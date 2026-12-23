use super::{msg, profile, Game, Result, Store};
use serde_json::{json, Value};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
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
    pub hotkey: AtomicBool,
    csv: Mutex<Option<PathBuf>>,
    boost: Mutex<bool>,
    discord: Mutex<Option<(String, File)>>,
}
pub fn sample(app: &AppHandle, g: &Game, token: &str, metrics: &mut Value, now: i64, session: i64) {
    let live = app.state::<Live>();
    if let Some(pid) = token.split('/').next().filter(|s| !s.is_empty()) {
        if let Some(path) = live.csv.lock().ok().and_then(|p| p.clone()) {
            if let Some(fps) = fps_tail(&path, pid) {
                metrics["fps"] = json!(fps)
            }
        }
    }
    if let Ok(mut slot) = live.current.lock() {
        *slot = Some((
            Instant::now(),
            json!({"id":g.id,"name":g.name,"metrics":metrics,"at":now,"start":session}),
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
    json!({"sample":current(&live),"hotkey":live.hotkey.load(Ordering::Relaxed),"boosted":live.boost.lock().is_ok_and(|b|*b)})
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
pub async fn overlay(app: AppHandle, visible: Option<bool>) -> Result<()> {
    if let Some(w) = app.get_webview_window("hud") {
        if visible.unwrap_or(!w.is_visible().map_err(msg)?) {
            w.show().map_err(msg)
        } else {
            w.hide().map_err(msg)
        }
    } else if visible != Some(false) {
        let w = WebviewWindowBuilder::new(&app, "hud", WebviewUrl::App("index.html".into()))
            .title("NEXORA • Live")
            .decorations(false)
            .always_on_top(true)
            .focused(false)
            .skip_taskbar(true)
            .resizable(false)
            .inner_size(350., 162.)
            .position(12., 12.)
            .build()
            .map_err(msg)?;
        w.set_ignore_cursor_events(true).map_err(msg)
    } else {
        Ok(())
    }
}
pub fn start(app: AppHandle) {
    // A minimized WebView may throttle its timers. End automatic changes even then.
    let cleanup = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let state = cleanup.state::<Live>();
        if current(&state).is_none() {
            release(&cleanup);
            if let Ok(mut pipe) = state.discord.lock() {
                *pipe = None;
            }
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

fn packet(f: &mut File, op: u32, v: Value) -> Result<()> {
    let bytes = v.to_string().into_bytes();
    for block in [
        &op.to_le_bytes()[..],
        &(bytes.len() as u32).to_le_bytes(),
        &bytes,
    ] {
        f.write_all(block).map_err(msg)?
    }
    Ok(())
}
fn reply(f: &mut File) -> Result<Value> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Pipes::PeekNamedPipe;
    let start = Instant::now();
    let mut bytes = Vec::new();
    let mut size = 8;
    while start.elapsed() < Duration::from_secs(3) {
        let mut ready = 0;
        if unsafe {
            PeekNamedPipe(
                f.as_raw_handle(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut ready,
                std::ptr::null_mut(),
            )
        } == 0
        {
            break;
        }
        let n = (ready as usize).min(size - bytes.len());
        if n == 0 {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        let pos = bytes.len();
        bytes.resize(pos + n, 0);
        f.read_exact(&mut bytes[pos..]).map_err(msg)?;
        if bytes.len() == 8 {
            size = 8 + u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
            if size > 131072 {
                break;
            }
        }
        if bytes.len() == size {
            let v: Value = serde_json::from_slice(&bytes[8..]).map_err(msg)?;
            if v["evt"] == "ERROR" {
                return Err("Discord declined Rich Presence. Check the application ID.".into());
            }
            return Ok(v);
        }
    }
    Err("Discord did not confirm the request.".into())
}
#[tauri::command]
pub async fn presence(app: AppHandle, client: String) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move||{
 let live=app.state::<Live>();let mut slot=live.discord.lock().map_err(msg)?;
 let sample=current(&live);
 if client.is_empty()||sample.is_none(){*slot=None;return Ok("Presence off".into())}
 if !(15..=22).contains(&client.len())||!client.bytes().all(|c|c.is_ascii_digit()){return Err("Enter a Discord application ID.".into())}
 let s=sample.unwrap();let key=format!("{}:{}",client,s["id"]);
 if slot.as_ref().is_some_and(|x|x.0==key){return Ok("Connected".into())}
 *slot=None;
 let mut pipe=(0..10).find_map(|i|File::options().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok()).ok_or("Open the Discord desktop app.")?;
 packet(&mut pipe,0,json!({"v":1,"client_id":client}))?;
 if reply(&mut pipe)?["evt"]!="READY"{return Err("Discord is not ready.".into())}
 let mut name=String::new();for ch in s["name"].as_str().unwrap_or("").chars(){if name.len()+ch.len_utf8()>118{break}name.push(ch)}
 packet(&mut pipe,1,json!({"cmd":"SET_ACTIVITY","nonce":"nexora","args":{"pid":std::process::id(),"activity":{"details":format!("Playing {name}")}}}))?;
 if reply(&mut pipe)?["nonce"]!="nexora"{return Err("Presence unconfirmed.".into())}
 *slot=Some((key,pipe));Ok("Connected".into())
 }).await.map_err(msg)?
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
