//! Several servers as real processes, which are killed at any time.
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PROGRAM: &str = env!("CARGO_BIN_EXE_cinderblock");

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
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn free_address() -> String {
    TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string()
}

fn until(what: &str, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(30), "waited too long: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A server with its own directory and address. Dropping it kills it.
struct Server {
    dir: PathBuf,
    address: String,
    process: Option<Child>,
}

impl Server {
    fn new(dir: &Path, name: &str) -> Server {
        Server { dir: dir.join(name), address: free_address(), process: None }
    }

    fn start(&mut self, options: &[&str]) {
        self.kill();
        let process = Command::new(PROGRAM)
            .args(["--dir", self.dir.to_str().unwrap(), "--listen", &self.address])
            .args(["--threads", "2"])
            .args(options)
            .env("CINDERBLOCK_PASSWORD", "correct horse")
            .stderr(Stdio::null())
            .spawn();
        self.process = Some(process.unwrap());
        until("start", || TcpStream::connect(&self.address).is_ok());
    }

    fn kill(&mut self) {
        if let Some(mut p) = self.process.take() {
            p.kill().unwrap();
            p.wait().unwrap();
        }
    }

    fn client(&self) -> Client {
        Client(BufReader::new(TcpStream::connect(&self.address).unwrap()))
    }

    fn ask(&self, command: &str) -> String {
        self.client().ask(command).unwrap()
    }

    fn log(&self) -> Vec<u8> {
        std::fs::read(self.dir.join("log")).unwrap_or_default()
    }

    /// How far its log is, to choose the one that takes over.
    fn place(&self) -> (u64, u64) {
        let info = self.ask("INFO");
        let get = |name: &str| {
            let at = info.find(name).unwrap() + name.len() + 1;
            info[at..].lines().next().unwrap().trim().parse().unwrap()
        };
        (get("log_rank"), get("log_bytes"))
    }

    fn kept(&self) -> usize {
        let names = std::fs::read_dir(&self.dir).unwrap();
        names.filter(|n| n.as_ref().unwrap().file_name().to_string_lossy().contains("kept")).count()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.kill();
    }
}

struct Client(BufReader<TcpStream>);
impl Client {
    fn reply(&mut self) -> std::io::Result<String> {
        let mut line = String::new();
        if self.0.read_line(&mut line)? == 0 {
            return Err(std::io::Error::other("closed"));
        }
        let n = line[1..].trim_end().to_string();
        Ok(match &line[..1] {
            "*" => {
                let all = (0..n.parse::<usize>().unwrap()).map(|_| self.reply());
                all.collect::<Result<Vec<_>, _>>()?.join("|")
            }
            "$" if n == "-1" => "nil".into(),
            "$" => {
                let mut bytes = vec![0; n.parse::<usize>().unwrap() + 2];
                self.0.read_exact(&mut bytes)?;
                String::from_utf8(bytes).unwrap().trim_end().into()
            }
            _ => line.trim_end().into(),
        })
    }
    fn ask(&mut self, command: &str) -> std::io::Result<String> {
        self.0.get_mut().write_all(format!("{command}\r\n").as_bytes())?;
        self.reply()
    }
}

fn same(a: &Server, b: &Server) {
    until("the same log", || a.log() == b.log());
}

#[test]
fn a_follower_is_a_copy_and_can_take_over() {
    let d = directory("follow");
    let (mut a, mut b) = (Server::new(&d, "a"), Server::new(&d, "b"));
    a.start(&[]);
    a.ask("ADD s VALUE one");
    a.ask("ADD x BASED ON s");
    let follow_a = ["--follow", &a.address.clone()];
    b.start(&follow_a);
    same(&a, &b);
    a.ask("ADD y BASED ON x");
    a.ask("REMOVE s");
    same(&a, &b);
    for q in ["VALID x", "VALID y", "WHY y", "CHANGES y", "GET s", "USES s", "CHANGES s"] {
        assert_eq!(a.ask(q), b.ask(q), "{q}");
    }
    // It only answers questions.
    for c in ["ADD z", "REMOVE s", "RESTORE s", "ERASE s", "BEGIN", "COMPACT", "EXPECT z"] {
        assert!(b.ask(c).starts_with("-READONLY"), "{c}");
    }
    a.ask("RESTORE s");
    same(&a, &b);
    assert_eq!(b.ask("REMOVE s DRY RUN COUNT"), ":3");
    assert_eq!(b.ask("VALID y"), ":1");
    assert!(b.ask("INFO").contains("role:follower"));
    until("a lag of zero", || a.ask("INFO").contains(", 0 bytes behind"));

    // While the follower is away, things happen, also a compaction.
    b.kill();
    a.ask("ADD new BASED ON y");
    b.start(&follow_a);
    same(&a, &b);
    assert_eq!(a.ask("COMPACT"), "+OK");
    a.ask("ADD newer BASED ON new");
    same(&a, &b);
    assert_eq!(a.ask("CHANGES y"), b.ask("CHANGES y"));
    assert_eq!(b.kept(), 0, "nothing was lost, so nothing has to be kept");

    // The leader dies, and the follower takes over.
    a.kill();
    assert_eq!(b.ask("PROMOTE"), "+OK");
    assert!(b.ask("PROMOTE").starts_with("-ERR"));
    b.ask("ADD after BASED ON newer");
    assert_eq!(b.ask("VALID after"), ":1");
    // The old one comes back, and makes a change that nobody else has. Then it has to follow.
    a.start(&[]);
    a.ask("ADD lost");
    let follow_b = ["--follow", &b.address.clone()];
    a.start(&follow_b);
    same(&b, &a);
    assert_eq!((a.ask("VALID lost"), a.ask("VALID after")), ("nil".into(), ":1".into()));
    assert_eq!(a.kept(), 1, "its own change must not vanish without a trace");
    // And once more, where the log can go on.
    a.start(&follow_b);
    b.ask("ADD more");
    same(&b, &a);
    assert_eq!(a.kept(), 1);
    // A promoted server does not follow by mistake.
    b.kill();
    let refused = Command::new(PROGRAM)
        .args(["--dir", b.dir.to_str().unwrap(), "--listen", &b.address, "--follow", &a.address])
        .output()
        .unwrap();
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("was promoted"));
    std::fs::remove_dir_all(&d).unwrap();
}

/// Servers die at any time, also in the middle of a change or a copy, and logs lose their ends. What
/// a client was told to have succeeded stays. Lean: `confirmed_is_kept`, `reached_good`.
fn confirmed_changes_survive(seeds: std::ops::Range<u64>) {
    let (mut told, mut unsure, mut copies) = (0, 0, 0);
    for seed in seeds {
        let d = directory(&format!("chaos{seed}"));
        let mut r = Random(seed * 7919 + 1);
        let mut servers: Vec<Server> = (0..3).map(|i| Server::new(&d, &format!("s{i}"))).collect();
        let mut leader = 0;
        servers[0].start(&["--confirm", "1"]);
        // What must be true: the content of each item.
        let mut truth: HashMap<String, String> = HashMap::new();
        for round in 0..6 {
            let at = servers[leader].address.clone();
            for (i, s) in servers.iter_mut().enumerate() {
                if i != leader {
                    let _ = std::fs::remove_file(s.dir.join("promoted"));
                    s.start(&["--follow", &at, "--confirm", "1"]);
                }
            }
            let connected = |s: &Server| {
                let info = s.ask("INFO");
                info.contains("state:connected") && info.contains("lag_bytes:0")
            };
            until("followers", || (0..3).filter(|&i| i != leader).all(|i| connected(&servers[i])));
            // Someone dies after some changes. All along, a client writes.
            let calm = r.below(60);
            let mut client = servers[leader].client();
            let mut maybe: Option<(String, String)> = None;
            let who = r.below(4);
            let mut process = None;
            for n in 0..calm + 200 {
                if n == calm {
                    let victim = if who == 3 { (leader + 1) % 3 } else { leader };
                    let wait = Duration::from_micros(r.below(3000) as u64);
                    let mut p = servers[victim].process.take().unwrap();
                    process = Some(std::thread::spawn(move || {
                        std::thread::sleep(wait);
                        p.kill().unwrap();
                        p.wait().unwrap();
                    }));
                }
                if r.below(40) == 0 {
                    let _ = client.ask("COMPACT");
                }
                let (k, v) = (format!("k{}", r.below(30)), format!("{seed}-{round}-{n}"));
                match client.ask(&format!("ADD {k} VALUE {v}")) {
                    Ok(reply) if !reply.starts_with('-') => {
                        told += 1;
                        truth.insert(k, v);
                    }
                    _ => {
                        unsure += 1;
                        maybe = Some((k, v));
                        break;
                    }
                }
            }
            process.unwrap().join().unwrap();
            if who == 3 {
                // The leader goes on with the other follower.
                maybe.iter().for_each(|m| _ = truth.remove(&m.0));
                continue;
            }
            // The old leader can lose the end of its log, as in a power failure: here, only what was
            // never confirmed, as the disk keeps what was saved.
            let old = leader;
            let (x, y) = ((old + 1) % 3, (old + 2) % 3);
            // The one that has more takes over.
            leader = if servers[x].place() >= servers[y].place() { x } else { y };
            until("an end of the copy", || servers[leader].ask("PROMOTE") == "+OK");
            // It vouches for nothing until someone follows.
            let at = servers[leader].address.clone();
            servers[3 - old - leader].start(&["--follow", &at, "--confirm", "1"]);
            for (k, v) in &truth {
                let have = servers[leader].ask(&format!("GET {k}"));
                let also = maybe.as_ref().is_some_and(|(mk, mv)| mk == k && *mv == have);
                assert!(have == *v || also, "seed {seed}, round {round}: {k} is {have}, not {v}");
            }
            if let Some((k, v)) = maybe {
                // Whether this happened is open, but now it is settled.
                if servers[leader].ask(&format!("GET {k}")) == v {
                    truth.insert(k, v);
                }
            }
            if r.below(2) == 0 {
                let log = servers[old].log();
                let cut = log.len() - r.below(40.min(log.len() - 8));
                std::fs::write(servers[old].dir.join("log"), &log[..cut]).unwrap();
            }
        }
        copies += servers.iter().map(|s| s.kept()).sum::<usize>();
        drop(servers);
        std::fs::remove_dir_all(&d).unwrap();
    }
    println!("{told} changes confirmed, {unsure} open, {copies} old logs kept");
    assert!(told > 100 && unsure > 0);
}

#[test]
fn what_was_confirmed_survives() {
    confirmed_changes_survive(1..3);
}

#[test]
#[ignore = "takes minutes"]
fn what_was_confirmed_survives_for_long() {
    confirmed_changes_survive(100..180);
}

/// The log of an old leader can end in the middle of the mark of the new one. Lean:
/// `end_of_a_mark_is_not_enough`.
#[test]
fn logs_can_end_anywhere() {
    for more in 1..12 {
        let d = directory(&format!("ends{more}"));
        let (mut a, mut b) = (Server::new(&d, "a"), Server::new(&d, "b"));
        a.start(&[]);
        a.ask("ADD x");
        b.start(&["--follow", &a.address.clone()]);
        same(&a, &b);
        b.ask("PROMOTE");
        // The old leader makes a change of its own, of each length, without a new mark.
        a.ask(&format!("ADD {}", "y".repeat(more * 2)));
        a.start(&["--follow", &b.address.clone()]);
        same(&a, &b);
        assert_eq!(a.kept(), 1);
        drop((a, b));
        std::fs::remove_dir_all(&d).unwrap();
    }
}

/// After a compaction, a follower that was away has the longer log, but not the last changes. Lean:
/// `longest_is_not_enough`.
#[test]
fn the_longest_log_is_not_the_right_one() {
    let d = directory("longest");
    let mut servers: Vec<Server> = (0..3).map(|i| Server::new(&d, &format!("s{i}"))).collect();
    let [a, b, c] = &mut servers[..] else { unreachable!() };
    a.start(&["--confirm", "1"]);
    let follow = ["--follow", &a.address.clone()];
    b.start(&follow);
    c.start(&follow);
    for i in 0..100 {
        a.ask(&format!("ADD x VALUE {i}"));
    }
    same(a, c);
    c.kill();
    assert_eq!(a.ask("COMPACT KEEP 0s"), "+OK");
    assert!(a.ask("ADD last").contains("last@1"));
    a.kill();
    c.start(&follow);
    assert!(c.log().len() > b.log().len());
    assert!(c.place() < b.place());
    assert_eq!((b.ask("VALID last"), c.ask("VALID last")), (":1".into(), "nil".into()));

    // An old leader that starts again and again alone stays behind the new one.
    assert_eq!(b.ask("PROMOTE"), "+OK");
    for i in 0..3 {
        a.start(&[]);
        a.ask(&format!("ADD alone{i}"));
    }
    assert!(a.place() < b.place() && a.log().len() > b.log().len());
    drop(servers);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn without_enough_followers_nothing_is_confirmed() {
    let d = directory("alone");
    let mut a = Server::new(&d, "a");
    a.start(&["--confirm", "1"]);
    let mut c = a.client();
    let start = Instant::now();
    assert!(c.ask("ADD x").unwrap().contains("too few followers"));
    assert!(start.elapsed() > Duration::from_secs(9));
    assert!(c.ask("PING").is_err(), "the connection ends");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn backups_of_a_running_server() {
    let d = directory("backup");
    let mut a = Server::new(&d, "a");
    a.start(&[]);
    for i in 0..300 {
        a.ask(&format!("ADD k{i} VALUE {}", "v".repeat(i * 20)));
    }
    let to = d.join("copy");
    let backup = || {
        let out = Command::new(PROGRAM)
            .args(["backup", "--connect", &a.address, "--to", to.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let text = String::from_utf8(out.stdout).unwrap();
        assert_eq!(std::fs::read(to.join("log")).unwrap(), a.log());
        text.split(' ').next().unwrap().parse::<u64>().unwrap()
    };
    assert!(backup() > 800_000);
    assert_eq!(backup(), 0);
    a.ask("ADD more");
    assert!(backup() < 100, "only what is new");
    a.ask("COMPACT");
    a.ask("ADD even-more");
    assert!(backup() > 800_000);
    let mut b = Server { dir: to, address: free_address(), process: None };
    b.start(&[]);
    assert_eq!((b.ask("VALID even-more"), b.ask("GET k2")), (":1".into(), "v".repeat(40)));
    drop((a, b));
    std::fs::remove_dir_all(&d).unwrap();
}

fn user(name: &str, role: &str) -> String {
    let mut p = Command::new(PROGRAM)
        .args(["user", name, role])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(b"correct horse\n").unwrap();
    String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn users_can_do_what_their_role_says() {
    let d = directory("roles");
    let file = d.join("users");
    let all = ["read", "write", "admin", "follow"];
    let lines: String = all.iter().map(|r| user(r, r)).collect();
    std::fs::write(&file, &lines).unwrap();
    let mut a = Server::new(&d, "a");
    a.start(&["--users", file.to_str().unwrap()]);
    let mut c = a.client();
    for q in ["VALID x", "ADD x", "PING", "INFO", "COMPACT", "REPLICATE - 0 x", "NONSENSE"] {
        assert!(c.ask(q).unwrap().starts_with("-NOAUTH"), "{q}");
    }
    assert!(c.ask("AUTH read wrong").unwrap().starts_with("-ERR"));
    assert!(c.ask("AUTH nobody correct").unwrap().starts_with("-ERR"));
    assert!(c.ask("PING").unwrap().starts_with("-NOAUTH"));
    // A long message from a stranger ends the connection.
    let mut s = a.client();
    s.0.get_mut().write_all(b"*2\r\n$4\r\nAUTH\r\n$1000000\r\n").unwrap();
    let _ = s.0.get_mut().write_all(&vec![b'x'; 300_000]);
    assert!(s.reply().is_err());

    let login = |role: &str| {
        let mut c = a.client();
        // The password has a space, so this cannot be a plain line.
        let n = role.len();
        let m = format!("*3\r\n$4\r\nAUTH\r\n${n}\r\n{role}\r\n$13\r\ncorrect horse\r\n");
        c.0.get_mut().write_all(m.as_bytes()).unwrap();
        assert_eq!(c.reply().unwrap(), "+OK");
        c
    };
    login("write").ask("ADD x").unwrap();
    let commands =
        ["VALID x", "REMOVE x DRY RUN", "ADD y BASED ON x", "BEGIN", "ERASE z", "COMPACT"];
    let allowed = [
        ("read", [true, true, false, false, false, false]),
        ("follow", [true, true, false, false, false, false]),
        ("write", [true, true, true, true, false, false]),
        ("admin", [true; 6]),
    ];
    for (role, can) in allowed {
        for (command, can) in commands.iter().zip(can) {
            let reply = login(role).ask(command).unwrap();
            assert_eq!(!reply.starts_with("-NOPERM"), can, "{role}: {command}: {reply}");
        }
        let many = login(role).ask("REPLICATE").unwrap();
        assert_eq!(many.starts_with("-NOPERM"), role == "read" || role == "write", "{role}");
    }
    // Commands that come at once are checked one by one.
    let mut c = login("read");
    c.0.get_mut().write_all(b"VALID x\r\nREMOVE x\r\nVALID x\r\n").unwrap();
    let replies: Vec<String> = (0..3).map(|_| c.reply().unwrap()).collect();
    assert!(replies[0] == ":1" && replies[1].starts_with("-NOPERM") && replies[2] == ":1");

    // A follower needs the right role.
    let mut b = Server::new(&d, "b");
    b.start(&["--follow", &a.address, "--user", "follow"]);
    same(&a, &b);
    b.start(&["--follow", &a.address, "--user", "read"]);
    until("no connection", || b.ask("INFO").contains("state:no connection"));

    // Who is no longer in the file is out, also with an open connection.
    let mut w = login("write");
    assert!(!w.ask("ADD w").unwrap().starts_with('-'));
    std::fs::write(
        &file,
        lines
            .lines()
            .filter(|l| !l.starts_with("write"))
            .fold(String::new(), |all, l| all + l + "\n"),
    )
    .unwrap();
    until("the end of the login", || w.ask("ADD w").unwrap().starts_with("-NOAUTH"));
    drop((a, b));
    std::fs::remove_dir_all(&d).unwrap();
}

/// A new certificate that vouches for itself.
fn certificate(d: &Path, name: &str) -> (String, String) {
    let [c, k] = ["cert", "key"].map(|x| d.join(format!("{name}.{x}")).display().to_string());
    let made = Command::new("openssl")
        .args(["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1"])
        .args(["-nodes", "-days", "2", "-subj", "/CN=localhost", "-keyout", &k, "-out", &c])
        .args(["-addext", "subjectAltName=DNS:localhost,IP:127.0.0.1"])
        .args(["-addext", "basicConstraints=critical,CA:FALSE"])
        .output()
        .expect("this test needs openssl");
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    (c, k)
}

#[test]
fn encrypted_connections() {
    let d = directory("tls");
    let ((c1, k1), (c2, k2)) = (certificate(&d, "one"), certificate(&d, "two"));
    let (cert, key) = (d.join("cert").display().to_string(), d.join("key").display().to_string());
    std::fs::copy(&c1, &cert).unwrap();
    std::fs::copy(&k1, &key).unwrap();
    let mut a = Server::new(&d, "a");
    a.start(&["--tls-cert", &cert, "--tls-key", &key]);
    let ask = |trust: &[&str], command: &[&str]| {
        let out = Command::new(PROGRAM)
            .args(["cli", "--connect", &a.address])
            .args(trust)
            .args(command)
            .output()
            .unwrap();
        (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    assert_eq!(ask(&["--trust", &c1], &["ADD", "x"]), (true, "x@1\n  now valid: x@1\n".into()));
    assert!(!ask(&["--trust", &c2], &["VALID", "x"]).0, "a stranger must not pass as the server");
    assert!(!ask(&[], &["VALID", "x"]).0, "nothing goes without encryption");

    let mut b = Server::new(&d, "b");
    b.start(&["--follow", &a.address, "--trust", &c1]);
    same(&a, &b);
    let to = d.join("copy").display().to_string();
    let backup = Command::new(PROGRAM)
        .args(["backup", "--connect", &a.address, "--trust", &c1, "--to", &to])
        .status()
        .unwrap();
    assert!(backup.success());
    assert_eq!(std::fs::read(d.join("copy/log")).unwrap(), a.log());

    // A new certificate counts without a restart.
    std::fs::copy(&k2, &key).unwrap();
    std::fs::copy(&c2, &cert).unwrap();
    until("the new certificate", || ask(&["--trust", &c2], &["VALID", "x"]).0);
    assert!(!ask(&["--trust", &c1], &["VALID", "x"]).0);
    drop((a, b));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn numbers_for_monitoring() {
    let d = directory("metrics");
    let (mut a, mut b) = (Server::new(&d, "a"), Server::new(&d, "b"));
    let (ma, mb) = (free_address(), free_address());
    a.start(&["--metrics", &ma]);
    b.start(&["--metrics", &mb, "--follow", &a.address]);
    let get = |at: &str, path: &str| {
        let mut s = TcpStream::connect(at).unwrap();
        s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).unwrap();
        let mut all = String::new();
        s.read_to_string(&mut all).unwrap();
        all
    };
    a.ask("ADD x");
    a.ask("VALID x");
    same(&a, &b);
    let all = get(&ma, "/metrics");
    for line in ["versions 1", "changes_total 1", "questions_total 1", "following 0"] {
        assert!(all.contains(&format!("\ncinderblock_{line}\n")), "{line} in {all}");
    }
    until("no lag", || {
        let all = get(&ma, "/metrics");
        all.lines().any(|l| l.starts_with("cinderblock_follower_lag_bytes{") && l.ends_with(" 0"))
    });
    assert!(get(&mb, "/metrics").contains("\ncinderblock_leader_connected 1\n"));
    assert!(get(&ma, "/health").starts_with("HTTP/1.1 200"));
    assert!(get(&mb, "/ready").starts_with("HTTP/1.1 200"));
    assert!(get(&mb, "/nothing").starts_with("HTTP/1.1 404"));
    a.kill();
    until("not ready without a leader", || get(&mb, "/ready").starts_with("HTTP/1.1 503"));
    assert!(get(&mb, "/health").starts_with("HTTP/1.1 200"));
    drop(b);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn there_is_a_limit_for_clients() {
    let d = directory("limit");
    let mut a = Server::new(&d, "a");
    a.start(&["--max-clients", "3"]);
    until("the first connection to end", || {
        let mut all: Vec<Client> = (0..3).map(|_| a.client()).collect();
        all.iter_mut().all(|c| c.ask("PING").is_ok_and(|r| r == "+PONG")) && {
            assert!(a.client().reply().unwrap().contains("too many clients"));
            true
        }
    });
    drop(a);
    std::fs::remove_dir_all(&d).unwrap();
}
