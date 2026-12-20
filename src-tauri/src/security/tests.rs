use super::*;

#[test]
fn nested_files_stream_and_report_read_errors() {
    let root = std::env::temp_dir().join(format!("nexora-scan-test-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let nested = root.join("nested");
    fs::create_dir(&nested).unwrap();
    fs::write(nested.join("photo.jpg.exe"), b"hello").unwrap();
    fs::write(root.join("copy.bin"), b"hello").unwrap();
    let big = root.join("asset.pack");
    let size: u64 = if std::env::var_os("NEXORA_TEST_LARGE_FILE").is_some() {
        (1u64 << 32) + 7
    } else {
        65 * 1024 * 1024 + 7
    };
    fs::File::create(&big).unwrap().set_len(size).unwrap();
    let locked = root.join("locked.txt");
    let handle = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&locked)
        .unwrap();
    let channel = Channel::new(|_| Ok(()));
    let cancel = AtomicBool::new(false);
    let mut session = Session {
        channel: &channel,
        cancel: &cancel,
        counts: Counts::default(),
        last: Instant::now(),
    };
    let files = collect(&root, &mut session, true);
    assert_eq!(session.counts.read, 3);
    assert_eq!(session.counts.bytes, size + 10);
    assert_eq!(session.counts.local, 1);
    assert_eq!(session.counts.skipped, 1);
    assert_eq!(
        files["2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"].len(),
        2
    );
    assert_eq!(files.len(), 2);
    drop(handle);
    for file in [
        locked,
        big,
        nested.join("photo.jpg.exe"),
        root.join("copy.bin"),
    ] {
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(nested).unwrap();
    fs::remove_dir(root).unwrap();
}
#[test]
fn reputation_flags_all_matching_paths_and_separates_unknowns() {
    let channel = Channel::new(|_| Ok(()));
    let cancel = AtomicBool::new(false);
    let mut s = Session {
        channel: &channel,
        cancel: &cancel,
        counts: Counts::default(),
        last: Instant::now(),
    };
    let db = rusqlite::Connection::open_in_memory().unwrap();
    let mut files = BTreeMap::new();
    files.insert(
        "cached".to_string(),
        vec!["one.exe".into(), "two.bin".into()],
    );
    db.execute_batch(
        "CREATE TABLE reputation(hash TEXT PRIMARY KEY,reply TEXT,checked INTEGER);
        INSERT INTO reputation VALUES('cached','2,1,64',unixepoch());",
    )
    .unwrap();
    assert!(review(&db, files, "fixture", &mut s).is_empty());
    assert_eq!(s.counts.flagged, 2);
    assert_eq!(s.counts.reviewed, 2);
    assert!(apply_verdict("unknown", &["asset.pack".into()], &mut s));
    assert_eq!(s.counts.unknown, 1);
    assert!(!apply_verdict("offline", &[], &mut s));
    assert!(!apply_verdict("0,0,0", &[], &mut s));
    assert!(clue("crack.dll", b"MZ").is_none());
    assert!(clue("music.mp3", b"MZ").is_some());
}
