use super::{connect, msg, script, Result, Store};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{collections::BTreeMap, process::Command};
use tauri::State;

pub const SCHEMA:&str="
CREATE TABLE IF NOT EXISTS scan_log(game TEXT,at INTEGER,payload TEXT);
CREATE INDEX IF NOT EXISTS scan_game ON scan_log(game,at);
CREATE TABLE IF NOT EXISTS integrity(game TEXT,folder TEXT,file TEXT,hash TEXT,PRIMARY KEY(game,folder,file));";

pub fn compare(
    db: &mut Connection,
    id: &str,
    folder: &str,
    hashes: &BTreeMap<String, Vec<String>>,
) -> Result<Value> {
    let tx = db.transaction().map_err(msg)?;
    let mut old = {
        let mut q = tx
            .prepare("SELECT file,hash FROM integrity WHERE game=?1 AND folder=?2")
            .map_err(msg)?;
        let values = q
            .query_map([id, folder], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(msg)?
            .collect::<rusqlite::Result<BTreeMap<_, _>>>()
            .map_err(msg)?;
        values
    };
    let baseline = old.is_empty();
    let mut changes = Vec::new();
    let mut total = 0;
    let mut add = |action: &str, name: &str| {
        total += 1;
        if changes.len() < 100 {
            changes.push(format!("{action} · {name}"))
        }
    };
    tx.execute(
        "DELETE FROM integrity WHERE game=?1 AND folder=?2",
        [id, folder],
    )
    .map_err(msg)?;
    {
        let mut put = tx
            .prepare("INSERT INTO integrity VALUES(?1,?2,?3,?4)")
            .map_err(msg)?;
        for (hash, files) in hashes {
            for file in files {
                if !baseline {
                    match old.remove(file) {
                        None => add("Added", file),
                        Some(before) if &before != hash => add("Changed", file),
                        _ => (),
                    }
                }
                put.execute(params![id, folder, file, hash]).map_err(msg)?;
            }
        }
    }
    for name in old.keys() {
        add("Removed", name)
    }
    tx.commit().map_err(msg)?;
    Ok(json!({"baseline":baseline,"total":total,"changes":changes}))
}
#[tauri::command]
pub fn scan_log(store: State<'_, Store>, id: String) -> Result<Vec<Value>> {
    let db = connect(&store)?;
    let mut q = db
        .prepare("SELECT at,payload FROM scan_log WHERE game=?1 ORDER BY rowid DESC LIMIT 20")
        .map_err(msg)?;
    let rows = q
        .query_map([id], |r| {
            let mut v: Value = serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default();
            v["at"] = json!(r.get::<_, i64>(0)?);
            Ok(v)
        })
        .map_err(msg)?
        .collect::<rusqlite::Result<_>>()
        .map_err(msg)?;
    Ok(rows)
}

#[tauri::command]
pub fn recap(store: State<'_, Store>, month: String) -> Result<Vec<Value>> {
    month_rows(&connect(&store)?, &month)
}
fn month_rows(db: &Connection, month: &str) -> Result<Vec<Value>> {
    let mut q=db.prepare("WITH bounds AS (SELECT unixepoch(?1||'-01','utc') a,unixepoch(?1||'-01','+1 month','utc') b)
 SELECT game,sum(min(at,b)-max(at-seconds,a)) AS elapsed,count(DISTINCT session)
 FROM play_sample JOIN play_session ON session=id CROSS JOIN bounds
 WHERE at>a AND at-seconds<b AND seconds>0 GROUP BY game ORDER BY elapsed DESC").map_err(msg)?;
    let values=q.query_map([month],|r|Ok(json!({"id":r.get::<_,String>(0)?,"seconds":r.get::<_,i64>(1)?,"sessions":r.get::<_,i64>(2)?}))).map_err(msg)?.collect::<rusqlite::Result<_>>().map_err(msg)?;
    Ok(values)
}

#[tauri::command]
pub async fn friends(account: String, key: String) -> Result<Value> {
    if account.len() != 17
        || !account.bytes().all(|c| c.is_ascii_digit())
        || key.len() != 32
        || !key.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Check your SteamID64 and Web API key.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let data = script(
            include_str!("../windows/friends.ps1"),
            &json!({"account":account,"key":key}).to_string(),
        )
        .map_err(|_| {
            "Steam could not return friends. Check your connection, privacy settings and key."
        })?;
        serde_json::from_str(&data).map_err(|_| "Steam returned an unreadable response.".into())
    })
    .await
    .map_err(msg)?
}
#[tauri::command]
pub fn open_link(kind: String) -> Result<()> {
    let url = match kind.as_str() {
        "issues" => "https://github.com/Tanjiro528/NEXORA/issues/new",
        "downloads" => "steam://open/downloads",
        "friends" => "steam://open/friends",
        _ => return Err("Unknown destination".into()),
    };
    Command::new(
        std::path::PathBuf::from(
            std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?,
        )
        .join("explorer.exe"),
    )
    .arg(url)
    .spawn()
    .map_err(msg)?;
    Ok(())
}
#[tauri::command]
pub async fn pending_updates() -> Result<Vec<String>> {
    tauri::async_runtime::spawn_blocking(|| {
        let data = script(include_str!("../windows/pending.ps1"), "")?;
        serde_json::from_str(&data).map_err(msg)
    })
    .await
    .map_err(msg)?
}
#[test]
fn changes_and_months() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(SCHEMA).unwrap();
    db.execute_batch(super::activity::SCHEMA).unwrap();
    let first = BTreeMap::from([("h".into(), vec!["x".into(), "z".into()])]);
    assert_eq!(
        compare(&mut db, "a", "p", &first).unwrap()["baseline"],
        true
    );
    let second = BTreeMap::from([("i".into(), vec!["x".into(), "y".into()])]);
    assert_eq!(compare(&mut db, "a", "p", &second).unwrap()["total"], 3);
    assert_eq!(compare(&mut db, "a", "p", &second).unwrap()["total"], 0);
    db.execute_batch("INSERT INTO play_session VALUES(1,'a',0);INSERT INTO play_sample VALUES(1,unixepoch('2026-03-01','utc')+10,25,'{}');").unwrap();
    assert_eq!(month_rows(&db, "2026-02").unwrap()[0]["seconds"], 15);
    assert_eq!(month_rows(&db, "2026-03").unwrap()[0]["seconds"], 10);
}
