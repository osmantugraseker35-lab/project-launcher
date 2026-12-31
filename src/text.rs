//! Bütün metinler text.json'da. Rust tarafı yalnızca anahtar taşır, sayfa çevirir.

use serde_json::Value;

pub const ALL: &str = include_str!("text.json");

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    En,
    Tr,
}

impl Lang {
    /// Seçim yapılmadıysa sistem dili ne olursa olsun İngilizce.
    pub fn from_saved(saved: Option<&str>) -> Lang {
        match saved {
            Some("tr") => Lang::Tr,
            _ => Lang::En,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Tr => "tr",
        }
    }

    pub fn get(self, key: &str) -> String {
        let table: Value = serde_json::from_str(ALL).unwrap_or_default();
        table[self.code()][key].as_str().unwrap_or(key).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Kodun kullandığı, sayfada t('…') ile geçmeyen anahtarlar.
    const FROM_CODE: &[&str] = &[
        "title",
        "other",
        "updated",
        "stillOpen",
        "offline",
        "cut",
        "redirect",
        "missing",
        "server",
        "list",
        "broken",
        "disk",
        "running",
        "updating",
        "noRelease",
        "missingProgram",
        "cannotOpen",
        "recordsLeft",
        "noWindow",
    ];

    #[test]
    fn every_text_exists_in_both_languages() {
        let table: BTreeMap<String, BTreeMap<String, String>> = serde_json::from_str(ALL).unwrap();
        let (en, tr) = (&table["en"], &table["tr"]);
        assert_eq!(en.keys().collect::<Vec<_>>(), tr.keys().collect::<Vec<_>>());
        for (key, text) in en {
            assert!(!text.is_empty() && !tr[key].is_empty(), "{key}");
            assert_eq!(text.contains("{v}"), tr[key].contains("{v}"), "{key}");
        }
        let page = include_str!("ui.html");
        let used = page.split("t('").skip(1).filter_map(|rest| rest.split_once('\'')).map(|(key, _)| key);
        for key in used.filter(|k| k.chars().all(char::is_alphabetic) && !k.is_empty()).chain(FROM_CODE.iter().copied()) {
            assert!(en.contains_key(key), "{key}");
        }
    }

    #[test]
    fn english_unless_turkish_was_chosen() {
        assert_eq!(Lang::from_saved(None), Lang::En);
        assert_eq!(Lang::from_saved(Some("de")), Lang::En);
        assert_eq!(Lang::from_saved(Some("tr")), Lang::Tr);
    }

    #[test]
    fn every_program_is_described_twice() {
        let projects: Vec<BTreeMap<String, String>> = serde_json::from_str(include_str!("../projeler.json")).unwrap();
        for p in projects {
            for key in ["depo", "ad", "aciklama", "name", "about"] {
                assert!(p.get(key).is_some_and(|v| !v.is_empty()), "{:?} {key}", p.get("depo"));
            }
        }
    }
}
