use super::{connect, game, msg, script, Game, Result, Store};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::OnceLock,
};
use tauri::Manager;

fn steam_id(g: &Game) -> Option<&str> {
    let id = g.id.strip_prefix("Steam/")?;
    (g.source == "Steam" && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}
fn cached_cover(root: &Path, id: &str, wide: bool) -> Option<PathBuf> {
    let base = root.join("appcache/librarycache");
    let dir = base.join(id);
    let mut dirs = vec![dir.clone()];
    if let Ok(entries) = fs::read_dir(&dir) {
        dirs.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    let names = if wide {
        [
            "library_hero.jpg",
            "library_header.jpg",
            "library_600x900.jpg",
        ]
    } else {
        ["library_600x900.jpg", "library_header.jpg", "header.jpg"]
    };
    for name in names {
        let old = base.join(format!("{id}_{name}"));
        if old.is_file() {
            return Some(old);
        }
        if let Some(p) = dirs.iter().map(|d| d.join(name)).find(|p| p.is_file()) {
            return Some(p);
        }
    }
    None
}
fn image(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let limit = 8 * 1024 * 1024;
    fs::File::open(path)
        .map_err(|_| "Cannot open picture.")?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read picture.")?;
    if bytes.len() as u64 > limit {
        return Err("Choose a picture smaller than 8 MiB.".into());
    }
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if bytes.starts_with(&[255, 216, 255]) {
        "jpeg"
    } else {
        return Err("Choose a PNG or JPEG picture.".into());
    };
    Ok(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}
#[tauri::command]
pub async fn artwork(
    app: tauri::AppHandle,
    id: String,
    wide: Option<bool>,
) -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(move ||{
        let store=app.state::<Store>();
        let db=connect(&store)?;
        if wide==Some(true){if let Some(data)=db.query_row("SELECT data FROM artwork WHERE id=?1",[format!("banner:{id}")],|r|r.get(0)).optional().map_err(msg)? {return Ok(Some(data))}}
        if let Some(cover)=db.query_row("SELECT data FROM artwork WHERE id=?1",[&id],|r|r.get(0)).optional().map_err(msg)? {return Ok(Some(cover))}
        let g=game(&store,&id)?;
        let Some(id)=steam_id(&g) else {return Ok(None)};
        static STEAM:OnceLock<Option<PathBuf>>=OnceLock::new();
        let root=STEAM.get_or_init(||{
            let result=script("(Get-ItemProperty 'HKCU:\\Software\\Valve\\Steam' -ErrorAction SilentlyContinue).SteamPath","").unwrap_or_default();
            if result.is_empty(){std::env::var_os("ProgramFiles(x86)").map(|p|PathBuf::from(p).join("Steam"))}else{Some(result.into())}
        });
        Ok(root.as_ref().and_then(|r|cached_cover(r,id,wide.unwrap_or(false))).and_then(|p|image(&p).ok()))
    }).await.map_err(msg)?
}
#[tauri::command]
pub async fn choose_artwork(
    app: tauri::AppHandle,
    id: String,
    wide: Option<bool>,
    clear: Option<bool>,
) -> Result<Option<String>> {
    let key = if wide == Some(true) {
        format!("banner:{id}")
    } else {
        id.clone()
    };
    if clear == Some(true) {
        connect(&app.state::<Store>())?
            .execute("DELETE FROM artwork WHERE id=?1", [key])
            .map_err(msg)?;
        return Ok(Some(String::new()));
    }
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Pictures", &["jpg", "jpeg", "png"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let cover = image(file.path())?;
    let store = app.state::<Store>();
    game(&store, &id)?;
    connect(&store)?
        .execute(
            "INSERT OR REPLACE INTO artwork VALUES(?1,?2)",
            params![key, cover],
        )
        .map_err(msg)?;
    Ok(Some(cover))
}

pub(super) fn digest(path: &Path) -> io::Result<Vec<u8>> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().to_vec())
}
pub(super) fn copy_saves(source: &Path, dest: &Path) -> Result<u64> {
    let source = source.canonicalize().map_err(msg)?;
    let dest = dest.canonicalize().map_err(msg)?;
    if dest.starts_with(&source) || source.starts_with(&dest) {
        return Err("Choose separate save and backup folders.".into());
    }
    copy_tree(&source, &dest, 0)
}
fn copy_tree(source: &Path, dest: &Path, depth: usize) -> Result<u64> {
    if depth > 64 {
        return Err("Choose a less deeply nested folder.".into());
    }
    let mut count = 0;
    for entry in fs::read_dir(source).map_err(|_| "Cannot read the selected save folder.")? {
        let entry = entry.map_err(|_| "Cannot list a save file.")?;
        let src = entry.path();
        let out = dest.join(entry.file_name());
        let meta = fs::symlink_metadata(&src).map_err(msg)?;
        if meta.file_attributes() & 0x400 != 0 {
            return Err("This folder contains a link or cloud placeholder. Choose a fully local save folder.".into());
        }
        if meta.is_dir() {
            fs::create_dir(&out).map_err(msg)?;
            count += copy_tree(&src, &out, depth + 1)?
        } else if meta.is_file() {
            fs::copy(&src, &out).map_err(msg)?;
            if digest(&src).map_err(msg)? != digest(&out).map_err(msg)? {
                return Err("A save changed during backup. Close the game and retry.".into());
            }
            count += 1;
        } else {
            return Err("Unsupported save file.".into());
        }
    }
    Ok(count)
}
#[tauri::command]
pub async fn backup_saves(app: tauri::AppHandle, id: String) -> Result<Option<String>> {
    let g = game(&app.state::<Store>(), &id)?;
    let Some(choice) = rfd::AsyncFileDialog::new()
        .set_title("Choose the folder containing your game saves")
        .pick_folder()
        .await
    else {
        return Ok(None);
    };
    let source = choice.path().canonicalize().map_err(msg)?;
    tauri::async_runtime::spawn_blocking(move || {
        let base = app
            .path()
            .app_local_data_dir()
            .map_err(msg)?
            .join("Save backups");
        fs::create_dir_all(&base).map_err(msg)?;
        let base = base.canonicalize().map_err(msg)?;
        if base.starts_with(&source)
            || source.starts_with(&base)
            || Path::new(&g.folder)
                .canonicalize()
                .is_ok_and(|p| base.starts_with(p))
        {
            return Err("Choose the original game save folder outside the backup location.".into());
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(msg)?
            .as_nanos();
        let name: String = g
            .name
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == ' ')
            .take(48)
            .collect();
        let out = base.join(format!("{name}-{stamp}"));
        fs::create_dir(&out).map_err(msg)?;
        let count = copy_saves(&source, &out)?;
        if count == 0 {
            return Err("The selected folder contained no files. Choose your save folder.".into());
        }
        Ok(Some(format!(
            "{count} save files copied and verified in {}",
            out.display()
        )))
    })
    .await
    .map_err(msg)?
}
#[tauri::command]
pub async fn manage_game(app: tauri::AppHandle, id: String, action: String) -> Result<String> {
    let g = game(&app.state::<Store>(), &id)?;
    let (uri,note)=match (action.as_str(),steam_id(&g)){
        ("uninstall",Some(id))=>(format!("steam://uninstall/{id}"),"Confirm removal in Steam, then refresh your library."),
        ("repair",Some(id))=>(format!("steam://validate/{id}"),"File verification requested in Steam."),
        ("uninstall",None) if g.source=="Epic"=>("com.epicgames.launcher://library".into(),"In Epic Library, open this game’s menu and choose Uninstall."),
        ("repair",None) if g.source=="Epic"=>("com.epicgames.launcher://library".into(),"In Epic Library, open Manage for this game and choose Verify."),
        ("uninstall",None)=>("ms-settings:appsfeatures".into(),"Find the game in Installed apps and open its Uninstall action. Unregistered games may only appear in their publisher’s launcher."),
        _=>return Err("Use the publisher’s repair or reinstall option for this game.".into())
    };
    tauri::async_runtime::spawn_blocking(move || {
        script("Start-Process -FilePath $env:NEXORA_TARGET", &uri)
    })
    .await
    .map_err(msg)?
    .map_err(|_| "Could not open the store or Windows settings.")?;
    Ok(note.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_copy_preserves_nested_content_and_originals() {
        let root = std::env::temp_dir().join(format!("nexora-backup-test-{}", std::process::id()));
        let src = root.join("source");
        let dst = root.join("copy");
        fs::create_dir_all(src.join("profile")).unwrap();
        fs::create_dir(&dst).unwrap();
        fs::write(src.join("profile/slot1"), b"progress").unwrap();
        assert_eq!(copy_saves(&src, &dst).unwrap(), 1);
        assert_eq!(
            digest(&src.join("profile/slot1")).unwrap(),
            digest(&dst.join("profile/slot1")).unwrap()
        );
        for d in [src, dst] {
            fs::remove_file(d.join("profile/slot1")).unwrap();
            fs::remove_dir(d.join("profile")).unwrap();
            fs::remove_dir(d).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
}
