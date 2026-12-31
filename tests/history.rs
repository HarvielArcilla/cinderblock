//! Questions about the past, compared with what the database said at that time.
use cinderblock::Db;

const START: u64 = 1_767_225_600_000; // 2026-01-01
const KEYS: usize = 25;

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// Everything that can be asked about each item, for now or for a time.
fn answers(db: &Db, at: Option<u64>) -> Vec<String> {
    (0..KEYS)
        .map(|i| {
            let k = format!("k{i}");
            let why = db.why(&k, at, 1000).unwrap_or_default();
            if why.first().is_some_and(|w| w.ends_with("is expected")) {
                // Later, it counts as not having been there.
                return "None None []".into();
            }
            format!("{:?} {:?} {why:?}", db.is_valid(&k, at).unwrap(), db.get(&k, at).unwrap())
        })
        .collect()
}

/// One random change. Returns the items that were taken away by it.
fn change(db: &mut Db, r: &mut Random, step: u64) -> Vec<String> {
    let mut k = || format!("k{}", r.below(KEYS));
    let (a, b, c) = (k(), k(), k());
    let version = |db: &Db, k: &str| {
        let why = db.why(k, None, 1).unwrap();
        why[0].split(' ').next().unwrap().to_string()
    };
    match r.below(20) {
        0..4 => {
            let old = db.is_valid(&a, None).unwrap().map(|_| version(db, &a));
            let _ = db.add(&a, Some(format!("v{}", step / 50).as_bytes()), &[]);
            old.into_iter().collect()
        }
        4..12 => {
            let inputs: Vec<&str> = [&b[..], &c]
                .into_iter()
                .filter(|k| db.is_valid(k, None).unwrap().is_some())
                .collect();
            let old = db.is_valid(&a, None).unwrap().map(|_| version(db, &a));
            if !inputs.is_empty() {
                let value = step.is_multiple_of(3).then(|| format!("w{}", step / 30));
                let _ = db.add(&a, value.as_ref().map(|v| v.as_bytes()), &inputs);
            }
            old.into_iter().collect()
        }
        12 => {
            db.expect(&a).unwrap();
            Vec::new()
        }
        13..17 => {
            let xs: Vec<&str> = [&a[..], &b]
                .into_iter()
                .filter(|k| db.is_valid(k, None).unwrap().is_some())
                .collect();
            let gone = xs.iter().map(|k| version(db, k)).collect();
            db.remove(&xs, false).unwrap();
            gone
        }
        _ => {
            let _ = db.restore(&[&a]);
            Vec::new()
        }
    }
}

#[test]
fn the_past_is_what_it_was() {
    let mut causes = 0;
    for seed in 1..40 {
        let mut r = Random(seed * 7919);
        let mut db = Db::in_memory();
        let mut then = Vec::new();
        for step in 0..250 {
            let now = START + 10 * step;
            db.set_time(now);
            let gone = change(&mut db, &mut r, step);
            db.graph().check();
            then.push((now, answers(&db, None)));
            // Whatever became void just now has a cause among what was taken away just now.
            for i in 0..KEYS {
                let Ok(why) = db.why(&format!("k{i}"), None, 1) else { continue };
                let Some((line, cause)) = why[0].split_once(", as ") else { continue };
                if line.contains(&format!("{:03}Z", now % 1000)) && line.contains(&time(now)) {
                    let root = cause.split(' ').next().unwrap();
                    assert!(
                        gone.iter().any(|g| g == root),
                        "seed {seed}, {step}: {why:?} but {gone:?}"
                    );
                    causes += 1;
                }
            }
        }
        let check = |db: &Db, from: u64| {
            for (now, said) in then.iter().filter(|t| t.0 >= from) {
                for (a, b) in answers(db, Some(*now)).iter().zip(said) {
                    assert_eq!(a, b, "seed {seed}, at {now}");
                }
                assert_eq!(&answers(db, Some(*now + 9)), said, "seed {seed}, after {now}");
            }
        };
        check(&db, 0);
        // A compaction without a limit changes no answer.
        let changes = |db: &Db| {
            (0..KEYS).map(|i| db.changes(&format!("k{i}"), None, 9999).ok()).collect::<Vec<_>>()
        };
        let all = changes(&db);
        db.compact(None).unwrap();
        db.graph().check();
        check(&db, 0);
        assert_eq!(changes(&db), all);
        // With a limit, validity stays known from then on.
        let mut short = Db::in_memory();
        std::mem::swap(&mut short, &mut db);
        let versions = short.info()[1].1;
        short.compact(Some(1000)).unwrap();
        short.graph().check();
        assert!(short.info()[1].1 < versions);
        let from = START + 10 * 249 - 1000;
        for (now, said) in then.iter().filter(|t| t.0 >= from) {
            for (i, said) in said.iter().enumerate() {
                let valid = short.is_valid(&format!("k{i}"), Some(*now)).unwrap();
                assert!(
                    said.starts_with(&format!("{valid:?}")),
                    "seed {seed}, k{i} at {now}: {valid:?} {said}"
                );
                if valid == Some(true) {
                    let why = short.why(&format!("k{i}"), Some(*now), 1000).unwrap();
                    assert!(said.ends_with(&format!("{why:?}")), "{why:?} {said}");
                }
            }
        }
        assert!(short.is_valid("k1", Some(from - 20)).is_err());
    }
    assert!(causes > 400, "{causes}");
}

fn time(ms: u64) -> String {
    let s = (ms - START) / 1000;
    format!("2026-01-01T00:00:{s:02}")
}

/// Lean: `forgetting_is_safe`.
#[test]
fn a_compacted_database_goes_on_the_same() {
    for seed in 1..30 {
        let (mut r1, mut r2) = (Random(seed), Random(seed));
        let (mut a, mut b) = (Db::in_memory(), Db::in_memory());
        for step in 0..600 {
            a.set_time(START + step);
            b.set_time(START + step);
            change(&mut a, &mut r1, step);
            change(&mut b, &mut r2, step);
            if step % 40 == 39 {
                b.compact(Some(5)).unwrap();
            }
            b.graph().check();
            for i in 0..KEYS {
                let k = format!("k{i}");
                assert_eq!(a.is_valid(&k, None).unwrap(), b.is_valid(&k, None).unwrap());
                assert_eq!(a.get(&k, None).unwrap(), b.get(&k, None).unwrap());
            }
        }
        assert!(b.info()[1].1 < a.info()[1].1);
    }
}

#[test]
fn an_audit() {
    let day = 86_400_000;
    let mut db = Db::in_memory();
    db.set_time(START);
    db.add("audit", Some(b"passed"), &[]).unwrap();
    db.add("report", Some(b"compliant"), &["audit"]).unwrap();
    db.set_time(START + 10 * day);
    db.add("audit", Some(b"failed"), &[]).unwrap();
    db.set_time(START + 20 * day);
    db.add("report", None, &["audit"]).unwrap();
    db.set_time(START + 30 * day);
    db.remove(&["audit"], false).unwrap();
    db.restore(&["audit"]).unwrap();
    let valid = |d| db.is_valid("report", Some(START + d * day)).unwrap();
    assert_eq!([valid(5), valid(15), valid(25)], [Some(true), Some(false), Some(true)]);
    assert_eq!(db.is_valid("report", Some(START - 1)).unwrap(), None);
    assert_eq!(db.get("audit", Some(START + 5 * day)).unwrap().unwrap(), b"passed");
    assert_eq!(
        db.why("report", Some(START + 5 * day), 9).unwrap(),
        ["report@1 is based on audit@1", "audit@1 is a source"]
    );
    assert_eq!(
        db.why("report", Some(START + 15 * day), 9).unwrap(),
        [
            "report@1 is void since 2026-01-11T00:00:00.000Z, as audit@1 was replaced",
            "a basis of report@1 fails: audit@1 is replaced"
        ]
    );
    assert_eq!(
        db.changes("report", None, 99).unwrap(),
        [
            "2026-01-01T00:00:00.000Z report@1 was based on audit@1",
            "2026-01-01T00:00:00.000Z report@1 became valid",
            "2026-01-11T00:00:00.000Z report@1 became void, as audit@1 was replaced",
            "2026-01-21T00:00:00.000Z report@1 was based on audit@2",
            "2026-01-21T00:00:00.000Z report@1 became valid",
            "2026-01-31T00:00:00.000Z report@1 became void, as audit@2 was removed",
            "2026-01-31T00:00:00.000Z report@1 became valid",
        ]
    );
    assert_eq!(db.changes("report", Some(START + 21 * day), 99).unwrap().len(), 2);
}

#[test]
fn erased_means_erased() {
    let d = std::env::temp_dir().join(format!("cinderblock-erase-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut db = Db::open(&d).unwrap();
    db.add("ann-example", Some(b"SECRET ONE"), &[]).unwrap();
    db.add("ann-example", Some(b"SECRET TWO"), &[]).unwrap();
    db.add("profile", Some(b"p"), &["ann-example"]).unwrap();
    db.add("other", Some(b"kept"), &[]).unwrap();
    assert_eq!(db.erase("ann-example").unwrap(), ["(erased)@2", "profile@1"]);
    assert!(
        db.get("ann-example", None).unwrap().is_none()
            && db.get("ann-example@1", None).unwrap().is_none()
    );
    assert!(!db.why("profile", None, 9).unwrap().concat().contains("ann"));
    db.sync().unwrap();
    db.compact(None).unwrap();
    let check = |db: &Db| {
        assert_eq!(db.is_valid("profile", None).unwrap(), Some(false));
        assert_eq!(db.get("other", None).unwrap().unwrap(), b"kept");
        db.graph().check();
        for f in std::fs::read_dir(&d).unwrap() {
            let bytes = std::fs::read(f.unwrap().path()).unwrap();
            assert!(!bytes.windows(3).any(|w| w == b"ann" || w == b"SEC"));
        }
    };
    check(&db);
    // It can be added again, as something new.
    assert_eq!(db.add("ann-example", None, &[]).unwrap().item, "ann-example@1");
    db.remove(&["ann-example"], false).unwrap();
    db.erase("ann-example").unwrap();
    db.compact(None).unwrap();
    drop(db);
    check(&Db::open(&d).unwrap());
    std::fs::remove_dir_all(d).unwrap();
}

/// Two texts with the same hash and length are still different.
#[test]
fn equal_hashes_are_not_equal_content() {
    let step = |h: u64, w: u64| {
        let h = (h ^ w).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^ (h >> 32)
    };
    let word = |b: &[u8; 8]| u64::from_le_bytes(*b);
    let h = 0xcbf2_9ce4_8422_2325u64 ^ 16;
    let last = step(h, word(b"approved")) ^ step(h, word(b"rejected")) ^ word(b" by Anna");
    let other = [*b"rejected", last.to_le_bytes()].concat();
    let mut db = Db::in_memory();
    db.add("doc", Some(b"approved by Anna"), &[]).unwrap();
    assert_eq!(db.add("doc", Some(b"approved by Anna"), &[]).unwrap().item, "doc@1");
    assert_eq!(db.add("doc", Some(&other), &[]).unwrap().item, "doc@2");
    assert_eq!(db.get("doc", None).unwrap().unwrap(), other);
}

/// Nobody sees a part of a removal, even if it takes more times than a millisecond has.
#[test]
fn long_removals_happen_at_once() {
    let mut db = Db::in_memory();
    db.set_time(START);
    db.add("root", None, &[]).unwrap();
    let n = 1_100_000;
    for i in 0..n {
        db.add(&format!("x{i}"), None, &["root"]).unwrap();
    }
    db.set_time(START + 10);
    db.remove_count(&["root"], false).unwrap();
    db.compact(None).unwrap();
    let count = |at| {
        (0..n)
            .step_by(1000)
            .filter(|i| db.is_valid(&format!("x{i}"), Some(at)).unwrap() == Some(true))
            .count()
    };
    let counts: Vec<usize> = (START + 5..START + 15).map(count).collect();
    assert!(counts.iter().all(|&c| c == 0 || c == n / 1000), "{counts:?}");
    assert_eq!((counts[0], counts[9]), (n / 1000, 0));
}

/// Bases that an item gets in the millisecond in which it becomes valid take no records, but
/// answers are the same.
#[test]
fn several_bases_at_once() {
    let mut db = Db::in_memory();
    db.set_time(START);
    for s in ["a", "b", "c", "d"] {
        db.add(s, None, &[]).unwrap();
    }
    db.set_time(START + 10);
    db.add("x", None, &["a"]).unwrap();
    db.add("x", None, &["b"]).unwrap();
    db.add("x", None, &["b", "c"]).unwrap();
    assert_eq!(db.graph().history_bytes(), 0);
    let told = |db: &Db| db.changes("x", None, 99).unwrap();
    let begin = told(&db);
    assert_eq!(begin.len(), 4, "{begin:?}");
    db.set_time(START + 20);
    db.add("x", None, &["d"]).unwrap();
    db.set_time(START + 30);
    db.remove(&["a", "b"], false).unwrap();
    assert_eq!(db.why("x", None, 9).unwrap(), ["x@1 is based on d@1", "d@1 is a source"]);
    db.set_time(START + 40);
    db.remove(&["d"], false).unwrap();
    for _ in 0..2 {
        let all = told(&db);
        assert_eq!(all[..4], begin);
        assert!(all[4].ends_with("x@1 was based on d@1") && all.len() == 6, "{all:?}");
        let at = |t: u64| db.why("x", Some(START + t), 9).unwrap();
        assert_eq!(at(10), ["x@1 is based on a@1", "a@1 is a source"]);
        assert_eq!(at(30), ["x@1 is based on d@1", "d@1 is a source"]);
        assert_eq!(at(40).len(), 5);
        assert!(at(40)[0].ends_with(", as d@1 was removed"));
        db.graph().check();
        db.compact(None).unwrap();
    }
}
