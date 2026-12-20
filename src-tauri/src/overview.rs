use super::{connect, game, msg, Result, Store};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{fs, os::windows::fs::MetadataExt, path::Path};
use tauri::{Manager, State};

#[tauri::command]
pub fn dashboard(store: State<'_, Store>) -> Result<Value> {
    summary(&connect(&store)?)
}

fn summary(db: &Connection) -> Result<Value> {
    let mut query = db
        .prepare(
            "SELECT game, sum(seconds), max(at) FROM play_session
        JOIN play_sample ON session=id GROUP BY game ORDER BY max(at) DESC",
        )
        .map_err(msg)?;
    let recent = query
        .query_map([], |r| {
            Ok(json!({"id":r.get::<_,String>(0)?,
        "seconds":r.get::<_,i64>(1)?,"at":r.get::<_,i64>(2)?}))
        })
        .map_err(msg)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(msg)?;
    let mut days=db.prepare("WITH RECURSIVE calendar(d) AS (
        SELECT date('now','localtime','-29 days') UNION ALL SELECT date(d,'+1 day')
        FROM calendar WHERE d<date('now','localtime')),
        bounds AS (SELECT d,unixepoch(d,'utc') a,unixepoch(d,'+1 day','utc') b FROM calendar)
        SELECT d,coalesce(sum(max(0,min(at,b)-max(at-seconds,a))),0)
        FROM bounds LEFT JOIN play_sample ON at>a AND at<=b+45 AND at-seconds<b GROUP BY d ORDER BY d").map_err(msg)?;
    let daily = days
        .query_map([], |r| {
            Ok(json!({"date":r.get::<_,String>(0)?,"seconds":r.get::<_,i64>(1)?}))
        })
        .map_err(msg)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(msg)?;
    Ok(json!({"recent":recent,"days":daily}))
}

fn measure(folder: &Path) -> Result<Value> {
    if !folder.is_absolute() || folder.parent().is_none() || !folder.is_dir() {
        return Err("Folder unavailable or a drive root.".into());
    }
    let mut stack = vec![folder.to_owned()];
    let mut bytes = 0u64;
    let mut skipped = 0u64;
    while let Some(path) = stack.pop() {
        let Ok(meta) = fs::symlink_metadata(&path) else {
            skipped += 1;
            continue;
        };
        if meta.file_attributes() & 0x400 != 0 {
            skipped += 1;
            continue;
        }
        if meta.is_file() {
            bytes += meta.len();
            continue;
        }
        let Ok(entries) = fs::read_dir(path) else {
            skipped += 1;
            continue;
        };
        for item in entries {
            match item {
                Ok(e) => stack.push(e.path()),
                Err(_) => skipped += 1,
            }
        }
    }
    Ok(json!({"bytes":bytes,"skipped":skipped}))
}

#[tauri::command]
pub async fn folder_size(app: tauri::AppHandle, id: String) -> Result<Value> {
    let g = game(&app.state::<Store>(), &id)?;
    tauri::async_runtime::spawn_blocking(move || measure(Path::new(&g.folder)))
        .await
        .map_err(msg)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_previous_sessions_on_upgrade() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(crate::activity::SCHEMA).unwrap();
        db.execute_batch(
            "INSERT INTO play_session VALUES(1,'Manual/bat',unixepoch()-12);
            INSERT INTO play_sample VALUES(1,unixepoch(),12,'{}');",
        )
        .unwrap();
        db.execute_batch(crate::activity::SCHEMA).unwrap();
        let data = summary(&db).unwrap();
        assert_eq!(data["recent"][0]["seconds"], 12);
        let days = data["days"].as_array().unwrap();
        assert_eq!(days.len(), 30);
        assert_eq!(
            days.iter()
                .map(|d| d["seconds"].as_i64().unwrap())
                .sum::<i64>(),
            12
        );
    }
    #[test]
    fn counts_nested_files() {
        let root = std::env::temp_dir().join(format!("nexora-size-{}", std::process::id()));
        fs::create_dir_all(root.join("nested")).unwrap();
        let file = root.join("nested/data");
        fs::write(&file, b"test").unwrap();
        assert_eq!(measure(&root).unwrap()["bytes"], 4);
        fs::remove_file(file).unwrap();
        fs::remove_dir(root.join("nested")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
