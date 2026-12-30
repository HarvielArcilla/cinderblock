//! A server that speaks the Redis protocol, so any Redis client can use it.
//!
//! There is no authentication or encryption. Listen only where every client is trusted.

use crate::protocol::{array, error, int, parse, text, NOTHING, OK};
use crate::{time, Db, Error};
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
/// The most lines of an explanation or a history.
const LINES: usize = 1000;

/// How the server runs.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// When a change is saved.
    pub sync: Sync,
    /// How many milliseconds of the past `COMPACT` keeps. `None` for all.
    pub keep: Option<u64>,
}

#[derive(Default)]
struct Saved {
    /// The log is saved up to here.
    to: u64,
    /// What has been handed to the operating system, and in which file.
    written: u64,
    file: Option<Arc<std::fs::File>>,
    busy: bool,
}

struct Shared {
    db: RwLock<Db>,
    /// Whoever changes the database holds this first, so that `COMPACT` can keep out changes
    /// while reads go on.
    writer: Mutex<()>,
    saved: Mutex<Saved>,
    changed: Condvar,
    config: Config,
}

/// Ends the server. Memory no longer matches the disk, so going on would promise changes
/// that are lost.
fn stop(why: impl std::fmt::Display) -> ! {
    eprintln!("cannot save, stopping: {why}");
    std::process::exit(1);
}

impl Shared {
    /// Says how far the log has been written. Called while nobody else can change it.
    fn wrote(&self, db: &Db) {
        let mut saved = self.saved.lock().unwrap();
        (saved.file, saved.written) = db.file();
    }

    /// Waits until everything written so far is saved. One client saves for all that wait.
    fn save(&self) {
        let mut saved = self.saved.lock().unwrap();
        let to = saved.written;
        while saved.to < to {
            if saved.busy {
                saved = self.changed.wait(saved).unwrap();
                continue;
            }
            let Some(file) = saved.file.clone() else { return };
            let end = saved.written;
            saved.busy = true;
            drop(saved);
            file.sync_data().unwrap_or_else(|e| stop(e));
            saved = self.saved.lock().unwrap();
            saved.to = saved.to.max(end);
            saved.busy = false;
            self.changed.notify_all();
        }
    }

    /// Reads go on while the new log is written, and stop only for the exchange.
    fn compact(&self, keep: Option<u64>) -> io::Result<()> {
        let _writer = self.writer.lock().unwrap();
        self.save();
        let new = self.db.read().unwrap().compacted(keep)?;
        let mut db = self.db.write().unwrap();
        let old = std::mem::replace(&mut *db, new);
        // From here on, the log on disk must be the new one.
        db.take_over().unwrap_or_else(|e| stop(e));
        self.wrote(&db);
        self.saved.lock().unwrap().to = db.file().1;
        drop(db);
        drop(old);
        Ok(())
    }
}

/// Serves clients until the process ends.
pub fn serve(listener: TcpListener, db: Db, config: Config) -> io::Result<()> {
    let shared = Arc::new(Shared {
        db: RwLock::new(db),
        writer: Mutex::new(()),
        saved: Mutex::default(),
        changed: Condvar::new(),
        config,
    });
    shared.wrote(&shared.db.read().unwrap());
    if config.sync == Sync::EverySecond {
        let shared = shared.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            shared.save();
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
            let kind = |c: &[Range<usize>]| match &input[c[0].clone()].to_ascii_uppercase()[..] {
                b"ADD" | b"EXPECT" | b"REMOVE" | b"RESTORE" | b"ERASE" => 1,
                b"COMPACT" => 2,
                _ => 0,
            };
            let this = kind(&commands[at]);
            let run = commands[at..].iter().take_while(|c| kind(c) == this).count();
            let these = &commands[at..at + run];
            match this {
                0 => {
                    let db = shared.db.read().unwrap();
                    these.iter().for_each(|c| query(&db, &input, c, &mut out));
                }
                1 => {
                    let _writer = shared.writer.lock().unwrap();
                    let mut db = shared.db.write().unwrap();
                    these.iter().for_each(|c| change(&mut db, &input, c, &mut out));
                    db.write().unwrap_or_else(|e| stop(e));
                    shared.wrote(&db);
                }
                _ => these.iter().for_each(|c| compact(shared, &input, c, &mut out)),
            }
            // Also after a read, as what it saw may not be saved yet.
            if shared.config.sync == Sync::Always {
                shared.save();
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
        let (item, void, valid) = db.add_item(key, value, &inputs).map_err(Some)?;
        array(out, 3);
        text(out, &db.text(item));
        db.reply(out, &void);
        db.reply(out, &valid);
        return Ok(());
    }
    let words = words(input, command).ok_or(None)?;
    let mut items = &words[..];
    if name == b"ERASE" {
        let [item] = items else { return Err(None) };
        texts(out, &db.erase(item).map_err(Some)?);
        return Ok(());
    }
    if name == b"RESTORE" {
        if items.is_empty() {
            return Err(None);
        }
        let valid = db.restore_items(items).map_err(Some)?;
        db.reply(out, &valid);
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
        let void = db.remove_items(items, dry).map_err(Some)?;
        db.reply(out, &void);
    }
    Ok(())
}

fn compact(shared: &Shared, input: &[u8], command: &[Range<usize>], out: &mut Vec<u8>) {
    let keep = match &words(input, command).unwrap_or_default()[..] {
        [] => shared.config.keep,
        [keep, length] if is(keep, "KEEP") => match (is(length, "ALL"), time::duration(length)) {
            (true, _) => None,
            (_, Some(ms)) => Some(ms),
            _ => {
                return error(
                    out,
                    "KEEP takes ALL or a length of time such as 90d, 12h, 30m or 45s",
                )
            }
        },
        _ => return error(out, "wrong arguments"),
    };
    match shared.compact(keep) {
        Ok(()) => out.extend(OK),
        Err(e) => error(out, e),
    }
}

fn query(db: &Db, input: &[u8], command: &[Range<usize>], out: &mut Vec<u8>) {
    let name = input[command[0].clone()].to_ascii_uppercase();
    let words = words(input, command).unwrap_or_default();
    // The last two words can give a time.
    let (words, at) = match &words[..] {
        [more @ .., word, t] if !more.is_empty() && (is(word, "AT") || is(word, "SINCE")) => {
            match time::parse(t) {
                Some(ms) => (more, Some((is(word, "SINCE"), ms))),
                None => {
                    return error(
                        out,
                        "times look like 2026-12-30, 2026-12-30T09:15:00Z or 1798622100250",
                    )
                }
            }
        }
        all => (all, None),
    };
    let (since, at) = match at {
        Some((true, ms)) => (Some(ms), None),
        Some((false, ms)) => (None, Some(ms)),
        None => (None, None),
    };
    let list = |out: &mut Vec<u8>, r: Result<Vec<String>, Error>| match r {
        Ok(l) => texts(out, &l),
        Err(e) => error(out, e),
    };
    match (&name[..], words) {
        (b"VALID", [item]) if since.is_none() => match db.is_valid(item, at) {
            Ok(Some(yes)) => int(out, yes as u8),
            Ok(None) => out.extend(NOTHING),
            Err(e) => error(out, e),
        },
        (b"GET", [item]) if since.is_none() => match db.get(item, at) {
            Ok(Some(value)) => {
                out.extend(format!("${}\r\n", value.len()).bytes());
                out.extend(value);
                out.extend(b"\r\n");
            }
            Ok(None) => out.extend(NOTHING),
            Err(e) => error(out, e),
        },
        (b"WHY", [item]) if since.is_none() => list(out, db.why(item, at, LINES)),
        (b"CHANGES", [item]) if at.is_none() => list(out, db.changes(item, since, LINES)),
        (b"USES", [item]) if at.is_none() && since.is_none() => list(out, db.uses(item)),
        (b"INFO", []) => {
            let lines: String = db.info().iter().map(|(k, v)| format!("{k}:{v}\r\n")).collect();
            text(out, &lines);
        }
        (b"PING", []) => out.extend(b"+PONG\r\n"),
        (b"COMMAND" | b"CLIENT", _) => out.extend(OK),
        _ => {
            let name = String::from_utf8_lossy(&name);
            error(out, format!("unknown command or wrong arguments: {name}"));
        }
    }
}
