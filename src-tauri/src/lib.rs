mod custom;
mod engine;
mod lab;
mod lang;
#[cfg(target_os = "macos")]
mod mac;
mod profiles;
mod settings;
mod watchdog;
mod windows;

use custom::{Draft, Imported, Problem};
use engine::{Control, Engine};
use parking_lot::{Mutex, RwLock};
use profiles::{Active, InForce, Profile};
use serde::Serialize;
use settings::{Appearance, Settings};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Theme, WebviewWindow, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const PANEL: &str = "panel";

pub struct Shared {
    /// The user's settings. After changing them, call `refresh`.
    pub settings: RwLock<Settings>,
    /// The app in front, by bundle ID.
    front: Mutex<Option<String>>,
    /// What the gestures use: `settings` with the profile of the app in front.
    active: RwLock<Arc<Active>>,
    pub engine: Mutex<Engine>,
    pub mouse_engine: Mutex<Engine>,
    pub windows: Mutex<windows::WindowGestures>,
    /// The gesture lab, while it is on. Off at every start and whenever the panel closes.
    lab: Mutex<Option<lab::Lab>>,
    app: OnceLock<AppHandle>,
}

impl Shared {
    fn new(settings: Settings) -> Self {
        Self {
            active: RwLock::new(Arc::new(profiles::resolve(&settings, None))),
            front: Mutex::new(None),
            settings: RwLock::new(settings),
            engine: Mutex::new(Engine::new()),
            mouse_engine: Mutex::new(Engine::new()),
            windows: Mutex::new(windows::WindowGestures::new()),
            lab: Mutex::new(None),
            app: OnceLock::new(),
        }
    }

    pub fn app(&self) -> Option<AppHandle> {
        self.app.get().cloned()
    }

    /// The settings in force for the app in front.
    pub fn active(&self) -> Arc<Active> {
        self.active.read().clone()
    }

    /// Another app came to the front: its profile applies from the next touch on.
    pub fn set_front(&self, bundle_id: Option<String>) {
        *self.front.lock() = bundle_id;
        self.refresh();
    }

    /// Works out the settings in force again, after a change of settings or of the app in front.
    fn refresh(&self) {
        let front = self.front.lock(); // held throughout, so two changes can't finish out of order
        let next = Arc::new(profiles::resolve(&self.settings.read(), front.as_deref()));
        let before = std::mem::replace(&mut *self.active.write(), next.clone());
        if before.profile != next.profile {
            // Only apps the user made a profile for are ever named here.
            match &next.profile {
                Some(p) if before.profile.as_ref().is_none_or(|b| b.bundle_id != p.bundle_id) => {
                    log::info!("haffa: profile {}{}", p.bundle_id, if p.enabled { "" } else { " (gestures off)" });
                }
                Some(_) => {}
                None => log::info!("haffa: profile global"),
            }
            if let Some(app) = self.app.get() {
                let _ = app.emit("haffa://profile", &next.profile);
            }
        }
        drop(front);
        self.lab(|l| Some(l.show(&[], clock(), self.engine.lock().status(), &next.settings)));
        #[cfg(target_os = "macos")]
        if before.settings.enabled && !next.settings.enabled {
            // Let go of the pointer if a slide was under way.
            let mut effects = self.engine.lock().reset();
            effects.extend(self.mouse_engine.lock().reset());
            mac::input::apply(self, effects);
        }
    }

    /// While the gesture lab is on, sends the panel the picture `f` makes, if any. Snapshots go
    /// to the panel only and are kept nowhere.
    pub fn lab(&self, f: impl FnOnce(&mut lab::Lab) -> Option<lab::Snapshot>) {
        let mut lab = self.lab.lock();
        if let (Some(shot), Some(app)) = (lab.as_mut().and_then(f), self.app.get()) {
            let _ = app.emit_to(PANEL, "haffa://lab", shot);
        }
    }

    /// Haffa's level HUD with the percentage.
    #[cfg(target_os = "macos")]
    pub fn show_hud(&self, h: mac::levels::Hud) {
        if let Some(app) = self.app.get() {
            mac::hud::show(app, h);
        }
    }

    /// Runs `f` on the main thread and waits for it (briefly). For AppKit calls from the
    /// trackpad threads.
    pub fn on_main<R: Send + 'static>(&self, f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
        let app = self.app.get()?;
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let _ = tx.send(f());
        })
        .ok()?;
        rx.recv_timeout(Duration::from_millis(500)).ok()
    }

    /// Live finger position on an edge for the panel's trackpad mirror (~30 fps).
    pub fn notify_edge(&self, c: Option<(Control, f32)>) {
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = ms();
        if c.is_some() && now.saturating_sub(LAST.load(Ordering::Relaxed)) < 33 {
            return;
        }
        LAST.store(now, Ordering::Relaxed);
        if let Some(app) = self.app.get() {
            let payload = c.map(|(control, y)| serde_json::json!({ "control": control, "y": y }));
            let _ = app.emit("haffa://edge", payload);
        }
    }

    pub fn notify_corner(&self, k: engine::Corner) {
        if let Some(app) = self.app.get() {
            let _ = app.emit("haffa://corner", k);
        }
    }

    pub fn notify_levels(&self) {
        // Throttled: a fast slide posts dozens of keys a second.
        static LAST: AtomicU64 = AtomicU64::new(0);
        let now = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
        if now.saturating_sub(LAST.load(Ordering::Relaxed)) < 60 {
            return;
        }
        LAST.store(now, Ordering::Relaxed);
        if let Some(app) = self.app.get() {
            let _ = app.emit("haffa://levels", levels());
        }
    }
}

static START: OnceLock<Instant> = OnceLock::new();

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Levels {
    volume: Option<f32>,
    brightness: Option<f32>,
    muted: bool,
}

fn levels() -> Levels {
    #[cfg(target_os = "macos")]
    {
        Levels { volume: mac::system::volume(), brightness: mac::system::brightness(), muted: mac::system::muted() }
    }
    #[cfg(not(target_os = "macos"))]
    Levels { volume: None, brightness: None, muted: false }
}

fn trusted() -> bool {
    #[cfg(target_os = "macos")]
    return mac::system::trusted();
    #[cfg(not(target_os = "macos"))]
    false
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppState {
    settings: Settings,
    /// The profile in force, if the app in front has one.
    profile: Option<InForce>,
    levels: Levels,
    trusted: bool,
    /// The language to show: "en" or "ar".
    language: &'static str,
    version: String,
    /// The settings file belongs to a newer Haffa, so changes aren't saved.
    newer_settings: bool,
}

#[tauri::command]
fn get_state(app: AppHandle, shared: tauri::State<'_, Arc<Shared>>) -> AppState {
    let settings = shared.settings.read().clone();
    AppState {
        newer_settings: settings.is_newer(),
        language: settings.language.current(),
        settings,
        profile: shared.active().profile.clone(),
        levels: levels(),
        trusted: trusted(),
        version: app.package_info().version.to_string(),
    }
}

/// The language to show, for the window preview and the HUD. Changes come as `haffa://language`.
#[tauri::command]
fn get_language(shared: tauri::State<'_, Arc<Shared>>) -> &'static str {
    shared.settings.read().language.current()
}

/// The desktop picture, for the panel's liquid-glass backdrop. Empty when unavailable.
#[tauri::command]
async fn wallpaper() -> tauri::ipc::Response {
    #[cfg(target_os = "macos")]
    let bytes = mac::system::wallpaper_jpeg().unwrap_or_default();
    #[cfg(not(target_os = "macos"))]
    let bytes = Vec::new();
    tauri::ipc::Response::new(bytes)
}

/// Where the panel sits on its screen, in points from the screen's top-left, so the page can
/// crop the wallpaper to exactly what is behind it.
#[derive(Serialize, Clone, Copy, Default)]
struct Placement {
    x: f64,
    y: f64,
    sw: f64,
    sh: f64,
}
static PLACEMENT: Mutex<Option<Placement>> = Mutex::new(None);

#[tauri::command]
fn placement() -> Option<Placement> {
    *PLACEMENT.lock()
}

#[tauri::command]
fn get_levels() -> Levels {
    levels()
}

#[tauri::command]
fn set_settings(app: AppHandle, shared: tauri::State<'_, Arc<Shared>>, patch: serde_json::Value) -> Result<Settings, String> {
    let before = shared.settings.read().clone();
    let next = before.patched(&patch)?;
    next.save();
    *shared.settings.write() = next.clone();
    shared.refresh();

    if before.open_at_login != next.open_at_login {
        let al = app.autolaunch();
        let r = if next.open_at_login { al.enable() } else { al.disable() };
        if let Err(e) = r {
            log::warn!("autostart: {e}");
        }
    }
    if before.appearance != next.appearance {
        apply_appearance(&app, next.appearance);
    }
    if before.language != next.language {
        let _ = app.emit("haffa://language", next.language.current());
    }
    Ok(next)
}

/// Changes the settings in place and saves them.
fn update<R>(shared: &Shared, f: impl FnOnce(&mut Settings) -> R) -> R {
    let mut s = shared.settings.write();
    let r = f(&mut s);
    s.save();
    drop(s);
    shared.refresh();
    r
}

#[derive(Serialize)]
struct Saved {
    id: u32,
    settings: Settings,
}

/// Adds a custom action, or replaces the one with `id`. The error lists what to fix.
#[tauri::command]
fn save_action(shared: tauri::State<'_, Arc<Shared>>, id: Option<u32>, action: Draft) -> Result<Saved, Vec<Problem>> {
    update(&shared, |s| s.put_action(id, action).map(|id| Saved { id, settings: s.clone() }))
}

#[tauri::command]
fn delete_action(shared: tauri::State<'_, Arc<Shared>>, id: u32) -> Settings {
    update(&shared, |s| {
        s.remove_action(id);
        s.clone()
    })
}

#[tauri::command]
fn export_actions(shared: tauri::State<'_, Arc<Shared>>) -> String {
    shared.settings.read().export_actions()
}

#[derive(Serialize)]
struct ImportDone {
    #[serde(flatten)]
    result: Imported,
    settings: Settings,
}

/// Adds exported actions and app profiles, except shell commands and the like: those come back
/// for the user to confirm.
#[tauri::command]
fn import_actions(shared: tauri::State<'_, Arc<Shared>>, json: String) -> Result<ImportDone, &'static str> {
    update(&shared, |s| s.import_actions(&json).map(|result| ImportDone { result, settings: s.clone() }))
}

/// Adds an app's profile, or replaces the one for `editing`. The error lists what to fix.
#[tauri::command]
fn save_profile(shared: tauri::State<'_, Arc<Shared>>, editing: Option<String>, profile: Profile) -> Result<Settings, Vec<Problem>> {
    update(&shared, |s| s.put_profile(editing.as_deref(), profile).map(|()| s.clone()))
}

#[tauri::command]
fn delete_profile(shared: tauri::State<'_, Arc<Shared>>, bundle_id: String) -> Settings {
    update(&shared, |s| {
        s.remove_profile(&bundle_id);
        s.clone()
    })
}

/// Apps to pick from when adding a profile.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub bundle_id: String,
    pub name: String,
    pub running: bool,
}

#[tauri::command]
async fn list_apps() -> Vec<AppInfo> {
    #[cfg(target_os = "macos")]
    return mac::workspace::apps();
    #[cfg(not(target_os = "macos"))]
    Vec::new()
}

/// Switches the gesture lab on or off, and returns its first picture. It only runs while the
/// panel is open.
#[tauri::command]
fn set_lab(shared: tauri::State<'_, Arc<Shared>>, on: bool) -> Option<lab::Snapshot> {
    let mut lab = shared.lab.lock();
    *lab = (on && PANEL_OPEN.load(Ordering::SeqCst)).then(lab::Lab::default);
    let status = shared.engine.lock().status();
    lab.as_mut().map(|l| l.show(&[], clock(), status, &shared.active().settings))
}

/// Seconds on the clock the gesture engine uses.
fn clock() -> f64 {
    #[cfg(target_os = "macos")]
    return mac::input::now();
    #[cfg(not(target_os = "macos"))]
    0.0
}

/// Names of the user's Shortcuts, so the panel can suggest them and warn about an unknown one.
/// None when macOS can't say.
#[tauri::command]
async fn list_shortcuts() -> Option<Vec<String>> {
    let out = std::process::Command::new("/usr/bin/shortcuts").arg("list").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect())
}

fn apply_appearance(app: &AppHandle, a: Appearance) {
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.set_theme(Some(if a == Appearance::Dark { Theme::Dark } else { Theme::Light }));
    }
}

#[tauri::command]
fn request_access() -> bool {
    #[cfg(target_os = "macos")]
    {
        let ok = mac::system::request_trust();
        if !ok {
            let _ = std::process::Command::new("open")
                .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
                .spawn();
        }
        ok
    }
    #[cfg(not(target_os = "macos"))]
    false
}

#[tauri::command]
fn open_url(url: String) {
    if url.starts_with("https://") || url.starts_with("mailto:") {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
}

#[tauri::command]
fn set_panel_height(app: AppHandle, height: f64) {
    if let Some(w) = app.get_webview_window(PANEL) {
        let _ = w.set_size(tauri::LogicalSize::new(320.0, height.clamp(200.0, 760.0)));
    }
}

#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// True when the panel sits on NSGlassEffectView (macOS 26), false for the older blur.
static LAST_HIDE: AtomicU64 = AtomicU64::new(0);
static PANEL_OPEN: AtomicBool = AtomicBool::new(false);

fn ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn hide_panel(w: &WebviewWindow) {
    if PANEL_OPEN.swap(false, Ordering::SeqCst) {
        LAST_HIDE.store(ms(), Ordering::SeqCst);
    }
    if let Some(shared) = w.try_state::<Arc<Shared>>() {
        *shared.lab.lock() = None;
    }
    let _ = w.hide();
    let _ = w.emit("haffa://visible", false);
}

fn toggle_panel(app: &AppHandle, anchor: Option<tauri::Rect>) {
    let Some(w) = app.get_webview_window(PANEL) else { return };
    if PANEL_OPEN.load(Ordering::SeqCst) {
        hide_panel(&w);
        return;
    }
    // A click on the icon first blurs the open panel; don't reopen it straight away.
    if ms().saturating_sub(LAST_HIDE.load(Ordering::SeqCst)) < 250 {
        return;
    }
    if let Some(rect) = anchor {
        let scale = w.scale_factor().unwrap_or(2.0);
        let pos = rect.position.to_physical::<f64>(scale);
        let size = rect.size.to_physical::<f64>(scale);
        let width = w.outer_size().map(|s| s.width as f64).unwrap_or(320.0 * scale);
        let mut x = pos.x + size.width / 2.0 - width / 2.0;
        if let Ok(Some(m)) = w.current_monitor().or_else(|_| w.primary_monitor()) {
            let left = m.position().x as f64 + 8.0 * scale;
            let right = m.position().x as f64 + m.size().width as f64 - width - 8.0 * scale;
            x = x.clamp(left, right.max(left));
        }
        let y = pos.y + size.height + 6.0 * scale;
        let _ = w.set_position(PhysicalPosition::new(x, y));
        if let Ok(Some(m)) = w.current_monitor().or_else(|_| w.primary_monitor()) {
            let ms = m.scale_factor();
            let p = Placement {
                x: (x - m.position().x as f64) / ms,
                y: (y - m.position().y as f64) / ms,
                sw: m.size().width as f64 / ms,
                sh: m.size().height as f64 / ms,
            };
            *PLACEMENT.lock() = Some(p);
            let _ = w.emit("haffa://placement", p);
        }
    }
    PANEL_OPEN.store(true, Ordering::SeqCst);
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.emit("haffa://visible", true);
}

pub fn run() {
    START.get_or_init(Instant::now);
    let shared = Arc::new(Shared::new(Settings::load()));

    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .level(log::LevelFilter::Info)
                .target(tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir { file_name: Some("haffa".into()) }))
                .max_file_size(512 * 1024)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_levels,
            get_language,
            wallpaper,
            placement,
            set_settings,
            save_action,
            delete_action,
            export_actions,
            import_actions,
            save_profile,
            delete_profile,
            list_apps,
            set_lab,
            list_shortcuts,
            request_access,
            open_url,
            set_panel_height,
            quit
        ])
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let _ = shared.app.set(app.handle().clone());

            let appearance = shared.settings.read().appearance;
            apply_appearance(app.handle(), appearance);

            if let Some(w) = app.get_webview_window(PANEL) {
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    mac::glass::apply(ns);
                }
                let w2 = w.clone();
                w.on_window_event(move |e| {
                    if let WindowEvent::Focused(false) = e {
                        hide_panel(&w2);
                    }
                });
            }

            #[cfg(target_os = "macos")]
            if let Some(w) = app.get_webview_window(mac::window::PREVIEW) {
                if let Ok(ns) = w.ns_window() {
                    mac::window::setup_preview_window(ns);
                }
            }
            #[cfg(target_os = "macos")]
            mac::betterdisplay::start(app.handle().clone());
            mac::media::start(app.handle().clone());

            #[cfg(target_os = "macos")]
            if let Some(w) = app.get_webview_window(mac::hud::HUD) {
                if let Ok(ns) = w.ns_window() {
                    mac::hud::setup(ns);
                }
            }

            let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
            TrayIconBuilder::with_id("haffa")
                .icon(icon)
                .icon_as_template(true)
                .tooltip("Haffa")
                .show_menu_on_left_click(false)
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = event {
                        toggle_panel(tray.app_handle(), Some(rect));
                    }
                })
                .build(app)?;

            #[cfg(target_os = "macos")]
            {
                if !mac::input::start(shared.clone()) {
                    log::error!("haffa: could not start trackpad input");
                }
                let front = shared.clone();
                mac::workspace::observe_front(move |id| front.set_front(id));
                mac::window::start_dividers(shared.clone());
                let hook = shared.clone();
                mac::output::set_hook(move |h| mac::window::on_event(&hook, h));
                // Posting keys and holding the pointer need Accessibility. Wait for it.
                let handle = app.handle().clone();
                std::thread::spawn(move || loop {
                    if mac::system::trusted() && mac::output::install_event_tap() {
                        log::info!("haffa: accessibility granted, event tap installed");
                        let _ = handle.emit("haffa://trusted", true);
                        break;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                });
            }

            // First launch: open the panel so the setup guide is the first thing seen.
            if !shared.settings.read().onboarded {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(700));
                    let h2 = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        let anchor = h2.tray_by_id("haffa").and_then(|t| t.rect().ok().flatten());
                        toggle_panel(&h2, anchor);
                    });
                });
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Haffa")
        .run(|_app, event| {
            // Menu bar app: closing the panel never quits.
            match event {
                tauri::RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
                #[cfg(target_os = "macos")]
                tauri::RunEvent::Exit => mac::actions::RUNNER.stop_all(),
                _ => {}
            }
        });
}
