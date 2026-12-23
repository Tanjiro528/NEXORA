use super::{
    connect, game,
    manage::{copy_saves, digest},
    msg, Result, Store,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};

pub const SCHEMA:&str="CREATE TABLE IF NOT EXISTS mirror(game TEXT PRIMARY KEY, folder TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS save_plan(game TEXT PRIMARY KEY, folder TEXT NOT NULL, auto INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS snapshots(stamp INTEGER PRIMARY KEY,game TEXT NOT NULL,files INTEGER NOT NULL,hash BLOB NOT NULL,source TEXT NOT NULL);";

fn stamp() -> Result<i64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(msg)?
        .as_millis() as i64)
}

fn local(p: &Path) -> Result<fs::Metadata> {
    let m = fs::symlink_metadata(p)
        .map_err(|_| "Cannot access save files. Check the folder and drive.")?;
    if m.file_attributes() & 0x400 != 0 {
        return Err("Choose fully local files without links or cloud placeholders.".into());
    }
    Ok(m)
}
fn fingerprint(root: &Path) -> Result<Vec<u8>> {
    fn visit(path: &Path, h: &mut Sha256, depth: usize) -> Result<()> {
        if depth > 64 {
            return Err("Choose a less deeply nested folder.".into());
        }
        let mut entries = fs::read_dir(path)
            .map_err(msg)?
            .collect::<std::io::Result<Vec<_>>>()
            .map_err(msg)?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let m = local(&p)?;
            let name = e.file_name();
            let bytes = name.as_encoded_bytes();
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(bytes);
            if m.is_dir() {
                h.update([1]);
                visit(&p, h, depth + 1)?;
                h.update([2])
            } else if m.is_file() {
                h.update([0]);
                h.update(digest(&p).map_err(msg)?)
            } else {
                return Err("Unsupported save file.".into());
            }
        }
        Ok(())
    }
    local(root)?;
    let mut h = Sha256::new();
    visit(root, &mut h, 0)?;
    Ok(h.finalize().to_vec())
}

fn copy_verified(source: &Path, out: &Path, expected: &[u8]) -> Result<u64> {
    fs::create_dir(out).map_err(msg)?;
    let result = copy_saves(source, out).and_then(|n| {
        if n == 0 {
            return Err("No files found. Choose a folder with saved games.".into());
        }
        if fingerprint(out)? != expected {
            return Err("Files changed during copying. Close the game and retry.".into());
        }
        Ok(n)
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(out);
    }
    result
}
fn root(store: &Store) -> Result<PathBuf> {
    let base = store.path.with_file_name("Save backups");
    fs::create_dir_all(&base).map_err(msg)?;
    local(&base)?;
    base.canonicalize().map_err(msg)
}
fn separate(a: &Path, b: &Path) -> Result<()> {
    if a.parent().is_none() || a.starts_with(b) || b.starts_with(a) {
        return Err("Choose a dedicated folder outside NEXORA backups.".into());
    }
    Ok(())
}
fn mirror(db: &Connection, base: &Path, id: &str) -> Result<()> {
    let folder: Option<String> = db
        .query_row("SELECT folder FROM mirror WHERE game=?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(msg)?;
    if let Some(folder) = folder {
        let (stamp, source, hash): (i64, String, Vec<u8>) = db
            .query_row(
                "SELECT stamp,source,hash FROM snapshots WHERE game=?1 ORDER BY stamp DESC LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(msg)?;
        let dest = Path::new(&folder)
            .canonicalize()
            .map_err(|_| "Sync folder unavailable. Reconnect or disable sync.")?;
        separate(&dest, &base.canonicalize().map_err(msg)?)?;
        separate(&dest, &Path::new(&source).canonicalize().map_err(msg)?)?;
        let out = dest.join(format!("NEXORA-{stamp}"));
        if out.exists() {
            if fingerprint(&out)? != hash {
                return Err(
                    "Conflicting sync copy. Keep a separate copy and choose a new sync folder."
                        .into(),
                );
            }
        } else {
            copy_verified(&base.join(stamp.to_string()), &out, &hash)?;
        }
    }
    Ok(())
}
fn snapshot(db: &Connection, base: &Path, id: &str, folder: &Path) -> Result<String> {
    let note = local_snapshot(db, base, id, folder)?;
    mirror(db, base, id).map_err(|e| format!("Local copy saved. Sync failed. {e}"))?;
    Ok(note)
}
fn local_snapshot(db: &Connection, base: &Path, id: &str, folder: &Path) -> Result<String> {
    local(folder)?;
    let src = folder.canonicalize().map_err(msg)?;
    let base = base.canonicalize().map_err(msg)?;
    separate(&src, &base)?;
    let hash = fingerprint(&src)?;
    let previous: Option<(i64, Vec<u8>)> = db
        .query_row(
            "SELECT stamp,hash FROM snapshots WHERE game=?1 ORDER BY stamp DESC LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(msg)?;
    if let Some((t, old)) = previous {
        if old == hash && fingerprint(&base.join(t.to_string())).is_ok_and(|v| v == hash) {
            return Ok("No changes. Latest backup verified.".into());
        }
    }
    let t = stamp()?;
    let out = base.join(t.to_string());
    let n = copy_verified(&src, &out, &hash)?;
    db.execute(
        "INSERT INTO snapshots VALUES(?1,?2,?3,?4,?5)",
        params![t, id, n, hash, folder.to_string_lossy()],
    )
    .map_err(msg)?;
    Ok(format!("Verified {n} files in {}", out.display()))
}

#[tauri::command]
pub fn save_history(store: State<'_, Store>, id: String) -> Result<Value> {
    let db = connect(&store)?;
    let plan = db
        .query_row(
            "SELECT folder,auto FROM save_plan WHERE game=?1",
            [&id],
            |r| Ok(json!({"folder":r.get::<_,String>(0)?,"auto":r.get::<_,bool>(1)?})),
        )
        .optional()
        .map_err(msg)?;
    let mut q = db
        .prepare("SELECT stamp,files,source FROM snapshots WHERE game=?1 ORDER BY stamp DESC")
        .map_err(msg)?;
    let rows=q.query_map([&id],|r|Ok(json!({"stamp":r.get::<_,i64>(0)?,"files":r.get::<_,i64>(1)?,"source":r.get::<_,String>(2)?}))).map_err(msg)?.collect::<rusqlite::Result<Vec<_>>>().map_err(msg)?;
    let sync: Option<String> = db
        .query_row("SELECT folder FROM mirror WHERE game=?1", [&id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(msg)?;
    Ok(json!({"plan":plan,"rows":rows,"sync":sync}))
}

#[tauri::command]
pub async fn save_action(
    app: tauri::AppHandle,
    id: String,
    action: String,
    version: Option<i64>,
) -> Result<String> {
    game(&app.state::<Store>(), &id)?;
    let choice = if matches!(action.as_str(), "choose" | "restore" | "sync" | "import") {
        let title = if action == "import" {
            "Select a downloaded NEXORA snapshot to import as a separate backup"
        } else if action == "sync" {
            "Select a private cloud-synced folder for this game"
        } else if action == "choose" {
            "Select only this game's save folder"
        } else {
            "Choose where to create a new restored folder"
        };
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_title(title)
            .pick_folder()
            .await
        else {
            return Ok(String::new());
        };
        Some(file.path().to_owned())
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || {
        let store = app.state::<Store>();
        let db = connect(&store)?;
        if action == "on" || action == "off" {
            db.execute(
                "UPDATE save_plan SET auto=?1 WHERE game=?2",
                params![action == "on", id],
            )
            .map_err(msg)?;
            return Ok("Backup preference saved.".into());
        }
        let base = root(&store)?;
        match action.as_str() {
            "import" => {
                let source = choice.unwrap();
                if !source
                    .file_name()
                    .and_then(|p| p.to_str())
                    .and_then(|s| s.strip_prefix("NEXORA-"))
                    .is_some_and(|v| v.parse::<u64>().is_ok())
                {
                    return Err(
                        "Choose a downloaded NEXORA snapshot folder with its original name.".into(),
                    );
                }
                let note = local_snapshot(&db, &base, &id, &source)?;
                Ok(format!(
                    "{note} Original saves unchanged. Use Restore copy in backup history."
                ))
            }
            "unlink" => {
                db.execute("DELETE FROM mirror WHERE game=?1", [&id])
                    .map_err(msg)?;
                Ok("Sync disconnected. Existing copies kept.".into())
            }
            "sync" => {
                let target = choice.unwrap();
                let path = target.to_str().ok_or("Unsupported folder name")?;
                let tx = db.unchecked_transaction().map_err(msg)?;
                tx.execute(
                    "INSERT OR REPLACE INTO mirror VALUES(?1,?2)",
                    params![id, path],
                )
                .map_err(msg)?;
                mirror(&tx, &base, &id)?;
                tx.commit().map_err(msg)?;
                Ok("Latest snapshot copied. Check upload status in your sync app.".into())
            }
            "choose" => {
                let p = choice.unwrap();
                let s = p.to_str().ok_or("Unsupported folder name.")?;
                let note = local_snapshot(&db, &base, &id, &p)?;
                db.execute("DELETE FROM mirror WHERE game=?1", [&id])
                    .map_err(msg)?;
                db.execute(
                    "INSERT OR REPLACE INTO save_plan VALUES(?1,?2,0)",
                    params![id, s],
                )
                .map_err(msg)?;
                Ok(note)
            }
            "backup" => {
                let p: String = db
                    .query_row("SELECT folder FROM save_plan WHERE game=?1", [&id], |r| {
                        r.get(0)
                    })
                    .map_err(msg)?;
                snapshot(&db, &base, &id, Path::new(&p))
            }
            "restore" => {
                let t = version.ok_or("Select a backup.")?;
                let hash: Vec<u8> = db
                    .query_row(
                        "SELECT hash FROM snapshots WHERE game=?1 AND stamp=?2",
                        params![id, t],
                        |r| r.get(0),
                    )
                    .map_err(msg)?;
                let src = base.join(t.to_string());
                if fingerprint(&src)? != hash {
                    return Err("Backup contents changed. Restore cancelled.".into());
                }
                let dest = choice.unwrap().canonicalize().map_err(msg)?;
                let out = dest.join(format!("NEXORA-Restored-{}", stamp()?));
                separate(&out, &base)?;
                let n = copy_verified(&src, &out, &hash)?;
                Ok(format!(
                    "Restored {n} files to {}. Original saves unchanged.",
                    out.display()
                ))
            }
            _ => Err("Unknown backup action.".into()),
        }
    })
    .await
    .map_err(msg)?
}

pub async fn before_launch(app: tauri::AppHandle, id: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move||{
 let store=app.state::<Store>();let db=connect(&store)?;
 let p:Option<String>=db.query_row("SELECT folder FROM save_plan WHERE game=?1 AND auto=1",[&id],|r|r.get(0)).optional().map_err(msg)?;
 if let Some(p)=p{snapshot(&db,&root(&store)?,&id,Path::new(&p)).map_err(|e|format!("Launch paused. {e} Check Save backups in Settings or turn off automatic backup."))?;}
 Ok(())
 }).await.map_err(msg)?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_restore() {
        let root = std::env::temp_dir().join(format!(
            "nexora-{}-{}",
            std::process::id(),
            stamp().unwrap()
        ));
        let base = root.join("copies");
        let saves = root.join("game");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(saves.join("slot")).unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        assert!(snapshot(&db, &base, "g", &saves).is_err());
        assert!(snapshot(&db, &base, "g", &root).is_err());
        let file = saves.join("slot/a");
        fs::write(&file, b"one").unwrap();
        snapshot(&db, &base, "g", &saves).unwrap();
        assert!(snapshot(&db, &base, "g", &saves)
            .unwrap()
            .contains("No changes"));
        let t: i64 = db
            .query_row("SELECT stamp FROM snapshots", [], |r| r.get(0))
            .unwrap();
        let cloud = root.join("cloud");
        fs::create_dir(&cloud).unwrap();
        db.execute(
            "INSERT INTO mirror VALUES('g',?1)",
            [cloud.to_str().unwrap()],
        )
        .unwrap();
        mirror(&db, &base, "g").unwrap();
        assert_eq!(
            fs::read(cloud.join(format!("NEXORA-{t}/slot/a"))).unwrap(),
            b"one"
        );
        let synced = cloud.join(format!("NEXORA-{t}/slot/a"));
        fs::write(&synced, b"conflict").unwrap();
        assert!(mirror(&db, &base, "g").is_err());
        assert_eq!(fs::read(&synced).unwrap(), b"conflict");
        let first = base.join(t.to_string());
        let expected = fingerprint(&first).unwrap();
        fs::write(&file, b"two").unwrap();
        snapshot(&db, &base, "g", &saves).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM snapshots", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert!(copy_verified(&first, &saves, &expected).is_err());
        let out = root.join("restored");
        copy_verified(&first, &out, &expected).unwrap();
        assert_eq!(fs::read(out.join("slot/a")).unwrap(), b"one");
        assert_eq!(fs::read(file).unwrap(), b"two");
        fs::write(first.join("slot/a"), b"tampered").unwrap();
        assert!(copy_verified(&first, &root.join("bad"), &expected).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
