//! A server that speaks the Redis protocol, so any Redis client can use it.
//!
//! Without users, everyone who can connect can do everything.

use crate::db::{Command, Done, Task};
use crate::follow::{self, Followers, Leader};
use crate::graph::{Graph, SMALL};
use crate::metrics::{self, Metrics};
use crate::net::{self, Stream, Target};
use crate::plan::{Host, Plan};
use crate::protocol::{array, error, int, parse, text, NOTHING, OK};
use crate::users::{Need, Role, User, Users};
use crate::{time, Change, Db, Error};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant};

/// When a change is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sync {
    /// Before the client hears that it succeeded.
    Always,
    /// Within about a second. A power failure can lose the last second.
    EverySecond,
}

/// Commands from one client that are read before the first one runs.
const BATCH: usize = 1024;
/// How long commands of one client run before others get a turn.
pub(crate) const TURN: Duration = Duration::from_micros(500);
/// Items whose names are written before others get a turn.
const NAMES: usize = 4096;
/// How much may have changed since a plan was made for it to take effect at once.
const TOUCHED: usize = 500;
/// The most bytes of the changes that a client can collect for a group.
const GROUP: usize = 1 << 30;
/// The most lines of an explanation or a history.
const LINES: usize = 1000;
/// What a client can send, and how long it can take, before it has logged in.
const STRANGER: (usize, Duration) = (1 << 16, Duration::from_secs(10));

/// How the server runs.
#[derive(Clone, Debug)]
pub struct Config {
    /// When a change is saved.
    pub sync: Sync,
    /// How many milliseconds of the past `COMPACT` keeps. `None` for all.
    pub keep: Option<u64>,
    /// How many cores work on a large change.
    pub threads: usize,
    /// The file with the users. Without it, everyone can do everything.
    pub users: Option<PathBuf>,
    /// The files with the certificate and the key for encrypted connections.
    pub tls: Option<(PathBuf, PathBuf)>,
    /// The server whose log this one copies.
    pub leader: Option<Target>,
    /// How many followers have to save a change before the client hears that it succeeded.
    pub confirm: usize,
    /// The most connections.
    pub clients: usize,
    /// Where to answer requests for metrics.
    pub metrics: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            sync: Sync::Always,
            keep: None,
            threads: 1,
            users: None,
            tls: None,
            leader: None,
            confirm: 0,
            clients: 10_000,
            metrics: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Saved {
    /// The log is saved up to here.
    pub to: u64,
    /// What has been handed to the operating system, in which file, and where that ends.
    pub written: u64,
    pub file: Option<Arc<std::fs::File>>,
    pub end: u64,
    busy: bool,
}

pub(crate) struct Shared {
    pub db: RwLock<Db>,
    /// Whoever changes the database holds this first, so that `COMPACT` can keep out changes
    /// while reads go on.
    pub writer: Mutex<()>,
    /// Whoever compacts or makes a large change takes this before anything else.
    large: Turn,
    /// Clients that wait for the database.
    pub waiting: AtomicUsize,
    pub saved: Mutex<Saved>,
    pub changed: Condvar,
    pub config: Config,
    /// Whether this server copies another one. Then it makes no changes itself.
    pub following: AtomicBool,
    pub leader: Leader,
    pub followers: Followers,
    pub metrics: Metrics,
    users: Option<Users>,
    tls: Option<RwLock<Arc<rustls::ServerConfig>>>,
}

/// Lets one large change in at a time. Unlike with a lock, another thread can end it.
#[derive(Default)]
struct Turn {
    taken: Mutex<bool>,
    free: Condvar,
}
/// Ends the turn when it is dropped.
pub(crate) struct Mine(Arc<Shared>);
impl Drop for Mine {
    fn drop(&mut self) {
        *self.0.large.taken.lock().unwrap() = false;
        self.0.large.free.notify_one();
    }
}
/// Also returns whether it had to wait.
pub(crate) fn turn(shared: &Arc<Shared>) -> (Mine, bool) {
    let mut taken = shared.large.taken.lock().unwrap();
    let waits = *taken;
    while *taken {
        taken = shared.large.free.wait(taken).unwrap();
    }
    *taken = true;
    (Mine(shared.clone()), waits)
}

/// The graph for a plan, which locks it only for a moment at a time.
impl Host for Shared {
    fn read<R>(&self, f: impl FnOnce(&Graph) -> R) -> R {
        f(self.db.read().unwrap().graph())
    }
}

/// What came of a change.
struct Changed {
    done: Done,
    /// As long as this is held, items keep their numbers.
    _mine: Option<Arc<Mine>>,
}

/// Makes a change that is too large for one step. Others can go on meanwhile: they see the
/// graph as before the change until all of it takes effect at once.
fn change_largely(shared: &Arc<Shared>, command: &Command) -> Result<Changed, Error> {
    let (mine, waited) = turn(shared);
    let mut tries = 0;
    let (task, item, plan) = loop {
        tries += 1;
        // If others keep changing what the command is about, they have to wait.
        let mut alone = (tries > 3).then(|| shared.writer.lock().unwrap());
        let writer = alone.is_none().then(|| shared.writer.lock().unwrap());
        let mut db = shared.db.write().unwrap();
        // It was too large just now. After some time, that may be different.
        let again = if waited || tries > 1 { db.try_change(command)? } else { None };
        if let Some(done) = again {
            db.write().unwrap_or_else(|e| stop(e));
            shared.wrote(&db);
            return Ok(Changed { done, _mine: Some(Arc::new(mine)) });
        }
        let task = db.resolve(command)?;
        let request = db.request(&task)?;
        db.graph_mut().save();
        drop(db);
        drop(writer);
        let mut plan = Plan::new(&**shared, &request);
        plan.run(&**shared, shared.config.threads);
        if let Task::Remove { dry: true, .. } = task {
            let old = shared.db.write().unwrap().graph_mut().saved.take();
            drop(old);
            let done = Done { item: None, void: plan.outcome().void, valid: Vec::new() };
            return Ok(Changed { done, _mine: Some(Arc::new(mine)) });
        }
        let mut repairs = 0;
        let made = loop {
            let _writer = alone.is_none().then(|| shared.writer.lock().unwrap());
            let mut db = shared.db.write().unwrap();
            let old = db.graph_mut().saved.take().unwrap();
            if old.touched() > TOUCHED && repairs < 5 {
                repairs += 1;
                db.graph_mut().save();
                drop(db);
                drop(_writer);
                plan.repair(&**shared, &old);
                continue;
            }
            plan.repair(db.graph(), &old);
            match db.resolve(command) {
                Ok(now) if now == task => {}
                Ok(_) => break None,
                Err(e) => return Err(e),
            }
            db.request(&task)?; // There must still be room.
            db.begin();
            let plan = db.graph_mut().attach(plan);
            let item = db.finish(command, &task)?;
            db.write().unwrap_or_else(|e| stop(e));
            shared.wrote(&db);
            break Some((item, plan));
        };
        alone.take();
        if let Some((item, plan)) = made {
            break (task, item, plan);
        }
    };
    let mine = Arc::new(mine);
    // The plan has taken effect. What is left can happen later.
    let (rest, still_mine) = (plan.clone(), mine.clone());
    std::thread::spawn(move || {
        let shared = &still_mine.0;
        for part in rest.parts() {
            shared.db.write().unwrap().graph_mut().copy(part);
            // Otherwise this thread could have the lock again before those that wait wake up.
            let start = Instant::now();
            while shared.waiting.load(Relaxed) > 0 && start.elapsed() < TURN {
                std::thread::sleep(Duration::from_micros(10));
            }
        }
        let last = shared.db.write().unwrap().graph_mut().detach();
        drop((last, rest));
    });
    let out = plan.outcome();
    let done = shared.db.read().unwrap().done(item, &task, out);
    Ok(Changed { done, _mine: Some(mine) })
}

/// Ends the server. Memory no longer matches the disk, so going on would promise changes
/// that are lost.
pub(crate) fn stop(why: impl std::fmt::Display) -> ! {
    eprintln!("cannot save, stopping: {why}");
    std::process::exit(1);
}

impl Shared {
    /// Says how far the log has been written. Called while nobody else can change it.
    pub fn wrote(&self, db: &Db) {
        let mut saved = self.saved.lock().unwrap();
        (saved.file, saved.written, saved.end) = db.file();
        if self.followers.sending.load(SeqCst) > 0 {
            self.changed.notify_all();
        }
    }

    /// Waits until everything written so far is as safe as the configuration says. Returns `false` if
    /// too few followers confirmed it in time.
    fn secure(&self) -> bool {
        if self.config.sync == Sync::Always {
            self.save();
        }
        if self.config.confirm == 0 || self.following.load(SeqCst) {
            return true;
        }
        let to = self.saved.lock().unwrap().written;
        let good = self.followers.wait(to, self.config.confirm);
        if !good {
            self.metrics.unconfirmed.fetch_add(1, Relaxed);
        }
        good
    }

    /// How many bytes the log of the leader has more.
    pub fn lag(&self) -> u64 {
        self.leader.end.load(SeqCst).saturating_sub(self.saved.lock().unwrap().end)
    }

    /// Whether this server should get questions.
    pub fn is_ready(&self) -> bool {
        let l = &self.leader;
        !self.following.load(SeqCst) || l.connected.load(SeqCst) && !l.copying.load(SeqCst)
    }

    /// Reads the files with users and certificates again from time to time.
    fn refresh(&self) {
        let mut last = [String::new(), String::new()];
        let mut tell = |i: usize, e: Option<String>| {
            let e = e.unwrap_or_default();
            if e != last[i] && !e.is_empty() {
                eprintln!("still using what was there before: {e}");
            }
            last[i] = e;
        };
        let when = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut times = self.config.tls.as_ref().map(|(c, k)| (when(c), when(k)));
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if let Some(users) = &self.users {
                tell(0, users.refresh().err());
            }
            if let (Some((c, k)), Some(tls)) = (&self.config.tls, &self.tls) {
                let now = Some((when(c), when(k)));
                if now != times {
                    match net::identity(c, k) {
                        Ok(new) => {
                            *tls.write().unwrap() = new;
                            times = now;
                            tell(1, None);
                        }
                        Err(e) => tell(1, Some(e.to_string())),
                    }
                }
            }
        }
    }

    /// Lets this server make changes. It no longer follows.
    fn promote(&self) -> Result<(), String> {
        let _writer = self.writer.lock().unwrap();
        if !self.following.load(SeqCst) {
            return Err("this server does not follow another one".into());
        }
        if self.leader.copying.load(SeqCst) {
            let why = "this server is getting a full copy, and has only old data until then";
            return Err(why.into());
        }
        let mut db = self.db.write().unwrap();
        db.promote().map_err(|e| e.to_string())?;
        db.graph_mut().small = SMALL;
        db.write().unwrap_or_else(|e| stop(e));
        self.wrote(&db);
        self.following.store(false, SeqCst);
        eprintln!("promoted: this server now makes changes itself");
        Ok(())
    }

    /// Waits until everything written so far is saved. One client saves for all that wait.
    pub fn save(&self) {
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
            let start = Instant::now();
            file.sync_data().unwrap_or_else(|e| stop(e));
            self.metrics.saves.add(1, start.elapsed());
            saved = self.saved.lock().unwrap();
            saved.to = saved.to.max(end);
            saved.busy = false;
            self.changed.notify_all();
        }
    }

    /// Reads go on while the new log is written, and stop only for the exchange.
    fn compact(self: &Arc<Shared>, keep: Option<u64>) -> io::Result<()> {
        let _mine = turn(self);
        let _writer = self.writer.lock().unwrap();
        let start = Instant::now();
        // Followers have to get the new log in full, so they cannot confirm the old one any more.
        if !self.secure() {
            return Err(io::Error::other("too few followers have confirmed all changes"));
        }
        self.save();
        let new = self.db.read().unwrap().compacted(keep)?;
        let mut db = self.db.write().unwrap();
        let old = std::mem::replace(&mut *db, new);
        db.graph_mut().small = SMALL;
        // From here on, the log on disk must be the new one.
        db.take_over().unwrap_or_else(|e| stop(e));
        self.wrote(&db);
        self.saved.lock().unwrap().to = db.file().1;
        self.followers.raise(db.file().1);
        drop(db);
        drop(old);
        self.metrics.compactions.add(1, start.elapsed());
        Ok(())
    }
}

/// Serves clients until the process ends.
pub fn serve(listener: TcpListener, mut db: Db, config: Config) -> io::Result<()> {
    if config.leader.is_none() {
        db.graph_mut().small = SMALL;
    }
    let users = match &config.users {
        None => None,
        Some(path) => Some(
            Users::open(path).map_err(|e| io::Error::other(format!("{}: {e}", path.display())))?,
        ),
    };
    let tls = match &config.tls {
        None => None,
        Some((certificate, key)) => Some(RwLock::new(net::identity(certificate, key)?)),
    };
    let metrics = config.metrics.as_ref().map(TcpListener::bind).transpose()?;
    let shared = Arc::new(Shared {
        db: RwLock::new(db),
        writer: Mutex::new(()),
        large: Turn::default(),
        waiting: AtomicUsize::new(0),
        saved: Mutex::default(),
        changed: Condvar::new(),
        following: AtomicBool::new(config.leader.is_some()),
        leader: Leader::default(),
        followers: Followers::default(),
        metrics: Metrics::default(),
        users,
        tls,
        config,
    });
    shared.wrote(&shared.db.read().unwrap());
    if let Some(listener) = metrics {
        let shared = shared.clone();
        std::thread::spawn(move || metrics::serve(listener, &shared));
    }
    if shared.users.is_some() || shared.tls.is_some() {
        let shared = shared.clone();
        std::thread::spawn(move || shared.refresh());
    }
    if let Some(leader) = shared.config.leader.clone() {
        let shared = shared.clone();
        std::thread::spawn(move || follow::run(&shared, &leader));
    }
    if shared.config.sync == Sync::EverySecond {
        let shared = shared.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            shared.save();
        });
    }
    for stream in listener.incoming() {
        // Running out of something, such as open files, is no reason to stop.
        let Ok(stream) = stream else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        /// A connection that counts.
        struct Here(Arc<Shared>);
        impl Drop for Here {
            fn drop(&mut self) {
                self.0.metrics.clients.fetch_sub(1, Relaxed);
            }
        }
        let many = shared.metrics.clients.fetch_add(1, Relaxed) >= shared.config.clients;
        let here = Here(shared.clone());
        if many {
            let _ = (&stream).write_all(b"-ERR too many clients\r\n");
            continue;
        }
        let _ = std::thread::Builder::new().spawn(move || welcome(stream, &here.0));
    }
    Ok(())
}

fn welcome(stream: TcpStream, shared: &Arc<Shared>) -> io::Result<()> {
    stream.set_nodelay(true)?;
    let tls = shared.tls.as_ref().map(|t| t.read().unwrap().clone());
    if tls.is_some() || shared.users.is_some() {
        stream.set_read_timeout(Some(STRANGER.1))?;
    }
    let mut stream = match tls {
        Some(config) => net::accept(stream, config)?,
        None => Stream::Plain(stream),
    };
    let end = client(&mut stream, shared);
    stream.close();
    end
}

/// Who is at the other end of a connection.
struct Session {
    user: Option<User>,
    /// Of the file with the users.
    version: u64,
    /// `None` before the login.
    role: Option<Role>,
}

impl Session {
    fn new(shared: &Shared) -> Session {
        let role = shared.users.is_none().then_some(Role::Admin);
        Session { user: None, version: 0, role }
    }

    /// Looks whether the user can still do the same.
    fn refresh(&mut self, shared: &Shared) {
        let (Some(users), Some(user)) = (&shared.users, &self.user) else { return };
        let version = users.version.load(Acquire);
        if version != self.version {
            self.version = version;
            self.user = users.still(user);
            self.role = self.user.as_ref().map(|u| u.role());
        }
    }

    fn login(&mut self, shared: &Shared, words: &[&str]) -> Result<(), &'static str> {
        let users = shared.users.as_ref().ok_or("this server has no users")?;
        let (name, password) = match words {
            [password] => ("default", password),
            [name, password] => (*name, password),
            _ => return Err("wrong arguments"),
        };
        let version = users.version.load(Acquire);
        let Some(user) = users.login(name, password.as_bytes()) else {
            shared.metrics.failed_logins.fetch_add(1, Relaxed);
            return Err("wrong name or password");
        };
        (self.version, self.role, self.user) = (version, Some(user.role()), Some(user));
        Ok(())
    }

    /// Says why a command is not possible, if it is not.
    #[inline]
    fn refuse(&self, shared: &Shared, input: &[u8], command: &[Range<usize>]) -> Option<String> {
        if self.role == Some(Role::Admin) && !shared.following.load(Relaxed) {
            return None;
        }
        let need = need(input, command);
        match self.role {
            None if need != Need::Nothing => Some("-NOAUTH log in first, with AUTH\r\n".into()),
            Some(role) if !role.can(need) => Some("-NOPERM this user cannot do that\r\n".into()),
            _ if shared.following.load(SeqCst) && changes(input, command) => {
                let leader = shared.config.leader.as_ref().map_or("", |l| &l.address);
                Some(format!("-READONLY this server follows {leader}\r\n"))
            }
            _ => None,
        }
    }
}

/// Whether a command changes something, in contrast to a dry run.
fn changes(input: &[u8], command: &[Range<usize>]) -> bool {
    matches!(need(input, command), Need::Write)
        || matches!(&input[command[0].clone()].to_ascii_uppercase()[..], b"ERASE" | b"COMPACT")
}

fn need(input: &[u8], command: &[Range<usize>]) -> Need {
    match &input[command[0].clone()].to_ascii_uppercase()[..] {
        b"AUTH" => Need::Nothing,
        b"REMOVE" => match read_change(input, command) {
            Some((Command::Remove { dry: true, .. }, _)) => Need::Read,
            _ => Need::Write,
        },
        b"ADD" | b"EXPECT" | b"RESTORE" | b"BEGIN" | b"COMMIT" | b"ABORT" => Need::Write,
        b"ERASE" | b"COMPACT" | b"PROMOTE" => Need::Admin,
        b"REPLICATE" | b"CONFIRM" => Need::Follow,
        _ => Need::Read,
    }
}

fn client(stream: &mut Stream, shared: &Arc<Shared>) -> io::Result<()> {
    let mut session = Session::new(shared);
    let arrived = Instant::now();
    let mut patient = !(shared.tls.is_some() || shared.users.is_some());
    let (mut input, mut start, mut end) = (vec![0; 1 << 16], 0, 0);
    let (mut args, mut out) = (Vec::new(), Vec::new());
    // Between BEGIN and COMMIT, the changes so far.
    let mut group: Option<Collected> = None;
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
        session.refresh(shared);
        let mut at = 0;
        while at < commands.len() {
            if let Some(why) = session.refuse(shared, &input, &commands[at]) {
                out.extend(why.bytes());
                at += 1;
                continue;
            }
            let kind = |c: &[Range<usize>]| match &input[c[0].clone()].to_ascii_uppercase()[..] {
                b"ADD" | b"EXPECT" | b"REMOVE" | b"RESTORE" | b"ERASE" => 1,
                b"COMPACT" => 2,
                b"BEGIN" | b"COMMIT" | b"ABORT" => 3,
                b"AUTH" | b"PROMOTE" | b"CONFIRM" | b"REPLICATE" => 4,
                _ => 0,
            };
            let this = kind(&commands[at]);
            if this == 4 {
                let name = input[commands[at][0].clone()].to_ascii_uppercase();
                let words = words(&input, &commands[at]).unwrap_or_default();
                at += 1;
                let done = match (&name[..], &words[..]) {
                    (b"AUTH", words) => session.login(shared, words).map_err(String::from),
                    (b"PROMOTE", []) => shared.promote(),
                    (b"CONFIRM", [id, end]) => match end.parse() {
                        Ok(end) if shared.followers.confirm(id, end) => Ok(()),
                        _ => Err("unknown follower".into()),
                    },
                    (b"REPLICATE", words) => {
                        stream.write_all(&out)?;
                        return follow::send(stream, shared, words);
                    }
                    _ => Err("wrong arguments".into()),
                };
                match done {
                    Ok(()) => out.extend(OK),
                    Err(why) => error(&mut out, why),
                }
                continue;
            }
            if this == 3 || group.is_some() && this != 0 {
                let start = Instant::now();
                let before = group.is_some();
                collect(shared, &mut group, &input, &commands[at], &mut out);
                at += 1;
                // After COMMIT.
                if before && group.is_none() {
                    shared.metrics.changes.add(1, start.elapsed());
                    if !shared.secure() {
                        return unconfirmed(stream);
                    }
                }
                continue;
            }
            let may = |c: &[Range<usize>]| session.refuse(shared, &input, c).is_none();
            let run = commands[at..].iter().take_while(|c| kind(c) == this && may(c)).count();
            let these = &commands[at..at + run];
            let mut ran = 0;
            while ran < run {
                let (start, before) = (Instant::now(), ran);
                let these = &these[ran..];
                let on = |i: &usize| *i == 0 || start.elapsed() < TURN;
                match this {
                    0 => {
                        shared.waiting.fetch_add(1, Relaxed);
                        let db = shared.db.read().unwrap();
                        shared.waiting.fetch_sub(1, Relaxed);
                        let slow = (0..these.len()).take_while(on).find(|&i| {
                            ran += 1;
                            !query(shared, &db, &input, &these[i], &mut out)
                        });
                        drop(db);
                        if let Some(i) = slow {
                            uses(shared, &input, &these[i], &mut out);
                        }
                    }
                    1 => {
                        let writer = shared.writer.lock().unwrap();
                        shared.waiting.fetch_add(1, Relaxed);
                        let mut db = shared.db.write().unwrap();
                        shared.waiting.fetch_sub(1, Relaxed);
                        let large = (0..these.len()).take_while(on).find(|&i| {
                            ran += 1;
                            !change(&mut db, &input, &these[i], &mut out)
                        });
                        db.write().unwrap_or_else(|e| stop(e));
                        shared.wrote(&db);
                        drop(db);
                        drop(writer);
                        if let Some(i) = large {
                            large_change(shared, &input, &these[i], &mut out);
                        }
                    }
                    _ => {
                        ran += 1;
                        compact(shared, &input, &these[0], &mut out);
                    }
                }
                let count = match this {
                    0 => &shared.metrics.questions,
                    _ => &shared.metrics.changes,
                };
                count.add((ran - before) as u64, start.elapsed());
            }
            // Also after a read, as what it saw may not be saved yet.
            if !shared.secure() {
                return unconfirmed(stream);
            }
            at += run;
        }
        if let Some(why) = wrong {
            error(&mut out, why);
            return stream.write_all(&out);
        }
        stream.write_all(&out)?;
        stream.flush()?;
        out.clear();
        if !patient && session.role.is_some() {
            patient = true;
            stream.socket().set_read_timeout(None)?;
        }
        if session.role.is_none()
            && (end - start > STRANGER.0 || arrived.elapsed() > 3 * STRANGER.1)
        {
            return Ok(());
        }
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

/// Ends a connection, as nobody can tell whether the last changes will stay.
fn unconfirmed(stream: &mut Stream) -> io::Result<()> {
    let mut out = Vec::new();
    error(&mut out, "too few followers confirmed in time. The change is here, but can be lost");
    stream.write_all(&out)
}

/// The changes of a group that is not complete.
#[derive(Default)]
struct Collected {
    input: Vec<u8>,
    commands: Vec<Vec<Range<usize>>>,
}

/// Runs `BEGIN`, `COMMIT` and `ABORT`, and collects what comes between them.
fn collect(
    shared: &Arc<Shared>,
    group: &mut Option<Collected>,
    input: &[u8],
    words: &[Range<usize>],
    out: &mut Vec<u8>,
) {
    let name = input[words[0].clone()].to_ascii_uppercase();
    match (&name[..], &mut *group, words.len()) {
        (b"BEGIN", None, 1) => {
            *group = Some(Collected::default());
            out.extend(OK);
        }
        (b"ABORT", Some(_), 1) => {
            *group = None;
            out.extend(OK);
        }
        (b"COMMIT", Some(all), 1) => {
            let all = std::mem::take(all);
            *group = None;
            commit(shared, &all, out);
        }
        (b"BEGIN", Some(_), 1) => error(out, "a group has begun already"),
        (b"COMMIT" | b"ABORT", None, 1) => error(out, "no group has begun"),
        (b"BEGIN" | b"COMMIT" | b"ABORT", ..) => error(out, "wrong arguments"),
        (_, Some(all), _) => {
            if all.input.len() > GROUP {
                return error(out, "the group is too long");
            }
            let mut changes = Vec::new();
            if !read_group(input, words, &mut changes) {
                return error(out, "this cannot be part of a group");
            }
            let copy = |r: &Range<usize>| {
                let from = all.input.len();
                all.input.extend(&input[r.clone()]);
                from..all.input.len()
            };
            all.commands.push(words.iter().map(copy).collect());
            out.extend(b"+QUEUED\r\n");
        }
        (_, None, _) => unreachable!(),
    }
}

/// Reads a change of a group. Returns `false` if it is wrong, or cannot be in a group.
fn read_group<'a>(input: &'a [u8], command: &[Range<usize>], to: &mut Vec<Change<'a>>) -> bool {
    if input[command[0].clone()].eq_ignore_ascii_case(b"EXPECT") {
        let keys = words(input, command).unwrap_or_default();
        to.extend(keys.iter().map(|k| Change::Expect(k)));
        return !keys.is_empty();
    }
    to.push(match read_change(input, command) {
        Some((Command::Add { key, value, inputs }, _)) => Change::Add { key, value, inputs },
        Some((Command::Remove { items, dry: false }, false)) => Change::Remove(items),
        Some((Command::Restore { items }, _)) => Change::Restore(items),
        _ => return false,
    });
    true
}

/// Makes the changes of a group in one step. Others wait for all of it.
fn commit(shared: &Arc<Shared>, all: &Collected, out: &mut Vec<u8>) {
    let mut changes = Vec::with_capacity(all.commands.len());
    for command in &all.commands {
        read_group(&all.input, command, &mut changes);
    }
    let _writer = shared.writer.lock().unwrap();
    shared.waiting.fetch_add(1, Relaxed);
    let mut db = shared.db.write().unwrap();
    shared.waiting.fetch_sub(1, Relaxed);
    match db.make_group(&changes) {
        Err(e) => refuse(Some(e), out),
        Ok(done) => {
            db.write().unwrap_or_else(|e| stop(e));
            shared.wrote(&db);
            array(out, 3);
            [&done.items, &done.void, &done.valid].iter().for_each(|l| db.reply(out, l));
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

/// Says why a change was not made. `None` stands for wrong arguments.
fn refuse(e: Option<Error>, out: &mut Vec<u8>) {
    match e {
        Some(Error::Io(e)) => stop(e),
        Some(e) => error(out, e),
        None => error(out, "wrong arguments"),
    }
}

/// Runs a command that changes something. Returns `false` if it is too large, and nothing has
/// happened.
fn change(db: &mut Db, input: &[u8], words: &[Range<usize>], out: &mut Vec<u8>) -> bool {
    if input[words[0].clone()].eq_ignore_ascii_case(b"EXPECT") {
        match expect(db, input, words) {
            Ok(new) => int(out, new),
            Err(e) => refuse(e, out),
        }
        return true;
    }
    let Some((command, count)) = read_change(input, words) else {
        refuse(None, out);
        return true;
    };
    match db.try_change(&command) {
        Err(e) => refuse(Some(e), out),
        Ok(None) => return false,
        Ok(Some(done)) if count => int(out, done.void.len() as u64),
        Ok(Some(done)) => {
            if let Command::Add { .. } = command {
                array(out, 3);
                text(out, &db.text(done.item.unwrap()));
                db.reply(out, &done.void);
                db.reply(out, &done.valid);
            } else {
                db.reply(out, if done.void.is_empty() { &done.valid } else { &done.void });
            }
        }
    }
    true
}

fn large_change(shared: &Arc<Shared>, input: &[u8], words: &[Range<usize>], out: &mut Vec<u8>) {
    let (command, count) = read_change(input, words).unwrap();
    match change_largely(shared, &command) {
        Err(e) => refuse(Some(e), out),
        Ok(Changed { done, .. }) if count => int(out, done.void.len() as u64),
        Ok(Changed { done, _mine }) => {
            if let Command::Add { .. } = command {
                array(out, 3);
                text(out, &shared.db.read().unwrap().text(done.item.unwrap()));
                names(shared, out, &done.void);
                names(shared, out, &done.valid);
            } else {
                names(shared, out, if done.void.is_empty() { &done.valid } else { &done.void });
            }
        }
    }
}

/// Writes the texts of many items as an array.
fn names(shared: &Shared, out: &mut Vec<u8>, items: &[u32]) {
    array(out, items.len());
    let some = |items: &[u32], out: &mut Vec<u8>| {
        for part in items.chunks(NAMES) {
            shared.db.read().unwrap().reply_part(out, part);
        }
    };
    let threads = shared.config.threads.min(items.len() / NAMES);
    if threads < 2 {
        return some(items, out);
    }
    std::thread::scope(|scope| {
        let parts = items.chunks(items.len().div_ceil(threads)).map(|part| {
            scope.spawn(move || {
                let mut out = Vec::new();
                some(part, &mut out);
                out
            })
        });
        let parts: Vec<_> = parts.collect();
        for part in parts {
            out.extend(part.join().unwrap());
        }
    });
}

/// `USES`, which can have a long answer.
fn uses(shared: &Shared, input: &[u8], words: &[Range<usize>], out: &mut Vec<u8>) {
    let item = std::str::from_utf8(&input[words[1].clone()]).unwrap_or_default();
    let begin = out.len();
    'again: loop {
        out.truncate(begin);
        let db = shared.db.read().unwrap();
        let (users, generation) = (db.users(item), db.generation);
        drop(db);
        let mut users = match users {
            Ok(users) => users,
            Err(e) => return error(out, e),
        };
        users.sort_unstable();
        users.dedup();
        array(out, users.len());
        for part in users.chunks(NAMES) {
            let db = shared.db.read().unwrap();
            if db.generation != generation {
                continue 'again; // Items have other numbers now.
            }
            db.reply_part(out, part);
        }
        return;
    }
}

/// Returns how many items are new. `None` as an error stands for wrong arguments.
fn expect(db: &mut Db, input: &[u8], command: &[Range<usize>]) -> Result<u64, Option<Error>> {
    let items = words(input, command).filter(|w| !w.is_empty()).ok_or(None)?;
    let mut new = 0;
    for item in items {
        new += db.expect(item).map_err(Some)? as u64;
    }
    Ok(new)
}

/// Reads a command that changes something, and whether only a number is wanted. `None` if it is
/// wrong.
fn read_change<'a>(input: &'a [u8], command: &[Range<usize>]) -> Option<(Command<'a>, bool)> {
    let name = input[command[0].clone()].to_ascii_uppercase();
    if name == b"ADD" {
        // Content can be any bytes.
        let word = |r: &Range<usize>| &input[r.clone()];
        let string = |r: &Range<usize>| std::str::from_utf8(word(r)).ok();
        let (mut value, mut inputs) = (None, Vec::new());
        let [_, key, rest @ ..] = command else { return None };
        let mut rest = rest;
        while let [first, second, more @ ..] = rest {
            if word(first).eq_ignore_ascii_case(b"VALUE") && value.is_none() {
                value = Some(word(second));
                rest = more;
            } else if word(first).eq_ignore_ascii_case(b"BASED")
                && word(second).eq_ignore_ascii_case(b"ON")
                && !more.is_empty()
            {
                inputs = more.iter().map(string).collect::<Option<_>>()?;
                rest = &[];
            } else {
                return None;
            }
        }
        let command = Command::Add { key: string(key)?, value, inputs };
        return rest.is_empty().then_some((command, false));
    }
    let mut items = words(input, command)?;
    if name == b"ERASE" {
        let [key] = items[..] else { return None };
        return Some((Command::Erase { key }, false));
    }
    if name == b"RESTORE" {
        return (!items.is_empty()).then_some((Command::Restore { items }, false));
    }
    let (mut count, mut dry) = (false, false);
    loop {
        match &items[..] {
            [.., last] if is(last, "COUNT") && !count => {
                items.pop();
                count = true;
            }
            [.., a, b] if is(a, "DRY") && is(b, "RUN") && !dry => {
                items.truncate(items.len() - 2);
                dry = true;
            }
            _ => break,
        }
    }
    (!items.is_empty()).then_some((Command::Remove { items, dry }, count))
}

fn compact(shared: &Arc<Shared>, input: &[u8], command: &[Range<usize>], out: &mut Vec<u8>) {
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

/// Runs a command that changes nothing. Returns `false` if it takes too long for one step, and
/// nothing has happened.
fn query(
    shared: &Shared,
    db: &Db,
    input: &[u8],
    command: &[Range<usize>],
    out: &mut Vec<u8>,
) -> bool {
    let name = input[command[0].clone()].to_ascii_uppercase();
    let words = words(input, command).unwrap_or_default();
    // The last two words can give a time.
    let (words, at) = match &words[..] {
        [more @ .., word, t] if !more.is_empty() && (is(word, "AT") || is(word, "SINCE")) => {
            match time::parse(t) {
                Some(ms) => (more, Some((is(word, "SINCE"), ms))),
                None => {
                    error(out, "times look like 2026-12-30, 2026-12-30T09:15:00Z or 1798622100250");
                    return true;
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
        (b"USES", [_]) if at.is_none() && since.is_none() => return false,
        (b"INFO", []) => {
            let mut lines: String = db.info().iter().map(|(k, v)| format!("{k}:{v}\r\n")).collect();
            if shared.following.load(SeqCst) {
                let l = &shared.leader;
                let state = match (l.connected.load(SeqCst), l.copying.load(SeqCst)) {
                    (false, _) => "no connection",
                    (true, true) => "getting a full copy",
                    (true, false) => "connected",
                };
                let leader = shared.config.leader.as_ref().map_or("", |l| &l.address);
                let lag = shared.lag();
                lines += &format!(
                    "role:follower\r\nleader:{leader}\r\nstate:{state}\r\nlag_bytes:{lag}\r\n"
                );
            } else {
                lines += "role:leader\r\n";
            }
            let written = shared.saved.lock().unwrap().written;
            for (address, lag) in shared.followers.lags(written) {
                lines += &format!("follower:{address}, {lag} bytes behind\r\n");
            }
            text(out, &lines);
        }
        (b"PING", []) => out.extend(b"+PONG\r\n"),
        (b"COMMAND" | b"CLIENT", _) => out.extend(OK),
        _ => {
            let name = String::from_utf8_lossy(&name);
            error(out, format!("unknown command or wrong arguments: {name}"));
        }
    }
    true
}
