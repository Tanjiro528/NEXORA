use super::{msg, profile, Game, Result, Store};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[derive(Default)]
pub struct Live {
    current: Mutex<Option<(Instant, Value)>>,
    enabled: AtomicBool,
    corner: Mutex<String>,
    pub hotkey: AtomicBool,
    csv: Mutex<Option<PathBuf>>,
    boost: Mutex<bool>,
}
fn presentmon() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("ProgramFiles")?);
    [
        "PresentMon/PresentMon.exe",
        "Intel/PresentMon/PresentMonConsole.exe",
    ]
    .iter()
    .map(|p| root.join(p))
    .find(|p| p.is_file())
}
fn capture(pid: &str) -> Option<f64> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let exe = presentmon()?;
    let id = pid.parse::<u32>().ok()?;
    if id == 0 {
        return None;
    }
    let mut child = Command::new(&exe)
        .current_dir(exe.parent()?)
        .args([
            "--process_id",
            pid,
            "--session_name",
            &format!("Nexora-{id}"),
            "--timed",
            "2",
            "--terminate_after_timed",
            "--output_stdout",
            "--no_console_stats",
        ])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let pipe = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut data = String::new();
        pipe.take(4 * 1024 * 1024).read_to_string(&mut data).ok()?;
        Some(data)
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < Duration::from_secs(6) => {
                std::thread::sleep(Duration::from_millis(100))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let data = reader.join().ok()??;
    let header = data.lines().find(|l| l.contains("ProcessID"))?;
    frames(header, &data, pid)
}
pub fn clear(app: &AppHandle, id: &str) {
    let live = app.state::<Live>();
    if let Ok(mut slot) = live.current.lock() {
        if slot.as_ref().is_some_and(|(_, v)| v["id"] == id) {
            *slot = None
        }
    };
}
pub fn sample(app: &AppHandle, g: &Game, token: &str, metrics: &mut Value, now: i64, session: i64) {
    let live = app.state::<Live>();
    let pid = token.split('/').next().unwrap_or_default();
    if metrics.as_object().is_some_and(|m| !m.is_empty()) {
        let path = live.csv.lock().ok().and_then(|p| p.clone());
        let fps = match path {
            Some(p) => fps_tail(&p, pid),
            None => capture(pid),
        };
        if let Some(fps) = fps {
            metrics["fps"] = json!(fps)
        }
    }
    if let Ok(mut slot) = live.current.lock() {
        *slot = Some((
            Instant::now(),
            json!({"pid":pid.parse::<u32>().ok(),"id":g.id,"name":g.name,"metrics":metrics,"at":now,"start":session}),
        ));
    };
}
fn fps_tail(path: &std::path::Path, pid: &str) -> Option<f64> {
    let mut f = File::open(path).ok()?;
    let m = f.metadata().ok()?;
    if m.modified().ok()?.elapsed().ok()?.as_secs() > 5 {
        return None;
    }
    let mut header = vec![0; 4096];
    let n = f.read(&mut header).ok()?;
    let head = std::str::from_utf8(&header[..n]).ok()?.lines().next()?;
    f.seek(SeekFrom::Start(m.len().saturating_sub(131072)))
        .ok()?;
    let mut bytes = Vec::new();
    f.take(131072).read_to_end(&mut bytes).ok()?;
    frames(
        head.trim_start_matches('\u{feff}'),
        &String::from_utf8_lossy(&bytes),
        pid,
    )
}
fn frames(header: &str, text: &str, pid: &str) -> Option<f64> {
    let cols: Vec<_> = header
        .split(',')
        .map(|s| s.trim().trim_matches('"'))
        .collect();
    let p = cols.iter().position(|s| *s == "ProcessID")?;
    let t = cols
        .iter()
        .position(|s| matches!(*s, "MsBetweenPresents" | "FrameTime"))?;
    let swap = cols.iter().position(|s| *s == "SwapChainAddress");
    let mut chain = None;
    let mut total = 0.;
    let mut count = 0;
    for line in text.split_terminator('\n').rev().take(600) {
        let fields: Vec<_> = line
            .split(',')
            .map(|s| s.trim().trim_matches('"'))
            .collect();
        if fields.len() != cols.len() || fields[p] != pid {
            continue;
        }
        if let Some(i) = swap {
            if *chain.get_or_insert(fields[i]) != fields[i] {
                continue;
            }
        }
        if let Ok(ms) = fields[t].parse::<f64>() {
            if ms > 0. && ms.is_finite() {
                count += 1;
                total += ms;
                if count == 60 {
                    break;
                }
            }
        }
    }
    if count < 5 {
        return None;
    }
    Some(count as f64 * 1000. / total)
}
#[tauri::command]
pub async fn fps_source(app: AppHandle, clear: bool) -> Result<Option<String>> {
    let path = if clear {
        None
    } else {
        let Some(p) = rfd::AsyncFileDialog::new()
            .add_filter("PresentMon CSV", &["csv"])
            .pick_file()
            .await
        else {
            return Ok(None);
        };
        if !p
            .path()
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
        {
            return Err("Choose a CSV file.".into());
        }
        Some(p.path().to_owned())
    };
    let name = path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_default();
    *app.state::<Live>().csv.lock().map_err(msg)? = path;
    Ok(Some(name))
}
fn current(live: &Live) -> Option<Value> {
    live.current
        .lock()
        .ok()?
        .as_ref()
        .filter(|x| x.0.elapsed() < Duration::from_secs(32))
        .map(|x| x.1.clone())
}
#[tauri::command]
pub fn live_read(live: State<'_, Live>) -> Value {
    json!({"enabled":live.enabled.load(Ordering::Relaxed),"presentmon":presentmon().is_some(),"sample":current(&live),"hotkey":live.hotkey.load(Ordering::Relaxed),"boosted":live.boost.lock().is_ok_and(|b|*b)})
}
pub fn release(app: &AppHandle) {
    let live = app.state::<Live>();
    if let Ok(mut on) = live.boost.lock() {
        if *on && profile(app.state::<Store>(), "restore".into()).is_ok() {
            *on = false
        }
    };
}
#[tauri::command]
pub fn session_boost(app: AppHandle, enabled: bool) -> Result<bool> {
    let live = app.state::<Live>();
    let mut on = live.boost.lock().map_err(msg)?;
    let want = enabled && current(&live).is_some();
    if want && !*on && !profile(app.state(), "status".into())? {
        *on = profile(app.state(), "performance".into())?
    }
    if !want && *on {
        *on = profile(app.state(), "restore".into())?
    }
    Ok(*on)
}
#[tauri::command]
pub fn fullscreen(window: tauri::WebviewWindow, enabled: bool) -> Result<()> {
    window.set_fullscreen(enabled).map_err(msg)
}

#[tauri::command]
pub fn overlay_position(live: State<'_, Live>, corner: String) -> Result<()> {
    if !matches!(corner.as_str(), "tr" | "tl" | "br" | "bl") {
        return Err("Invalid corner".into());
    }
    *live.corner.lock().map_err(msg)? = corner;
    Ok(())
}
#[tauri::command]
pub async fn overlay(app: AppHandle, visible: Option<bool>) -> Result<bool> {
    let live = app.state::<Live>();
    let enabled = visible.unwrap_or(!live.enabled.load(Ordering::Relaxed));
    if enabled && app.get_webview_window("hud").is_none() {
        let w = WebviewWindowBuilder::new(&app, "hud", WebviewUrl::App("index.html".into()))
            .title("NEXORA Live")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .focusable(false)
            .visible(false)
            .always_on_top(true)
            .focused(false)
            .skip_taskbar(true)
            .resizable(false)
            .inner_size(640., 30.)
            .build()
            .map_err(msg)?;
        w.set_ignore_cursor_events(true).map_err(msg)?;
    }
    live.enabled.store(enabled, Ordering::Relaxed);
    Ok(enabled)
}
fn refresh_hud(app: &AppHandle) -> Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };
    let Some(w) = app.get_webview_window("hud") else {
        return Ok(());
    };
    let live = app.state::<Live>();
    let mut pid = 0;
    let mut rect = windows_sys::Win32::Foundation::RECT::default();
    let valid = unsafe {
        let hwnd = GetForegroundWindow();
        GetWindowThreadProcessId(hwnd, &mut pid);
        GetWindowRect(hwnd, &mut rect) != 0
    };
    let show = valid
        && pid != 0
        && live.enabled.load(Ordering::Relaxed)
        && current(&live).is_some_and(|v| v["pid"] == pid);
    if !show {
        if w.is_visible().map_err(msg)? {
            w.hide().map_err(msg)?
        }
        return Ok(());
    }
    if let Some(m) = w
        .monitor_from_point(
            (rect.left + rect.right) as f64 / 2.,
            (rect.top + rect.bottom) as f64 / 2.,
        )
        .map_err(msg)?
    {
        let corner = live.corner.lock().map_err(msg)?.clone();
        let size = w.outer_size().map_err(msg)?;
        let x = if corner.ends_with('l') {
            12
        } else {
            (m.size().width as i32 - size.width as i32 - 12).max(0)
        };
        let y = if corner.starts_with('b') {
            (m.size().height as i32 - size.height as i32 - 12).max(0)
        } else {
            12
        };
        let point = tauri::PhysicalPosition::new(m.position().x + x, m.position().y + y);
        if w.outer_position().map_err(msg)? != point {
            w.set_position(point).map_err(msg)?
        }
    }
    if !w.is_visible().map_err(msg)? {
        w.show().map_err(msg)?
    }
    Ok(())
}
pub fn start(app: AppHandle) {
    let hud = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(350));
        let _ = refresh_hud(&hud);
    });
    // A minimized WebView may throttle its timers. End automatic changes even then.
    let cleanup = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let state = cleanup.state::<Live>();
        if current(&state).is_none() {
            release(&cleanup);
        }
    });
    std::thread::spawn(move || {
        use windows_sys::Win32::UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_NOREPEAT},
            WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
        };
        unsafe {
            if RegisterHotKey(std::ptr::null_mut(), 1, MOD_ALT | MOD_NOREPEAT, 78) == 0 {
                return;
            }
            app.state::<Live>().hotkey.store(true, Ordering::Relaxed);
            let mut message = MSG::default();
            while GetMessageW(&mut message, std::ptr::null_mut(), WM_HOTKEY, WM_HOTKEY) > 0 {
                if message.message == WM_HOTKEY {
                    tauri::async_runtime::block_on(overlay(app.clone(), None)).ok();
                }
            }
        }
    });
}

#[test]
fn frames_require_matching_process() {
    let csv = "tool,55,10\n".repeat(10);
    assert_eq!(
        frames("Application,ProcessID,FrameTime", &csv, "55"),
        Some(100.)
    );
    assert_eq!(frames("Application,ProcessID,FrameTime", &csv, "56"), None);
}
