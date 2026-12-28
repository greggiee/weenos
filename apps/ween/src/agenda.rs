//! Events from the calendars whose private iCal address the user has typed in. Google, Outlook,
//! iCloud and Nextcloud all have one. It is only read, and only from that address.

use std::{collections::HashMap, fs, io::Write, path::PathBuf, process::Stdio, sync::Mutex};

use jiff::{
    SignedDuration, Span, Timestamp, Zoned,
    civil::{Date, DateTime, Time, Weekday},
    tz::TimeZone,
};

/// One thing that happens, at one time.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub start: Zoned,
    pub end: Zoned,
    pub all_day: bool,
    pub title: String,
    pub place: String,
}

#[derive(Clone, Debug, Default)]
pub struct Calendar {
    pub name: String,
    events: Vec<Event>,
}

#[derive(Clone, Debug)]
struct Event {
    id: String,
    start: Moment,
    long: SignedDuration,
    title: String,
    place: String,
    rule: Option<Rule>,
    extra: Vec<Moment>,
    /// Not at these times, though the rule says so
    except: Vec<Moment>,
    /// Stands for this one of a row of events
    instead: Option<Moment>,
    cancelled: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Moment {
    at: DateTime,
    zone: TimeZone,
    all_day: bool,
}

impl Moment {
    fn zoned(&self) -> Option<Zoned> {
        self.at.to_zoned(self.zone.clone()).ok()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug)]
struct Rule {
    every: Every,
    step: i64,
    count: Option<usize>,
    until: Option<Moment>,
    /// Weekday, and which one of the month: 0 all, -1 the last
    days: Vec<(i8, Weekday)>,
    month_days: Vec<i8>,
    months: Vec<i8>,
    /// Which of the days found in a month count
    places: Vec<i32>,
    week_start: Weekday,
}

// ---------------------------------------------------------------- reading

fn weekday(text: &str) -> Option<Weekday> {
    use Weekday::*;
    let all = [("MO", Monday), ("TU", Tuesday), ("WE", Wednesday), ("TH", Thursday), ("FR", Friday), ("SA", Saturday), ("SU", Sunday)];
    all.iter().find(|(name, _)| *name == text).map(|(_, day)| *day)
}

/// `20261224`, `20261224T180000` in some zone, or `20261224T170000Z`.
fn moment(value: &str, zone: Option<&str>) -> Option<Moment> {
    let number = |from: usize, to: usize| value.get(from..to)?.parse::<i16>().ok();
    let day = Date::new(number(0, 4)?, number(4, 6)? as i8, number(6, 8)? as i8).ok()?;
    if value.len() < 15 {
        return Some(Moment { at: day.to_datetime(Time::midnight()), zone: TimeZone::system(), all_day: true });
    }
    let time = Time::new(number(9, 11)? as i8, number(11, 13)? as i8, number(13, 15)?.min(59) as i8, 0).ok()?;
    let zone = if value.ends_with('Z') {
        TimeZone::UTC
    } else {
        zone.and_then(|name| TimeZone::get(name.trim_matches('"')).ok()).unwrap_or_else(TimeZone::system)
    };
    Some(Moment { at: day.to_datetime(time), zone, all_day: false })
}

fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => match letters.next() {
                Some('n' | 'N') => out.push(' '),
                Some(other) => out.push(other),
                None => {}
            },
            letter if letter.is_control() => out.push(' '),
            letter => out.push(letter),
        }
    }
    out.trim().to_string()
}

fn rule(text: &str) -> Option<Rule> {
    let parts: HashMap<&str, &str> = text.split(';').filter_map(|part| part.split_once('=')).collect();
    let numbers = |key: &str| -> Vec<i32> {
        parts.get(key).iter().flat_map(|list| list.split(',')).filter_map(|one| one.parse().ok()).collect()
    };
    Some(Rule {
        every: match *parts.get("FREQ")? {
            "DAILY" => Every::Day,
            "WEEKLY" => Every::Week,
            "MONTHLY" => Every::Month,
            "YEARLY" => Every::Year,
            _ => return None,
        },
        step: parts.get("INTERVAL").and_then(|step| step.parse().ok()).unwrap_or(1).clamp(1, 1000),
        count: parts.get("COUNT").and_then(|count| count.parse().ok()),
        until: parts.get("UNTIL").and_then(|until| moment(until, None)),
        days: parts
            .get("BYDAY")
            .iter()
            .flat_map(|list| list.split(','))
            .filter_map(|day| {
                let (which, name) = day.split_at_checked(day.len().checked_sub(2)?)?;
                Some((if which.is_empty() { 0 } else { which.parse().ok()? }, weekday(name)?))
            })
            .collect(),
        month_days: numbers("BYMONTHDAY").into_iter().map(|day| day as i8).collect(),
        months: numbers("BYMONTH").into_iter().map(|month| month as i8).collect(),
        places: numbers("BYSETPOS"),
        week_start: parts.get("WKST").and_then(|day| weekday(day)).unwrap_or(Weekday::Monday),
    })
}

pub fn read(text: &str) -> Option<Calendar> {
    if !text.trim_start_matches('\u{feff}').trim_start().starts_with("BEGIN:VCALENDAR") {
        return None;
    }
    // long lines go on behind a space
    let text = text.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let mut calendar = Calendar::default();
    let mut event: Option<HashMap<String, Vec<(Option<String>, String)>>> = None;
    let mut inside = 0;
    for line in text.lines() {
        // a colon may stand between quotes in front of the value
        let mut quoted = false;
        let colon = line.char_indices().find(|(_, letter)| {
            quoted ^= *letter == '"';
            *letter == ':' && !quoted
        });
        let Some((colon, _)) = colon else { continue };
        let (head, value) = (&line[..colon], &line[colon + 1..]);
        let mut head = head.split(';');
        let name = head.next().unwrap_or_default().to_ascii_uppercase();
        let zone = head.find_map(|part| part.strip_prefix("TZID=")).map(str::to_string);
        match (name.as_str(), value) {
            ("BEGIN", "VEVENT") => (event, inside) = (Some(HashMap::new()), 0),
            ("END", "VEVENT") => calendar.events.extend(event.take().and_then(|parts| one(&parts))),
            // alarms and the like have titles of their own
            ("BEGIN", _) if event.is_some() => inside += 1,
            ("END", _) if event.is_some() => inside -= 1,
            ("X-WR-CALNAME", name) => calendar.name = plain(name),
            _ if inside == 0 => {
                if let Some(event) = &mut event {
                    event.entry(name).or_default().push((zone, value.to_string()));
                }
            }
            _ => {}
        }
    }
    Some(calendar)
}

fn one(parts: &HashMap<String, Vec<(Option<String>, String)>>) -> Option<Event> {
    let text = |key: &str| parts.get(key).and_then(|all| all.first()).map(|(_, value)| value.as_str());
    let times = |key: &str| -> Vec<Moment> {
        let all = parts.get(key).into_iter().flatten();
        all.flat_map(|(zone, value)| value.split(',').filter_map(|one| moment(one, zone.as_deref()))).collect()
    };
    let start = times("DTSTART").into_iter().next()?;
    let long = match (times("DTEND").first(), text("DURATION")) {
        (Some(end), _) => end.zoned()?.duration_since(&start.zoned()?),
        (None, Some(long)) => {
            let span: Span = long.parse().ok()?;
            start.zoned()?.checked_add(span).ok()?.duration_since(&start.zoned()?)
        }
        _ if start.all_day => SignedDuration::from_hours(24),
        _ => SignedDuration::ZERO,
    };
    Some(Event {
        id: text("UID").unwrap_or_default().to_string(),
        long: long.max(SignedDuration::ZERO),
        title: plain(text("SUMMARY").unwrap_or_default()),
        place: plain(text("LOCATION").unwrap_or_default()),
        rule: text("RRULE").and_then(rule),
        extra: times("RDATE"),
        except: times("EXDATE"),
        instead: times("RECURRENCE-ID").into_iter().next(),
        cancelled: text("STATUS") == Some("CANCELLED"),
        start,
    })
}

// ---------------------------------------------------------------- repeating

impl Rule {
    fn in_month(&self, first: Date, start: Date) -> Vec<Date> {
        let long = first.days_in_month();
        let mut days: Vec<i8> = if !self.month_days.is_empty() {
            let days = self.month_days.iter().map(|day| if *day < 0 { long + 1 + day } else { *day });
            days.filter(|day| (1..=long).contains(day)).collect()
        } else if !self.days.is_empty() {
            let all = |weekday: Weekday| (1..=long).filter(move |day| first.with().day(*day).build().is_ok_and(|date| date.weekday() == weekday));
            let picked = self.days.iter().flat_map(|(which, weekday)| {
                let all: Vec<i8> = all(*weekday).collect();
                match *which {
                    0 => all,
                    which if which > 0 => all.get(which as usize - 1).copied().into_iter().collect(),
                    which => all.iter().rev().nth((-which) as usize - 1).copied().into_iter().collect(),
                }
            });
            picked.collect()
        } else {
            // the 31st simply does not happen in April
            Some(start.day()).filter(|day| *day <= long).into_iter().collect()
        };
        if !self.month_days.is_empty() && !self.days.is_empty() {
            days.retain(|day| first.with().day(*day).build().is_ok_and(|date| self.days.iter().any(|(_, weekday)| *weekday == date.weekday())));
        }
        days.sort();
        days.dedup();
        if !self.places.is_empty() {
            let at = |place: &i32| if *place > 0 { days.get(*place as usize - 1) } else { days.iter().rev().nth((-place) as usize - 1) };
            days = self.places.iter().filter(|place| **place != 0).filter_map(at).copied().collect();
            days.sort();
        }
        days.into_iter().filter_map(|day| first.with().day(day).build().ok()).collect()
    }

    /// The days of the nth day, week, month or year.
    fn round(&self, start: Date, number: i64) -> Option<Vec<Date>> {
        let far = number.checked_mul(self.step)?;
        let month_fits = |date: &Date| self.months.is_empty() || self.months.contains(&date.month());
        Some(match self.every {
            Every::Day => {
                let day = start.checked_add(Span::new().try_days(far).ok()?).ok()?;
                let fits = self.days.is_empty() || self.days.iter().any(|(_, weekday)| *weekday == day.weekday());
                Some(day).filter(|day| fits && month_fits(day)).into_iter().collect()
            }
            Every::Week => {
                let into = start.weekday().since(self.week_start);
                let first = start.checked_sub(Span::new().days(into)).ok()?.checked_add(Span::new().try_weeks(far).ok()?).ok()?;
                let mut days: Vec<i8> = self.days.iter().map(|(_, day)| day.since(self.week_start)).collect();
                if days.is_empty() {
                    days.push(into);
                }
                days.sort();
                days.dedup();
                days.into_iter().filter_map(|day| first.checked_add(Span::new().days(day)).ok()).filter(month_fits).collect()
            }
            Every::Month => {
                let first = start.first_of_month().checked_add(Span::new().try_months(far).ok()?).ok()?;
                if month_fits(&first) { self.in_month(first, start) } else { Vec::new() }
            }
            Every::Year => {
                let year = start.first_of_year().checked_add(Span::new().try_years(far).ok()?).ok()?;
                let mut months = if self.months.is_empty() { vec![start.month()] } else { self.months.clone() };
                months.sort();
                let firsts = months.into_iter().filter_map(|month| year.with().month(month).build().ok());
                firsts.flat_map(|first| self.in_month(first, start)).collect()
            }
        })
    }

    fn days(&self, start: &Moment, last: Date) -> Vec<Date> {
        let first = start.at.date();
        let mut found = Vec::new();
        for number in 0..40_000 {
            let Some(days) = self.round(first, number) else { break };
            for day in days.into_iter().filter(|day| *day >= first) {
                let late = self.until.as_ref().is_some_and(|until| {
                    if until.all_day || start.all_day {
                        day > until.at.date()
                    } else {
                        let now = Moment { at: day.to_datetime(start.at.time()), ..start.clone() };
                        now.zoned().zip(until.zoned()).is_some_and(|(now, until)| now > until)
                    }
                });
                if late || day > last || self.count.is_some_and(|count| found.len() >= count) {
                    return found;
                }
                found.push(day);
            }
        }
        found
    }
}

/// Everything that happens in between, from all calendars, in order.
pub fn between(calendars: &[Calendar], from: &Zoned, to: &Zoned) -> Vec<Entry> {
    let mut entries = Vec::new();
    for calendar in calendars {
        let instead: Vec<(&str, Timestamp)> = calendar
            .events
            .iter()
            .filter_map(|event| Some((event.id.as_str(), event.instead.as_ref()?.zoned()?.timestamp())))
            .collect();
        for event in &calendar.events {
            let mut starts = vec![event.start.clone()];
            if let Some(rule) = event.rule.as_ref().filter(|_| event.instead.is_none()) {
                // the zone of the event may already have tomorrow
                let last = to.date().tomorrow().unwrap_or(to.date());
                let at = |day: Date| Moment { at: day.to_datetime(event.start.at.time()), ..event.start.clone() };
                starts = rule.days(&event.start, last).into_iter().map(at).collect();
            }
            starts.extend(event.extra.iter().cloned());
            for start in starts {
                let Some(at) = start.zoned() else { continue };
                let gone = event.cancelled
                    || event.except.iter().any(|except| except.zoned().is_some_and(|except| except.timestamp() == at.timestamp()))
                    || event.instead.is_none() && instead.contains(&(event.id.as_str(), at.timestamp()));
                let Ok(end) = at.checked_add(event.long) else { continue };
                if gone || at >= *to || end < *from || (end == *from && !event.long.is_zero()) {
                    continue;
                }
                let here = TimeZone::system();
                entries.push(Entry {
                    start: at.with_time_zone(here.clone()),
                    end: end.with_time_zone(here),
                    all_day: start.all_day,
                    title: event.title.clone(),
                    place: event.place.clone(),
                });
            }
        }
    }
    entries.sort_by(|a, b| (a.start.date(), !a.all_day, &a.start).cmp(&(b.start.date(), !b.all_day, &b.start)));
    entries.dedup();
    entries
}

// ---------------------------------------------------------------- the addresses

fn file() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| crate::home().join(".config"));
    config.join("ween/calendars")
}

/// Whoever has such an address can read the calendar, so nobody else may read the file.
pub fn addresses() -> Vec<String> {
    let text = fs::read_to_string(file()).unwrap_or_default();
    text.lines().filter(|line| line.starts_with("https://")).map(str::to_string).collect()
}

pub fn keep(addresses: &[String]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let (file, draft) = (file(), file().with_extension("new"));
    fs::create_dir_all(file.parent().unwrap())?;
    let _ = fs::remove_file(&draft);
    let mut out = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&draft)?;
    out.write_all(addresses.join("\n").as_bytes())?;
    fs::rename(draft, file)
}

/// `webcal://` is the same thing under another name.
pub fn tidy(address: &str) -> Option<String> {
    let address = address.trim();
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("webcal://"))?;
    let fine = rest.contains('.') && !rest.contains(|c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\'));
    fine.then(|| format!("https://{rest}"))
}

/// Never shows the address, not even to the list of running programs.
pub async fn fetch(address: String) -> Option<Calendar> {
    use tokio::io::AsyncWriteExt;
    let mut curl = tokio::process::Command::new("curl");
    curl.args(["-fsSL", "--proto", "=https", "--max-time", "30", "--max-filesize", "30000000", "--compressed", "-K", "-"]);
    let mut child = curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true).spawn().ok()?;
    child.stdin.take()?.write_all(format!("url = \"{address}\"\n").as_bytes()).await.ok()?;
    let output = child.wait_with_output().await.ok()?;
    let text = output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())?;
    tokio::task::spawn_blocking(move || read(&text)).await.ok()?
}

/// All of them; one that does not answer keeps what it said last.
pub async fn all() -> Vec<Calendar> {
    static LAST: Mutex<Vec<(String, Calendar)>> = Mutex::new(Vec::new());
    let news = addresses().into_iter().map(|address| async { (address.clone(), fetch(address).await) });
    let news = futures_util::future::join_all(news).await;
    let mut last = LAST.lock().unwrap();
    let old = std::mem::take(&mut *last);
    for (address, calendar) in news {
        let calendar = calendar.or_else(|| old.iter().find(|(known, _)| *known == address).map(|(_, old)| old.clone()));
        last.extend(calendar.map(|calendar| (address, calendar)));
    }
    last.iter().map(|(_, calendar)| calendar.clone()).collect()
}

/// `14:30`, or nothing for a whole day.
pub fn time(entry: &Entry) -> String {
    if entry.all_day { String::new() } else { format!("{:02}:{:02}", entry.start.hour(), entry.start.minute()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(event: &str, from: &str, to: &str) -> Vec<String> {
        let text = format!("BEGIN:VCALENDAR\r\nX-WR-CALNAME:Mine\r\n{event}\r\nEND:VCALENDAR\r\n");
        let calendar = read(&text).unwrap();
        assert_eq!(calendar.name, "Mine");
        let at = |day: &str| day.parse::<Date>().unwrap().to_zoned(TimeZone::system()).unwrap();
        between(&[calendar], &at(from), &at(to)).iter().map(|entry| format!("{} {}", entry.start.strftime("%m-%d"), entry.title)).collect()
    }

    fn event(start: &str, rule: &str) -> String {
        format!("BEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:{start}\r\nSUMMARY:x\r\n{rule}\r\nEND:VEVENT")
    }

    #[test]
    fn events_repeat_as_google_writes_them() {
        let year = |start: &str, rule: &str| days(&event(start, rule), "2026-01-01", "2027-01-01").join(",").replace(" x", "");
        assert_eq!(year("20260105", "RRULE:FREQ=WEEKLY;COUNT=4;BYDAY=MO,WE"), "01-05,01-07,01-12,01-14");
        assert_eq!(year("20260105", "RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=20260202;BYDAY=MO"), "01-05,01-19,02-02");
        assert_eq!(year("20260131", "RRULE:FREQ=MONTHLY;COUNT=3"), "01-31,03-31,05-31");
        assert_eq!(year("20260130", "RRULE:FREQ=MONTHLY;BYDAY=-1FR;COUNT=3"), "01-30,02-27,03-27");
        assert_eq!(year("20260113", "RRULE:FREQ=MONTHLY;BYDAY=2TU;COUNT=2"), "01-13,02-10");
        assert_eq!(year("20260101", "RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=2"), "01-30,02-27");
        assert_eq!(year("19900302", "RRULE:FREQ=YEARLY"), "03-02");
        assert_eq!(year("20260101", "RRULE:FREQ=DAILY;COUNT=4\r\nEXDATE;VALUE=DATE:20260102,20260103"), "01-01,01-04");
    }

    #[test]
    fn one_of_a_row_can_move_and_text_is_unfolded() {
        let row = "BEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=Europe/Budapest:20260302T180000\r\nDTEND;TZID=Europe/Budapest:20260302T190000\r\n\
                   RRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Long na\r\n me\\, yes\r\nBEGIN:VALARM\r\nSUMMARY:no\r\nEND:VALARM\r\nEND:VEVENT\r\n\
                   BEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20260303T170000Z\r\nDTSTART:20260310T170000Z\r\nSUMMARY:moved\r\nEND:VEVENT\r\n\
                   BEGIN:VEVENT\r\nUID:b\r\nDTSTART:20260304T120000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:never\r\nEND:VEVENT";
        let found = days(row, "2026-03-01", "2026-04-01");
        assert_eq!(found, ["03-02 Long name, yes", "03-04 Long name, yes", "03-10 moved"]);
        assert!(read("<html>").is_none());
    }

    #[test]
    fn only_safe_addresses_are_taken() {
        assert_eq!(tidy(" webcal://a.b/c.ics "), Some("https://a.b/c.ics".into()));
        assert!(tidy("http://a.b/c.ics").is_none() && tidy("https://a.b/c\"\noutput = x").is_none());
    }
}
