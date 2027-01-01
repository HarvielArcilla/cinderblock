//! Followers: servers that copy the log of another one, and can take over from it.
//!
//! The log of a follower is the same as that of its leader, byte by byte, up to some place. When a
//! follower connects, it says what its last mark is, and where its log ends. If the leader has the same
//! mark before that place, all before it is the same. Lean: `follower_is_a_beginning`.
//! Otherwise the follower starts anew, and keeps its old log if that can have something else.

use crate::db::{random, Db, Relation};
use crate::log::{crc32, read, HEAD, MAGIC};
use crate::net::{ask, command, line, Stream, Target};
use crate::server::{stop, turn, Shared, Sync, TURN};
use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The most bytes of the log that are sent at once.
const PART: u64 = 1 << 20;
/// How often a leader says that it is there.
const BEAT: Duration = Duration::from_secs(1);
/// After so much silence, the other side counts as gone.
pub(crate) const SILENCE: Duration = Duration::from_secs(5);
/// How long a change waits for followers to confirm it.
const CONFIRM: Duration = Duration::from_secs(10);

/// A server that copies the log of this one.
pub(crate) struct Follower {
    id: String,
    address: String,
    /// What was ever written, when its log was empty.
    base: u64,
    /// Up to here, it has saved the log.
    saved: u64,
}

/// The followers of this server.
#[derive(Default)]
pub(crate) struct Followers {
    list: Mutex<Vec<Follower>>,
    confirmed: Condvar,
    /// How many connections send the log.
    pub sending: AtomicUsize,
    /// Everything up to here was confirmed before a compaction.
    floor: AtomicU64,
}

impl Followers {
    /// Waits until enough followers have saved everything up to `to`. Returns whether they did.
    pub fn wait(&self, to: u64, enough: usize) -> bool {
        let start = Instant::now();
        let mut list = self.list.lock().unwrap();
        loop {
            let have = list.iter().filter(|f| f.base + f.saved >= to).count();
            if have >= enough || to <= self.floor.load(SeqCst) {
                return true;
            }
            let Some(left) = CONFIRM.checked_sub(start.elapsed()) else { return false };
            list = self.confirmed.wait_timeout(list, left).unwrap().0;
        }
    }

    pub fn raise(&self, floor: u64) {
        self.floor.store(floor, SeqCst);
    }

    /// Returns `false` if there is no such follower.
    pub fn confirm(&self, id: &str, saved: u64) -> bool {
        let mut list = self.list.lock().unwrap();
        let Some(f) = list.iter_mut().find(|f| f.id == id) else { return false };
        f.saved = saved;
        self.confirmed.notify_all();
        true
    }

    /// The address of each, and how many bytes it is behind.
    pub fn lags(&self, written: u64) -> Vec<(String, u64)> {
        let list = self.list.lock().unwrap();
        list.iter().map(|f| (f.address.clone(), written.saturating_sub(f.base + f.saved))).collect()
    }
}

/// What a follower knows about its leader.
#[derive(Default)]
pub(crate) struct Leader {
    /// Where its log ends.
    pub end: AtomicU64,
    pub connected: AtomicBool,
    /// Whether this server is getting a full copy, and has old data until then.
    pub copying: AtomicBool,
}

fn relation_name(r: Relation) -> &'static str {
    match r {
        Relation::Beginning => "CONTINUE",
        Relation::Older => "OLDER",
        Relation::Unknown => "COPY",
    }
}

/// Sends the log to a follower until the connection ends.
pub(crate) fn send(stream: &mut Stream, shared: &Arc<Shared>, words: &[&str]) -> io::Result<()> {
    let refuse =
        |stream: &mut Stream, why: &str| stream.write_all(format!("-ERR {why}\r\n").as_bytes());
    let [mark, end, id] = words else { return refuse(stream, "wrong arguments") };
    let mark = if *mark == "-" { Ok(None) } else { u128::from_str_radix(mark, 16).map(Some) };
    let (Ok(mark), Ok(mut at)) = (mark, end.parse::<u64>()) else {
        return refuse(stream, "wrong arguments");
    };
    let (relation, file, base, now) = {
        let db = shared.db.read().unwrap();
        let saved = shared.saved.lock().unwrap();
        (db.relation(mark, at), saved.file.clone(), saved.written - saved.end, saved.end)
    };
    let Some(file) = file else { return refuse(stream, "this server keeps nothing on disk") };
    if relation != Relation::Beginning {
        at = 0;
    }
    struct Here<'a>(&'a Followers, &'a str);
    impl Drop for Here<'_> {
        fn drop(&mut self) {
            self.0.sending.fetch_sub(1, SeqCst);
            self.0.list.lock().unwrap().retain(|f| f.id != self.1);
        }
    }
    shared.followers.sending.fetch_add(1, SeqCst);
    let _here = Here(&shared.followers, id);
    if *id != "-" {
        let address = stream.socket().peer_addr()?.to_string();
        let mut list = shared.followers.list.lock().unwrap();
        list.retain(|f| f.id != *id);
        list.push(Follower { id: id.to_string(), address, base, saved: 0 });
    }
    stream.socket().set_write_timeout(Some(2 * SILENCE))?;
    stream.write_all(format!("+{} {now}\r\n", relation_name(relation)).as_bytes())?;

    let mut bytes = Vec::new();
    loop {
        let (same, end) = {
            let mut saved = shared.saved.lock().unwrap();
            let same = |f: &Option<Arc<File>>| f.as_ref().is_some_and(|f| Arc::ptr_eq(f, &file));
            if same(&saved.file) && saved.end == at {
                saved = shared.changed.wait_timeout(saved, BEAT).unwrap().0;
            }
            (same(&saved.file), saved.end)
        };
        if !same {
            return Ok(()); // The log was replaced, so the follower has to ask again.
        }
        if end == at {
            stream.write_all(format!(":{end}\r\n").as_bytes())?;
            stream.flush()?;
            continue;
        }
        let len = (end - at).min(PART);
        bytes.clear();
        bytes.extend(format!(":{end}\r\n${len}\r\n").bytes());
        let from = bytes.len();
        bytes.resize(from + len as usize, 0);
        file.read_exact_at(&mut bytes[from..], at)?;
        bytes.extend(b"\r\n");
        stream.write_all(&bytes)?;
        stream.flush()?;
        at += len;
    }
}

/// What comes from a leader.
enum Part {
    /// Its log ends here.
    End(u64),
    /// More of the log was added to the buffer.
    Bytes,
}

fn receive(stream: &mut BufReader<Stream>, to: &mut Vec<u8>) -> io::Result<Part> {
    let strange = || io::Error::other("the leader does not speak the protocol");
    let head = line(stream)?;
    let (kind, n) = head.split_at_checked(1).ok_or_else(strange)?;
    let n: u64 = n.parse().map_err(|_| strange())?;
    match kind {
        ":" => Ok(Part::End(n)),
        "$" if n <= PART => {
            let from = to.len();
            to.resize(from + n as usize + 2, 0);
            stream.read_exact(&mut to[from..])?;
            to.truncate(from + n as usize);
            Ok(Part::Bytes)
        }
        _ => Err(strange()),
    }
}

/// The entry at the start of some bytes, and how long it is with its head. `None` if it is not all
/// there.
fn entry(bytes: &[u8]) -> io::Result<Option<(&[u8], usize)>> {
    let Some((head, rest)) = bytes.split_at_checked(HEAD as usize) else { return Ok(None) };
    let len = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize;
    let Some(entry) = rest.get(..len) else { return Ok(None) };
    if crc32(entry) != u32::from_le_bytes(head[4..].try_into().unwrap()) {
        return Err(io::Error::other("the log was damaged on its way"));
    }
    Ok(Some((entry, HEAD as usize + len)))
}

/// Follows a leader until this server is promoted.
pub(crate) fn run(shared: &Arc<Shared>, leader: &Target) {
    let id = format!("{:032x}", random());
    let mut last = String::new();
    while shared.following.load(SeqCst) {
        let why = match follow(shared, leader, &id) {
            Ok(()) => continue,
            Err(e) => e.to_string(),
        };
        shared.leader.connected.store(false, SeqCst);
        shared.leader.copying.store(false, SeqCst);
        if why != last && shared.following.load(SeqCst) {
            eprintln!("following {leader:?}: {why}. Trying again");
            last = why;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn follow(shared: &Arc<Shared>, leader: &Target, id: &str) -> io::Result<()> {
    let mut stream = leader.connect(Some(SILENCE))?;
    // Confirmations go another way, so that nobody has to read and write at the same time.
    let mut back = leader.connect(Some(SILENCE))?;
    let (mark, end) = shared.db.read().unwrap().place();
    let mark = mark.map_or("-".into(), |m| format!("{m:032x}"));
    let reply = ask(&mut stream, &["REPLICATE", &mark, &end.to_string(), id])?;
    let (relation, goal) = reply[1..].split_once(' ').unwrap_or_default();
    let goal: u64 = goal.parse().map_err(|_| io::Error::other("this is not a leader"))?;
    let mut copy = match relation {
        "CONTINUE" => None,
        _ => Some(shared.db.read().unwrap().successor()?),
    };
    shared.leader.copying.store(copy.is_some(), SeqCst);
    shared.leader.end.store(goal, SeqCst);
    shared.leader.connected.store(true, SeqCst);
    eprintln!(
        "following {leader:?}{}",
        if copy.is_some() { ", with a full copy first" } else { "" }
    );
    let confirm = |back: &mut BufReader<Stream>| {
        if shared.config.sync == Sync::Always {
            shared.save();
        }
        let end = shared.saved.lock().unwrap().end;
        ask(back, &["CONFIRM", id, &end.to_string()])
    };
    if copy.is_none() {
        confirm(&mut back)?;
    }
    let (mut buffer, mut magic) = (Vec::new(), copy.is_some());
    loop {
        if !shared.following.load(SeqCst) {
            return Ok(());
        }
        if let Part::End(end) = receive(&mut stream, &mut buffer)? {
            shared.leader.end.store(end, SeqCst);
            continue;
        }
        let mut at = 0;
        if magic {
            if buffer.len() < MAGIC.len() {
                continue;
            }
            if !buffer.starts_with(MAGIC) {
                return Err(io::Error::other("the leader has a log of another version"));
            }
            (at, magic) = (MAGIC.len(), false);
        }
        if let Some(new) = &mut copy {
            while let Some((bytes, len)) = entry(&buffer[at..])? {
                new.follow(bytes).map_err(io::Error::other)?;
                new.write_if_long()?;
                at += len;
            }
            if new.place().1 >= goal {
                replace(shared, copy.take().unwrap(), relation == "COPY")?;
                shared.leader.copying.store(false, SeqCst);
                confirm(&mut back)?;
            }
        } else {
            while entry(&buffer[at..])?.is_some() {
                let _writer = shared.writer.lock().unwrap();
                if !shared.following.load(SeqCst) {
                    return Ok(());
                }
                shared.waiting.fetch_add(1, Relaxed);
                let mut db = shared.db.write().unwrap();
                shared.waiting.fetch_sub(1, Relaxed);
                let start = Instant::now();
                while let Some((bytes, len)) = entry(&buffer[at..])? {
                    db.follow(bytes).unwrap_or_else(|e| stop(e));
                    at += len;
                    if start.elapsed() > TURN {
                        break;
                    }
                }
                db.write().unwrap_or_else(|e| stop(e));
                shared.wrote(&db);
            }
            if at > 0 {
                confirm(&mut back)?;
            }
        }
        buffer.drain(..at);
    }
}

/// Puts a full copy in the place of what this server has.
fn replace(shared: &Arc<Shared>, mut new: Db, keep: bool) -> io::Result<()> {
    new.sync()?;
    let _mine = turn(shared);
    let _writer = shared.writer.lock().unwrap();
    if !shared.following.load(SeqCst) {
        return Ok(());
    }
    let mut db = shared.db.write().unwrap();
    if keep && db.place().1 > MAGIC.len() as u64 {
        let name = format!("log.kept-{}", crate::time::now());
        db.keep_log(&name)?;
        eprintln!(
            "the old log can have changes that the leader does not have. It is now in {name}"
        );
    }
    let old = std::mem::replace(&mut *db, new);
    db.take_over().unwrap_or_else(|e| stop(e));
    shared.wrote(&db);
    let mut saved = shared.saved.lock().unwrap();
    saved.to = saved.written;
    drop((saved, db));
    drop(old);
    Ok(())
}

/// Copies the log of a running server into a directory. If there is a copy already, only adds what is
/// new. Returns how many bytes came, and how many there are.
pub fn backup(server: &Target, dir: &Path) -> io::Result<(u64, u64)> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join("log");
    let (mut mark, mut end) = (None, 0);
    if path.exists() {
        let file = File::open(&path)?;
        file.try_lock().map_err(|_| io::Error::other("a server uses this directory"))?;
        let size = file.metadata()?.len();
        let name = path.display().to_string();
        end = read(BufReader::with_capacity(1 << 20, file), size, &name, |_, e| {
            mark = Db::mark(e).or(mark);
            Ok(())
        })?;
    }
    let mut stream = server.connect(Some(SILENCE))?;
    let mark = mark.map_or("-".into(), |m| format!("{m:032x}"));
    stream.get_mut().write_all(&command(&["REPLICATE", &mark, &end.to_string(), "-"]))?;
    let reply = line(&mut stream)?;
    let strange = || io::Error::other(reply.trim_start_matches("-ERR ").to_string());
    let (relation, goal) = reply.split_once(' ').ok_or_else(strange)?;
    let goal: u64 = goal.parse().map_err(|_| strange())?;
    // A full copy gets its name once it is complete.
    let (at, begin) = match relation {
        "+CONTINUE" => (path.clone(), end),
        "+OLDER" | "+COPY" => (dir.join("log.part"), 0),
        _ => return Err(strange()),
    };
    let file = OpenOptions::new().write(true).create(true).truncate(false).open(&at)?;
    file.set_len(begin)?;
    let (mut done, mut buffer, mut magic) = (begin, Vec::new(), begin == 0);
    while done < goal {
        if let Part::End(_) = receive(&mut stream, &mut buffer)? {
            continue;
        }
        let mut whole = 0;
        if magic && buffer.len() >= MAGIC.len() {
            (whole, magic) = (MAGIC.len(), false);
        }
        while let Some((_, len)) = entry(&buffer[whole..])?.filter(|_| !magic) {
            whole += len;
        }
        file.write_all_at(&buffer[..whole], done)?;
        done += whole as u64;
        buffer.drain(..whole);
    }
    file.sync_all()?;
    if at != path {
        std::fs::rename(&at, &path)?;
    }
    File::open(dir)?.sync_all()?;
    stream.get_mut().close();
    Ok((done - begin, done))
}
