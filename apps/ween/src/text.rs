//! Translations: the first column of text.tsv is English and is also the key.

use std::{collections::HashMap, sync::LazyLock};

const LANGUAGES: [&str; 8] = ["en", "hu", "de", "es", "fr", "it", "pt", "pl"];

static TABLE: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let wanted = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
        .unwrap_or_default();
    let column = LANGUAGES.iter().position(|code| wanted.starts_with(code)).unwrap_or(0);
    column_of(column)
});

fn column_of(column: usize) -> HashMap<&'static str, &'static str> {
    include_str!("text.tsv")
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let key = cells.next()?;
            let value = if column == 0 { key } else { cells.nth(column - 1)? };
            Some((key, value))
        })
        .collect()
}

/// The text in the user's language, or in English where a translation is missing.
pub fn t(english: &'static str) -> &'static str {
    TABLE.get(english).copied().unwrap_or(english)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_has_every_language() {
        for line in include_str!("text.tsv").lines() {
            let cells: Vec<_> = line.split('\t').collect();
            assert_eq!(cells.len(), LANGUAGES.len(), "{line}");
            assert!(cells.iter().all(|cell| !cell.trim().is_empty()), "{line}");
        }
    }

    #[test]
    fn every_used_text_is_translated() {
        let known = column_of(1);
        let sources = [
            include_str!("main.rs"),
            include_str!("view.rs"),
            include_str!("widgets.rs"),
            include_str!("applet.rs"),
        ];
        for source in sources {
            for (at, _) in source.match_indices("t(\"") {
                if source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let key = source[at + 3..].split('"').next().unwrap();
                assert!(known.contains_key(key), "not translated: {key}");
            }
        }
        let layouts = crate::look::LAYOUTS.iter().map(|layout| layout.about);
        let checks = crate::system::anticheat().into_iter().map(|(name, _)| name);
        let names = crate::look::EFFECTS.iter().map(|effect| effect.1);
        let glasses = crate::look::GLASSES.iter().map(|glass| glass.0);
        let habits = crate::look::OPENS.iter().map(|(_, name)| *name);
        let kinds = crate::look::KINDS.iter().map(|(_, name)| *name);
        let dates = crate::widgets::MONTHS.into_iter().chain(crate::widgets::DAYS);
        let more = habits.chain(kinds).chain(dates);
        for key in layouts.chain(checks).chain(names).chain(glasses).chain(more) {
            assert!(known.contains_key(key), "not translated: {key}");
        }
    }
}
