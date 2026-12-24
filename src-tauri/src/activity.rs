use super::{connect, game, msg, script, Game, Result, Store};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};

pub const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS batch_tracking(game TEXT PRIMARY KEY,target TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS play_session(id INTEGER PRIMARY KEY,game TEXT NOT NULL,started INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS session_game ON play_session(game,id);
CREATE TABLE IF NOT EXISTS play_sample(session INTEGER NOT NULL,at INTEGER NOT NULL,seconds INTEGER NOT NULL,metrics TEXT NOT NULL,PRIMARY KEY(session,at));
CREATE TABLE IF NOT EXISTS store_page(game TEXT PRIMARY KEY,checked INTEGER NOT NULL,payload TEXT NOT NULL);";
#[derive(Default)]
pub struct Tracking {
    active: Mutex<HashSet<String>>,
    quiet: AtomicBool,
}
#[tauri::command]
pub fn sampling_mode(tracking: State<'_, Tracking>, quiet: bool) {
    tracking.quiet.store(quiet, Ordering::Relaxed);
}

#[derive(Deserialize)]
struct Observation {
    token: String,
    metrics: Value,
}
struct Last {
    token: String,
    at: i64,
    session: i64,
}
fn cpu_counters() -> Option<(u64, u64)> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // Windows fills all three caller-owned FILETIME structures.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}
fn memory_percent() -> Option<u32> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // The API requires the length field to be initialized before the call.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.dwMemoryLoad)
}
fn record(
    db: &mut Connection,
    id: &str,
    now: i64,
    last: Option<&Last>,
    sample: Observation,
) -> Result<Last> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(msg)?;
    let prev = last.filter(|p| p.token == sample.token && (0..=45).contains(&(now - p.at)));
    let session = match prev {
        Some(p) => p.session,
        None => {
            tx.execute(
                "INSERT INTO play_session(game,started) VALUES(?1,?2)",
                params![id, now],
            )
            .map_err(msg)?;
            tx.last_insert_rowid()
        }
    };
    let latest: Option<i64> = tx
        .query_row(
            "SELECT max(at) FROM play_sample JOIN play_session ON id=session WHERE game=?1",
            [id],
            |r| r.get(0),
        )
        .map_err(msg)?;
    let from = prev.map_or(now, |p| p.at).max(latest.unwrap_or(now));
    let seconds = (now - from).max(0);
    tx.execute(
        "INSERT OR IGNORE INTO play_sample VALUES(?1,?2,?3,?4)",
        params![session, now, seconds, sample.metrics.to_string()],
    )
    .map_err(msg)?;
    tx.commit().map_err(msg)?;
    Ok(Last {
        token: sample.token,
        at: now,
        session,
    })
}
/// Snapshot the live process tree. The caller holds the original batch handle so
/// Windows cannot recycle its PID after a short-lived script exits.
fn descendants(root: u32) -> HashSet<u32> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    };
    let mut children = std::collections::HashMap::<u32, Vec<u32>>::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return HashSet::new();
        }
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut found = Process32FirstW(snapshot, &mut entry);
        while found != 0 {
            children
                .entry(entry.th32ParentProcessID)
                .or_default()
                .push(entry.th32ProcessID);
            found = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    let mut result = HashSet::new();
    let mut stack = vec![root];
    while let Some(parent) = stack.pop() {
        for child in children.remove(&parent).unwrap_or_default() {
            if child != root && result.insert(child) {
                stack.push(child);
            }
        }
    }
    result
}

pub fn watch(
    app: tauri::AppHandle,
    g: Game,
    started_ms: Option<u64>,
    batch: Option<std::process::Child>,
) {
    let tracking = app.state::<Tracking>();
    let watch_key = batch
        .as_ref()
        .map_or_else(|| g.id.clone(), |child| format!("{}/{}", g.id, child.id()));
    if !tracking
        .active
        .lock()
        .is_ok_and(|mut set| set.insert(watch_key.clone()))
    {
        return;
    }
    let watch = super::background::Lease::new(&app);
    std::thread::spawn(move || {
        let _watch = watch;
        let tracking = app.state::<Tracking>();
        let mut previous = None;
        let mut pinned: Option<String> = None;
        let mut seen = false;
        let mut missing = false;
        let mut launch = super::live::Launch::default();
        let mut session_start = 0;
        let mut previous_cpu = None;
        let mut deadline = Instant::now() + Duration::from_secs(300);
        while Instant::now() < deadline {
            let batch_pids = batch.as_ref().map(|child| descendants(child.id()));
            let settings = json!({"pinned":pinned,"batchPids":batch_pids,"folder":g.folder,"target":g.target,"exact":g.source=="Manual","startedMs":started_ms,"quiet":tracking.quiet.load(Ordering::Relaxed)});
            let observation = script(
                include_str!("../windows/session-probe.ps1"),
                &settings.to_string(),
            )
            .ok()
            .and_then(|v| serde_json::from_str::<Option<Observation>>(&v).ok());
            // A failed probe is not evidence that the game exited.
            let Some(observation) = observation else {
                std::thread::sleep(Duration::from_secs(4));
                continue;
            };
            if let Some(mut sample) = observation {
                missing = false;
                if !tracking.quiet.load(Ordering::Relaxed) {
                    if let Some(pid) = sample
                        .token
                        .split('/')
                        .next()
                        .and_then(|s| s.parse::<u32>().ok())
                    {
                        super::pulse::enrich(&mut sample.metrics, pid);
                    }
                    let current = cpu_counters();
                    if let (Some((idle, total)), Some((old_idle, old_total))) =
                        (current, previous_cpu)
                    {
                        let elapsed = total.saturating_sub(old_total);
                        if elapsed > 0 {
                            sample.metrics["cpu"] = json!(
                                100.0
                                    * (elapsed.saturating_sub(idle.saturating_sub(old_idle))
                                        as f64)
                                    / elapsed as f64
                            );
                        }
                    }
                    if let Some(ram) = memory_percent() {
                        sample.metrics["ram"] = json!(ram)
                    }
                    previous_cpu = current;
                } else {
                    previous_cpu = None;
                    sample.metrics = json!({});
                }
                if batch.is_some() {
                    pinned = Some(sample.token.clone());
                }
                seen = true;
                deadline = Instant::now() + Duration::from_secs(45);
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64;
                if previous
                    .as_ref()
                    .is_none_or(|p: &Last| p.token != sample.token || now - p.at > 45)
                {
                    session_start = now;
                }
                super::live::sample(
                    &app,
                    &g,
                    &sample.token,
                    &mut sample.metrics,
                    now,
                    session_start,
                    &mut launch,
                );
                previous = connect(&app.state::<Store>())
                    .and_then(|mut db| record(&mut db, &g.id, now, previous.as_ref(), sample))
                    .ok();
            } else {
                if seen && missing {
                    break;
                }
                missing = seen;
                previous = None;
                previous_cpu = None;
            }
            std::thread::sleep(Duration::from_secs(if seen && !missing { 12 } else { 4 }));
        }
        super::live::clear(&app, &g.id);
        if let Ok(mut set) = tracking.active.lock() {
            set.remove(&watch_key);
        };
    });
}
#[tauri::command]
pub fn activity(store: State<'_, Store>, id: String, session: Option<i64>) -> Result<Value> {
    let db = connect(&store)?;
    history(&db, id, session)
}
fn history(db: &Connection, id: String, session: Option<i64>) -> Result<Value> {
    let mut q=db.prepare("SELECT s.id,s.started,coalesce(sum(p.seconds),0) FROM play_session s JOIN play_sample p ON p.session=s.id WHERE s.game=?1 GROUP BY s.id ORDER BY s.id DESC LIMIT 30").map_err(msg)?;
    let sessions=q.query_map([&id],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"start":r.get::<_,i64>(1)?,"seconds":r.get::<_,i64>(2)?}))).map_err(msg)?.collect::<rusqlite::Result<Vec<_>>>().map_err(msg)?;
    let selected = session
        .or_else(|| sessions.first().and_then(|v| v["id"].as_i64()))
        .unwrap_or(0);
    let mut points=db.prepare("SELECT at,metrics FROM play_sample JOIN play_session ON session=id WHERE game=?1 AND id=?2 ORDER BY at").map_err(msg)?;
    let samples=points.query_map(params![id,selected],|r|{
        let metrics:String=r.get(1)?;
        Ok(json!({"at":r.get::<_,i64>(0)?,"metrics":serde_json::from_str::<Value>(&metrics).unwrap_or(Value::Null)}))
    }).map_err(msg)?.collect::<rusqlite::Result<Vec<_>>>().map_err(msg)?;
    let mut daily=db.prepare("WITH RECURSIVE days(d) AS (SELECT date('now','localtime','-6 day') UNION ALL SELECT date(d,'+1 day') FROM days WHERE d<date('now','localtime')),
      bounds AS (SELECT d,unixepoch(d,'utc') a,unixepoch(d,'+1 day','utc') b FROM days),
      intervals AS (SELECT at,seconds FROM play_sample JOIN play_session ON id=session WHERE game=?1 AND at>=unixepoch('now','-8 days'))
      SELECT d,coalesce(sum(max(0,min(at,b)-max(at-seconds,a))),0) FROM bounds LEFT JOIN intervals ON at>a AND at-seconds<b GROUP BY d ORDER BY d").map_err(msg)?;
    let days = daily
        .query_map([&id], |r| {
            Ok(json!({"date":r.get::<_,String>(0)?,"seconds":r.get::<_,i64>(1)?}))
        })
        .map_err(msg)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(msg)?;
    let total:i64=db.query_row("SELECT coalesce(sum(seconds),0) FROM play_sample JOIN play_session ON id=session WHERE game=?1",[id],|r|r.get(0)).map_err(msg)?;
    Ok(json!({"sessions":sessions,"samples":samples,"days":days,"total":total}))
}

#[tauri::command]
pub async fn store_page(app: tauri::AppHandle, id: String) -> Result<Option<Value>> {
    let g = game(&app.state::<Store>(), &id)?;
    if !matches!(
        g.source.as_str(),
        "Steam" | "Epic" | "GOG" | "Ubisoft" | "Rockstar"
    ) {
        return Ok(None);
    }
    let request = json!({"id":g.id,"name":g.name}).to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let db = connect(&app.state::<Store>())?;
        let cached: Option<(String, bool)> = db
            .query_row(
                "SELECT payload,checked>unixepoch()-86400 FROM store_page WHERE game=?1",
                [&id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(msg)?;
        if let Some((ref value, true)) = cached {
            return Ok(serde_json::from_str(value).ok());
        }
        if let Ok(raw) = script(include_str!("../windows/store-page.ps1"), &request) {
            if let Ok(page) = serde_json::from_str::<Value>(&raw) {
                db.execute(
                    "INSERT OR REPLACE INTO store_page VALUES(?1,unixepoch(),?2)",
                    params![id, raw],
                )
                .map_err(msg)?;
                return Ok(Some(page));
            }
        }
        Ok(cached.and_then(|(s, _)| serde_json::from_str(&s).ok()))
    })
    .await
    .map_err(msg)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_contiguous_confirmed_runtime_counts() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        let obs = |name: &str| Observation {
            token: name.into(),
            metrics: json!({"gpu":0,"cpuTemp":null}),
        };
        let a = record(&mut db, "x", 100, None, obs("one")).unwrap();
        let b = record(&mut db, "x", 112, Some(&a), obs("one")).unwrap();
        let c = record(&mut db, "x", 500, Some(&b), obs("one")).unwrap();
        record(&mut db, "x", 510, Some(&c), obs("two")).unwrap();
        let total: i64 = db
            .query_row("SELECT sum(seconds) FROM play_sample", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 12);
        let result = history(&db, "x".into(), Some(a.session)).unwrap();
        assert_eq!(result["days"].as_array().unwrap().len(), 7);
        assert_eq!(result["total"], 12);
        assert_eq!(result["samples"][0]["metrics"]["gpu"], 0);
        assert!(result["samples"][0]["metrics"]["cpuTemp"].is_null());
    }
}

#[cfg(test)]
mod batch_process_tests {
    use super::descendants;
    use std::process::{Command, Stdio};

    #[test]
    fn batch_tree_contains_its_child_and_excludes_its_parent() {
        let mut child = Command::new(crate::system("cmd.exe"))
            .args(["/d", "/q", "/k"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let parent = std::process::id();
        let found_child = descendants(parent).contains(&child.id());
        let found_parent = descendants(child.id()).contains(&parent);
        drop(child.stdin.take());
        let _ = child.kill();
        child.wait().unwrap();
        assert!(found_child);
        assert!(!found_parent);
    }
}
