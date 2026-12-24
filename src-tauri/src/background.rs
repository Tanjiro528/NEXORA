use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Window, WindowEvent,
};

#[derive(Default)]
pub struct Lifecycle {
    holds: AtomicUsize,
    hidden: AtomicBool,
}
impl Lifecycle {
    fn busy(&self) -> bool {
        self.holds.load(SeqCst) > 0
    }
    fn should_exit(&self) -> bool {
        self.hidden.load(SeqCst) && !self.busy()
    }
}

// The launch command holds one lease until it hands off to the game watcher.
// This covers store startup, batch scripts and concurrent game launches.
pub struct Lease(AppHandle);
impl Lease {
    pub fn new(app: &AppHandle) -> Self {
        app.state::<Lifecycle>().holds.fetch_add(1, SeqCst);
        Self(app.clone())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if self.0.state::<Lifecycle>().holds.fetch_sub(1, SeqCst) != 1 {
            return;
        }
        let app = self.0.clone();
        let _ = self.0.run_on_main_thread(move || {
            if app.state::<Lifecycle>().should_exit() {
                quit(&app)
            }
        });
    }
}
fn quit(app: &AppHandle) {
    super::live::release(app);
    app.exit(0);
}
pub(crate) fn reopen(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.show().is_err() {
            return;
        }
        app.state::<Lifecycle>().hidden.store(false, SeqCst);
        let _ = w.unminimize();
        let _ = w.set_focus();
        if let Some(tray) = app.tray_by_id("pulse-tray") {
            let _ = tray.set_visible(false);
        }
    }
}
fn show_tray(app: &AppHandle) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id("pulse-tray") {
        return tray.set_visible(true);
    }
    let open = MenuItem::with_id(app, "open-nexora", "Open NEXORA", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(
        app,
        "quit-nexora",
        "Quit NEXORA and stop monitoring",
        true,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&open, &quit_item])?;
    let mut builder = TrayIconBuilder::with_id("pulse-tray")
        .tooltip("NEXORA · Game tracking active")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open-nexora" => reopen(app),
            "quit-nexora" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                reopen(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone())
    }
    builder.build(app)?;
    Ok(())
}
pub fn on_window(window: &Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { api, .. } if app.state::<Lifecycle>().busy() => {
            api.prevent_close();
            if show_tray(app).is_ok() && window.hide().is_ok() {
                app.state::<Lifecycle>().hidden.store(true, SeqCst);
            } else {
                // Preserve access via the taskbar if the tray is unavailable.
                let _ = window.minimize();
            }
        }
        WindowEvent::Destroyed => quit(app),
        _ => {}
    }
}
#[test]
fn only_exit_when_hidden_and_final_watch_finishes() {
    let state = Lifecycle::default();
    assert!(!state.busy() && !state.should_exit());
    state.holds.store(2, SeqCst);
    state.hidden.store(true, SeqCst);
    assert!(!state.should_exit());
    state.holds.fetch_sub(1, SeqCst);
    assert!(!state.should_exit());
    state.holds.fetch_sub(1, SeqCst);
    assert!(state.should_exit());
    state.hidden.store(false, SeqCst);
    assert!(!state.should_exit());
}
