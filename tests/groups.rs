//! Groups of changes.
use cinderblock::server::{serve, Config, Sync};
use cinderblock::{Change, Db, Error};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn directory(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cinderblock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// Groups against the same changes one by one, also after a restart, and groups that fail.
/// Lean: `group_is_exact`.
#[test]
fn groups_are_all_or_nothing() {
    let dir = directory("groups");
    let (mut made, mut refused) = (0, 0);
    for seed in 1..60u64 {
        let mut r = Random(seed * 7919);
        let _ = std::fs::remove_dir_all(&dir);
        let (mut a, mut b) = (Db::open(&dir).unwrap(), Db::in_memory());
        let keys: Vec<String> = (0..12).map(|i| format!("k{i}")).collect();
        if seed % 3 > 0 {
            // Otherwise, most groups are about something that does not exist.
            for db in [&mut a, &mut b] {
                db.set_time(1_797_999_999_999);
                keys.iter().for_each(|k| _ = db.expect(k).unwrap());
            }
        }
        for step in 0..40u64 {
            a.set_time(1_798_000_000_000 + step);
            b.set_time(1_798_000_000_000 + step);
            let values: Vec<String> = (0..12).map(|i| format!("v{step}-{i}")).collect();
            let (mut changes, mut given) = (Vec::new(), Vec::new());
            for value in values.iter().take(1 + r.below(12)) {
                let key = &keys[r.below(12)][..];
                let some = |r: &mut Random| -> Vec<&str> {
                    (0..r.below(3)).map(|_| &keys[r.below(12)][..]).filter(|&k| k != key).collect()
                };
                changes.push(match r.below(8) {
                    0 => Change::Expect(key),
                    1 => Change::Remove(vec![key]),
                    2 => Change::Restore(vec![key]),
                    3..5 => Change::Add { key, value: None, inputs: some(&mut r) },
                    _ if r.below(20) > 0 && given.contains(&key) => Change::Remove(vec![key]),
                    _ => {
                        given.push(key);
                        let value = Some(value.as_bytes());
                        Change::Add { key, value, inputs: some(&mut r) }
                    }
                });
            }
            let look = |db: &Db| -> Vec<_> {
                let one = |k: &String| {
                    (db.is_valid(k, None).unwrap(), db.get(k, None).unwrap(), db.uses(k).ok())
                };
                keys.iter().map(one).collect()
            };
            let before = look(&a);
            let done = a.group(&changes);
            if done.is_err() {
                refused += 1;
                assert_eq!(look(&a), before, "seed {seed}, step {step}");
                continue;
            }
            let mut items = Vec::new();
            for change in &changes {
                match change {
                    Change::Add { key, value, inputs } => {
                        items.push(b.add(key, *value, inputs).unwrap().item)
                    }
                    Change::Expect(key) => drop(b.expect(key).unwrap()),
                    Change::Remove(items) => drop(b.remove(items, false).unwrap()),
                    Change::Restore(items) => drop(b.restore(items).unwrap()),
                }
            }
            let done = done.unwrap();
            made += 1;
            assert_eq!(done.items, items, "seed {seed}, step {step}");
            assert_eq!(look(&a), look(&b), "seed {seed}, step {step}: {changes:?}");
            a.graph().check();
            // What the group says is what one can see.
            for (list, valid) in [(&done.void, false), (&done.valid, true)] {
                assert!(list.iter().all(|x| a.is_valid(x, None).unwrap() == Some(valid)));
            }
            if step % 7 == 0 {
                a.sync().unwrap();
                drop(a);
                a = Db::open(&dir).unwrap();
                assert_eq!(look(&a), look(&b));
                a.graph().check();
            }
            if step % 11 == 0 {
                a.compact(None).unwrap();
                assert_eq!(look(&a), look(&b));
            }
        }
        // The past is the same as well.
        for t in 0..40 {
            let at = Some(1_798_000_000_000 + t);
            for k in &keys {
                assert_eq!(
                    a.is_valid(k, at).unwrap(),
                    b.is_valid(k, at).unwrap(),
                    "{seed} {k} {t}"
                );
            }
        }
    }
    assert!(made > 500 && refused > 500, "{made} {refused}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Wherever the log ends, a group is there in full or not at all.
#[test]
fn a_crash_leaves_no_half_group() {
    let d = directory("half-group");
    let mut db = Db::open(&d).unwrap();
    db.add("a", Some(b"1"), &[]).unwrap();
    db.add("b", None, &["a"]).unwrap();
    db.sync().unwrap();
    let before = std::fs::metadata(d.join("log")).unwrap().len();
    db.group(&[
        Change::Add { key: "a", value: Some(b"2"), inputs: vec![] },
        Change::Add { key: "c", value: Some(b"three"), inputs: vec!["a", "b"] },
        Change::Add { key: "b", value: None, inputs: vec!["a"] },
    ])
    .unwrap();
    db.sync().unwrap();
    drop(db);
    let log = std::fs::read(d.join("log")).unwrap();
    for end in before as usize..=log.len() {
        std::fs::write(d.join("log"), &log[..end]).unwrap();
        let db = Db::open(&d).unwrap();
        let all = end == log.len();
        assert_eq!(db.is_valid("b", None).unwrap(), Some(true));
        assert_eq!(db.is_valid("a@2", None).unwrap().is_some(), all);
        assert_eq!(db.get("c", None).unwrap(), all.then(|| b"three".to_vec()));
    }
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_group_that_fails_changes_nothing() {
    let mut db = Db::in_memory();
    db.add("a", None, &[]).unwrap();
    db.expect("e").unwrap();
    let add = |key, value: Option<&'static [u8]>, inputs| Change::Add { key, value, inputs };
    let begin = [
        add("e", Some(b"x"), vec!["a"]),
        add("n", Some(b"1"), vec!["e"]),
        Change::Remove(vec!["a"]),
        Change::Expect("m"),
    ];
    let with = |last: Change<'static>| [begin.to_vec(), vec![last]].concat();
    let mut fails = |last| {
        let e = db.group(&with(last)).unwrap_err();
        assert_eq!(db.is_valid("n", None).unwrap(), None);
        assert_eq!(db.is_valid("m", None).unwrap(), None);
        assert_eq!(db.is_valid("a", None).unwrap(), Some(true));
        assert_eq!(db.is_valid("e", None).unwrap(), Some(false));
        db.graph().check();
        e
    };
    assert!(matches!(fails(Change::Remove(vec!["none"])), Error::Unknown(_)));
    assert!(matches!(fails(add("n", Some(b"2"), vec![])), Error::Twice(_)));
    assert!(matches!(fails(add("n", None, vec!["n"])), Error::BasedOnReplaced(_)));
    assert!(matches!(fails(add("x@y", None, vec![])), Error::BadKey(_)));
    let done = db.group(&with(add("n", Some(b"1"), vec![]))).unwrap();
    assert_eq!(done.items, ["e@1", "n@1", "n@1"]);
    assert_eq!((done.void, done.valid), (vec!["a@1".into()], vec!["n@1".into()]));
}

#[test]
fn groups_over_the_network() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let config = Config { sync: Sync::Always, keep: None, threads: 1 };
    std::thread::spawn(move || serve(listener, Db::in_memory(), config));
    let ask = |s: &mut TcpStream, commands: &str, reply: &str| {
        s.write_all(commands.as_bytes()).unwrap();
        let mut got = vec![0; reply.len()];
        s.read_exact(&mut got).unwrap();
        assert_eq!(String::from_utf8_lossy(&got), reply, "{commands}");
    };
    let (mut a, mut b) =
        (TcpStream::connect(address).unwrap(), TcpStream::connect(address).unwrap());
    ask(&mut a, "BEGIN\r\nADD s\r\n", "+OK\r\n+QUEUED\r\n");
    ask(&mut a, "ADD x BASED ON s\r\nVALID x\r\n", "+QUEUED\r\n$-1\r\n");
    ask(&mut b, "VALID s\r\n", "$-1\r\n");
    ask(
        &mut a,
        "COMMIT\r\n",
        "*3\r\n*2\r\n$3\r\ns@1\r\n$3\r\nx@1\r\n*0\r\n*2\r\n$3\r\ns@1\r\n$3\r\nx@1\r\n",
    );
    ask(&mut b, "VALID x\r\nABORT\r\n", ":1\r\n-ERR no group has begun\r\n");
    ask(&mut b, "BEGIN\r\nREMOVE s\r\n", "+OK\r\n+QUEUED\r\n");
    ask(&mut b, "REMOVE s DRY RUN\r\n", "-ERR this cannot be part of a group\r\n");
    ask(&mut b, "ABORT\r\nVALID x\r\n", "+OK\r\n:1\r\n");
    ask(
        &mut b,
        "BEGIN\r\nREMOVE s\r\nREMOVE t\r\nCOMMIT\r\nVALID x\r\n",
        "+OK\r\n+QUEUED\r\n+QUEUED\r\n-ERR there is no item t\r\n:1\r\n",
    );
}
