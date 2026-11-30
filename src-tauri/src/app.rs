//! App state, config files, the effects dispatcher and window management.

use crate::{hook, tray, win};
use catkey_core::engine::Effect;
use catkey_core::{compile, Compiled, Config, Settings};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// True while the window (and its webview) exists.
pub static UI_OPEN: AtomicBool = AtomicBool::new(false);
/// Set while a backup is being restored: nothing in memory may overwrite the restored files.
pub static NO_SAVE: AtomicBool = AtomicBool::new(false);

pub const POWERTOYS_ENGINE: &str = "PowerToys.KeyboardManagerEngine.exe";

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    #[serde(default)]
    pub day: String,
    #[serde(default)]
    pub today: u64,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub per_rule: HashMap<String, u64>,
    #[serde(skip)]
    pub dirty: bool,
}

pub struct AppState {
    pub dir: PathBuf,
    pub config: Mutex<Config>,
    pub compiled: Mutex<Arc<Compiled>>,
    pub stats: Mutex<Stats>,
    pub first_run: bool,
    pub config_reset: bool,
    /// config.json came from an older Cat Key and was brought up to date (the UI says so once).
    pub upgraded: AtomicBool,
    pub icons: Mutex<HashMap<String, Option<String>>>,
}

/// %APPDATA%\CatKey on Windows, ~/Library/Application Support/CatKey on a Mac.
pub fn config_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
            .unwrap_or_else(std::env::temp_dir)
            .join("CatKey")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("CatKey")
    }
}

pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn save_config_file(dir: &Path, cfg: &Config) -> Result<(), String> {
    if NO_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    write_atomic(&dir.join("config.json"), &text)
}

/// (config, first run?, was the file broken and replaced?)
/// (config, first run, file was damaged, upgraded from an older version)
fn load_config(dir: &Path) -> (Config, bool, bool, bool) {
    let path = dir.join("config.json");
    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Config>(&text) {
            Ok(mut c) => {
                let upgraded = c.migrate();
                c.normalize();
                (c, false, false, upgraded)
            }
            Err(e) => {
                crate::log(&format!("config.json could not be read ({e}); keeping a copy and starting fresh"));
                let _ = std::fs::copy(&path, dir.join("config.broken.json"));
                (Config::default(), false, true, false)
            }
        },
        Err(_) => (Config::default(), true, false, false),
    }
}

fn load_stats(dir: &Path) -> Stats {
    std::fs::read_to_string(dir.join("stats.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_stats(app: &AppHandle) {
    if NO_SAVE.load(Ordering::SeqCst) {
        return;
    }
    let state = app.state::<AppState>();
    let snapshot = {
        let mut s = state.stats.lock().unwrap();
        if !s.dirty {
            return;
        }
        s.dirty = false;
        s.clone()
    };
    if let Ok(text) = serde_json::to_string(&snapshot) {
        let _ = write_atomic(&state.dir.join("stats.json"), &text);
    }
}

fn bump_stats(app: &AppHandle, rule_id: Option<&str>) {
    let state = app.state::<AppState>();
    let mut s = state.stats.lock().unwrap();
    let today = win::local_date();
    if s.day != today {
        s.day = today;
        s.today = 0;
    }
    s.today += 1;
    s.total += 1;
    if let Some(id) = rule_id {
        *s.per_rule.entry(id.to_string()).or_insert(0) += 1;
    }
    s.dirty = true;
}

/// Apply a config from the UI: normalize, hand to the keyboard thread, save.
pub fn apply_config(app: &AppHandle, cfg: Config) -> Result<Config, String> {
    let state = app.state::<AppState>();
    let mut cfg = cfg;
    cfg.normalize();
    let compiled = Arc::new(compile(&cfg));
    hook::send(hook::Cmd::Config(compiled.clone()));
    hook::send(hook::Cmd::Enabled(cfg.enabled));
    *state.compiled.lock().unwrap() = compiled;
    let old = {
        let mut g = state.config.lock().unwrap();
        std::mem::replace(&mut *g, cfg.clone())
    };
    save_config_file(&state.dir, &cfg)?;
    // Asleep, the whole cat sleeps: no Dock, paw prints, switcher or coach tips either.
    let mut awake = cfg.settings.clone();
    if !cfg.enabled {
        awake.coach = false;
        awake.dock.on = false;
        awake.paws.on = false;
        awake.switcher.on = false;
    }
    crate::coach::set_settings(&awake);
    crate::dock::set_settings(&awake.dock);
    crate::paws::set_settings(&awake.paws);
    crate::switcher::set_settings(&awake.switcher);
    if old.settings.purr_volume != cfg.settings.purr_volume {
        crate::purr::set_volume_only(cfg.settings.purr_volume);
        if crate::purr::is_on() {
            crate::purr::set(true, None);
        }
    }
    if old.settings.launch_at_startup != cfg.settings.launch_at_startup
        || old.settings.admin_mode != cfg.settings.admin_mode
    {
        let s = cfg.settings.clone();
        std::thread::spawn(move || {
            if let Err(e) = apply_startup(&s) {
                crate::log(&format!("startup setting: {e}"));
            }
        });
    }
    tray::refresh(app);
    Ok(cfg)
}

pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let mut cfg = app.state::<AppState>().config.lock().unwrap().clone();
    if cfg.enabled == enabled {
        return;
    }
    cfg.enabled = enabled;
    if apply_config(app, cfg).is_ok() {
        let _ = app.emit("ck://enabled", enabled);
    }
}

pub fn toggle_enabled(app: &AppHandle) {
    let on = app.state::<AppState>().config.lock().unwrap().enabled;
    set_enabled(app, !on);
}

/// Make "start with Windows" match the settings (Run key, or a logon task in admin mode).
pub fn apply_startup(settings: &Settings) -> Result<(), String> {
    let elevated = win::is_elevated();
    if !settings.launch_at_startup {
        win::set_run_entry(None);
        if elevated {
            win::delete_admin_task()?;
        }
        return Ok(());
    }
    if settings.admin_mode && elevated {
        // Also when it still starts another copy (a portable one from before an install).
        if !win::admin_task_exists() || !win::admin_task_is_ours() {
            win::create_admin_task()?;
        }
        win::set_run_entry(None);
    } else {
        let cmd = win::autostart_command();
        if win::get_run_entry().as_deref() != Some(cmd.as_str()) && !win::set_run_entry(Some(&cmd)) {
            return Err("couldn't write the startup entry".into());
        }
        if elevated && !settings.admin_mode {
            win::delete_admin_task()?;
        }
    }
    Ok(())
}

/// "on" | "off" | "blocked" (Windows switched it off in Startup apps) | "missing"
pub fn startup_status(settings: &Settings) -> &'static str {
    if !settings.launch_at_startup {
        return "off";
    }
    if settings.admin_mode && win::is_elevated() {
        return if win::admin_task_exists() && win::admin_task_is_ours() { "on" } else { "missing" };
    }
    match win::get_run_entry() {
        Some(cmd) if cmd == win::autostart_command() => {
            if win::startup_approved() == Some(false) {
                "blocked"
            } else {
                "on"
            }
        }
        _ => "missing",
    }
}

static CREATING: AtomicBool = AtomicBool::new(false);

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    if CREATING.swap(true, Ordering::SeqCst) {
        return; // already being created
    }
    // On Windows, creating a webview from the main thread inside an event handler
    // (tray click, menu, second-instance callback) deadlocks. Build it from a thread.
    let app = app.clone();
    std::thread::spawn(move || {
        build_main(&app);
        CREATING.store(false, Ordering::SeqCst);
    });
}

fn build_main(app: &AppHandle) {
    let built = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Cat Key")
        .inner_size(1040.0, 720.0)
        .min_inner_size(820.0, 600.0)
        .decorations(false)
        .shadow(true)
        .resizable(true)
        .center()
        .visible(false)
        .background_color(tauri::window::Color(22, 18, 29, 255))
        .build();
    match built {
        Ok(w) => {
            UI_OPEN.store(true, Ordering::SeqCst);
            w.on_window_event(|e| {
                if let WindowEvent::Destroyed = e {
                    UI_OPEN.store(false, Ordering::SeqCst);
                    hook::set_capture(false);
                    hook::send(hook::Cmd::StopRecord);
                }
            });
            // If the page is slow to say it's ready, show the window anyway.
            std::thread::sleep(Duration::from_millis(1800));
            if !w.is_visible().unwrap_or(false) {
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
        Err(e) => crate::log(&format!("could not open the window: {e}")),
    }
}

#[derive(Serialize, Clone)]
struct RecordPayload {
    phase: &'static str,
    shortcut: Option<String>,
}

/// A shortcut that opens one of Cat Key's own tools ("catkey://switch").
fn cat_tool(app: &AppHandle, tool: &str) {
    match tool.trim().trim_end_matches('/').to_lowercase().as_str() {
        "switch" | "switcher" => crate::switcher::from_shortcut(),
        "catgpt" => crate::catgpt::from_shortcut(""),
        t if t.starts_with("catgpt/") => crate::catgpt::from_shortcut(&t[7..]),
        "window" | "open" | "" => show_main(app),
        other => crate::log(&format!("no Cat Key tool called {other}")),
    }
}

fn start_dispatcher(app: AppHandle, rx: Receiver<Effect>) {
    std::thread::Builder::new()
        .name("catkey-effects".into())
        .spawn(move || {
            #[cfg(windows)]
            unsafe {
                use windows_sys::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
                CoInitializeEx(std::ptr::null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
            }
            while let Ok(e) = rx.recv() {
                match e {
                    Effect::Fired { rule } => {
                        let id = {
                            let state = app.state::<AppState>();
                            let c = state.compiled.lock().unwrap();
                            c.rule_ids.get(rule as usize).cloned()
                        };
                        bump_stats(&app, id.as_deref());
                        if UI_OPEN.load(Ordering::Relaxed) {
                            let _ = app.emit("ck://fired", id);
                        }
                    }
                    Effect::Launch { target, args } => {
                        // Cat Key's own tools, for shortcuts: catkey://switch …
                        if let Some(tool) = target.strip_prefix("catkey://") {
                            cat_tool(&app, tool);
                            continue;
                        }
                        if let Err(err) = win::launch(&target, &args) {
                            crate::log(&format!("open {target}: {err}"));
                            let _ = app.emit("ck://error", format!("Couldn't open {target}: {err}"));
                        }
                    }
                    Effect::Toggled { enabled } => {
                        let a = app.clone();
                        // Called from the keyboard thread's pause hotkey: config + tray + UI.
                        let mut cfg = a.state::<AppState>().config.lock().unwrap().clone();
                        cfg.enabled = enabled;
                        let _ = apply_config(&a, cfg);
                        let _ = a.emit("ck://enabled", enabled);
                    }
                    Effect::RecordUpdate { shortcut } => {
                        let _ = app.emit("ck://record", RecordPayload { phase: "update", shortcut: Some(shortcut) });
                    }
                    Effect::RecordDone { shortcut } => {
                        let _ = app.emit("ck://record", RecordPayload { phase: "done", shortcut });
                    }
                    Effect::RecordCancelled => {
                        let _ = app.emit("ck://record", RecordPayload { phase: "cancel", shortcut: None });
                    }
                }
            }
        })
        .expect("start effects thread");
}

pub fn run(args: Vec<String>) {
    let autostart = args.iter().any(|a| a == "--autostart");
    // For automated testing only: keys typed by other programs count as real presses.
    let beside_exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("catkey-test-keys")));
    if args.iter().any(|a| a == "--test-keys") || beside_exe.map(|f| f.exists()).unwrap_or(false) {
        hook::set_test_keys(true);
        crate::log("test mode: keys typed by other programs are remapped too");
    }
    win::opt_out_of_power_throttling_for_process();
    let dir = config_dir();
    let _ = std::fs::create_dir_all(&dir);
    let (cfg, first_run, config_reset, upgraded) = load_config(&dir);

    if autostart && !cfg.settings.launch_at_startup {
        // Started by a leftover startup entry after the user turned it off.
        let _ = apply_startup(&cfg.settings);
        return;
    }
    // A second copy only wakes the first one up (single-instance plugin) and exits.
    let second = win::another_instance_running();
    if second {
        // We were started by the user, so we may hand the foreground to the first copy.
        win::allow_any_foreground();
    }
    if (first_run || upgraded) && !second {
        // Save the starter set (or an upgrade) once, so it isn't offered again after the user changes it.
        if let Err(e) = save_config_file(&dir, &cfg) {
            crate::log(&format!("couldn't save config.json: {e}"));
        }
    }

    // The keyboard works from here on, before any window exists.
    let compiled = Arc::new(compile(&cfg));
    let (tx, rx) = mpsc::channel::<Effect>();
    if !second {
        hook::start(compiled.clone(), cfg.enabled, tx);
    }

    let settings = cfg.settings.clone();
    // Started asleep: the Dock, paw prints, switcher and coach sleep too.
    let mut coach_settings = cfg.settings.clone();
    if !cfg.enabled {
        coach_settings.coach = false;
        coach_settings.dock.on = false;
        coach_settings.paws.on = false;
        coach_settings.switcher.on = false;
    }
    crate::purr::set_volume_only(cfg.settings.purr_volume);
    let state = AppState {
        stats: Mutex::new(load_stats(&dir)),
        dir,
        config: Mutex::new(cfg),
        compiled: Mutex::new(compiled),
        first_run,
        config_reset,
        upgraded: AtomicBool::new(upgraded),
        icons: Mutex::new(HashMap::new()),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if !argv.iter().any(|a| a == "--autostart") {
                show_main(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            crate::commands::get_state,
            crate::commands::get_status,
            crate::commands::get_stats,
            crate::commands::save_config,
            crate::commands::set_enabled,
            crate::commands::start_recording,
            crate::commands::stop_recording,
            crate::commands::running_apps,
            crate::commands::installed_apps,
            crate::commands::app_icon,
            crate::commands::pick_program,
            crate::commands::import_powertoys,
            crate::commands::import_file,
            crate::commands::export_file,
            crate::commands::restore_defaults,
            crate::commands::set_admin_mode,
            crate::commands::mac_allow,
            crate::shape::shape_window,
            crate::commands::restart_normal,
            crate::commands::ui_ready,
            crate::commands::window_minimize,
            crate::commands::window_toggle_maximize,
            crate::commands::window_close,
            crate::commands::quit_app,
            crate::commands::open_link,
            crate::commands::open_ai_app,
            crate::commands::open_system_page,
            crate::commands::repair_startup,
            crate::commands::restart_app,
            crate::commands::key_log,
            crate::commands::key_log_take,
            crate::commands::save_text,
            crate::commands::open_text_file,
            crate::commands::powertoys_rules,
            crate::commands::clipboard_seq,
            crate::commands::read_clipboard,
            crate::commands::focus_window,
            crate::commands::set_tracked,
            crate::commands::tracked_counts,
            crate::commands::coach_stats,
            crate::commands::set_coach_dict,
            crate::commands::coach_demo,
            crate::commands::coach_last,
            crate::commands::coach_forget,
            crate::commands::purr_set,
            crate::commands::purr_state,
            crate::commands::data_info,
            crate::commands::open_data_folder,
            crate::commands::save_progress,
            crate::commands::load_progress,
            crate::commands::backup_now,
            crate::commands::restore_backup,
            crate::commands::set_capture,
            crate::commands::coach_hide,
            crate::commands::coach_ignore,
            crate::commands::coach_adjust,
            crate::commands::coach_take_adjust,
            crate::dock::dock_info,
            crate::dock::dock_open,
            crate::dock::dock_peek,
            crate::dock::dock_pin,
            crate::dock::dock_tab,
            crate::dock::dock_press,
            crate::dock::dock_add_text,
            crate::dock::dock_remove,
            crate::dock::dock_set_cut,
            crate::dock::dock_clear,
            crate::dock::dock_open_item,
            crate::dock::dock_reveal,
            crate::dock::dock_copy_item,
            crate::dock::dock_drag_out,
            crate::dock::dock_purr_volume,
            crate::dock::clip_copy,
            crate::dock::dock_keep_clip,
            crate::dock::clip_pin,
            crate::dock::clip_delete,
            crate::dock::clip_clear,
            crate::dock::clip_pause,
            crate::dock::timer_start,
            crate::dock::timer_pause,
            crate::dock::timer_resume,
            crate::dock::timer_stop,
            crate::dock::walk_last,
            crate::dock::walk_test,
            crate::dock::dock_set_end,
            crate::dock::dock_hide,
            crate::catgpt::catgpt_info,
            crate::catgpt::catgpt_ask_capture,
            crate::catgpt::catgpt_shot,
            crate::catgpt::catgpt_draw,
            crate::catgpt::catgpt_record,
            crate::catgpt::catgpt_note,
            crate::catgpt::catgpt_add_files,
            crate::catgpt::catgpt_pick_files,
            crate::catgpt::catgpt_remove,
            crate::catgpt::catgpt_clear,
            crate::catgpt::catgpt_open_folder,
            crate::catgpt::catgpt_open_item,
            crate::catgpt::catgpt_image,
            crate::catgpt::catgpt_send,
            crate::catgpt::catgpt_recent,
            crate::catgpt::catgpt_wheel_last,
            crate::catgpt::catgpt_wheel_hide,
            crate::catgpt::catgpt_canvas_bg,
            crate::catgpt::catgpt_canvas_new,
            crate::catgpt::catgpt_canvas_save,
            crate::catgpt::catgpt_canvas_close,
            crate::catgpt::catgpt_wheel_open,
            crate::paws::paws_try,
            crate::paws::paws_colors,
            crate::switcher::switch_state,
            crate::switcher::switch_ready,
            crate::switcher::switch_to,
            crate::switcher::switch_close_window,
            crate::switcher::switch_hide,
            crate::switcher::switch_try,
            crate::commands::take_inbox,
            crate::commands::mcp_info,
            crate::commands::mcp_connect,
        ])
        .setup(move |app| {
            if second {
                std::process::exit(0);
            }
            let handle = app.handle().clone();
            tray::create(&handle)?;
            start_dispatcher(handle.clone(), rx);
            crate::coach::start(handle.clone(), handle.state::<AppState>().dir.clone(), &coach_settings);
            // For the release check: "--dock-test" shows the Dock, a cat walk and a short timer.
            let dock_test = std::env::args().any(|a| a == "--dock-test");
            let mut dock_settings = coach_settings.dock.clone();
            if dock_test {
                dock_settings.on = true;
            }
            crate::dock::start(&handle, handle.state::<AppState>().dir.clone(), &dock_settings);
            crate::paws::start(&handle, &coach_settings.paws);
            crate::switcher::start(&handle, &coach_settings.switcher);
            crate::catgpt::start(&handle);
            if dock_test {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(3));
                    crate::dock::walk(&h, "Release check: the cat walks.".into());
                    crate::dock::timer_start(h.clone(), 0.1, "Release check".into());
                    crate::log("dock: test walk and timer started");
                    // The paws too: the paw pointer and a print next to the pointer.
                    crate::paws::set_settings(&catkey_core::config::PawSettings { on: true, cursor: true, colors: Vec::new() });
                    crate::paws::paws_try();
                    crate::log("dock: test paws tried");
                    // A picture of the walk (and the Dock) for the run's artifacts.
                    std::thread::sleep(Duration::from_millis(1500));
                    crate::catgpt::ci_picture("walk");
                    // And the app switcher: the list of windows, and its panel once.
                    std::thread::sleep(Duration::from_secs(1));
                    crate::switcher::self_test(&h);
                    // And a coach tip.
                    std::thread::sleep(Duration::from_secs(2));
                    crate::coach::demo();
                    let mut tip = false;
                    for _ in 0..20 {
                        std::thread::sleep(Duration::from_millis(500));
                        tip = h.get_webview_window("coach").and_then(|w| w.is_visible().ok()).unwrap_or(false);
                        if tip {
                            break;
                        }
                    }
                    crate::log(&format!("dock: coach tip shown {tip}"));
                    // And CatGPT: the basket, a screenshot, the wheel, the canvas, a short recording.
                    std::thread::sleep(Duration::from_secs(1));
                    crate::catgpt::ci_test();
                    #[cfg(windows)]
                    ci_keys(&h);
                    // Opening at login: the checkup must read back what Fix it writes.
                    let s = Settings { launch_at_startup: true, ..Settings::default() };
                    match apply_startup(&s) {
                        Ok(()) => crate::log(&format!("dock: login item after Fix it: {}", startup_status(&s))),
                        Err(e) => crate::log(&format!("dock: login item after Fix it: error {e}")),
                    }
                    // Mac: Allow can clear Cat Key's own old permission entry (nothing else).
                    #[cfg(target_os = "macos")]
                    crate::win::reset_permissions(&["ScreenCapture"]);
                });
            }
            let saver = handle.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(120));
                save_stats(&saver);
            });
            // Packs an AI app sent through Cat Key's MCP connection: show them.
            let inbox = handle.clone();
            std::thread::Builder::new()
                .name("catkey-inbox".into())
                .spawn(move || {
                    let mut told: Option<std::time::Instant> = None;
                    loop {
                        std::thread::sleep(Duration::from_millis(1500));
                        if !crate::mcp::inbox_waiting() {
                            told = None;
                            continue;
                        }
                        if told.is_some_and(|t| t.elapsed() < Duration::from_secs(15)) {
                            continue;
                        }
                        told = Some(std::time::Instant::now());
                        show_main(&inbox);
                        let _ = inbox.emit_to("main", "ck://inbox", ());
                    }
                })
                .ok();
            std::thread::spawn(move || {
                if let Err(e) = apply_startup(&settings) {
                    crate::log(&format!("startup setting: {e}"));
                }
            });
            if !autostart {
                show_main(&handle);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Cat Key failed to start");

    app.run(|app, event| match event {
        RunEvent::ExitRequested { code, api, .. } => {
            // Closing the window just hides Cat Key in the tray; only Quit exits.
            if code.is_none() {
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            // The normal pointer back, if it was a paw.
            #[cfg(windows)]
            crate::paw_cursor::apply(false, &[]);
            hook::send(hook::Cmd::Quit);
            save_stats(app);
            crate::coach::flush(true);
            crate::purr::set(false, None);
            std::thread::sleep(Duration::from_millis(60));
        }
        // Mac: clicking Cat Key in the Dock brings the window back.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main(app),
        _ => {}
    });
}

/// The release check only: record a shortcut and fire a starter shortcut with keys typed
/// the way a keyboard would (the test mode counts them as real), and log what came back.
#[cfg(windows)]
fn ci_keys(app: &AppHandle) {
    use tauri::Listener;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP};
    let sent = std::sync::atomic::AtomicU32::new(0);
    let keys = |seq: &[(u16, bool)]| {
        for &(vk, down) in seq {
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if down { 0 } else { KEYEVENTF_KEYUP }, time: 0, dwExtraInfo: 0 } },
            };
            let n = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
            if n == 1 {
                sent.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            } else {
                crate::log(&format!("dock: keys SendInput refused (error {})", unsafe { windows_sys::Win32::Foundation::GetLastError() }));
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    hook::set_test_keys(true);
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let t2 = tx.clone();
    let a = app.listen("ck://record", move |e| {
        let _ = tx.send(format!("record {}", e.payload()));
    });
    let b = app.listen("ck://fired", move |e| {
        let _ = t2.send(format!("fired {}", e.payload()));
    });
    let drain = |what: &str| {
        std::thread::sleep(Duration::from_millis(1200));
        let got: Vec<String> = rx.try_iter().collect();
        crate::log(&format!("dock: keys {what}: {}", if got.is_empty() { "nothing came back".into() } else { got.join(" | ") }));
    };
    // A second, bare hook on its own thread: if it hears the keys and Cat Key's doesn't,
    // Cat Key's hook is at fault; if neither does, the keys never reached this desktop.
    static BARE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    unsafe extern "system" fn bare(code: i32, w: usize, l: isize) -> isize {
        BARE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        windows_sys::Win32::UI::WindowsAndMessaging::CallNextHookEx(std::ptr::null_mut(), code, w, l)
    }
    let (bare_tx, bare_rx) = std::sync::mpsc::channel::<u32>();
    std::thread::spawn(move || unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(bare), windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null()), 0);
        let _ = bare_tx.send(windows_sys::Win32::System::Threading::GetCurrentThreadId());
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&msg);
        }
        if !h.is_null() {
            UnhookWindowsHookEx(h);
        }
    });
    let bare_thread = bare_rx.recv().unwrap_or(0);
    std::thread::sleep(Duration::from_millis(200));
    hook::diag_set(true);
    crate::commands::start_recording();
    std::thread::sleep(Duration::from_millis(300));
    keys(&[(0xA2, true), (0xA0, true), (0x4B, true), (0x4B, false), (0xA0, false), (0xA2, false)]);
    drain("recording Ctrl+Shift+K");
    keys(&[(0xA4, true), (0x43, true), (0x43, false), (0xA4, false)]);
    drain("pressing Alt+C");
    let (_, lines) = hook::diag_take();
    hook::diag_set(false);
    crate::log(&format!("dock: keys thread {}; a bare test hook heard {} key events", hook::pulse(), BARE.load(std::sync::atomic::Ordering::Relaxed)));
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(bare_thread, windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT, 0, 0) };
    crate::log(&format!("dock: keys sent {} of 10, hook installed {}, front window ours {}", sent.load(std::sync::atomic::Ordering::Relaxed), hook::hook_ok(), crate::hook::own_front()));
    crate::log(&format!("dock: keys seen by the hook: {}", if lines.is_empty() { "none".into() } else { lines.join(" / ") }));
    app.unlisten(a);
    app.unlisten(b);
    hook::set_test_keys(false);
}
