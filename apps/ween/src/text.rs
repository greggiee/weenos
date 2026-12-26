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
}

/// Every `t("…")` in these files, and every one of the keys, has to be in the table.
#[cfg(test)]
pub fn check<'a>(sources: &[&'a str], keys: impl Iterator<Item = &'a str>) {
    let known = column_of(1);
    let mut used: Vec<&str> = keys.collect();
    for source in sources {
        for (at, _) in source.match_indices("t(\"") {
            if !source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                used.push(source[at + 3..].split('"').next().unwrap());
            }
        }
    }
    let missing: Vec<_> = used.into_iter().filter(|key| !known.contains_key(key)).collect();
    assert!(missing.is_empty(), "not translated: {missing:#?}");
}
