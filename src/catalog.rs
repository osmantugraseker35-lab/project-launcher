//! Katalog ve surum.json okuma. Buradan geçmeyen hiçbir ad dosya yoluna ya da adrese girmez.

use serde::{Deserialize, Serialize};

pub const MAX_SIZE: u64 = 600 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub surum: String,
    pub dosya: String,
    pub boyut: u64,
    pub sha256: String,
    /// Boşsa dosya son sürümden indirilir.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etiket: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    /// Sabit kimlik: kurulum klasörü, exe ve mutex adı. Depo adı değişse de aynı kalır.
    pub depo: String,
    /// Deponun şimdiki adı, kimlikten farklıysa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adres: Option<String>,
    pub ad: String,
    pub aciklama: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yayin: Option<Release>,
}

#[derive(Deserialize)]
struct Catalog {
    projeler: Vec<serde_json::Value>,
}

impl Project {
    pub fn repo(&self) -> &str {
        self.adres.as_deref().unwrap_or(&self.depo)
    }

    /// surum.json'daki exe ya eski kimliği ya da deponun yeni adını taşır.
    pub fn owns(&self, file: &str) -> bool {
        file.strip_suffix(".exe").is_some_and(|stem| stem == self.depo || stem == self.repo())
    }
}

/// Depo, dosya ve etiket adları: tek parça, ayraçsız.
pub fn safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with('.')
        && !s.ends_with('.')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !reserved(s)
}

fn reserved(s: &str) -> bool {
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")))
}

pub fn valid_release(r: &Release) -> bool {
    let name = r.dosya.to_ascii_lowercase();
    parse_version(&r.surum).is_some()
        && safe_name(&r.dosya)
        && (name.ends_with(".exe") || name.ends_with(".zip"))
        && r.etiket.as_deref().is_none_or(safe_name)
        && r.boyut > 0
        && r.boyut <= MAX_SIZE
        && r.sha256.len() == 64
        && r.sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Bozuk satırlar atlanır, geri kalanı kullanılır.
pub fn parse_catalog(data: &[u8]) -> Option<Vec<Project>> {
    let catalog: Catalog = serde_json::from_slice(data).ok()?;
    let mut out: Vec<Project> = Vec::new();
    for value in catalog.projeler {
        let Ok(mut p) = serde_json::from_value::<Project>(value) else {
            continue;
        };
        if !safe_name(&p.depo) || p.depo == "atolye" || p.ad.trim().is_empty() || out.iter().any(|q| q.depo == p.depo) {
            continue;
        }
        p.adres = p.adres.filter(|a| safe_name(a));
        for (text, limit) in [(&mut p.ad, 60), (&mut p.name, 60), (&mut p.aciklama, 240), (&mut p.about, 240)] {
            *text = text.chars().take(limit).collect();
        }
        // Etiketli kayıtların dosya adı projeler.json'da elle yazılır.
        p.yayin = p.yayin.take().filter(|r| valid_release(r) && (r.etiket.is_some() || p.owns(&r.dosya)));
        out.push(p);
    }
    Some(out)
}

fn parse_version(s: &str) -> Option<[u64; 4]> {
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut out = [0; 4];
    for (i, part) in s.split('.').enumerate() {
        *out.get_mut(i)? = part.parse().ok()?;
    }
    Some(out)
}

pub fn newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("1.10.0", "1.9.9"));
        assert!(newer("v2.0", "1.99"));
        assert!(!newer("1.2.3", "1.2.3"));
        assert!(!newer("1.2", "1.2.0"));
        assert!(!newer("bozuk", "1.0.0"));
    }

    #[test]
    fn release_checks() {
        let good = Release { surum: "1.2.3".into(), dosya: "suret.exe".into(), boyut: 5, sha256: "a".repeat(64), etiket: None };
        assert!(valid_release(&good));
        for bad in ["../x.exe", "a/b.exe", "a\\b.exe", "C:x.exe", "x.bat", "con.exe", ".exe"] {
            let r = Release { dosya: bad.into(), ..good.clone() };
            assert!(!valid_release(&r), "{bad}");
        }
        assert!(!valid_release(&Release { sha256: "ab".into(), ..good.clone() }));
        assert!(!valid_release(&Release { etiket: Some("..".into()), ..good }));
    }

    #[test]
    fn renamed_repo_keeps_identity() {
        let json = r#"{"projeler":[
            {"depo":"cizelge","adres":"school-timetable","ad":"Çizelge","aciklama":""},
            {"depo":"suret","adres":"../baskasi","ad":"Suret","aciklama":""}
        ]}"#;
        let list = parse_catalog(json.as_bytes()).unwrap();
        assert_eq!((list[0].depo.as_str(), list[0].repo()), ("cizelge", "school-timetable"));
        assert_eq!(list[1].repo(), "suret");
    }

    #[test]
    fn catalog_rejects_a_foreign_exe_name() {
        let sha = "a".repeat(64);
        let row = |file: &str| {
            format!(
                r#"{{"projeler":[{{"depo":"cizelge","adres":"school-timetable","ad":"Ç","aciklama":"","yayin":{{"surum":"1","dosya":"{file}","boyut":1,"sha256":"{sha}"}}}}]}}"#
            )
        };
        let kept = |file: &str| parse_catalog(row(file).as_bytes()).unwrap()[0].yayin.is_some();
        assert!(kept("cizelge.exe") && kept("school-timetable.exe"));
        assert!(!kept("other.exe"));
    }

    #[test]
    fn catalog_drops_bad_rows() {
        let json = r#"{"projeler":[
            {"depo":"suret","ad":"Suret","aciklama":"x","komut":"cmd /c del"},
            {"depo":"../..","ad":"Kötü","aciklama":""},
            {"depo":"suret","ad":"Tekrar","aciklama":""},
            {"ad":"deposuz"},
            {"depo":"kanca","ad":"Kanca","aciklama":"","yayin":{"surum":"1","dosya":"..\\a.exe","boyut":1,"sha256":"0"}}
        ]}"#;
        let list = parse_catalog(json.as_bytes()).unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[1].yayin.is_none());
        assert!(parse_catalog(b"{}").is_none());
    }
}
