//! The log after a crash. On its own, as other tests start processes, which inherit the
//! lock of an open database for a moment.
use cinderblock::Db;

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cinderblock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn state(db: &Db) -> Vec<String> {
    (0..60)
        .map(|i| {
            let k = format!("k{i}");
            format!(
                "{:?} {:?} {:?}",
                db.is_valid(&k, None).unwrap(),
                db.get(&k, None).unwrap(),
                db.why(&k, None, 100).unwrap_or_default()
            )
        })
        .collect()
}

/// Writes everything, and returns the size of the log.
fn end(db: &mut Db) -> u64 {
    db.write().unwrap();
    db.info().iter().find(|i| i.0 == "log_bytes").unwrap().1
}

/// Cuts the log at every byte: whatever is left must be a state that existed.
#[test]
fn every_cut_leaves_a_state_that_existed() {
    let (d, e) = (dir("cuts"), dir("cuts2"));
    let mut db = Db::open(&d).unwrap();
    let mut seen = vec![(end(&mut db), state(&db))];
    let mut r = 12345u64;
    for i in 0..160 {
        if i == 60 {
            // From here on, the log starts with a snapshot, which is there as a whole.
            db.compact(None).unwrap();
            seen = vec![(end(&mut db), state(&db))];
        }
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let k = |n: u64| format!("k{}", (r >> n) % 60);
        let _ = match r >> 60 {
            0 | 1 => db.expect(&k(10)).map(drop),
            2..=9 => {
                let inputs: Vec<String> = (0..(r >> 40) % 3).map(|j| k(20 + 7 * j)).collect();
                let inputs: Vec<&str> = inputs
                    .iter()
                    .map(|s| s.as_str())
                    .filter(|s| db.is_valid(s, None).unwrap().is_some())
                    .collect();
                let value = format!("v{}", i / 40);
                db.add(&k(10), Some(value.as_bytes()), &inputs).map(drop)
            }
            10..=12 => db.remove(&[&k(10)], false).map(drop),
            _ => db.restore(&[&k(10)]).map(drop),
        };
        let end = end(&mut db);
        if end != seen.last().unwrap().0 {
            seen.push((end, state(&db)));
        }
    }
    drop(db);
    let bytes = std::fs::read(d.join("log")).unwrap();
    std::fs::create_dir_all(&e).unwrap();
    for cut in (seen[0].0 as usize..=bytes.len()).rev() {
        std::fs::write(e.join("log"), &bytes[..cut]).unwrap();
        std::fs::write(e.join("log.new"), &bytes[..cut / 2]).unwrap();
        let db = Db::open(&e).unwrap();
        let want = &seen.iter().rfind(|s| s.0 <= cut as u64).unwrap_or(&seen[0]).1;
        assert_eq!(&state(&db), want, "cut at {cut}");
        db.graph().check();
    }
    // Damage in the middle is noticed.
    let mut broken = bytes.clone();
    broken[bytes.len() / 2] ^= 1;
    std::fs::write(e.join("log"), broken).unwrap();
    assert!(Db::open(&e).is_err());
    std::fs::remove_dir_all(d).unwrap();
    std::fs::remove_dir_all(e).unwrap();
}
