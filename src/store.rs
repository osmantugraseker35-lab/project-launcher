//! Kurulu projeler: apps/<depo>/ altında dosyalar ve kurulu.json.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::{self, MAX_SIZE, Project, Release};
use crate::net;
use crate::update;

const RECORD: &str = "kurulu.json";

#[derive(Clone, Serialize, Deserialize)]
pub struct Installed {
    pub surum: String,
    pub calistir: String,
    pub sha256: String,
    pub boyut: u64,
    pub ad: String,
    pub aciklama: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub about: String,
}

pub struct Store {
    pub root: PathBuf,
}

impl Store {
    pub fn dir(&self, repo: &str) -> PathBuf {
        self.root.join("apps").join(repo)
    }

    /// Kaydı ve çalıştırılacak dosyası tam olan kurulum. Yarım kalan sayılmaz.
    pub fn installed(&self, repo: &str) -> Option<Installed> {
        let data = fs::read(self.dir(repo).join(RECORD)).ok()?;
        let i: Installed = serde_json::from_slice(&data).ok()?;
        (catalog::safe_name(&i.calistir) && self.dir(repo).join(&i.calistir).is_file()).then_some(i)
    }

    pub fn all(&self) -> Vec<(String, Installed)> {
        let Ok(entries) = fs::read_dir(self.root.join("apps")) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| catalog::safe_name(n))
            .filter_map(|n| self.installed(&n).map(|i| (n, i)))
            .collect()
    }

    /// Program açık mı: ortak mutex adı ya da exe'nin yazmaya kapalı olması.
    pub fn running(&self, repo: &str) -> bool {
        if mutex_exists(&format!("osmantugraseker35-lab-acik-{repo}")) {
            return true;
        }
        let Ok(entries) = fs::read_dir(self.dir(repo)) else {
            return false;
        };
        entries.flatten().any(|e| {
            let path = e.path();
            path.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) && OpenOptions::new().write(true).open(&path).is_err()
        })
    }

    pub fn install(&self, project: &Project, release: &Release, progress: &mut dyn FnMut(u64)) -> Result<(), String> {
        let repo = project.depo.as_str();
        let _lock = update::Lock::take(repo).ok_or(UPDATING)?;
        if self.running(repo) {
            return Err(OPEN.into());
        }
        let tmp = self.root.join("gecici").join(repo);
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).map_err(disk)?;
        let tag = release.etiket.clone().unwrap_or_else(|| format!("v{}", release.surum));
        let url = format!("{}/{}/releases/download/{tag}/{}", update::base(), project.repo(), release.dosya);
        let file = tmp.join(&release.dosya);
        let shared = update::Release {
            version: release.surum.clone(),
            file: release.dosya.clone(),
            size: release.boyut,
            sha256: release.sha256.clone(),
        };
        let mut fetch = |url: &str, sink: &mut dyn Write| net::get(url, sink);
        let result =
            update::download(&url, &file, &shared, &mut fetch, progress).map_err(disk).and_then(|()| self.place(project, release, &tmp));
        let _ = fs::remove_dir_all(&tmp);
        result
    }

    /// Doğrulanmış dosyayı hazırlayıp eski kurulumun yerine taşır.
    fn place(&self, project: &Project, release: &Release, tmp: &Path) -> Result<(), String> {
        let repo = project.depo.as_str();
        let ready = tmp.join("hazir");
        fs::create_dir(&ready).map_err(disk)?;
        let file = tmp.join(&release.dosya);
        let run = if release.dosya.to_ascii_lowercase().ends_with(".zip") {
            unzip(&file, &ready)?;
            let run = format!("{repo}.exe");
            if !ready.join(&run).is_file() {
                return Err(BROKEN.into());
            }
            run
        } else {
            fs::rename(&file, ready.join(&release.dosya)).map_err(disk)?;
            release.dosya.clone()
        };
        let record = Installed {
            surum: release.surum.clone(),
            calistir: run,
            sha256: release.sha256.clone(),
            boyut: release.boyut,
            ad: project.ad.clone(),
            aciklama: project.aciklama.clone(),
            name: project.name.clone(),
            about: project.about.clone(),
        };
        write_record(&ready, &record).map_err(disk)?;

        let target = self.dir(repo);
        fs::create_dir_all(self.root.join("apps")).map_err(disk)?;
        let old = tmp.join("eski");
        if target.exists() {
            // Programın kendi yanına yazdığı dosyalar güncellemede kaybolmasın.
            keep_extra(&target, &ready).map_err(disk)?;
            fs::rename(&target, &old).map_err(disk)?;
        }
        if let Err(e) = fs::rename(&ready, &target) {
            let _ = fs::rename(&old, &target);
            return Err(disk(e));
        }
        Ok(())
    }

    /// Program kendini güncellediyse kayıttaki sürüm geride kalır.
    pub fn refresh(&self, repo: &str, latest: &Release) {
        let Some(mut record) = self.installed(repo) else {
            return;
        };
        if record.sha256 != latest.sha256 && update::file_hash(&self.dir(repo).join(&record.calistir)).is_ok_and(|h| h == latest.sha256) {
            record.surum = latest.surum.clone();
            record.sha256 = latest.sha256.clone();
            record.boyut = latest.boyut;
            let _ = write_record(&self.dir(repo), &record);
        }
    }

    pub fn remove(&self, repo: &str) -> Result<(), String> {
        let _lock = update::Lock::take(repo).ok_or(UPDATING)?;
        if self.running(repo) {
            return Err(OPEN.into());
        }
        // Önce tek adımda kenara al: silme yarıda kalırsa kurulu görünmesin.
        let trash = self.root.join("gecici").join(format!("sil-{repo}"));
        let _ = fs::remove_dir_all(&trash);
        fs::create_dir_all(self.root.join("gecici")).map_err(disk)?;
        fs::rename(self.dir(repo), &trash).map_err(disk)?;
        let _ = fs::remove_dir_all(trash);
        Ok(())
    }
}

// Hatalar text.json anahtarı olarak döner.
const BROKEN: &str = "broken";
const OPEN: &str = "running";
const UPDATING: &str = "updating";

/// "Other" hatalar ya net.rs'in anahtarıdır ya da ortak güncelleyicinin bozuk dosya iletisi.
pub fn disk(e: io::Error) -> String {
    if e.kind() != io::ErrorKind::Other {
        return match e.raw_os_error() {
            Some(code) => format!("disk:{code}"),
            None => "disk".into(),
        };
    }
    match e.to_string().as_str() {
        key @ ("offline" | "cut" | "redirect" | "missing" | "server") => key.into(),
        _ => BROKEN.into(),
    }
}

fn write_record(dir: &Path, record: &Installed) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(record)?;
    fs::write(dir.join(RECORD), data)
}

pub fn mutex_exists(name: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    unsafe {
        let handle = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, net::wide(name).as_ptr());
        if handle.is_null() {
            return false;
        }
        CloseHandle(handle);
        true
    }
}

fn keep_extra(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        let kind = entry.file_type()?;
        let is_program = entry.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
        // Güncelleyici kalıntıları taşınmaz.
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let leftover = name.ends_with(".eski") || name.ends_with(".bozuk");
        if dest.exists() || is_program || leftover {
            continue;
        }
        if kind.is_dir() {
            fs::create_dir(&dest)?;
            keep_extra(&entry.path(), &dest)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

pub fn unzip(archive: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(archive).map_err(disk)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| BROKEN.to_string())?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|_| BROKEN.to_string())?;
        let path = entry.enclosed_name().ok_or(BROKEN)?;
        let raw = entry.name().replace('\\', "/");
        if entry.is_symlink() || raw.starts_with('/') || raw.contains(':') || raw.split('/').any(|p| p == "..") {
            return Err(BROKEN.into());
        }
        let out = dest.join(path);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(disk)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(disk)?;
        }
        let mut target = File::create(&out).map_err(disk)?;
        let mut limited = io::Read::take(&mut entry, MAX_SIZE - total + 1);
        total += io::copy(&mut limited, &mut target).map_err(|_| BROKEN.to_string())?;
        if total > MAX_SIZE {
            return Err(BROKEN.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atolye-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("out")).unwrap();
        dir
    }

    fn make_zip(path: &Path, entry: &str) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        zip.start_file(entry, SimpleFileOptions::default()).unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn zip_cannot_escape() {
        let dir = scratch("zip");
        let archive = dir.join("a.zip");
        for bad in ["../kacak", "a/../../kacak", "..\\kacak", "/kacak", "C:\\kacak"] {
            make_zip(&archive, bad);
            assert!(unzip(&archive, &dir.join("out")).is_err(), "{bad}");
        }
        assert!(!dir.join("kacak").exists());
        make_zip(&archive, "alt/iyi.txt");
        unzip(&archive, &dir.join("out")).unwrap();
        assert!(dir.join("out/alt/iyi.txt").is_file());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn open_program_is_noticed() {
        let dir = scratch("run");
        let store = Store { root: dir.clone() };
        fs::create_dir_all(store.dir("x")).unwrap();
        let exe = store.dir("x").join("x.exe");
        fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        assert!(!store.running("x"));
        let mut child =
            std::process::Command::new(&exe).args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(store.running("x"));
        assert!(store.remove("x").is_err());
        child.kill().unwrap();
        child.wait().unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn half_install_does_not_count() {
        let dir = scratch("half");
        let store = Store { root: dir.clone() };
        fs::create_dir_all(store.dir("x")).unwrap();
        fs::write(store.dir("x").join("x.exe"), b"yarim").unwrap();
        assert!(store.installed("x").is_none());
        fs::write(store.dir("x").join(RECORD), r#"{"surum":"1","calistir":"yok.exe","sha256":"","boyut":1,"ad":"X","aciklama":""}"#)
            .unwrap();
        assert!(store.installed("x").is_none());
        store.remove("x").unwrap();
        assert!(!store.dir("x").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
