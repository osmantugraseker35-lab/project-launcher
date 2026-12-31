#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod net;
mod store;
mod text;
// Güncelleyici exe'lerle ortaktır.
#[allow(dead_code)]
mod update;

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::IconExtWindows;
use tao::window::{Icon, Theme, WindowBuilder};
use wry::http::Request;
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

use catalog::{Project, Release};
use net::wide;
use store::Store;
use text::Lang;

const NAME: &str = "atolye";
/// Depo ve exe adı. Veri klasörü ile mutex NAME olarak kalır.
const REPO: &str = "project-launcher";
const LANG: &str = "lang:";
const THEME: &str = "theme:";
const UI: &str = include_str!("ui.html");

#[derive(Default)]
struct State {
    projects: Vec<Project>,
    /// Bu açılışta surum.json'dan okunanlar.
    fresh: BTreeMap<String, Release>,
    busy: BTreeMap<String, u64>,
    errors: BTreeMap<String, String>,
    checking: bool,
    checked: bool,
    /// Üstteki duyuru: anahtar ve varsa sürüm.
    note: Option<(String, String)>,
}

impl State {
    fn project(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|p| p.depo == id)
    }

    fn latest(&self, repo: &str) -> Option<Release> {
        self.fresh.get(repo).cloned().or_else(|| self.project(repo)?.yayin.clone())
    }
}

struct App {
    state: Mutex<State>,
    store: Store,
    /// Projelerin kayıt klasörlerinin kökü.
    records: PathBuf,
    proxy: EventLoopProxy<String>,
}

impl App {
    /// Katalogdaki sıra korunur, katalogda kalmamış kurulular sona eklenir.
    fn rows(&self, state: &State) -> Vec<Value> {
        let installed: BTreeMap<_, _> = self.store.all().into_iter().collect();
        let mut names: Vec<&str> = state.projects.iter().map(|p| p.depo.as_str()).collect();
        let listed: HashSet<&str> = names.iter().copied().collect();
        names.extend(installed.keys().map(String::as_str).filter(|n| !listed.contains(n)));
        names
            .into_iter()
            .filter_map(|repo| {
                let project = state.project(repo);
                let latest = state.latest(repo);
                let local = installed.get(repo);
                let (ad, aciklama, name, about) = match (project, local) {
                    (Some(p), _) => (&p.ad, &p.aciklama, &p.name, &p.about),
                    (None, Some(i)) => (&i.ad, &i.aciklama, &i.name, &i.about),
                    (None, None) => return None,
                };
                // İngilizcesi olmayan eski kayıtlarda Türkçesi görünür.
                let en_name = if name.is_empty() { ad } else { name };
                let en_about = if about.is_empty() { aciklama } else { about };
                if local.is_none() && latest.is_none() {
                    return None;
                }
                let update = local.zip(latest.as_ref()).filter(|(i, l)| i.sha256 != l.sha256 && catalog::newer(&l.surum, &i.surum));
                Some(json!({
                    "id": repo,
                    "name": { "en": en_name, "tr": ad },
                    "about": { "en": en_about, "tr": aciklama },
                    "size": local.map(|i| i.boyut).or(latest.as_ref().map(|l| l.boyut)),
                    "next": update.map(|(_, l)| l.surum.as_str()),
                    "installed": local.is_some(),
                    "progress": state.busy.get(repo),
                    "error": state.errors.get(repo),
                    "records": local.is_some() && self.records.join(repo).is_dir(),
                }))
            })
            .collect()
    }

    fn publish(&self) {
        let state = self.state.lock().unwrap();
        let view = json!({
            "rows": self.rows(&state),
            "checking": state.checking,
            "note": state.note,
        });
        // Kilit bırakılmadan gönderilir ki eski bir görünüm yenisinin ardından gelmesin.
        let _ = self.proxy.send_event(format!("render({view})"));
    }

    fn cache(&self) -> PathBuf {
        self.store.root.join("katalog.json")
    }

    /// Her açılışta bir kez: katalog, sonra sürüm bilgileri.
    fn check(&self) {
        let url = format!("{}/{REPO}/releases/download/katalog/katalog.json", update::base());
        let mut data = Vec::new();
        let online =
            net::get(&url, &mut data).map_err(store::disk).and_then(|()| catalog::parse_catalog(&data).ok_or_else(|| "list".to_string()));
        match online {
            Ok(projects) => {
                let tmp = self.cache().with_extension("yeni");
                if fs::write(&tmp, &data).is_ok() {
                    let _ = fs::rename(tmp, self.cache());
                }
                self.state.lock().unwrap().projects = projects;
                self.publish();
            }
            Err(e) => {
                let mut state = self.state.lock().unwrap();
                state.checking = false;
                state.note = Some((e, String::new()));
                drop(state);
                return self.publish();
            }
        }

        // Etiketli kayıtların surum.json'u yoktur.
        let projects: Vec<Project> = {
            let state = self.state.lock().unwrap();
            state.projects.iter().filter(|p| p.yayin.as_ref().is_none_or(|y| y.etiket.is_none())).cloned().collect()
        };
        std::thread::scope(|scope| {
            for project in &projects {
                scope.spawn(move || {
                    if let Some(release) = fetch_release(project) {
                        let repo = &project.depo;
                        self.store.refresh(repo, &release);
                        let mut state = self.state.lock().unwrap();
                        state.fresh.insert(repo.clone(), release);
                        drop(state);
                        self.publish();
                    }
                });
            }
        });
        self.state.lock().unwrap().checking = false;
        self.publish();
    }

    fn start_check(self: &Arc<Self>) {
        let mut state = self.state.lock().unwrap();
        let first = !state.checked;
        if first {
            state.checked = true;
            state.checking = true;
            if let Ok(data) = fs::read(self.cache()) {
                state.projects = catalog::parse_catalog(&data).unwrap_or_default();
            }
        }
        drop(state);
        self.publish();
        if !first {
            return;
        }

        let app = self.clone();
        std::thread::spawn(move || app.check());

        let app = self.clone();
        std::thread::spawn(move || {
            let Ok(exe) = std::env::current_exe() else {
                return;
            };
            if let Some(version) = self_update(&exe) {
                app.state.lock().unwrap().note = Some(("updated".into(), version));
                app.publish();
            }
        });
    }

    fn download(self: &Arc<Self>, repo: String) {
        {
            let mut state = self.state.lock().unwrap();
            if state.busy.contains_key(&repo) {
                return;
            }
            state.busy.insert(repo.clone(), 0);
            state.errors.remove(&repo);
        }
        self.publish();
        let app = self.clone();
        std::thread::spawn(move || {
            let result = app.fetch_and_install(&repo);
            app.state.lock().unwrap().busy.remove(&repo);
            app.finish(repo, result);
        });
    }

    fn finish(&self, repo: String, result: Result<(), String>) {
        let mut state = self.state.lock().unwrap();
        match result {
            Ok(()) => state.errors.remove(&repo),
            Err(text) => state.errors.insert(repo, text),
        };
        drop(state);
        self.publish();
    }

    fn fetch_and_install(&self, repo: &str) -> Result<(), String> {
        let found = {
            let state = self.state.lock().unwrap();
            state.project(repo).cloned().zip(state.latest(repo))
        };
        let Some((project, mut release)) = found else {
            return Err("noRelease".into());
        };
        // Açılıştan beri yeni sürüm çıkmış olabilir.
        if release.etiket.is_none()
            && let Some(fresh) = fetch_release(&project)
        {
            release = fresh.clone();
            let mut state = self.state.lock().unwrap();
            state.fresh.insert(repo.to_string(), fresh);
        }
        let mut shown = 0;
        let size = release.boyut;
        self.store.install(&project, &release, &mut |done| {
            let percent = done * 100 / size;
            if percent != shown {
                shown = percent;
                let mut state = self.state.lock().unwrap();
                state.busy.insert(repo.to_string(), percent);
                drop(state);
                self.publish();
            }
        })
    }

    fn open(&self, repo: &str) -> Result<(), String> {
        let installed = self.store.installed(repo).ok_or("missingProgram")?;
        let dir = self.store.dir(repo);
        // 0.4'ten önceki kanca penceresiz bir sunucu; ayarsız açılabildiği tek kip deneme kipi.
        let old_kanca = repo == "kanca" && catalog::newer("0.4.0", &installed.surum);
        let args = if old_kanca { "--dene" } else { "" };
        // Çift tıklamayla aynı: konsol programı kendi penceresini ve çıktısını alır.
        let code = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                wide("open").as_ptr(),
                wide(&dir.join(&installed.calistir).to_string_lossy()).as_ptr(),
                wide(args).as_ptr(),
                wide(&dir.to_string_lossy()).as_ptr(),
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            )
        };
        if code as usize > 32 { Ok(()) } else { Err("cannotOpen".into()) }
    }

    fn remove(self: &Arc<Self>, repo: String, records: bool) {
        let app = self.clone();
        std::thread::spawn(move || {
            let mut result = app.store.remove(&repo);
            if result.is_ok() && records {
                let dir = app.records.join(&repo);
                if dir.is_dir() && fs::remove_dir_all(dir).is_err() {
                    result = Err("recordsLeft".into());
                }
            }
            app.finish(repo, result);
        });
    }

    fn command(self: &Arc<Self>, text: &str) {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return;
        };
        let cmd = message["cmd"].as_str().unwrap_or("");
        if cmd == "ready" {
            return self.start_check();
        }
        if cmd == "theme" {
            let dark = message["value"] == "dark";
            let name = if dark { "dark" } else { "light" };
            let _ = fs::write(self.store.root.join("tema"), name);
            // Başlık çubuğu pencerenin iş parçacığında değişir.
            let _ = self.proxy.send_event(format!("{THEME}{name}"));
            return;
        }
        if cmd == "language" {
            let lang = Lang::from_saved(message["value"].as_str());
            let _ = fs::write(self.store.root.join("language"), lang.code());
            let _ = self.proxy.send_event(format!("{LANG}{}", lang.code()));
            return;
        }
        let repo = message["id"].as_str().unwrap_or("").to_string();
        if !catalog::safe_name(&repo) || repo == NAME {
            return;
        }
        match cmd {
            "get" => self.download(repo),
            "open" => {
                let result = self.open(&repo);
                self.finish(repo, result);
            }
            "remove" => self.remove(repo, message["records"] == true),
            _ => {}
        }
    }
}

fn fetch_release(project: &Project) -> Option<Release> {
    let url = format!("{}/{}/releases/latest/download/surum.json", update::base(), project.repo());
    let mut data = Vec::new();
    net::get(&url, &mut data).ok()?;
    parse_release(project, &data)
}

fn parse_release(project: &Project, data: &[u8]) -> Option<Release> {
    let mut release: Release = serde_json::from_slice(data).ok()?;
    release.etiket = None;
    release.sha256.make_ascii_lowercase();
    (catalog::valid_release(&release) && project.owns(&release.dosya)).then_some(release)
}

/// Ortak güncelleyici depo adını exe adıyla aynı sayar, başlatıcıda ikisi de REPO.
fn self_update(exe: &Path) -> Option<String> {
    let mut fetch = |url: &str, sink: &mut dyn Write| net::get(url, sink);
    update::cleanup(REPO, exe);
    match update::update(REPO, exe, env!("CARGO_PKG_VERSION"), &mut fetch, &update::starts) {
        Ok(update::Outcome::Updated(version)) => Some(version),
        _ => None,
    }
}

fn home() -> PathBuf {
    // Deneme derlemesinde veriler başka klasöre alınabilir.
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("ATOLYE_DIR") {
        return dir.into();
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("osmantugraseker35-lab")
}

/// İkinci kez açılırsa var olan pencere öne getirilir.
fn already_open() -> bool {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_RESTORE, SetForegroundWindow, ShowWindow};
    let name = format!("osmantugraseker35-lab-acik-{NAME}");
    if store::mutex_exists(&name) {
        unsafe {
            for lang in [Lang::En, Lang::Tr] {
                let window = FindWindowW(std::ptr::null(), wide(&lang.get("title")).as_ptr());
                if !window.is_null() {
                    ShowWindow(window, SW_RESTORE);
                    SetForegroundWindow(window);
                    return true;
                }
            }
        }
    }
    unsafe { CreateMutexW(std::ptr::null(), 0, wide(&name).as_ptr()) };
    false
}

fn main() {
    // Güncelleme, yeni exe'nin açılabildiğine böyle bakar.
    if std::env::args().any(|a| a == "--denetle") || already_open() {
        return;
    }
    if let Err(error) = run() {
        if let Ok(exe) = std::env::current_exe()
            && update::rollback(&exe)
        {
            let _ = std::process::Command::new(exe).spawn();
            return;
        }
        let lang = saved_lang(&home().join(NAME));
        let text = format!("{}\n\n{error}", lang.get("noWindow"));
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                wide(&text).as_ptr(),
                wide(&lang.get("title")).as_ptr(),
                0x10,
            );
        }
    }
}

fn saved_lang(root: &Path) -> Lang {
    Lang::from_saved(fs::read_to_string(root.join("language")).ok().as_deref())
}

/// Seçim yapılmadıysa Windows'un ayarı geçerlidir.
fn dark_theme(saved: Option<&str>, system: Theme) -> bool {
    match saved {
        Some("dark") => true,
        Some("light") => false,
        _ => system == Theme::Dark,
    }
}

fn page(lang: Lang, theme: &str) -> String {
    UI.replacen("<html lang=\"en\">", &format!("<html lang=\"{}\" data-theme=\"{theme}\">", lang.code()), 1).replacen(
        "/*TEXT*/null",
        text::ALL,
        1,
    )
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let records = home();
    let root = records.join(NAME);
    let _ = fs::create_dir_all(&root);
    let _ = fs::remove_dir_all(root.join("gecici"));

    let lang = saved_lang(&root);
    let event_loop = EventLoopBuilder::<String>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(lang.get("title"))
        .with_window_icon(Icon::from_resource(1, None).ok())
        .with_inner_size(LogicalSize::new(860.0, 720.0))
        .with_min_inner_size(LogicalSize::new(360.0, 420.0))
        .build(&event_loop)?;

    let saved = fs::read_to_string(root.join("tema")).ok();
    let dark = dark_theme(saved.as_deref(), window.theme());
    window.set_theme(Some(if dark { Theme::Dark } else { Theme::Light }));
    // Tema sayfa yüklenmeden yazılır, açılışta renk değişmez.
    let (name, background) = if dark { ("dark", (23, 27, 25, 255)) } else { ("light", (251, 250, 246, 255)) };
    let page = page(lang, name);

    let app = Arc::new(App { state: Mutex::default(), store: Store { root: root.clone() }, records, proxy: event_loop.create_proxy() });
    let mut context = WebContext::new(Some(root.join("webview")));
    let handler = app.clone();
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(page)
        .with_background_color(background)
        .with_ipc_handler(move |request: Request<String>| handler.command(request.body()))
        .with_navigation_handler(|url| url.starts_with("data:") || url.starts_with("about:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_hotkeys_zoom(true)
        .build(&window)?;
    let _ = webview.focus();

    event_loop.run(move |event, _, control| {
        *control = ControlFlow::Wait;
        match event {
            Event::UserEvent(script) => {
                if let Some(name) = script.strip_prefix(THEME) {
                    window.set_theme(Some(if name == "dark" { Theme::Dark } else { Theme::Light }));
                } else if let Some(code) = script.strip_prefix(LANG) {
                    window.set_title(&Lang::from_saved(Some(code)).get("title"));
                } else {
                    let _ = webview.evaluate_script(&script);
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *control = ControlFlow::Exit,
            _ => {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_accepts_only_the_old_and_the_new_exe_name() {
        let project: Project = serde_json::from_str(r#"{"depo":"kanca","adres":"webhook-delivery","ad":"Kanca","aciklama":""}"#).unwrap();
        let sha = "A".repeat(64);
        let manifest = |file: &str| format!(r#"{{"surum":"0.4.1","dosya":"{file}","boyut":5,"sha256":"{sha}"}}"#);
        for file in ["kanca.exe", "webhook-delivery.exe"] {
            let release = parse_release(&project, manifest(file).as_bytes()).unwrap();
            assert_eq!((release.dosya.as_str(), release.sha256), (file, "a".repeat(64)));
        }
        for file in ["suret.exe", "../kanca.exe", "kanca.zip"] {
            assert!(parse_release(&project, manifest(file).as_bytes()).is_none(), "{file}");
        }
    }

    #[test]
    fn every_page_command_is_handled() {
        for command in UI.split("send('").skip(1).filter_map(|rest| rest.split_once('\'')).map(|(name, _)| name) {
            assert!(["ready", "theme", "language", "get", "open", "remove"].contains(&command), "{command}");
        }
    }

    #[test]
    fn saved_theme_wins_over_system() {
        assert!(dark_theme(None, Theme::Dark));
        assert!(!dark_theme(None, Theme::Light));
        assert!(dark_theme(Some("dark"), Theme::Light));
        assert!(!dark_theme(Some("light"), Theme::Dark));
        let html = page(Lang::Tr, "dark");
        assert!(html.contains("<html lang=\"tr\" data-theme=\"dark\">") && !html.contains("/*TEXT*/"));
    }
}
