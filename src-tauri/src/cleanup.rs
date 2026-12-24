use super::{connect, msg, script, Game, Result, Store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use tauri::{Manager, State};

// Friendly labels for common executable names. Inventory comes from Windows.
const APPS: &[(&str, &str)] = &[
    ("brave", "Brave"),
    ("chrome", "Google Chrome"),
    ("msedge", "Microsoft Edge"),
    ("firefox", "Firefox"),
    ("opera", "Opera"),
    ("vivaldi", "Vivaldi"),
    ("spotify", "Spotify"),
    ("vlc", "VLC"),
    ("musicbee", "MusicBee"),
    ("discord", "Discord"),
    ("telegram", "Telegram"),
    ("whatsapp", "WhatsApp"),
    ("slack", "Slack"),
    ("ms-teams", "Microsoft Teams"),
    ("zoom", "Zoom"),
];
pub const SCHEMA:&str="CREATE TABLE IF NOT EXISTS cleanup_rules(id INTEGER PRIMARY KEY CHECK(id=1),config TEXT NOT NULL);";
#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Off,
    Review,
    Auto,
    All,
}
#[derive(Deserialize, Serialize, Default)]
pub struct Rules {
    mode: Mode,
    close: BTreeSet<String>,
    keep: BTreeSet<String>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    key: String,
    token: String,
    #[serde(default)]
    bytes: u64,
}

fn known(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 255
        && key == key.to_lowercase()
        && !key
            .chars()
            .any(|c| c.is_control() || r#"\/:*?"<>|"#.contains(c))
        && !matches!(
            key,
            "explorer" | "nexora" | "steam" | "cmd" | "powershell" | "pwsh" | "msmpeng"
        )
}
impl Rules {
    fn normalized(mut self) -> Result<Self> {
        if self.keep.iter().chain(&self.close).any(|k| !known(k)) {
            return Err("Unsupported app. Refresh the list.".into());
        }
        self.close.retain(|k| !self.keep.contains(k));
        Ok(self)
    }
    fn wants(&self, key: &str) -> bool {
        self.mode != Mode::Off
            && known(key)
            && !self.keep.contains(key)
            && (self.mode == Mode::All || self.close.contains(key))
    }
    fn targets(&self) -> BTreeSet<String> {
        self.close
            .iter()
            .filter(|k| self.wants(k))
            .cloned()
            .collect()
    }
}
fn load(db: &rusqlite::Connection) -> Result<Rules> {
    use rusqlite::OptionalExtension;
    let data: Option<String> = db
        .query_row("SELECT config FROM cleanup_rules WHERE id=1", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(msg)?;
    data.map_or_else(
        || Ok(Rules::default()),
        |s| serde_json::from_str::<Rules>(&s).map_err(msg)?.normalized(),
    )
}
fn save(db: &rusqlite::Connection, rules: Rules) -> Result<Rules> {
    let rules = rules.normalized()?;
    db.execute(
        "INSERT OR REPLACE INTO cleanup_rules VALUES(1,?1)",
        [serde_json::to_string(&rules).map_err(msg)?],
    )
    .map_err(msg)?;
    Ok(rules)
}
#[tauri::command]
pub fn cleanup_save(store: State<'_, Store>, rules: Rules) -> Result<Rules> {
    let _guard = store.writes.lock().map_err(msg)?;
    save(&connect(&store)?, rules)
}
fn available() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.ullAvailPhys)
}
fn inventory() -> Result<Vec<Item>> {
    let response = script(
        include_str!("../windows/cleanup.ps1"),
        &json!({"action":"list"}).to_string(),
    )
    .map_err(|_| "Cannot read running apps. Try Refresh.")?;
    serde_json::from_str(&response).map_err(|_| "Cannot read the app list.".into())
}
fn excluded(db: &rusqlite::Connection) -> Result<BTreeSet<String>> {
    let mut q=db.prepare("SELECT target FROM games UNION SELECT executable FROM games WHERE executable IS NOT NULL UNION SELECT target FROM batch_tracking").map_err(msg)?;
    let paths = q.query_map([], |r| r.get::<_, String>(0)).map_err(msg)?;
    let mut blocked = BTreeSet::new();
    for path in paths {
        let path = path.map_err(msg)?;
        if let Some(stem) = Path::new(&path).file_stem().and_then(|x| x.to_str()) {
            blocked.insert(stem.to_lowercase());
        }
    }
    Ok(blocked)
}
#[tauri::command]
pub async fn cleanup_plan(app: tauri::AppHandle, settings: bool) -> Result<Value> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = connect(&app.state::<Store>())?;
        let rules = load(&db)?;
        let blocked=excluded(&db)?;
        let (mut apps,unavailable)=if !settings && rules.mode!=Mode::All && rules.targets().is_empty(){
            (vec![],false)
        }else{match inventory(){
            Ok(apps)=>(apps,false),
            Err(_) if settings=>(vec![],true),
            Err(e)=>return Err(e),
        }};
        apps.retain(|a|known(&a.key) && !blocked.contains(&a.key) && (settings || rules.wants(&a.key)));
        let labels:BTreeMap<_,_>=apps.iter().map(|a|&a.key).chain(&rules.keep).chain(&rules.close)
            .map(|key|(key.clone(),APPS.iter().find(|a|a.0==key).map(|a|a.1.to_owned()).unwrap_or_else(||format!("{key}.exe")))).collect();
        Ok(json!({"rules":rules,"apps":apps,"labels":labels,"unavailable":unavailable,"available":available()}))
    })
    .await
    .map_err(msg)?
}
fn allowed(db: &rusqlite::Connection, items: Vec<Item>, mode: Mode) -> Result<Vec<Item>> {
    let rules = load(db)?;
    if rules.mode != mode {
        return Ok(vec![]);
    }

    let protected = excluded(db)?;
    let mut seen = BTreeSet::new();
    Ok(items
        .into_iter()
        .filter(|i| {
            let valid = i.token.len() < 80
                && i.token.split(':').count() == 3
                && i.token.split(':').all(|x| x.parse::<u64>().is_ok());
            valid
                && rules.wants(&i.key)
                && !protected.contains(&i.key)
                && seen.insert(i.token.clone())
        })
        .take(64)
        .collect())
}
#[derive(Deserialize)]
pub struct Request {
    mode: Mode,
    items: Vec<Item>,
}
pub async fn before_launch(app: tauri::AppHandle, request: Option<Request>, game: &Game) -> String {
    let Some(request) = request else {
        return String::new();
    };
    if request.items.is_empty() {
        return String::new();
    }
    let folder = game.folder.clone();
    tauri::async_runtime::spawn_blocking(move || -> Result<String> {
        let store = app.state::<Store>();
        let _guard = store.writes.lock().map_err(msg)?;
        let db = connect(&store)?;
        let items = allowed(&db, request.items, request.mode)?;
        if items.is_empty() {
            return Ok("Cleanup skipped. ".into());
        }
        let names: BTreeSet<_> = items.iter().map(|i| i.key.as_str()).collect();
        let payload = json!({"action":"close","items":items,"names":names,"folder":folder});
        let reply = script(include_str!("../windows/cleanup.ps1"), &payload.to_string())?;
        let status: Value = serde_json::from_str(&reply).map_err(msg)?;
        let exited = status["exited"].as_u64().ok_or("No response")?;
        let asked = status["asked"].as_u64().ok_or("No response")?;
        let ram = available()
            .map(|n| format!("{:.1} GiB RAM available. ", n as f64 / 1073741824.))
            .unwrap_or_default();
        let remaining = if exited < items.len() as u64 {
            "Some apps may still be open. "
        } else {
            ""
        };
        Ok(format!(
            "Close requests sent: {asked}. Exited: {exited}. {remaining}{ram}"
        ))
    })
    .await
    .ok()
    .and_then(|x| x.ok())
    .unwrap_or_else(|| "Cleanup could not be confirmed. ".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(key: &str) -> Item {
        Item {
            key: key.into(),
            token: "12:1234:5678".into(),
            bytes: 1,
        }
    }
    #[test]
    fn all_mode_includes_new_apps_but_honors_exceptions() {
        let mut rules = Rules::default();
        assert!(!rules.wants("paint app"));
        rules.mode = Mode::All;
        assert!(rules.wants("paint app"));
        rules.keep.insert("paint app".into());
        for name in [
            "paint app",
            "explorer",
            "steam",
            "nexora",
            "../app",
            "msmpeng",
        ] {
            assert!(!rules.wants(name))
        }
        rules.mode = Mode::Auto;
        assert!(!rules.wants("newapp"));
    }
    #[test]
    fn whitelist_and_game_exclusions_win() {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        db.execute_batch("CREATE TABLE games(target TEXT,executable TEXT);CREATE TABLE batch_tracking(target TEXT);INSERT INTO games VALUES('C:\\games\\vlc.exe',NULL);").unwrap();
        assert!(load(&db).unwrap().targets().is_empty());
        let mut r = Rules::default();
        r.mode = Mode::Review;
        r.close
            .extend(["chrome".into(), "vlc".into(), "spotify".into()]);
        r.keep.insert("chrome".into());
        save(&db, r).unwrap();
        assert!(!load(&db).unwrap().close.contains("chrome"));
        let list = allowed(
            &db,
            vec![
                item("steam"),
                item("chrome"),
                item("vlc"),
                item("spotify"),
                item("spotify"),
            ],
            Mode::Review,
        )
        .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].key, "spotify");
        assert!(allowed(&db, list, Mode::Auto).unwrap().is_empty());
        let mut r = load(&db).unwrap();
        r.close.insert("explorer".into());
        assert!(save(&db, r).is_err());
    }
}
