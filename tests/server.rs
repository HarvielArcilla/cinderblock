//! Several clients of one server, with large changes at the same time.
use cinderblock::server::{serve, Config, Sync};
use cinderblock::Db;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::Instant;

struct Client(BufReader<TcpStream>);
impl Client {
    fn new(address: &str) -> Client {
        let s = TcpStream::connect(address).unwrap();
        s.set_nodelay(true).unwrap();
        Client(BufReader::new(s))
    }
    fn reply(&mut self) -> Vec<String> {
        let mut line = String::new();
        self.0.read_line(&mut line).unwrap();
        let n = line[1..].trim_end();
        match &line[..1] {
            "*" => (0..n.parse::<usize>().unwrap()).flat_map(|_| self.reply()).collect(),
            "$" if n == "-1" => vec!["nil".into()],
            "$" => {
                let mut bytes = vec![0; n.parse::<usize>().unwrap() + 2];
                self.0.read_exact(&mut bytes).unwrap();
                vec![String::from_utf8(bytes).unwrap().trim_end().into()]
            }
            _ => vec![line.trim_end().into()],
        }
    }
    fn ask(&mut self, command: &str) -> Vec<String> {
        self.0.get_mut().write_all(format!("{command}\r\n").as_bytes()).unwrap();
        self.reply()
    }
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

/// Ends the other threads, also if a test fails.
struct Over<'a>(&'a AtomicBool);
impl Drop for Over<'_> {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

#[test]
fn large_changes_do_not_disturb_others() {
    let dir = std::env::temp_dir().join(format!("cinderblock-server-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = &listener.local_addr().unwrap().to_string();
    let db = Db::open(&dir).unwrap();
    let config = Config { sync: Sync::EverySecond, threads: 3, ..Config::default() };
    std::thread::spawn(move || serve(listener, db, config));
    let mut a = Client::new(address);
    // 200,000 items that all rest on `root`. Some have a late basis on `other`.
    const N: usize = 200_000;
    a.ask("ADD root");
    let mut r = Random(1);
    for from in (0..N).step_by(500) {
        let mut text = String::new();
        for i in from..from + 500 {
            let on = if i < 1000 { "root".into() } else { format!("n{}", r.below(i)) };
            text += &format!("ADD n{i} BASED ON {on}\r\n");
        }
        a.0.get_mut().write_all(text.as_bytes()).unwrap();
        (0..500).for_each(|_| assert_eq!(a.reply().len(), 2));
    }
    a.ask("ADD other");
    for from in (0..N).step_by(500) {
        let text: String = (from..from + 500)
            .step_by(100)
            .map(|i| format!("ADD n{i} BASED ON other\r\n"))
            .collect();
        a.0.get_mut().write_all(text.as_bytes()).unwrap();
        (0..5).for_each(|_| assert_eq!(a.reply().len(), 1));
    }
    let over = &AtomicBool::new(false);
    std::thread::scope(|scope| {
        // Small changes of its own items, some of which are based on what the large ones change.
        let writers: Vec<_> = (0..2u64)
            .map(|w| {
                scope.spawn(move || {
                    let (mut c, mut r) = (Client::new(address), Random(w + 7));
                    let mut removed: HashMap<usize, bool> = HashMap::new();
                    let mut i = 0;
                    while !over.load(Relaxed) {
                        let x = format!("w{w}-{i}");
                        c.ask(&format!("ADD {x} VALUE 1"));
                        assert_eq!(c.ask(&format!("VALID {x}")), [":1"]);
                        c.ask(&format!("ADD {x}-on BASED ON {x} n{}", r.below(N)));
                        if r.below(3) == 0 {
                            c.ask(&format!("ADD {x} VALUE 2"));
                            assert_eq!(c.ask(&format!("VALID {x}@1")), [":0"]);
                            assert_eq!(c.ask(&format!("VALID {x}-on")), [":0"]);
                        }
                        let n = r.below(N);
                        let gone = r.below(2) == 0 && !removed.contains_key(&n);
                        if gone && n > 1000 && n % 2 == w as usize {
                            c.ask(&format!("REMOVE n{n}"));
                            assert_eq!(c.ask(&format!("VALID n{n}")), [":0"]);
                            removed.insert(n, true);
                        }
                        i += 1;
                    }
                    removed.into_keys().collect::<Vec<_>>()
                })
            })
            .collect();
        // A large change is seen as a whole or not at all.
        scope.spawn(move || {
            let mut c = Client::new(address);
            while !over.load(Relaxed) {
                // Commands that are sent together are answered for the same moment.
                let start = Instant::now();
                let both = [c.ask("VALID root@1\r\nVALID n1"), c.reply()];
                assert!(both[0] == both[1] || start.elapsed().as_micros() > 500, "{both:?}");
                assert!(c.ask("USES root@1").len() >= 1000);
            }
        });
        scope.spawn(move || {
            let mut c = Client::new(address);
            while !over.load(Relaxed) {
                assert_eq!(c.ask("COMPACT"), ["+OK"]);
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
        });
        let _over = Over(over);
        let start = Instant::now();
        while start.elapsed().as_secs() < 12 {
            let dry = a.ask("REMOVE root DRY RUN COUNT");
            assert!(dry[0][1..].parse::<usize>().unwrap() > N / 3, "{dry:?}");
            let void = a.ask("REMOVE root");
            assert!(void.len() > N / 3 && void.contains(&"root@1".into()));
            assert_eq!(a.ask("VALID root"), [":0"]);
            let valid = a.ask("RESTORE root");
            assert!(valid.len() > N / 3 && valid.contains(&"root@1".into()));
        }
        let new = a.ask("ADD root VALUE new BASED ON other");
        assert!(new.len() > N / 3 && new[0] == "root@2" && new.last().unwrap() == "root@2");
        assert!(a.ask("WHY n1")[0].contains(", as root@1 was replaced"));
        over.store(true, Relaxed);
        let removed: Vec<usize> = writers.into_iter().flat_map(|w| w.join().unwrap()).collect();
        assert!(!removed.is_empty());
    });
    // The log leads to the same state.
    a.ask("COMPACT");
    let all: Vec<String> =
        (0..N).step_by(97).map(|i| a.ask(&format!("VALID n{i}")).remove(0)).collect();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let copy = dir.with_extension("copy");
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(dir.join("log"), copy.join("log")).unwrap();
    let db = Db::open(&copy).unwrap();
    db.graph().check();
    for (i, valid) in (0..N).step_by(97).zip(all) {
        let same = db.is_valid(&format!("n{i}"), None).unwrap().unwrap();
        assert_eq!(valid, format!(":{}", same as u8), "n{i}");
    }
    std::fs::remove_dir_all(&copy).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
