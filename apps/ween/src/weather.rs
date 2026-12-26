//! The weather from open-meteo.com. Only the town that the user typed is sent, and only while the widget is up.

use serde::Deserialize;

#[derive(Clone, Debug, PartialEq)]
pub struct Weather {
    pub town: String,
    pub now: f32,
    pub sky: &'static str,
    /// Weekday (Monday is 0), sky, lowest and highest.
    pub days: Vec<(usize, &'static str, f32, f32)>,
}

#[derive(Deserialize)]
struct Places {
    results: Vec<Place>,
}

#[derive(Deserialize)]
struct Place {
    name: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct Forecast {
    current: Current,
    daily: Daily,
}

#[derive(Deserialize)]
struct Current {
    temperature_2m: f32,
    weather_code: u32,
    is_day: u8,
}

#[derive(Deserialize)]
struct Daily {
    time: Vec<String>,
    weather_code: Vec<u32>,
    temperature_2m_max: Vec<f32>,
    temperature_2m_min: Vec<f32>,
}

/// Icon of a WMO weather code.
fn sky(code: u32, day: bool) -> &'static str {
    match code {
        0 if day => "weather-clear-symbolic",
        0 => "weather-clear-night-symbolic",
        1 | 2 if day => "weather-few-clouds-symbolic",
        1 | 2 => "weather-few-clouds-night-symbolic",
        3 => "weather-overcast-symbolic",
        45 | 48 => "weather-fog-symbolic",
        51..=57 | 80 => "weather-showers-scattered-symbolic",
        61..=67 | 81 | 82 => "weather-showers-symbolic",
        71..=77 | 85 | 86 => "weather-snow-symbolic",
        95..=99 => "weather-storm-symbolic",
        _ => "weather-symbolic",
    }
}

async fn fetch(address: &str, values: &[String]) -> Option<Vec<u8>> {
    let mut curl = tokio::process::Command::new("curl");
    curl.args(["-fsSG", "--max-time", "15", "--max-filesize", "1000000", "--url", address]);
    for value in values {
        curl.args(["--data-urlencode", value]);
    }
    let output = curl.output().await.ok()?;
    output.status.success().then_some(output.stdout)
}

fn put_together(place: Place, forecast: &[u8]) -> Option<Weather> {
    let Forecast { current, daily } = serde_json::from_slice(forecast).ok()?;
    let days = daily
        .time
        .iter()
        .zip(&daily.weather_code)
        .zip(daily.temperature_2m_min.iter().zip(&daily.temperature_2m_max))
        .filter_map(|((day, code), (low, high))| {
            let day: jiff::civil::Date = day.parse().ok()?;
            Some((day.weekday().to_monday_zero_offset() as usize, sky(*code, true), *low, *high))
        })
        .collect();
    Some(Weather {
        town: place.name,
        now: current.temperature_2m,
        sky: sky(current.weather_code, current.is_day == 1),
        days,
    })
}

pub async fn read(town: &str) -> Option<Weather> {
    let places = fetch(
        "https://geocoding-api.open-meteo.com/v1/search",
        &[format!("name={}", town.trim()), "count=1".into()],
    )
    .await?;
    let place = serde_json::from_slice::<Places>(&places).ok()?.results.into_iter().next()?;
    let forecast = fetch(
        "https://api.open-meteo.com/v1/forecast",
        &[
            format!("latitude={}", place.latitude),
            format!("longitude={}", place.longitude),
            "current=temperature_2m,weather_code,is_day".into(),
            "daily=weather_code,temperature_2m_max,temperature_2m_min".into(),
            "timezone=auto".into(),
            "forecast_days=5".into(),
        ],
    )
    .await?;
    put_together(place, &forecast)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forecast_is_understood() {
        let place = Place { name: "London".into(), latitude: 51.5, longitude: -0.1 };
        let text = br#"{"latitude":51.49,"current":{"time":"2026-12-26T09:30","temperature_2m":12.4,"weather_code":3,"is_day":1},
            "daily":{"time":["2026-12-26","2026-12-27"],"weather_code":[61,0],
            "temperature_2m_max":[13.0,11.2],"temperature_2m_min":[6.7,5.6]}}"#;
        let weather = put_together(place, text).unwrap();
        assert_eq!((weather.now, weather.sky), (12.4, "weather-overcast-symbolic"));
        // 26 December 2026 is a Saturday
        assert_eq!(weather.days[0], (5, "weather-showers-symbolic", 6.7, 13.0));
        assert_eq!(weather.days[1].1, "weather-clear-symbolic");
    }
}
