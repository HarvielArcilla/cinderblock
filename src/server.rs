//! A server that speaks the Redis protocol, so any Redis client can use it.
//!
//! There is no authentication or encryption. Listen only where every client is trusted.

use crate::protocol::{array, error, int, parse, text, NOTHING, OK};
use crate::{Db, Error};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::ops::Range;
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::Duration;

/// When a change is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sync {
    /// Before the client hears that it succeeded.
    Always,
    /// Within about a second. A power failure can lose the last second.
    EverySecond,
}

/// Commands from one client that run before others get a turn.
const BATCH: usize = 1024;

#[derive(Default)]
struct Saved {
    to: u64,
    busy: bool,
}

struct Shared {
    db: RwLock<Db>,
    file: Option<Arc<std::fs::File>>,
    saved: Mutex<Saved>,
    changed: Condvar,
    sync: Sync,
}

/// Ends the server. Memory no longer matches the disk, so going on would promise changes
/// that are lost.
fn stop(why: impl std::fmt::Display) -> ! {
    eprintln!("cannot save, stopping: {why}");
    std::process::exit(1);
}

impl Shared {
    /// Waits until the log is saved up to `to`. One client saves for all that wait.
    fn save(&self, to: u64) {
        let Some(file) = &self.file else { return };
        let mut saved = self.saved.lock().unwrap();
        while saved.to < to {
            if saved.busy {
                saved = self.changed.wait(saved).unwrap();
                continue;
            }
            saved.busy = true;
            drop(saved);
            let end = file.metadata().unwrap_or_else(|e| stop(e)).len();
            file.sync_data().unwrap_or_else(|e| stop(e));
            saved = self.saved.lock().unwrap();
            *saved = Saved { to: end, busy: false };
            self.changed.notify_all();
        }
    }
}

/// Serves clients until the process ends.
pub fn serve(listener: TcpListener, db: Db, sync: Sync) -> io::Result<()> {
    let shared = Arc::new(Shared {
        file: db.file(),
        db: RwLock::new(db),
        saved: Mutex::default(),
        changed: Condvar::new(),
        sync,
    });
    if sync == Sync::EverySecond {
        let shared = shared.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            if let Some(file) = &shared.file {
                file.sync_data().unwrap_or_else(|e| stop(e));
            }
        });
    }
    for stream in listener.incoming() {
        let shared = shared.clone();
        let stream = stream?;
        std::thread::spawn(move || client(stream, &shared));
    }
    Ok(())
}

fn client(mut stream: TcpStream, shared: &Shared) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let (mut input, mut start, mut end) = (vec![0; 1 << 16], 0, 0);
    let (mut args, mut out) = (Vec::new(), Vec::new());
    loop {
        // As many whole commands as there are.
        let mut commands: Vec<Vec<Range<usize>>> = Vec::new();
        let mut wrong = None;
        while commands.len() < BATCH {
            match parse(&input[start..end], &mut args) {
                Ok(Some(len)) => {
                    if !args.is_empty() {
                        commands
                            .push(args.iter().map(|r| r.start + start..r.end + start).collect());
                    }
                    start += len;
                }
                Ok(None) => break,
                Err(why) => {
                    wrong = Some(why);
                    break;
                }
            }
        }
        let mut at = 0;
        while at < commands.len() {
            let word = |c: &[Range<usize>]| input[c[0].clone()].to_ascii_uppercase();
            let writes = |c: &[Range<usize>]| {
                matches!(&word(c)[..], b"ADD" | b"EXPECT" | b"REMOVE" | b"RESTORE")
            };
            let kind = writes(&commands[at]);
            let run = commands[at..].iter().take_while(|c| writes(c) == kind).count();
            let these = &commands[at..at + run];
            if kind {
                let mut db = shared.db.write().unwrap();
                these.iter().for_each(|c| change(&mut db, &input, c, &mut out));
                let to = db.write().unwrap_or_else(|e| stop(e));
                drop(db);
                if shared.sync == Sync::Always {
                    shared.save(to);
                }
            } else {
                let db = shared.db.read().unwrap();
                these.iter().for_each(|c| query(&db, &input, c, &mut out));
            }
            at += run;
        }
        if let Some(why) = wrong {
            error(&mut out, why);
            return stream.write_all(&out);
        }
        stream.write_all(&out)?;
        out.clear();
        if commands.len() == BATCH {
            continue;
        }
        input.copy_within(start..end, 0);
        (start, end) = (0, end - start);
        if end == input.len() {
            input.resize(2 * end, 0);
        }
        match stream.read(&mut input[end..])? {
            0 => return Ok(()),
            n => end += n,
        }
    }
}

fn words<'a>(input: &'a [u8], command: &[Range<usize>]) -> Option<Vec<&'a str>> {
    command[1..].iter().map(|r| std::str::from_utf8(&input[r.clone()]).ok()).collect()
}

fn texts(out: &mut Vec<u8>, list: &[String]) {
    array(out, list.len());
    list.iter().for_each(|t| text(out, t));
}

fn is(word: &str, what: &str) -> bool {
    word.eq_ignore_ascii_case(what)
}

fn change(db: &mut Db, input: &[u8], command: &[Range<usize>], out: &mut Vec<u8>) {
    if let Err(e) = try_change(db, input, command, out) {
        if let Some(Error::Io(e)) = &e {
            stop(e);
        }
        match e {
            Some(e) => error(out, e),
            None => error(out, "wrong arguments"),
        }
    }
}

/// `None` as an error stands for wrong arguments.
fn try_change(
    db: &mut Db,
    input: &[u8],
    command: &[Range<usize>],
    out: &mut Vec<u8>,
) -> Result<(), Option<Error>> {
    let name = input[command[0].clone()].to_ascii_uppercase();
    if name == b"ADD" {
        // Content can be any bytes.
        let mut rest = &command[1..];
        let mut next = |n: usize| {
            let (these, more) = rest.split_at_checked(n)?;
            rest = more;
            Some(these.iter().map(|r| &input[r.clone()]).collect::<Vec<_>>())
        };
        let key = std::str::from_utf8(next(1).ok_or(None)?[0]).map_err(|_| None)?;
        let mut value = None;
        let mut inputs = Vec::new();
        while let Some(word) = next(1) {
            if word[0].eq_ignore_ascii_case(b"VALUE") && value.is_none() {
                value = Some(next(1).ok_or(None)?[0]);
            } else if word[0].eq_ignore_ascii_case(b"BASED") {
                if !next(1).ok_or(None)?[0].eq_ignore_ascii_case(b"ON") {
                    return Err(None);
                }
                while let Some(i) = next(1) {
                    inputs.push(std::str::from_utf8(i[0]).map_err(|_| None)?);
                }
                if inputs.is_empty() {
                    return Err(None);
                }
            } else {
                return Err(None);
            }
        }
        let added = db.add(key, value, &inputs).map_err(Some)?;
        array(out, 3);
        text(out, &added.item);
        texts(out, &added.void);
        texts(out, &added.valid);
        return Ok(());
    }
    let words = words(input, command).ok_or(None)?;
    let mut items = &words[..];
    if name == b"RESTORE" {
        if items.is_empty() {
            return Err(None);
        }
        texts(out, &db.restore(items).map_err(Some)?);
        return Ok(());
    }
    if name == b"EXPECT" {
        let mut new = 0;
        for item in items {
            new += db.expect(item).map_err(Some)? as u64;
        }
        if items.is_empty() {
            return Err(None);
        }
        int(out, new);
        return Ok(());
    }
    let mut count = false;
    let mut dry = false;
    loop {
        match items {
            [more @ .., last] if is(last, "COUNT") && !count => (items, count) = (more, true),
            [more @ .., a, b] if is(a, "DRY") && is(b, "RUN") && !dry => {
                (items, dry) = (more, true)
            }
            _ => break,
        }
    }
    if items.is_empty() {
        return Err(None);
    }
    if count {
        int(out, db.remove_count(items, dry).map_err(Some)? as u64);
    } else {
        texts(out, &db.remove(items, dry).map_err(Some)?);
    }
    Ok(())
}

fn query(db: &Db, input: &[u8], command: &[Range<usize>], out: &mut Vec<u8>) {
    let name = input[command[0].clone()].to_ascii_uppercase();
    let words = words(input, command).unwrap_or_default();
    let list = |out: &mut Vec<u8>, r: Result<Vec<String>, Error>| match r {
        Ok(l) => texts(out, &l),
        Err(e) => error(out, e),
    };
    match (&name[..], &words[..]) {
        (b"VALID", [item]) => match db.is_valid(item) {
            Some(yes) => int(out, yes as u8),
            None => out.extend(NOTHING),
        },
        (b"GET", [item]) => match db.get(item) {
            Ok(Some(value)) => {
                out.extend(format!("${}\r\n", value.len()).bytes());
                out.extend(value);
                out.extend(b"\r\n");
            }
            Ok(None) => out.extend(NOTHING),
            Err(e) => error(out, e),
        },
        (b"WHY", [item]) => list(out, db.why(item, 1000)),
        (b"USES", [item]) => list(out, db.uses(item)),
        (b"INFO", []) => {
            let lines: String = db.info().iter().map(|(k, v)| format!("{k}:{v}\r\n")).collect();
            text(out, &lines);
        }
        (b"PING", []) => out.extend(b"+PONG\r\n"),
        (b"COMMAND" | b"CLIENT", _) => out.extend(OK),
        _ => error(
            out,
            format!("unknown command or wrong arguments: {}", String::from_utf8_lossy(&name)),
        ),
    }
}
