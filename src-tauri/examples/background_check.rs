//! Windows smoke test with two blank WebViews and no game, sensors or user database.
#[path = "../src/background.rs"]
mod background;
mod live {
    pub fn release(_: &tauri::AppHandle) {}
}
use std::{thread, time::Duration};
use tauri::{ WebviewUrl, WebviewWindowBuilder};
fn main() {
    let mut context = tauri::generate_context!();
    context.config_mut().app.windows.clear();
    context.config_mut().identifier = "app.nexora.traytest".into();
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(35));
        std::process::exit(2);
    });
    tauri::Builder::default()
        .manage(background::Lifecycle::default())
        .on_window_event(background::on_window)
        .setup(|app| {
            let app = app.handle().clone();
            thread::spawn(move || {
                let make = |name: &str| {
                    WebviewWindowBuilder::new(
                        &app,
                        name,
                        WebviewUrl::External("about:blank".parse().unwrap()),
                    )
                    .title("NEXORA background test")
                    .inner_size(120., 40.)
                    .position(-3000., -3000.)
                    .focused(false)
                    .skip_taskbar(true)
                    .build()
                    .unwrap()
                };
                let main = make("main");
                let hud = make("hud");
                let one = background::Lease::new(&app);
                let two = background::Lease::new(&app);
                for step in 0..2 {
                    main.close().unwrap();
                    for _ in 0..60 {
                        thread::sleep(Duration::from_millis(50));
                        if !main.is_visible().unwrap() {
                            break;
                        }
                    }
                    assert!(!main.is_visible().unwrap());
                    assert!(hud.is_visible().unwrap());
                    assert!(app.tray_by_id("pulse-tray").is_some());
                    if step == 0 {
                        background::reopen(&app);
                        assert!(main.is_visible().unwrap());
                    }
                }
                drop(one);
                thread::sleep(Duration::from_millis(500));
                assert!(hud.is_visible().unwrap());
                println!("Tray, reopen and separate HUD passed. Waiting for final watcher exit.");
                drop(two);
            });
            Ok(())
        })
        .run(context)
        .unwrap();
}
