#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pulse;
mod activity;
mod live;
mod extras;
mod overview;
use activity::{sampling_mode, store_page};
mod manage;
mod backups;
mod cleanup;
use manage::{artwork, backup_saves, choose_artwork, manage_game};
mod security;
use rusqlite::{params, Connection, OptionalExtension};
use security::{scan, stop_scan};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Mutex,
};
use tauri::{Manager, State};

type Result<T> = std::result::Result<T, String>;
const HIDDEN: u32 = 0x08000000;
struct Store {
    path: PathBuf,
    writes: Mutex<()>,
    welcome: std::sync::atomic::AtomicBool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Game {
    id: String,
    source: String,
    name: String,
    folder: String,
    target: String,
    #[serde(default)]
    executable: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Discovery {
    games: Vec<Game>,
    warnings: Vec<String>,
}

fn msg(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn connect(store: &Store) -> Result<Connection> {
    let db = Connection::open(&store.path).map_err(msg)?;
    db.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(msg)?;
    Ok(db)
}
fn save(db: &Connection, game: &Game) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO games(id,source,name,folder,target,executable) VALUES (?1,?2,?3,?4,?5,?6)",
        params![game.id, game.source, game.name, game.folder, game.target, game.executable],
    )
    .map_err(msg)?;
    Ok(())
}
fn read_game(row: &rusqlite::Row<'_>) -> rusqlite::Result<Game> {
    Ok(Game {
        id: row.get(0)?,
        source: row.get(1)?,
        name: row.get(2)?,
        folder: row.get(3)?,
        target: row.get(4)?,
        executable: row.get(5)?,
    })
}
fn game(store: &Store, id: &str) -> Result<Game> {
    connect(store)?
        .query_row("SELECT * FROM games WHERE id=?1", [id], read_game)
        .map_err(msg)
}
fn system(file: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32")
        .join(file)
}
fn checked(out: Output) -> Result<String> {
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().into())
    } else {
        Err(format!(
            "Windows returned {}. {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}
fn script(code: &str, target: &str) -> Result<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let script = format!("[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)\n$ErrorActionPreference='Stop'\ntry {{\n{code}\n}} catch {{ [Console]::Error.WriteLine($_.Exception.Message + ' (' + $_.FullyQualifiedErrorId + ')'); exit 1 }}");
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    checked(
        Command::new(system(r"WindowsPowerShell\v1.0\powershell.exe"))
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                &STANDARD.encode(bytes),
            ])
            .env("NEXORA_TARGET", target)
            .creation_flags(HIDDEN)
            .output()
            .map_err(msg)?,
    )
}

#[tauri::command]
fn first_visit(store: State<'_, Store>) -> bool {
    store
        .welcome
        .swap(false, std::sync::atomic::Ordering::Relaxed)
}

fn missing(path: &Path, directory: bool) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) => {
            if directory {
                !meta.is_dir()
            } else {
                !meta.is_file()
            }
        }
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

fn available(g: &Game) -> bool {
    if missing(Path::new(&g.folder), true) {
        return false;
    }
    let file = match g.source.as_str() {
        "Manual" | "GOG" | "Rockstar" => Some(g.target.as_str()),
        _ => g.executable.as_deref(),
    };
    !file.is_some_and(|p| missing(Path::new(p), false))
}

#[tauri::command]
async fn library(app: tauri::AppHandle) -> Result<Vec<Game>> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = connect(&app.state::<Store>())?;
        visible_games(&db)
    })
    .await
    .map_err(msg)?
}

fn visible_games(db: &Connection) -> Result<Vec<Game>> {
    let mut query = db
        .prepare("SELECT * FROM games ORDER BY name COLLATE NOCASE,source")
        .map_err(msg)?;
    let rows = query.query_map([], read_game).map_err(msg)?;
    let mut games = rows.collect::<rusqlite::Result<Vec<_>>>().map_err(msg)?;
    drop(query);
    games.retain(available);
    Ok(games)
}
#[tauri::command]
async fn discover(app: tauri::AppHandle) -> Result<Vec<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let store = app.state::<Store>();
        let _guard = store.writes.lock().map_err(msg)?;
        let data: Discovery =
            serde_json::from_str(&script(include_str!("../windows/discover.ps1"), "")?)
                .map_err(msg)?;
        let mut db = connect(&store)?;
        let tx = db.transaction().map_err(msg)?;
        if data.warnings.is_empty() && !data.games.is_empty() {
            tx.execute("DELETE FROM games WHERE source!='Manual'", [])
                .map_err(msg)?;
        }
        for g in data.games {
            save(&tx, &g)?;
        }
        tx.commit().map_err(msg)?;
        Ok(data.warnings)
    })
    .await
    .map_err(msg)?
}
#[tauri::command]
async fn add_game(app: tauri::AppHandle) -> Result<bool> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Games and Windows batch files", &["exe", "bat", "cmd"])
        .add_filter("Windows batch files", &["bat", "cmd"])
        .pick_file()
        .await
    else {
        return Ok(false);
    };
    let p = file.path();
    if !p.is_file() || !(is_exe(p) || is_batch(p)) {
        return Err("Choose an existing .exe, .bat or .cmd file.".into());
    }
    let target = p.to_string_lossy().to_string();
    let game = Game {
        id: format!("Manual/{}", target.to_lowercase()),
        source: "Manual".into(),
        name: p
            .file_stem()
            .ok_or("Missing filename")?
            .to_string_lossy()
            .into(),
        folder: p
            .parent()
            .ok_or("Missing directory")?
            .to_string_lossy()
            .into(),
        target,
        executable: None,
    };
    save(&connect(&app.state::<Store>())?, &game)?;
    Ok(true)
}
fn is_batch(p: &Path) -> bool {
    p.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"))
}

fn batch_command(path: &Path, folder: &Path) -> Command {
    let mut command = Command::new(system("cmd.exe"));
    // Expand the selected path once, inside quotes, with delayed expansion disabled.
    command
        .args(["/d", "/v:off", "/s", "/c"])
        .raw_arg(r#"""%NEXORA_BATCH%"""#)
        .env("NEXORA_BATCH", path)
        .current_dir(folder);
    command
}

fn is_exe(p: &Path) -> bool {
    p.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| x.eq_ignore_ascii_case("exe"))
}
#[tauri::command]
async fn choose_batch_game(app: tauri::AppHandle, id: String) -> Result<Option<String>> {
    let g = game(&app.state::<Store>(), &id)?;
    if g.source != "Manual" || !is_batch(Path::new(&g.target)) {
        return Err("Select a batch game first.".into());
    }
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Choose the game EXE for playtime and statistics (Cancel to skip)")
        .set_directory(&g.folder)
        .add_filter("Game executable", &["exe"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path();
    if !path.is_file() || !path.is_absolute() || !is_exe(path) {
        return Err("Choose an existing game EXE.".into());
    }
    let target = path.to_string_lossy().into_owned();
    connect(&app.state::<Store>())?
        .execute(
            "INSERT OR REPLACE INTO batch_tracking(game,target) VALUES(?1,?2)",
            params![id, target],
        )
        .map_err(msg)?;
    Ok(Some(target))
}

#[tauri::command]
async fn launch(app: tauri::AppHandle, id: String, cleanup: Option<cleanup::Request>) -> Result<String> {
    let g = game(&app.state::<Store>(), &id)?;
    if !available(&g) {
        return Err(
            "Game files are missing. Reconnect the drive or restore the game, then refresh.".into(),
        );
    }
    match g.source.as_str() {
        "Steam" | "Epic" | "Ubisoft" => {
            let valid = if g.source == "Steam" {
                g.target
                    .strip_prefix("steam://rungameid/")
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            } else if g.source == "Ubisoft" {
                g.target
                    .strip_prefix("uplay://launch/")
                    .and_then(|s| s.strip_suffix("/0"))
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            } else {
                g.target.starts_with("com.epicgames.launcher://apps/")
                    && g.target.ends_with("?action=launch")
            };
            if !valid {
                return Err("Invalid store launch address.".into());
            }
        }
        "GOG"|"Rockstar"|"Manual"=>{
            let path=Path::new(&g.target);
            if !path.is_absolute() || !path.is_file() || !(is_exe(path) || (g.source=="Manual" && is_batch(path))) {
                return Err("The registered game file is missing or unsupported.".into())
            }
        }
        _=>return Err("Unsupported game source.".into()),
    }
    backups::before_launch(app.clone(),id.clone()).await?;
    let report=cleanup::before_launch(app.clone(),cleanup,&g).await;
    let mut watched=g.clone();
    match g.source.as_str(){
        "Steam"|"Epic"|"Ubisoft"=>{
            tauri::async_runtime::spawn_blocking(move || {
                script("Start-Process -FilePath $env:NEXORA_TARGET", &g.target)
            })
            .await
            .map_err(msg)??;
        }
        "GOG" | "Rockstar" | "Manual" => {
            let p = Path::new(&g.target);
            if g.source == "Manual" && is_batch(p) {
                if !p.is_absolute() || !p.is_file() {
                    return Err("The selected batch file is missing.".into());
                }
                let saved: Option<String> = connect(&app.state::<Store>())?
                    .query_row(
                        "SELECT target FROM batch_tracking WHERE game=?1",
                        [&id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(msg)?;
                let target = saved.filter(|s| Path::new(s).is_file());
                let started = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(msg)?
                    .as_millis() as u64;
                let batch = batch_command(p, Path::new(&g.folder))
                    .spawn()
                    .map_err(msg)?;
                if let Some(target) = target {
                    watched.folder = Path::new(&target)
                        .parent()
                        .ok_or("Missing game folder")?
                        .to_string_lossy()
                        .into_owned();
                    watched.target = target;
                    activity::watch(app, watched, Some(started), None);
                } else {
                    activity::watch(app, watched, Some(started), Some(batch));
                }
                return Ok(report);
            }
            if !p.is_absolute() || !is_exe(p) || !p.is_file() {
                return Err("The registered game executable is missing.".into());
            }
            Command::new(p).current_dir(g.folder).spawn().map_err(msg)?;
        }
        _ => return Err("Unsupported game source.".into()),
    }
    activity::watch(app, watched, None, None);
    Ok(report)
}
#[tauri::command]
async fn monitor() -> Result<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut m:serde_json::Value=serde_json::from_str(&script(include_str!("../windows/monitor.ps1"), "")?).map_err(msg)?;
        pulse::enrich(&mut m,0);
        Ok(m)
    })
    .await
    .map_err(msg)?
}

fn power(args: &[&str]) -> Result<String> {
    checked(
        Command::new(system("powercfg.exe"))
            .args(args)
            .creation_flags(HIDDEN)
            .output()
            .map_err(msg)?,
    )
}
fn active_plan() -> Result<String> {
    power(&["/getactivescheme"])?
        .split_whitespace()
        .find(|s| uuid::Uuid::parse_str(s).is_ok())
        .map(str::to_owned)
        .ok_or_else(|| "Windows did not report the active power plan.".into())
}
const HIGH: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
#[tauri::command]
fn profile(store: State<'_, Store>, action: String) -> Result<bool> {
    let _guard = store.writes.lock().map_err(msg)?;
    let db = connect(&store)?;
    let prior: Option<String> = db
        .query_row("SELECT prior FROM profile WHERE id=1", [], |r| r.get(0))
        .optional()
        .map_err(msg)?;
    match action.as_str() {
        "status" => return Ok(prior.is_some()),
        "performance" if prior.is_none() => {
            let old = active_plan()?;
            if old.eq_ignore_ascii_case(HIGH) {
                return Err("Windows already uses High performance.".into());
            }
            if !power(&["/list"])?.to_lowercase().contains(HIGH) {
                return Err("This PC does not expose a High performance plan.".into());
            }
            db.execute("INSERT INTO profile VALUES (1,?1)", [old])
                .map_err(msg)?;
            if let Err(e) = power(&["/setactive", HIGH]) {
                db.execute("DELETE FROM profile", []).map_err(msg)?;
                return Err(e);
            }
        }
        "restore" => {
            if let Some(old) = prior {
                if active_plan()?.eq_ignore_ascii_case(HIGH) {
                    power(&["/setactive", &old])?;
                }
                db.execute("DELETE FROM profile", []).map_err(msg)?;
            }
        }
        "performance" => (),
        _ => return Err("Unknown power profile.".into()),
    }
    Ok(action == "performance")
}
#[tauri::command]
async fn hardware(app: tauri::AppHandle, id: Option<String>) -> Result<serde_json::Value> {
    let folder = match id {
        Some(id) => game(&app.state::<Store>(), &id)?.folder,
        None => std::env::var("SystemRoot").unwrap_or_default(),
    };
    tauri::async_runtime::spawn_blocking(move || {
        serde_json::from_str(&script(include_str!("../windows/hardware.ps1"), &folder)?)
            .map_err(msg)
    })
    .await
    .map_err(msg)?
}

#[tauri::command]
async fn update_release(source: String, install: Option<String>) -> Result<serde_json::Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let request = serde_json::json!({"source":source,"install":install,
            "key":include_str!("../windows/release.xml"),"current":env!("CARGO_PKG_VERSION")});
        let response = script(include_str!("../windows/update.ps1"), &request.to_string())?;
        serde_json::from_str(&response).map_err(msg)
    })
    .await
    .map_err(msg)?
}
fn migrate_library(db: &Connection) -> rusqlite::Result<()> {
    let tx = rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('games') WHERE name='executable')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        tx.execute_batch("ALTER TABLE games ADD COLUMN executable TEXT")?;
    }
    tx.commit()
}
fn main() {
    pulse::helper_entry();
    tauri::Builder::default().manage(live::Live::default()).manage(security::Scanner::default()).manage(activity::Tracking::default()).setup(|app| {
        let dir = app.path().app_local_data_dir()?;
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("library.sqlite3");
        let db = Connection::open(&path)?;
        db.busy_timeout(std::time::Duration::from_secs(10))?;
        let first = is_new_library(&db)?;
        if path.metadata()?.len()>0 && !dir.join("library-before-1.1.1.sqlite3").exists() {
            let backup = dir.join(format!("backup-{}.tmp",std::process::id()));
            if db.execute("VACUUM INTO ?1",[backup.to_string_lossy().as_ref()]).is_ok() {
                let _ = std::fs::rename(backup, dir.join("library-before-1.1.1.sqlite3"));
            }
        }
        db.execute_batch("CREATE TABLE IF NOT EXISTS games(id TEXT PRIMARY KEY,source TEXT NOT NULL,name TEXT NOT NULL,folder TEXT NOT NULL,target TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS artwork(id TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS profile(id INTEGER PRIMARY KEY CHECK(id=1),prior TEXT NOT NULL);")?;
        migrate_library(&db)?;
        db.execute_batch(activity::SCHEMA)?;
        db.execute_batch(backups::SCHEMA)?;
        db.execute_batch(cleanup::SCHEMA)?;
        db.execute_batch(extras::SCHEMA)?;
        app.manage(Store { path, writes:Mutex::new(()), welcome:std::sync::atomic::AtomicBool::new(first) });
        live::start(app.handle().clone());
        Ok(())
    }).invoke_handler(tauri::generate_handler![cleanup::cleanup_plan,cleanup::cleanup_save,extras::recap,extras::open_link,extras::scan_log,live::auto_overlay,live::request_frames,live::overlay_position,live::overlay,live::live_read,live::fullscreen,live::fps_source,live::session_boost,backups::save_history,backups::save_action,first_visit,overview::dashboard,overview::folder_size,update_release,library,discover,add_game,choose_batch_game,launch,scan,stop_scan,monitor,profile,artwork,choose_artwork,backup_saves,manage_game,hardware,activity::activity,sampling_mode,store_page])
        .on_window_event(|w,e|{if w.label()=="main" && matches!(e,tauri::WindowEvent::Destroyed){live::release(w.app_handle());w.app_handle().exit(0);}})
        .run(tauri::generate_context!()).expect("NEXORA could not start");
}

#[cfg(test)]
mod batch_tests {
    use super::*;

    #[test]
    fn launches_only_the_selected_script_in_its_own_folder() {
        let folder = std::env::temp_dir().join(format!("nexora-batch-test-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for extension in ["BAT", "cmd"] {
            let path = folder.join(format!("test & %PATH% ! (game).{extension}"));
            assert!(is_batch(&path));
            std::fs::write(&path, "@echo off\r\necho success>result.txt\r\n").unwrap();
            assert!(batch_command(&path, &folder).status().unwrap().success());
            let result = folder.join("result.txt");
            assert_eq!(std::fs::read_to_string(&result).unwrap().trim(), "success");
            std::fs::remove_file(result).unwrap();
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(folder).unwrap();
    }
}
fn is_new_library(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='games')",
        [],
        |r| r.get(0),
    )
}

#[cfg(test)]
mod library_tests {
    use super::*;
    #[test]
    fn old_library_migrates_and_missing_files_return_without_losing_history() {
        let db = Connection::open_in_memory().unwrap();
        assert!(is_new_library(&db).unwrap());
        db.execute_batch(
            "CREATE TABLE games(id TEXT PRIMARY KEY,source TEXT,name TEXT,folder TEXT,target TEXT);
            CREATE TABLE artwork(id TEXT PRIMARY KEY,data TEXT);
            INSERT INTO artwork VALUES ('test','cover');",
        )
        .unwrap();
        assert!(!is_new_library(&db).unwrap());
        let root = std::env::temp_dir().join(format!("nexora-visibility-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("Game File.BAT");
        db.execute(
            "INSERT INTO games VALUES('test','Manual','Test',?1,?2)",
            params![root.to_str(), path.to_str()],
        )
        .unwrap();
        migrate_library(&db).unwrap();
        migrate_library(&db).unwrap();
        std::fs::write(&path, b"").unwrap();
        let mut g = visible_games(&db).unwrap().pop().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(visible_games(&db).unwrap().is_empty());
        g.source = "Steam".into();
        g.target = "steam://rungameid/123".into();
        assert!(available(&g));
        g.source = "Epic".into();
        g.executable = Some(path.display().to_string());
        assert!(!available(&g));
        std::fs::write(&path, b"").unwrap();
        assert_eq!(visible_games(&db).unwrap()[0].id, "test");
        assert_eq!(
            db.query_row("SELECT data FROM artwork", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "cover"
        );
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
        assert!(!available(&g));
    }
}
