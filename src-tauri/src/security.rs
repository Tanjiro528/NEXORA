use super::{connect, game, system, Store, HIDDEN};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{ipc::Channel, Manager, State};

#[derive(Default)]
pub struct Scanner {
    lock: Mutex<()>,
    cancel: AtomicBool,
}

#[derive(Default, Serialize, Clone)]
pub struct Counts {
    read: usize,
    bytes: u64,
    skipped: usize,
    local: usize,
    reviewed: usize,
    unknown: usize,
    flagged: usize,
}
#[derive(Serialize, Clone)]
pub struct Update<'a> {
    phase: &'a str,
    path: &'a str,
    detail: &'a str,
    counts: &'a Counts,
}
struct Session<'a> {
    channel: &'a Channel<serde_json::Value>,
    cancel: &'a AtomicBool,
    counts: Counts,
    last: Instant,
}
impl Session<'_> {
    fn send(&self, phase: &str, path: &str, detail: &str) {
        // Channel payload is serialized synchronously. Use an owned JSON value for IPC.
        let update = Update {
            phase,
            path,
            detail,
            counts: &self.counts,
        };
        if let Ok(json) = serde_json::to_value(update) {
            if self.channel.send(json).is_err() {
                self.cancel.store(true, Ordering::Relaxed);
            }
        }
    }
    fn tick(&mut self, phase: &str, path: &str) {
        if self.last.elapsed() >= Duration::from_millis(300) {
            self.send(phase, path, "");
            self.last = Instant::now();
        }
    }
    fn stopped(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    fn skip(&mut self, path: &str, why: &str) {
        self.counts.skipped += 1;
        self.send("skipped", path, why);
    }
}
fn clue(name: &str, header: &[u8]) -> Option<&'static str> {
    let lower = name.to_lowercase();
    if lower.contains('\u{202e}') {
        return Some("Filename contains a direction override that can disguise its extension.");
    }
    let (stem, ext) = lower.rsplit_once('.')?;
    let document = |x: &str| {
        matches!(
            x,
            "jpg" | "jpeg" | "png" | "gif" | "pdf" | "txt" | "mp3" | "mp4" | "doc" | "docx"
        )
    };
    if matches!(
        ext,
        "exe" | "scr" | "com" | "cmd" | "bat" | "js" | "vbs" | "ps1" | "lnk"
    ) && stem
        .rsplit_once('.')
        .is_some_and(|(_, inner)| document(inner))
    {
        return Some("An executable or script has a double extension that resembles a document or media file.");
    }
    if header.starts_with(b"MZ") && document(ext) {
        return Some("The file starts with a Windows executable marker despite its document or media extension.");
    }
    None
}
fn collect(root: &Path, session: &mut Session, online: bool) -> BTreeMap<String, Vec<String>> {
    let mut hashes = BTreeMap::<String, Vec<String>>::new();
    let mut dirs = vec![root.to_owned()];
    let mut buffer = vec![0u8; 1024 * 1024];
    while let Some(dir) = dirs.pop() {
        if session.stopped() {
            break;
        }
        let display = |p: &Path| {
            p.strip_prefix(root)
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned()
        };
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(_) => {
                session.skip(&display(&dir), "Folder could not be listed.");
                continue;
            }
        };
        for item in entries {
            if session.stopped() {
                return hashes;
            }
            let Ok(item) = item else {
                session.skip(&display(&dir), "An entry could not be listed.");
                continue;
            };
            let p = item.path();
            let name = display(&p);
            let Ok(meta) = fs::symlink_metadata(&p) else {
                session.skip(&name, "File information was unavailable.");
                continue;
            };
            if meta.file_attributes() & 0x400 != 0 {
                session.skip(&name, "Linked or cloud-managed entry was skipped.");
                continue;
            }
            if meta.is_dir() {
                dirs.push(p);
                continue;
            }
            if !meta.is_file() {
                session.skip(&name, "Unsupported filesystem entry.");
                continue;
            }
            let Ok(mut f) = OpenOptions::new().read(true).share_mode(1).open(&p) else {
                session.skip(&name, "File is locked, missing, or unreadable.");
                continue;
            };
            let mut digest = Sha256::new();
            let mut head = Vec::new();
            loop {
                if session.stopped() {
                    return hashes;
                }
                match f.read(&mut buffer) {
                    Ok(0) => {
                        let hash = format!("{:x}", digest.finalize());
                        session.counts.read += 1;
                        if let Some(reason) = clue(&item.file_name().to_string_lossy(), &head) {
                            session.counts.local += 1;
                            session.send("indicator", &name, reason);
                        }
                        if online {
                            hashes.entry(hash).or_default().push(name.clone())
                        }
                        break;
                    }
                    Ok(n) => {
                        if head.len() < 2 {
                            head.extend_from_slice(&buffer[..n.min(2 - head.len())]);
                        }
                        digest.update(&buffer[..n]);
                        session.counts.bytes += n as u64;
                        session.tick("reading", &name);
                    }
                    Err(_) => {
                        session.skip(&name, "Could not read the complete file.");
                        break;
                    }
                }
            }
        }
    }
    hashes
}
fn lookup(hash: &str, key: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let script = include_str!("../windows/reputation.ps1");
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let child = Command::new(system(r"WindowsPowerShell\v1.0\powershell.exe"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &STANDARD.encode(bytes),
        ])
        .creation_flags(HIDDEN)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return "offline".into();
    };
    if let Some(mut input) = child.stdin.take() {
        let payload = serde_json::json!({"hash":hash,"key":key}).to_string();
        let _ = input.write_all(payload.as_bytes());
    }
    child
        .wait_with_output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}
fn apply_verdict(reply: &str, paths: &[String], s: &mut Session) -> bool {
    if reply == "unknown" {
        s.counts.unknown += paths.len();
        return true;
    }
    let stats: Vec<_> = reply
        .split(',')
        .filter_map(|n| n.parse::<u32>().ok())
        .collect();
    let [malicious, suspicious, total] = stats.as_slice() else {
        return false;
    };
    if *total == 0 || malicious.saturating_add(*suspicious) > *total {
        return false;
    }
    s.counts.reviewed += paths.len();
    if *malicious > 0 || *suspicious > 0 {
        for path in paths {
            s.counts.flagged += 1;
            s.send("flagged",path,&format!("VirusTotal report: {malicious} malicious and {suspicious} suspicious out of {total} responding engines."));
        }
    }
    true
}
fn review(
    db: &rusqlite::Connection,
    hashes: BTreeMap<String, Vec<String>>,
    key: &str,
    s: &mut Session,
) -> String {
    if db.execute_batch("CREATE TABLE IF NOT EXISTS reputation(hash TEXT PRIMARY KEY,reply TEXT NOT NULL,checked INTEGER NOT NULL)").is_err() {
        return "The report cache could not be opened. Online checks were skipped.".into()
    }
    let mut last: Option<Instant> = None;
    let mut queue: Vec<_> = hashes.into_iter().collect();
    queue.sort_by_key(|(_, paths)| {
        !paths.iter().any(|path| {
            let ext = Path::new(path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            matches!(
                ext.as_str(),
                "exe" | "dll" | "sys" | "scr" | "ps1" | "cmd" | "bat" | "js" | "vbs"
            )
        })
    });
    for (hash, paths) in queue {
        if s.stopped() {
            break;
        }
        s.tick("reports", &paths[0]);
        let cache: Option<String> = db
            .query_row(
                "SELECT reply FROM reputation WHERE hash=?1 AND checked>unixepoch()-86400",
                [&hash],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        if cache
            .as_deref()
            .is_some_and(|v| apply_verdict(v, &paths, s))
        {
            continue;
        }
        while last.is_some_and(|t| t.elapsed() < Duration::from_secs(16)) {
            if s.stopped() {
                return String::new();
            }
            s.tick("reports", &paths[0]);
            std::thread::sleep(Duration::from_millis(150));
        }
        last = Some(Instant::now());
        let reply = lookup(&hash, key);
        if !apply_verdict(&reply, &paths, s) {
            return match reply.as_str(){
                "key"=>"VirusTotal rejected the API key. Check it and scan again.",
                "limit"=>"VirusTotal’s request allowance is exhausted. Retry later to continue with cached results.",
                _=>"VirusTotal could not be reached or returned an incomplete response. Retry when connected.",
            }.into();
        }
        let _ = db.execute(
            "INSERT OR REPLACE INTO reputation VALUES(?1,?2,unixepoch())",
            params![hash, reply],
        );
    }
    String::new()
}
#[tauri::command]
pub fn stop_scan(scanner: State<'_, Scanner>) {
    scanner.cancel.store(true, Ordering::Relaxed)
}
#[tauri::command]
pub async fn scan(
    app: tauri::AppHandle,
    id: String,
    key: String,
    choose_folder: bool,
    events: Channel<serde_json::Value>,
) -> Result<(), String> {
    let g = game(&app.state::<Store>(), &id)
        .map_err(|_| "Game could not be found. Refresh your library.")?;
    let mut root = PathBuf::from(g.folder);
    if choose_folder && g.source == "Manual" {
        let picked = rfd::AsyncFileDialog::new()
            .set_directory(&root)
            .pick_folder()
            .await
            .ok_or("Folder selection canceled.")?;
        let selected = picked
            .path()
            .canonicalize()
            .map_err(|_| "That folder is unavailable.")?;
        let exe = Path::new(&g.target)
            .canonicalize()
            .map_err(|_| "The selected game executable is unavailable.")?;
        if !exe.starts_with(&selected) {
            return Err("Choose a folder containing this game’s executable.".into());
        }
        root = selected;
    }
    if !root.is_dir() {
        return Err(
            "The game folder is missing. Refresh the library or add the game again.".into(),
        );
    }
    if fs::symlink_metadata(&root)
        .map_err(|_| "Cannot read the game folder.")?
        .file_attributes()
        & 0x400
        != 0
    {
        return Err("Choose the actual game folder instead of its link.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let scanner = app.state::<Scanner>();
        let _guard = scanner
            .lock
            .try_lock()
            .map_err(|_| "Another scan is running.")?;
        scanner.cancel.store(false, Ordering::Relaxed);
        let mut s = Session {
            channel: &events,
            cancel: &scanner.cancel,
            counts: Counts::default(),
            last: Instant::now(),
        };
        s.send("reading", &root.to_string_lossy(), "");
        let hashes = collect(&root, &mut s, true);
        let mut changes=serde_json::Value::Null;
        if !s.stopped() && s.counts.skipped==0 {
            if let Ok(mut db)=connect(&app.state::<Store>()){
                changes=super::extras::compare(&mut db,&id,&root.to_string_lossy(),&hashes).unwrap_or_default();
            }
        }
        let inventory_failed=changes.is_null() && s.counts.skipped==0 && !s.stopped();
        let mut note = String::new();
        if !key.is_empty() && !s.stopped() {
            s.send("reports", "", "");
            match connect(&app.state::<Store>()) {
                Ok(db) => note = review(&db, hashes, &key, &mut s),
                Err(_) => {
                    note = "The report cache is unavailable. Online checks were skipped.".into()
                }
            }
        }
        if inventory_failed{note.push_str(" File comparison could not be saved.")}
        let phase = if s.stopped() {
            "stopped"
        } else if !note.is_empty() || s.counts.skipped > 0 {
            "partial"
        } else {
            "finished"
        };
        let entry=serde_json::json!({"online":!key.is_empty(),"phase":phase,"counts":s.counts,"integrity":changes,"folder":root});
        if let Ok(db)=connect(&app.state::<Store>()){
            let _=db.execute("INSERT INTO scan_log VALUES(?1,unixepoch(),?2)",params![id,entry.to_string()]);
            let _=db.execute("DELETE FROM scan_log WHERE game=?1 AND rowid NOT IN (SELECT rowid FROM scan_log WHERE game=?1 ORDER BY rowid DESC LIMIT 20)",[&id]);
        }
        s.send(phase, "", &note);
        Ok(())
    })
    .await
    .map_err(|_| "The scan was interrupted. Try again.")?
}

#[cfg(test)]
mod tests;
