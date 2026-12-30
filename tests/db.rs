//! Versions, the log and the server.
use cinderblock::{Db, Error};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cinderblock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn versions() {
    let d = dir("versions");
    let mut db = Db::open(&d).unwrap();
    db.set_time(1_767_225_600_000);
    db.add("data", Some(b"1,2"), &[]).unwrap();
    let a = db.add("model", Some(b"m"), &["data"]).unwrap();
    assert_eq!(
        (a.item.as_str(), a.void.len(), a.valid),
        ("model@1", 0, vec!["model@1".to_string()])
    );
    // The same content is the same version.
    assert_eq!(db.add("data", Some(b"1,2"), &[]).unwrap().item, "data@1");
    let a = db.add("data", Some(b"1,3"), &[]).unwrap();
    assert_eq!(a.item, "data@2");
    assert_eq!(a.void, ["data@1", "model@1"]);
    assert_eq!(db.is_valid("model", None).unwrap(), Some(false));
    assert_eq!(
        db.why("model", None, 9).unwrap(),
        [
            "model@1 is void since 2026-01-01T00:00:00.000Z, as data@1 was replaced",
            "a basis of model@1 fails: data@1 is replaced"
        ]
    );
    // Another basis brings the model back.
    assert_eq!(db.add("model", None, &["data"]).unwrap().valid, ["model@1"]);
    assert_eq!(
        db.why("model", None, 9).unwrap(),
        ["model@1 is based on data@2", "data@2 is a source"]
    );
    assert_eq!(db.get("data@1", None).unwrap().unwrap(), b"1,2");
    assert_eq!(db.get("data", None).unwrap().unwrap(), b"1,3");
    assert_eq!(db.uses("data").unwrap(), ["model@1"]);
    assert!(matches!(db.restore(&["data@1"]), Err(Error::Replaced(_))));
    assert!(matches!(db.add("data", Some(b"x"), &["data"]), Err(Error::BasedOnReplaced(_))));
    assert!(matches!(db.add("a@b", None, &[]), Err(Error::BadKey(_))));
    assert!(matches!(db.add("new", None, &["nothing"]), Err(Error::Unknown(_))));
    assert_eq!(db.is_valid("new", None).unwrap(), None);
    // A version that rests on the old one through another item falls with it.
    db.add("report", Some(b"r"), &["model"]).unwrap();
    let a = db.add("model", Some(b"m2"), &["report"]).unwrap();
    assert_eq!(
        (a.valid.len(), db.is_valid("model", None).unwrap(), db.is_valid("report", None).unwrap()),
        (0, Some(false), Some(false))
    );
    db.graph().check();
    drop(db);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn expected_items() {
    let mut db = Db::in_memory();
    assert!(db.expect("lib").unwrap());
    assert!(!db.expect("lib").unwrap());
    db.add("app", None, &["lib"]).unwrap();
    assert_eq!(
        db.why("app", None, 9).unwrap(),
        ["app@1 is void", "a basis of app@1 fails: lib is expected"]
    );
    // The item is what was expected, and not a newer version.
    let a = db.add("lib", Some(b"code"), &[]).unwrap();
    assert_eq!(
        (a.item.as_str(), a.valid),
        ("lib@1", vec!["lib@1".to_string(), "app@1".to_string()])
    );
    assert_eq!(db.add("lib", Some(b"new"), &[]).unwrap().void.len(), 2);
}

#[test]
fn dry_runs_change_nothing() {
    let mut db = Db::in_memory();
    db.add("a", None, &[]).unwrap();
    db.add("b", None, &["a"]).unwrap();
    db.add("a", None, &["b"]).unwrap(); // a loop
    db.add("c", None, &[]).unwrap();
    db.add("c", None, &["b"]).unwrap();
    assert_eq!(db.remove(&["a"], true).unwrap(), ["a@1", "b@1"]);
    assert_eq!(
        (db.is_valid("a", None).unwrap(), db.is_valid("b", None).unwrap()),
        (Some(true), Some(true))
    );
    assert_eq!(db.remove(&["a"], false).unwrap(), ["a@1", "b@1"]);
    // What is already removed stays so.
    assert_eq!(db.remove(&["a", "c"], true).unwrap(), ["c@1"]);
    assert_eq!(
        (db.is_valid("a", None).unwrap(), db.is_valid("c", None).unwrap()),
        (Some(false), Some(true))
    );
    db.graph().check();
}

struct Server(Child, u16);
impl Server {
    fn start(dir: &std::path::Path, port: u16) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cinderblock"))
            .args(["--dir", dir.to_str().unwrap(), "--listen", &format!("127.0.0.1:{port}")])
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stderr.as_mut().unwrap()).read_line(&mut line).unwrap();
        assert!(line.contains("listening"), "{line}");
        Server(child, port)
    }
    fn connect(&self) -> TcpStream {
        TcpStream::connect(("127.0.0.1", self.1)).unwrap()
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn ask(s: &mut TcpStream, commands: &str, until: &str) -> String {
    s.write_all(commands.as_bytes()).unwrap();
    let mut got = String::new();
    let mut buffer = [0; 4096];
    while !got.ends_with(until) {
        let n = s.read(&mut buffer).unwrap();
        assert!(n > 0, "closed after {got:?}");
        got += std::str::from_utf8(&buffer[..n]).unwrap();
    }
    got
}

#[test]
fn server_speaks_the_protocol() {
    let d = dir("server");
    let server = Server::start(&d, 17501);
    let mut s = server.connect();
    let got = ask(
        &mut s,
        "ADD a VALUE x\r\nADD b BASED ON a\r\nADD c BASED ON a b\r\nREMOVE a DRY RUN COUNT\r\nVALID c\r\n\
         REMOVE a COUNT\r\nVALID c\r\nVALID d\r\nGET a\r\nADD\r\nADD x BASED b\r\nREMOVE COUNT\r\nPING\r\n",
        "PONG\r\n",
    );
    assert_eq!(
        got,
        "*3\r\n$3\r\na@1\r\n*0\r\n*1\r\n$3\r\na@1\r\n*3\r\n$3\r\nb@1\r\n*0\r\n*1\r\n$3\r\nb@1\r\n\
         *3\r\n$3\r\nc@1\r\n*0\r\n*1\r\n$3\r\nc@1\r\n:3\r\n:1\r\n:3\r\n:0\r\n$-1\r\n$1\r\nx\r\n\
         -ERR wrong arguments\r\n-ERR wrong arguments\r\n-ERR wrong arguments\r\n+PONG\r\n"
    );
    let versions: String = (0..12).map(|i| format!("ADD v VALUE {i}\r\n")).collect();
    let got =
        ask(&mut s, &format!("{versions}ADD w BASED ON v\r\nREMOVE v\r\nPING\r\n"), "PONG\r\n");
    assert!(got.ends_with("*2\r\n$4\r\nv@12\r\n$3\r\nw@1\r\n+PONG\r\n"), "{got}");
    drop(server);
    std::fs::remove_dir_all(d).unwrap();
}

/// Clients write while the server is killed. Whatever was confirmed must still be there.
#[test]
fn confirmed_changes_survive_a_kill() {
    let d = dir("kill");
    for round in 0..10 {
        let mut server = Server::start(&d, 17502);
        let clients: Vec<_> = (0..4)
            .map(|c| {
                let mut s = server.connect();
                std::thread::spawn(move || {
                    let mut done = 0;
                    for i in 0.. {
                        let line = format!("ADD r{round}c{c}i{i}\r\n");
                        let mut buffer = [0; 200];
                        if s.write_all(line.as_bytes()).is_err()
                            || !matches!(s.read(&mut buffer), Ok(1..))
                        {
                            break;
                        }
                        done = i + 1;
                    }
                    done
                })
            })
            .collect();
        // One more client compacts the log again and again.
        let mut s = server.connect();
        let compacting = std::thread::spawn(move || {
            let mut buffer = [0; 200];
            let mut n = 0;
            while s.write_all(b"COMPACT\r\n").is_ok() && matches!(s.read(&mut buffer), Ok(5)) {
                assert!(buffer.starts_with(b"+OK"));
                n += 1;
            }
            n
        });
        std::thread::sleep(std::time::Duration::from_millis(150));
        server.0.kill().unwrap();
        server.0.wait().unwrap();
        let done: Vec<i32> = clients.into_iter().map(|c| c.join().unwrap()).collect();
        assert!(done.iter().all(|&n| n > 0));
        assert!(compacting.join().unwrap() > 0);
        let db = Db::open(&d).unwrap();
        for (c, n) in done.iter().enumerate() {
            for i in 0..*n {
                assert_eq!(db.is_valid(&format!("r{round}c{c}i{i}"), None).unwrap(), Some(true));
            }
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn command_line() {
    let d = dir("cli");
    let server = Server::start(&d, 17503);
    let run = |words: &[&str], input: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cinderblock"))
            .args(["cli", "--connect", "127.0.0.1:17503"])
            .args(words)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        (String::from_utf8(out.stdout).unwrap(), out.status.success())
    };
    let input = "ADD scan VALUE \"two words\"\nADD ticket BASED ON scan\nGET scan\n\nREMOVE scan\nVALID x\n";
    assert_eq!(
        run(&[], input),
        ("scan@1\n  now valid: scan@1\nticket@1\n  now valid: ticket@1\ntwo words\nscan@1\nticket@1\n(no such item)\n".into(), true)
    );
    assert_eq!(run(&["VALID", "ticket", "AT", "2020-01-01"], "").0, "(no such item)\n");
    assert!(run(&["CHANGES", "ticket", "SINCE", "2020-01-01"], "")
        .0
        .contains("became void, as scan@1 was removed"));
    assert!(!run(&["VALID", "ticket", "AT", "yesterday"], "").1);
    assert_eq!(run(&["COMPACT", "KEEP", "0s"], ""), ("OK\n".into(), true));
    assert!(run(&["VALID", "ticket", "AT", "2020-01-01"], "")
        .0
        .contains("history is only kept from"));
    drop(server);
    std::fs::remove_dir_all(d).unwrap();
}
