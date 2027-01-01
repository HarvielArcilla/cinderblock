//! Items with keys, versions and content, on top of the graph.

use crate::events::{Event, Kind};
use crate::graph::{Full, Graph, Outcome, Request, SET, SOURCE};
use crate::lists::{List, Lists};
use crate::log::Log;
use crate::protocol::{array, digits};
use crate::table::Table;
use crate::time;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::{fmt, io};

/// Why something could not be done. Nothing has changed then.
#[derive(Debug)]
pub enum Error {
    /// There is no such item or version.
    Unknown(String),
    /// A key is empty, longer than 1,024 bytes, or contains `@`.
    BadKey(String),
    /// A new version cannot be based on the one that it replaces.
    BasedOnReplaced(String),
    /// A replaced version cannot be brought back or get another basis.
    Replaced(String),
    /// Content is longer than 1 MiB, or a group longer than 1 GiB.
    TooLong,
    /// A group gives an item new content twice.
    Twice(String),
    /// There are too many items or entries.
    Full,
    /// The past is only known from this time on, in milliseconds since 1970.
    Forgotten(u64),
    /// The disk failed. Memory and disk may differ from now on, so the database should be
    /// opened again.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unknown(k) => write!(f, "there is no item {k}"),
            Error::BadKey(k) => write!(f, "keys have 1 to 1024 bytes and no @: {k:?}"),
            Error::BasedOnReplaced(k) => write!(f, "{k} would be based on what it replaces"),
            Error::Replaced(k) => write!(f, "{k} has been replaced by a newer version"),
            Error::TooLong => write!(f, "content can have at most 1 MiB, and a group 1 GiB"),
            Error::Twice(k) => write!(f, "a group can give {k} new content only once"),
            Error::Full => write!(f, "the database is full"),
            Error::Forgotten(ms) => {
                write!(f, "history is only kept from {} on", time::format(*ms))
            }
            Error::Io(e) => write!(f, "{e}"),
        }
    }
}
impl std::error::Error for Error {}
impl From<Full> for Error {
    fn from(_: Full) -> Self {
        Error::Full
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

#[derive(Clone, Copy)]
struct Key {
    /// Where the name is, after two bytes with its length. The highest bit tells that it was erased.
    at: u64,
    /// All that are kept, the current one last. Their numbers have no gaps.
    versions: List,
}
const ERASED: u64 = 1 << 63;
impl Key {
    fn erased(&self) -> bool {
        self.at & ERASED != 0
    }
}

/// One version of an item.
#[derive(Clone, Copy)]
struct Version {
    key: u32,
    /// Zero as long as the item is only expected.
    number: u32,
    len: u32,
    hash: u32,
    /// Where the content is in the log.
    at: u64,
}

/// What a call of [`Db::add`] did.
#[derive(Debug, PartialEq, Eq)]
pub struct Added {
    /// The version that the item now has.
    pub item: String,
    /// What became void, because a version was replaced.
    pub void: Vec<String>,
    /// What became valid.
    pub valid: Vec<String>,
}

/// One of the changes of a [`group`](Db::group). See the methods of [`Db`] with the same names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change<'a> {
    /// Adds an item, or another basis for it.
    Add {
        /// The key of the item.
        key: &'a str,
        /// Its content, if that is new.
        value: Option<&'a [u8]>,
        /// What it is based on. A source has none.
        inputs: Vec<&'a str>,
    },
    /// Creates an item that has no basis yet.
    Expect(&'a str),
    /// Removes items.
    Remove(Vec<&'a str>),
    /// Takes back the removal of items.
    Restore(Vec<&'a str>),
}

/// What a [`group`](Db::group) did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Grouped {
    /// The version that each added item now has, in the order of the additions.
    pub items: Vec<String>,
    /// What became void.
    pub void: Vec<String>,
    /// What became valid.
    pub valid: Vec<String>,
}

/// The same as [`Change`], with items as numbers.
enum Step<'a> {
    Add {
        key: &'a [u8],
        content: Content,
        inputs: Vec<u32>,
        value: &'a [u8],
        /// Where the content is in the log.
        at: u64,
    },
    Expect(&'a [u8]),
    Remove(Vec<u32>),
    Restore(Vec<u32>),
}

#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Removed,
    Replaced,
    Restored,
}

/// A group that is being put together. Its new versions exist already, but nothing has happened to
/// them.
struct Group<'a> {
    /// How many versions, keys and bytes of names there were before.
    before: (usize, usize, usize),
    /// Versions that were filled, as they were.
    filled: Vec<(u32, Version)>,
    /// New content.
    given: HashMap<u32, &'a [u8]>,
    /// What happens to items in the end, and these in order.
    fates: HashMap<u32, Fate>,
    order: Vec<u32>,
    new: Vec<(u32, Vec<u32>)>,
    items: Vec<u32>,
}

/// What a group did, with items as numbers.
#[derive(Default)]
pub(crate) struct DoneGroup {
    pub items: Vec<u32>,
    pub void: Vec<u32>,
    pub valid: Vec<u32>,
}

/// A database. Dropping it loses nothing that [`sync`](Self::sync) has saved.
///
/// Times are in milliseconds since 1970. Methods that take `Option<u64>` as a time answer for
/// that time, or for now. What happened during a millisecond counts as if it was at its start.
pub struct Db {
    graph: Graph,
    names: Vec<u8>,
    keys: Vec<Key>,
    versions: Vec<Version>,
    of: Lists,
    known: Table,
    log: Log,
    /// The past is known after this time of the graph.
    cut: u64,
    fixed: Option<u64>,
    /// The marks in the log, and where each begins. Whoever starts to write first puts a new one there,
    /// so that logs can be compared. Lean: `one_mark_is_enough_in_bytes`.
    marks: Marks,
    /// Grows with each mark. Of two logs with the same leaders, the one with the higher rank, and then
    /// the longer one, has all that the other one confirmed. Lean: `furthest_has_all`.
    rank: u64,
    /// The marks of the log that the last compaction replaced, and where that log ended.
    before: (u64, Marks),
    /// Whether the last mark is from this process, which has written all that follows.
    own: bool,
    /// Changes when items get other numbers.
    pub(crate) generation: u64,
}

const NONE: u32 = u32::MAX;

/// A number that nobody else has.
pub(crate) type Mark = u128;
type Marks = Vec<(Mark, u64)>;
/// How many marks of a replaced log are kept.
const MARKS: usize = 1000;

/// A promotion counts more than any number of starts, so that an old leader that starts again does not
/// get ahead of the new one.
const PROMOTION: u64 = 1_000_000_000;

/// A random number, from the keys that the standard library takes from the operating system.
pub(crate) fn random() -> u128 {
    use std::hash::{BuildHasher, RandomState};
    let one = || RandomState::new().hash_one(std::process::id()) as u128;
    one() << 64 | one()
}

/// How the log of a follower relates to the one here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Relation {
    /// It is the beginning of this one.
    Beginning,
    /// This one has all that is in it, but was compacted since.
    Older,
    /// It can have changes that are not here.
    Unknown,
}

/// The last mark that begins before `end`. Another log can end in the middle of a mark here, and then
/// the two differ. Lean: `end_of_a_mark_is_not_enough`.
fn last_mark(marks: &Marks, end: u64) -> Option<Mark> {
    marks.iter().rev().find(|m| m.1 <= end).map(|m| m.0)
}

/// The first byte of each kind of entry in the log. The time of the change follows. Entries
/// for snapshots come at the start of a compacted log.
mod entry {
    pub const ADD: u8 = 1;
    pub const REMOVE: u8 = 2;
    pub const RESTORE: u8 = 3;
    pub const EXPECT: u8 = 4;
    pub const ERASE: u8 = 5;
    /// Several of the first four in one.
    pub const GROUP: u8 = 6;
    /// Comes before all that a process writes. Has no time.
    pub const MARK: u8 = 7;
    pub const KEY: u8 = 16;
    pub const VERSION: u8 = 17;
    pub const SET: u8 = 18;
    pub const BASES: u8 = 19;
    pub const END: u8 = 20;
}

/// A change, as a user puts it.
pub(crate) enum Command<'a> {
    Add { key: &'a str, value: Option<&'a [u8]>, inputs: Vec<&'a str> },
    Remove { items: Vec<&'a str>, dry: bool },
    Restore { items: Vec<&'a str> },
    Erase { key: &'a str },
}

/// The same, with items as numbers.
#[derive(Clone, PartialEq)]
pub(crate) enum Task {
    /// `old` is the current version, if there is one.
    Add {
        content: Content,
        old: Option<u32>,
        inputs: Vec<u32>,
    },
    Remove {
        items: Vec<u32>,
        dry: bool,
    },
    Restore {
        items: Vec<u32>,
    },
    Erase {
        key: u32,
        items: Vec<u32>,
    },
}

/// What a change did. The item is for `Add`.
pub(crate) struct Done {
    pub item: Option<u32>,
    pub void: Vec<u32>,
    pub valid: Vec<u32>,
}

/// What `ADD` does with content.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Content {
    /// The current version already has it, or none was given.
    Same = 0,
    /// It makes a new version.
    New = 1,
    /// It belongs to the version that was expected.
    Fill = 2,
}

fn hash(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ bytes.len() as u64;
    for chunk in bytes.chunks(8) {
        let mut word = [0; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        h = (h ^ u64::from_le_bytes(word)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h ^= h >> 32;
    }
    h
}

fn check_key(key: &str) -> Result<(), Error> {
    if key.is_empty() || key.len() > 1024 || key.contains('@') {
        return Err(Error::BadKey(key.into()));
    }
    Ok(())
}

/// Reads numbers from an entry.
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (a, b) = self.0.split_at_checked(n).ok_or("entry too short")?;
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn u128(&mut self) -> Result<u128, String> {
        Ok((self.u64()? as u128) << 64 | self.u64()? as u128)
    }
    fn list(&mut self) -> Result<Vec<u32>, String> {
        (0..self.u32()?).map(|_| self.u32()).collect()
    }
}

/// Writes numbers to an entry.
struct Entry(Vec<u8>);
impl Entry {
    fn new(kind: u8) -> Entry {
        Entry(vec![kind])
    }
    fn u8(mut self, n: u8) -> Self {
        self.0.push(n);
        self
    }
    fn u32(mut self, n: u32) -> Self {
        self.0.extend(n.to_le_bytes());
        self
    }
    fn u64(mut self, n: u64) -> Self {
        self.0.extend(n.to_le_bytes());
        self
    }
    fn u128(self, n: u128) -> Self {
        self.u64((n >> 64) as u64).u64(n as u64)
    }
    fn list(self, l: &[u32]) -> Self {
        l.iter().fold(self.u32(l.len() as u32), |e, &n| e.u32(n))
    }
    fn bytes(mut self, b: &[u8]) -> Self {
        self.0.extend(b);
        self
    }
}

impl Db {
    fn empty(log: Log) -> Db {
        Db {
            graph: Graph::default(),
            names: Vec::new(),
            keys: Vec::new(),
            versions: Vec::new(),
            of: Lists::default(),
            known: Table::new(),
            log,
            cut: 0,
            fixed: None,
            marks: Vec::new(),
            rank: 0,
            before: (0, Vec::new()),
            own: false,
            generation: 0,
        }
    }

    /// A database that is not saved.
    pub fn in_memory() -> Db {
        Db::empty(Log::in_memory())
    }

    /// Opens the database in a directory, or creates it.
    pub fn open(dir: impl AsRef<Path>) -> io::Result<Db> {
        let mut db = Db::in_memory();
        let log = Log::open(dir.as_ref(), |at, entry| db.replay(at, entry))?;
        db.log = log;
        Ok(db)
    }

    #[doc(hidden)]
    pub fn set_time(&mut self, ms: u64) {
        self.fixed = Some(ms);
    }

    fn now(&self) -> u64 {
        self.fixed.unwrap_or_else(time::now).max(Graph::ms(self.graph.clock()))
    }

    fn replay<'a>(&mut self, at: u64, bytes: &'a [u8]) -> Result<(), String> {
        let all = bytes.len();
        let mut r = Reader(bytes);
        let kind = r.u8()?;
        if kind >= entry::KEY {
            return self.load(kind, at + bytes.len() as u64, r);
        }
        if kind == entry::MARK {
            self.marks.push((r.u128()?, at));
            self.rank = r.u64()?;
            let end = r.u64()?;
            if end > 0 {
                let old = (0..r.u32()?).map(|_| Ok((r.u128()?, r.u64()?)));
                self.before = (end, old.collect::<Result<_, String>>()?);
            }
            return Ok(());
        }
        self.graph.begin(r.u64()?);
        let known =
            |db: &Db, xs: Vec<u32>| match xs.iter().all(|&x| (x as usize) < db.versions.len()) {
                true => Ok(xs),
                false => Err("unknown item".to_string()),
            };
        let content = |n: u8| match n {
            0 => Ok(Content::Same),
            1 => Ok(Content::New),
            2 => Ok(Content::Fill),
            _ => Err("unknown kind of content".to_string()),
        };
        match kind {
            entry::ADD => {
                let content = content(r.u8()?)?;
                let inputs = r.list()?;
                let inputs = known(self, inputs)?;
                let key_len = r.u32()? as usize;
                let key = r.take(key_len)?;
                if content != Content::New && self.key(key).is_none() {
                    return Err("unknown key".into());
                }
                let value_at = at + (bytes.len() - r.0.len()) as u64;
                let old = self.key(key).map(|k| self.current(k));
                let task = Task::Add { content, old, inputs };
                let request = self.request(&task).map_err(|e| e.to_string())?;
                self.graph.update(&request);
                self.apply_add(key, &task, r.0, value_at).map_err(|e| e.to_string())?;
            }
            entry::EXPECT => drop(self.new_version(r.0).map_err(|e| e.to_string())?),
            entry::REMOVE => {
                let xs = r.list()?;
                let xs = known(self, xs)?;
                self.graph.update(&Request { take: xs.into(), ..Request::default() });
            }
            entry::RESTORE => {
                let xs = r.list()?;
                let xs = known(self, xs)?;
                self.graph.update(&Request { back: xs.into(), ..Request::default() });
            }
            entry::ERASE => {
                let k = r.u32()?;
                if k as usize >= self.keys.len() {
                    return Err("unknown key".into());
                }
                let take = self.all_versions(k).to_vec();
                self.graph.update(&Request { take: take.into(), ..Request::default() });
                self.apply_erase(k);
            }
            entry::GROUP => {
                let mut group = self.new_group();
                for _ in 0..r.u32()? {
                    let list = |r: &mut Reader, db: &Db| r.list().and_then(|xs| known(db, xs));
                    let bytes = |r: &mut Reader<'a>| r.u32().and_then(|n| r.take(n as usize));
                    let step = match r.u8()? {
                        entry::ADD => {
                            let content = content(r.u8()?)?;
                            let (inputs, key) = (list(&mut r, self)?, bytes(&mut r)?);
                            if content != Content::New && self.key(key).is_none() {
                                return Err("unknown key".into());
                            }
                            let value = bytes(&mut r)?;
                            let at = at + (all - r.0.len() - value.len()) as u64;
                            Step::Add { key, content, inputs, value, at }
                        }
                        entry::EXPECT => Step::Expect(bytes(&mut r)?),
                        entry::REMOVE => Step::Remove(list(&mut r, self)?),
                        entry::RESTORE => Step::Restore(list(&mut r, self)?),
                        _ => return Err("unknown kind of change".into()),
                    };
                    self.stage(&mut group, step).map_err(|e| e.to_string())?;
                }
                self.commit(group).map_err(|e| e.to_string())?;
            }
            _ => return Err("unknown kind of entry".into()),
        }
        Ok(())
    }

    fn name(&self, k: u32) -> &[u8] {
        let at = (self.keys[k as usize].at & !ERASED) as usize;
        let len = u16::from_le_bytes([self.names[at], self.names[at + 1]]);
        &self.names[at + 2..][..len as usize]
    }

    fn key(&self, name: &[u8]) -> Option<u32> {
        self.known.get(hash(name) as u32, |k| self.name(k) == name)
    }

    fn all_versions(&self, k: u32) -> &[u32] {
        self.of.get(&self.keys[k as usize].versions)
    }

    fn current(&self, k: u32) -> u32 {
        *self.all_versions(k).last().unwrap()
    }

    fn is_current(&self, x: u32) -> bool {
        self.current(self.versions[x as usize].key) == x
    }

    /// `key` for the version that was current at a time, or `key@2` for a certain one.
    fn find(&self, text: &str, t: u64) -> Result<u32, Error> {
        let unknown = || Error::Unknown(text.into());
        let (name, number) = match text.rsplit_once('@') {
            Some((name, n)) => (name, Some(n.parse::<u32>().map_err(|_| unknown())?)),
            None => (text, None),
        };
        let k = self.key(name.as_bytes()).ok_or_else(unknown)?;
        let all = self.all_versions(k);
        match number {
            Some(n) => {
                let first = self.versions[all[0] as usize].number;
                let i = n.checked_sub(first).ok_or_else(unknown)?;
                all.get(i as usize).copied().ok_or_else(unknown)
            }
            None if t == u64::MAX => Ok(*all.last().unwrap()),
            None => {
                let i = all.partition_point(|&x| self.graph.created(x).is_some_and(|c| c <= t));
                Ok(all[i.checked_sub(1).ok_or_else(unknown)?])
            }
        }
    }

    fn find_all(&self, texts: &[&str]) -> Result<Vec<u32>, Error> {
        texts.iter().map(|t| self.find(t, u64::MAX)).collect()
    }

    /// The time of the graph for a time in milliseconds, or the end of time for now.
    fn at(&self, ms: Option<u64>) -> Result<u64, Error> {
        let Some(ms) = ms else { return Ok(u64::MAX) };
        let t = self.graph.time(ms);
        if t < self.cut {
            return Err(Error::Forgotten(Graph::ms(self.cut) + 1));
        }
        Ok(t)
    }

    /// The key and version of an item, as in `key@2`.
    pub(crate) fn text(&self, x: u32) -> String {
        let v = &self.versions[x as usize];
        if self.keys[v.key as usize].erased() {
            return format!("(erased)@{}", v.number);
        }
        format!("{}@{}", String::from_utf8_lossy(self.name(v.key)), v.number)
    }

    /// Writes the texts of items as an array of the protocol.
    pub(crate) fn reply(&self, out: &mut Vec<u8>, xs: &[u32]) {
        array(out, xs.len());
        self.reply_part(out, xs);
    }

    /// The same, without the head of the array.
    pub(crate) fn reply_part(&self, out: &mut Vec<u8>, xs: &[u32]) {
        for &x in xs {
            let v = &self.versions[x as usize];
            let key = &self.keys[v.key as usize];
            let name = if key.erased() { b"(erased)" } else { self.name(v.key) };
            let len = name.len() + 2 + v.number.checked_ilog10().unwrap_or(0) as usize;
            out.push(b'$');
            digits(out, len as i128);
            out.extend(b"\r\n");
            out.extend(name);
            out.push(b'@');
            digits(out, v.number as i128);
            out.extend(b"\r\n");
        }
    }

    fn texts(&self, xs: &[u32]) -> Vec<String> {
        xs.iter().map(|&x| self.text(x)).collect()
    }

    /// Finds the items of a command. Changes nothing.
    pub(crate) fn resolve(&self, command: &Command) -> Result<Task, Error> {
        Ok(match command {
            Command::Add { key, value, inputs } => {
                check_key(key)?;
                if value.is_some_and(|v| v.len() > 1 << 20) {
                    return Err(Error::TooLong);
                }
                let inputs = self.find_all(inputs)?;
                let old = self.key(key.as_bytes()).map(|k| self.current(k));
                if old.is_some_and(|x| inputs.contains(&x)) {
                    return Err(Error::BasedOnReplaced(key.to_string()));
                }
                Task::Add { content: self.compare(old, *value)?, old, inputs }
            }
            Command::Remove { items, dry } => {
                let mut items = self.find_all(items)?;
                // There is nothing to remove of an item that is only expected.
                items.retain(|&x| self.versions[x as usize].number > 0);
                items.sort_unstable();
                items.dedup();
                Task::Remove { items, dry: *dry }
            }
            Command::Restore { items } => {
                let items = self.find_all(items)?;
                if let Some(&x) = items.iter().find(|&&x| !self.is_current(x)) {
                    return Err(Error::Replaced(self.text(x)));
                }
                Task::Restore { items }
            }
            Command::Erase { key } => {
                let k = self.key(key.as_bytes()).ok_or_else(|| Error::Unknown(key.to_string()))?;
                Task::Erase { key: k, items: self.all_versions(k).to_vec() }
            }
        })
    }

    /// Whether content is new for an item whose current version is `old`.
    fn compare(&self, old: Option<u32>, value: Option<&[u8]>) -> io::Result<Content> {
        let Some(x) = old else { return Ok(Content::New) };
        let old = self.versions[x as usize];
        Ok(match value {
            _ if old.number == 0 => Content::Fill,
            // Different content can have the same hash.
            Some(v)
                if old.len != v.len() as u32
                    || old.hash != hash(v) as u32
                    || self.log.read(old.at, v.len())? != v =>
            {
                Content::New
            }
            _ => Content::Same,
        })
    }

    /// What a task asks of the graph. Makes sure that there is room for all of it.
    pub(crate) fn request<'a>(&mut self, task: &'a Task) -> Result<Request<'a>, Error> {
        let none = Request::default();
        self.graph.has_room(0)?;
        Ok(match task {
            Task::Remove { items, .. } | Task::Erase { items, .. } => {
                Request { take: items.into(), ..none }
            }
            Task::Restore { items } => Request { back: items.into(), ..none },
            Task::Add { content: Content::New, old, inputs } => {
                // The new version comes once the old one is gone.
                self.graph.has_room(4 * inputs.len() + 4)?;
                self.graph.has_numbers()?;
                Request {
                    take: old.iter().copied().collect::<Vec<_>>().into(),
                    replaced: old.is_some() as usize,
                    ..none
                }
            }
            Task::Add { old, inputs, .. } => {
                let x = old.unwrap();
                let basis = match inputs.is_empty() {
                    true => SOURCE,
                    false => self.graph.basis(x, &mut inputs.clone())?,
                };
                Request { new: vec![(x, basis)].into(), back: vec![x].into(), ..none }
            }
        })
    }

    /// Whether a task has no effect at all.
    fn is_idle(&self, task: &Task) -> bool {
        match task {
            Task::Remove { items, .. } => items.iter().all(|&x| self.graph.is_removed(x)),
            Task::Restore { items } => !items.iter().any(|&x| self.graph.is_removed(x)),
            _ => false,
        }
    }

    /// Does what a command says. If that is too much for one step, this does nothing, and returns
    /// `None`.
    pub(crate) fn try_change(&mut self, command: &Command) -> Result<Option<Done>, Error> {
        self.change_with(command, |graph, request, dry| match dry {
            true => graph.try_dry(request),
            false => graph.try_update(request),
        })
    }

    /// Does what a command says, however long it takes.
    fn change(&mut self, command: &Command) -> Result<Done, Error> {
        let done = self.change_with(command, |graph, request, dry| {
            Some(match dry {
                true => Outcome { void: graph.dry_remove(&request.take), valid: Vec::new() },
                false => graph.update(request),
            })
        })?;
        Ok(done.unwrap())
    }

    fn change_with(
        &mut self,
        command: &Command,
        update: impl FnOnce(&mut Graph, &Request, bool) -> Option<Outcome>,
    ) -> Result<Option<Done>, Error> {
        let task = self.resolve(command)?;
        if self.is_idle(&task) {
            return Ok(Some(Done { item: None, void: Vec::new(), valid: Vec::new() }));
        }
        let request = self.request(&task)?;
        let dry = matches!(task, Task::Remove { dry: true, .. });
        if !dry {
            self.begin();
        }
        let Some(out) = update(&mut self.graph, &request, dry) else { return Ok(None) };
        let item = if dry { None } else { self.finish(command, &task)? };
        Ok(Some(self.done(item, &task, out)))
    }

    /// Starts an update at the present time.
    pub(crate) fn begin(&mut self) {
        if !self.own && self.log.file.is_some() {
            self.start_rank(self.rank + 1);
        }
        let now = self.now();
        self.graph.begin(now);
    }

    /// Puts a new mark into the log.
    fn start_rank(&mut self, rank: u64) {
        let mark = random();
        self.marks.push((mark, self.log.next()));
        self.log.append(&Entry::new(entry::MARK).u128(mark).u64(rank).u64(0).0);
        (self.rank, self.own) = (rank, true);
    }

    /// This database no longer follows another one.
    pub(crate) fn promote(&mut self) -> io::Result<()> {
        self.log.note_promotion()?;
        self.start_rank((self.rank / PROMOTION + 1) * PROMOTION);
        Ok(())
    }

    /// The mark in an entry, if it is one.
    pub(crate) fn mark(entry: &[u8]) -> Option<Mark> {
        let mut r = Reader(entry);
        (r.u8() == Ok(entry::MARK)).then(|| r.u128().ok())?
    }

    /// The last mark and the end of the log.
    pub(crate) fn place(&self) -> (Option<Mark>, u64) {
        (self.marks.last().map(|m| m.0), self.log.size())
    }

    /// Compares a log with that last mark and that end with this one.
    pub(crate) fn relation(&self, mark: Option<Mark>, end: u64) -> Relation {
        let (old_end, old) = &self.before;
        if mark.is_some() && end <= self.log.size() && last_mark(&self.marks, end) == mark {
            Relation::Beginning
        } else if mark.is_some() && end <= *old_end && last_mark(old, end) == mark {
            Relation::Older
        } else {
            Relation::Unknown
        }
    }

    /// Does what an entry of the log of another server says, and logs the same.
    pub(crate) fn follow(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.own = false;
        self.replay(self.log.next(), bytes)?;
        self.log.append(bytes);
        Ok(())
    }

    /// An empty database, whose log can [take over](Self::take_over) from the one here.
    pub(crate) fn successor(&self) -> io::Result<Db> {
        let log = self.log.successor()?;
        Ok(Db { fixed: self.fixed, generation: self.generation + 1, ..Db::empty(log) })
    }

    /// Keeps the log under another name.
    pub(crate) fn keep_log(&self, name: &str) -> io::Result<()> {
        self.log.keep(name)
    }

    pub(crate) fn write_if_long(&mut self) -> io::Result<()> {
        self.log.write_if_long()
    }

    /// What to tell the user.
    pub(crate) fn done(&self, item: Option<u32>, task: &Task, out: Outcome) -> Done {
        let Outcome { void, mut valid } = out;
        if let (Task::Add { content: Content::New, .. }, Some(x)) = (task, item) {
            valid.extend(Some(x).filter(|&x| self.graph.is_valid(x)));
        }
        Done { item, void, valid }
    }

    /// Does the rest of a change after its [`request`](Self::request) has taken effect, and logs it.
    pub(crate) fn finish(&mut self, command: &Command, task: &Task) -> Result<Option<u32>, Error> {
        let now = self.graph.started();
        let mut item = None;
        match (command, task) {
            (Command::Add { key, value, .. }, Task::Add { content, inputs, .. }) => {
                let value = if *content == Content::Same { None } else { *value };
                let value = value.unwrap_or_default();
                let entry = Entry::new(entry::ADD).u64(now).u8(*content as u8).list(inputs);
                let entry = entry.u32(key.len() as u32).bytes(key.as_bytes());
                let value_at = self.log.next() + entry.0.len() as u64;
                item = Some(self.apply_add(key.as_bytes(), task, value, value_at)?);
                self.log.append(&entry.bytes(value).0);
            }
            (_, Task::Remove { items, .. }) => self.save_items(entry::REMOVE, now, items),
            (_, Task::Restore { items }) => self.save_items(entry::RESTORE, now, items),
            (_, Task::Erase { key, .. }) => {
                self.apply_erase(*key);
                self.log.append(&Entry::new(entry::ERASE).u64(now).u32(*key).0);
            }
            (_, Task::Add { .. }) => unreachable!(),
        }
        Ok(item)
    }

    /// Adds an item, or another basis for it. Without `inputs`, it is a source. If there is
    /// a `value` that differs from the current content, this makes a new version, which
    /// replaces the old one. An item that was removed comes back.
    pub fn add(
        &mut self,
        key: &str,
        value: Option<&[u8]>,
        inputs: &[&str],
    ) -> Result<Added, Error> {
        let done = self.change(&Command::Add { key, value, inputs: inputs.into() })?;
        Ok(Added {
            item: self.text(done.item.unwrap()),
            void: self.texts(&done.void),
            valid: self.texts(&done.valid),
        })
    }

    /// Makes many changes as one. Later ones build on earlier ones, but nobody sees only a part of
    /// them, also not after a crash. If one of them fails, none is made. An item that has a basis in
    /// the end is not void in between. Lean: `group_is_exact`.
    ///
    /// ```
    /// use cinderblock::{Change, Db};
    ///
    /// let mut db = Db::in_memory();
    /// db.add("old-scan", None, &[])?;
    /// db.add("report", None, &["old-scan"])?;
    /// let done = db.group(&[
    ///     Change::Remove(vec!["old-scan"]),
    ///     Change::Add { key: "new-scan", value: None, inputs: vec![] },
    ///     Change::Add { key: "report", value: None, inputs: vec!["new-scan"] },
    /// ])?;
    /// // The report was never void.
    /// assert_eq!((done.void, done.valid), (vec!["old-scan@1".into()], vec!["new-scan@1".into()]));
    /// # Ok::<(), cinderblock::Error>(())
    /// ```
    pub fn group(&mut self, changes: &[Change]) -> Result<Grouped, Error> {
        let done = self.make_group(changes)?;
        let [items, void, valid] = [&done.items, &done.void, &done.valid].map(|l| self.texts(l));
        Ok(Grouped { items, void, valid })
    }

    pub(crate) fn make_group(&mut self, changes: &[Change]) -> Result<DoneGroup, Error> {
        if changes.is_empty() {
            return Ok(DoneGroup::default());
        }
        self.begin();
        let mut entry =
            Entry::new(entry::GROUP).u64(self.graph.started()).u32(changes.len() as u32);
        let mut group = self.new_group();
        for change in changes {
            let step = self.step(&group, change, &mut entry);
            if let Err(e) = step.and_then(|step| self.stage(&mut group, step)) {
                self.abandon(group);
                return Err(e);
            }
            if entry.0.len() > 1 << 30 {
                self.abandon(group);
                return Err(Error::TooLong);
            }
        }
        let done = self.commit(group)?;
        self.log.append(&entry.0);
        Ok(done)
    }

    /// Finds the items of a change, given what comes before it, and writes it to the entry.
    fn step<'a>(
        &self,
        group: &Group,
        change: &Change<'a>,
        entry: &mut Entry,
    ) -> Result<Step<'a>, Error> {
        let mut write = |kind: u8, f: &dyn Fn(Entry) -> Entry| {
            let e = Entry(std::mem::take(&mut entry.0)).u8(kind);
            *entry = f(e);
            self.log.next() + entry.0.len() as u64
        };
        Ok(match change {
            Change::Add { key, value, inputs } => {
                check_key(key)?;
                if value.is_some_and(|v| v.len() > 1 << 20) {
                    return Err(Error::TooLong);
                }
                let inputs = self.find_all(inputs)?;
                let old = self.key(key.as_bytes()).map(|k| self.current(k));
                if old.is_some_and(|x| inputs.contains(&x)) {
                    return Err(Error::BasedOnReplaced(key.to_string()));
                }
                let content = match old.and_then(|x| group.given.get(&x)) {
                    None => self.compare(old, *value)?,
                    Some(given) if value.is_none_or(|v| v == *given) => Content::Same,
                    Some(_) => return Err(Error::Twice(key.to_string())),
                };
                let value = match content {
                    Content::Same => &[],
                    _ => value.unwrap_or_default(),
                };
                let end = write(entry::ADD, &|e| {
                    let e = e.u8(content as u8).list(&inputs).u32(key.len() as u32);
                    e.bytes(key.as_bytes()).u32(value.len() as u32).bytes(value)
                });
                let at = end - value.len() as u64;
                Step::Add { key: key.as_bytes(), content, inputs, value, at }
            }
            Change::Expect(key) => {
                check_key(key)?;
                write(entry::EXPECT, &|e| e.u32(key.len() as u32).bytes(key.as_bytes()));
                Step::Expect(key.as_bytes())
            }
            Change::Remove(items) => {
                let mut items = self.find_all(items)?;
                items.retain(|&x| self.versions[x as usize].number > 0);
                write(entry::REMOVE, &|e| e.list(&items));
                Step::Remove(items)
            }
            Change::Restore(items) => {
                let items = self.find_all(items)?;
                if let Some(&x) = items.iter().find(|&&x| !self.is_current(x)) {
                    return Err(Error::Replaced(self.text(x)));
                }
                write(entry::RESTORE, &|e| e.list(&items));
                Step::Restore(items)
            }
        })
    }

    fn new_group<'a>(&self) -> Group<'a> {
        Group {
            before: (self.versions.len(), self.keys.len(), self.names.len()),
            filled: Vec::new(),
            given: HashMap::new(),
            fates: HashMap::new(),
            order: Vec::new(),
            new: Vec::new(),
            items: Vec::new(),
        }
    }

    /// Adds a step to a group. Changes the versions and keys, but not what is valid.
    fn stage<'a>(&mut self, group: &mut Group<'a>, step: Step<'a>) -> Result<(), Error> {
        let mut fate = |x: u32, fate: Fate| {
            if group.fates.insert(x, fate).is_none() {
                group.order.push(x);
            }
        };
        match step {
            Step::Add { key, content, inputs, value, at } => {
                let old = self.key(key).map(|k| self.current(k));
                let x = match old {
                    Some(x) if content != Content::New => {
                        fate(x, Fate::Restored);
                        x
                    }
                    _ => {
                        old.into_iter().for_each(|x| fate(x, Fate::Replaced));
                        self.new_version(key)?
                    }
                };
                if content != Content::Same {
                    let version = &mut self.versions[x as usize];
                    if content == Content::Fill {
                        group.filled.push((x, *version));
                    }
                    version.number += 1;
                    let hash = hash(value) as u32;
                    (version.len, version.at, version.hash) = (value.len() as u32, at, hash);
                    group.given.insert(x, value);
                }
                group.new.push((x, inputs));
                group.items.push(x);
            }
            Step::Expect(key) => {
                if self.key(key).is_none() {
                    self.new_version(key)?;
                }
            }
            Step::Remove(items) => items.into_iter().for_each(|x| fate(x, Fate::Removed)),
            Step::Restore(items) => items.into_iter().for_each(|x| fate(x, Fate::Restored)),
        }
        Ok(())
    }

    /// Lets a group take effect. If there is no room for it, nothing changes.
    fn commit(&mut self, group: Group) -> Result<DoneGroup, Error> {
        if let Err(e) = self.graph.has_room_for(&group.new) {
            self.abandon(group);
            return Err(e.into());
        }
        let with = |fate: Fate| -> Vec<u32> {
            group.order.iter().copied().filter(|x| group.fates[x] == fate).collect()
        };
        let (mut take, back) = (with(Fate::Removed), with(Fate::Restored));
        let removed = take.len();
        take.extend(with(Fate::Replaced));
        let out = self.graph.group_with(&take, take.len() - removed, &back, &group.new)?;
        Ok(DoneGroup { items: group.items, void: out.void, valid: out.valid })
    }

    /// Puts everything back as it was before a group.
    fn abandon(&mut self, group: Group) {
        let (versions, keys, names) = group.before;
        while self.versions.len() > versions {
            let k = self.versions.pop().unwrap().key as usize;
            self.of.pop(&mut self.keys[k].versions);
            self.graph.drop_item();
        }
        for k in (keys..self.keys.len()).rev() {
            let hash = hash(self.name(k as u32)) as u32;
            self.known.remove(hash, |other| other == k as u32);
        }
        self.keys.truncate(keys);
        self.names.truncate(names);
        for (x, version) in group.filled.into_iter().filter(|f| (f.0 as usize) < versions) {
            self.versions[x as usize] = version;
        }
    }

    /// The part of an addition that is not in its [`request`](Self::request). Returns the item.
    fn apply_add(&mut self, name: &[u8], task: &Task, value: &[u8], at: u64) -> Result<u32, Error> {
        let Task::Add { content, old, inputs } = task else { unreachable!() };
        let x = match old {
            Some(x) if *content != Content::New => *x,
            _ => self.new_version(name)?,
        };
        if *content != Content::Same {
            let version = &mut self.versions[x as usize];
            version.number += 1;
            (version.len, version.at, version.hash) = (value.len() as u32, at, hash(value) as u32);
        }
        if *content == Content::New {
            // Nothing is based on it yet, so this is a small update.
            if inputs.is_empty() {
                self.graph.add_source(x)?;
            } else {
                self.graph.add_basis(x, &mut inputs.clone())?;
            }
        }
        Ok(x)
    }

    /// A version without content. The first has number 0, others that of the one before.
    fn new_version(&mut self, name: &[u8]) -> Result<u32, Error> {
        let known = self.key(name);
        let x = self.graph.add_item()?;
        let k = known.unwrap_or_else(|| self.new_key(name, false));
        let versions = &mut self.keys[k as usize].versions;
        let number = match versions.len() {
            0 => 0,
            n => self.versions[self.of.at(*versions, n - 1) as usize].number,
        };
        self.of.push(versions, x);
        self.versions.push(Version { key: k, number, len: 0, at: 0, hash: hash(b"") as u32 });
        Ok(x)
    }

    fn new_key(&mut self, name: &[u8], erased: bool) -> u32 {
        let k = self.keys.len() as u32;
        let at = self.names.len() as u64 | if erased { ERASED } else { 0 };
        self.names.extend((name.len() as u16).to_le_bytes());
        self.names.extend(name);
        self.keys.push(Key { at, versions: List::default() });
        if !erased {
            self.known.insert(hash(name) as u32, k);
        }
        k
    }

    /// Creates an item that has no basis yet, so that others can already be based on it. It
    /// is void until it is added. Returns whether it is new.
    pub fn expect(&mut self, key: &str) -> Result<bool, Error> {
        check_key(key)?;
        if self.key(key.as_bytes()).is_some() {
            return Ok(false);
        }
        self.begin();
        let now = self.graph.started();
        self.new_version(key.as_bytes())?;
        let entry = Entry::new(entry::EXPECT).u64(now);
        self.log.append(&entry.bytes(key.as_bytes()).0);
        Ok(true)
    }

    fn save_items(&mut self, kind: u8, now: u64, items: &[u32]) {
        self.log.append(&Entry::new(kind).u64(now).list(items).0);
    }

    /// Removes items, all at once. Returns everything that became void, including them.
    /// If `dry`, nothing changes.
    pub fn remove(&mut self, items: &[&str], dry: bool) -> Result<Vec<String>, Error> {
        let done = self.change(&Command::Remove { items: items.into(), dry })?;
        Ok(self.texts(&done.void))
    }

    /// The same, but returns only how many became void.
    pub fn remove_count(&mut self, items: &[&str], dry: bool) -> Result<usize, Error> {
        Ok(self.change(&Command::Remove { items: items.into(), dry })?.void.len())
    }

    /// Takes back the removal of items. Returns everything that became valid.
    pub fn restore(&mut self, items: &[&str]) -> Result<Vec<String>, Error> {
        let done = self.change(&Command::Restore { items: items.into() })?;
        Ok(self.texts(&done.valid))
    }

    /// Removes all versions of an item for good. Key and content can no longer be read, and
    /// the next [`compact`](Self::compact) deletes them from the disk. Returns everything
    /// that became void.
    pub fn erase(&mut self, key: &str) -> Result<Vec<String>, Error> {
        let done = self.change(&Command::Erase { key })?;
        Ok(self.texts(&done.void))
    }

    /// The part of an erasure that is not in its [`request`](Self::request).
    fn apply_erase(&mut self, k: u32) {
        if !self.keys[k as usize].erased() {
            let name = self.name(k).to_vec();
            self.known.remove(hash(&name) as u32, |other| other == k);
            let at = &mut self.keys[k as usize].at;
            self.names[*at as usize + 2..][..name.len()].fill(0);
            *at |= ERASED;
        }
        for x in self.all_versions(k).to_vec() {
            self.versions[x as usize].len = 0;
        }
    }

    /// Whether an item is or was valid. `None` if there is or was no such item.
    pub fn is_valid(&self, item: &str, at: Option<u64>) -> Result<Option<bool>, Error> {
        let t = self.at(at)?;
        let Ok(x) = self.find(item, t) else { return Ok(None) };
        Ok(Some(if at.is_none() { self.graph.is_valid(x) } else { self.graph.valid_at(x, t) }))
    }

    /// The content of an item, valid or not. `None` if there is or was no such item.
    pub fn get(&self, item: &str, at: Option<u64>) -> Result<Option<Vec<u8>>, Error> {
        let Ok(x) = self.find(item, self.at(at)?) else { return Ok(None) };
        let v = &self.versions[x as usize];
        Ok(Some(if v.len == 0 { Vec::new() } else { self.log.read(v.at, v.len as usize)? }))
    }

    /// The items that are directly based on an item.
    pub fn uses(&self, item: &str) -> Result<Vec<String>, Error> {
        let mut users = self.users(item)?;
        users.sort_unstable();
        users.dedup();
        Ok(self.texts(&users))
    }

    /// The same as numbers, in no order, and maybe with repetitions.
    pub(crate) fn users(&self, item: &str) -> Result<Vec<u32>, Error> {
        Ok(self.graph.users(self.find(item, u64::MAX)?).collect())
    }

    /// Whether a removed version was replaced by a newer one at the time.
    fn was_replaced(&self, x: u32, t: u64) -> bool {
        if self.graph.replaced(x).is_some_and(|r| r <= t) {
            return true;
        }
        let all = self.all_versions(self.versions[x as usize].key);
        let next = all.partition_point(|&y| y <= x);
        all.get(next).and_then(|&y| self.graph.created(y)).is_some_and(|c| c <= t)
    }

    fn state(&self, x: u32, t: u64) -> &'static str {
        let now = self.graph.past(x, t);
        if now.valid {
            "valid"
        } else if self.graph.created(x).is_none_or(|c| c > t) {
            "expected"
        } else if !now.removed {
            "void"
        } else if self.was_replaced(x, t) {
            "replaced"
        } else {
            "removed"
        }
    }

    /// An item and its state. One that is only expected has no version yet.
    fn told(&self, x: u32, t: u64) -> String {
        let state = self.state(x, t);
        let mut text = self.text(x);
        if state == "expected" {
            text.truncate(text.rfind('@').unwrap_or(text.len()));
        }
        format!("{text} is {state}")
    }

    /// What was removed or replaced so that an item became void. Lean: `every_loss_has_a_cause`.
    fn root(&self, mut x: u32, mut t: u64) -> Option<String> {
        while let Some((y, before)) = self.graph.cause(x, t) {
            (x, t) = (y, before);
        }
        let state = if self.keys[self.versions[x as usize].key as usize].erased() {
            "erased"
        } else if self.was_replaced(x, t) {
            "replaced"
        } else {
            "removed"
        };
        self.graph.past(x, t).removed.then(|| format!("{} was {state}", self.text(x)))
    }

    /// Why an item is or was valid or void, as lines of text. For a valid item, these lead
    /// down to sources, for at most `limit` items. For a void one, they say what caused it, and
    /// what each basis lacks.
    pub fn why(&self, item: &str, at: Option<u64>, limit: usize) -> Result<Vec<String>, Error> {
        let t = self.at(at)?;
        let x = self.find(item, t)?;
        let mut out = Vec::new();
        let now = self.graph.past(x, t);
        if !now.valid {
            let state = self.state(x, t);
            let mut line = self.told(x, t);
            let flips = self.graph.events(x).into_iter().rev().filter(|e| e.is_flip());
            if let Some(fell) = flips.into_iter().find(|e| e.time() <= t) {
                line += &format!(" since {}", time::format(Graph::ms(fell.time())));
                if let Some(root) = self.root(x, t).filter(|_| state == "void") {
                    line += &format!(", as {root}");
                }
            }
            out.push(line);
            for basis in self.graph.bases(x).take(if now.removed { 0 } else { now.bases }) {
                let lacks: Vec<String> = basis
                    .iter()
                    .filter(|&&p| !self.graph.valid_at(p, t))
                    .map(|&p| self.told(p, t))
                    .collect();
                out.push(format!("a basis of {} fails: {}", self.text(x), lacks.join(", ")));
            }
            return Ok(out);
        }
        let mut seen = HashSet::from([x]);
        let mut queue = VecDeque::from([x]);
        while let Some(x) = queue.pop_front() {
            if out.len() == limit {
                out.push("...".into());
                break;
            }
            out.push(match self.graph.why(x, t) {
                Some(basis) => {
                    queue.extend(basis.iter().copied().filter(|&p| seen.insert(p)));
                    format!("{} is based on {}", self.text(x), self.texts(basis).join(", "))
                }
                None if self.graph.past(x, t).source => format!("{} is a source", self.text(x)),
                None => format!("{} was based on something that was erased", self.text(x)),
            });
        }
        Ok(out)
    }

    /// What happened to an item since a time, the oldest first, as at most `limit` lines of
    /// text that start with the time. Without a version, this is about all of them.
    pub fn changes(
        &self,
        item: &str,
        since: Option<u64>,
        limit: usize,
    ) -> Result<Vec<String>, Error> {
        let since = match since {
            Some(ms) => self.at(Some(ms.saturating_sub(1)))? + 1,
            None => 0,
        };
        let x = self.find(item, u64::MAX)?;
        let xs = match item.contains('@') {
            true => vec![x],
            false => self.all_versions(self.versions[x as usize].key).to_vec(),
        };
        let mut all: Vec<(Event, u32, usize)> = Vec::new();
        for x in xs {
            let mut bases = 0;
            for e in self.graph.events(x) {
                match e.kind() {
                    Kind::BornBasis | Kind::BornSource => {
                        let first = if e.is_basis() { Kind::Basis } else { Kind::Source };
                        all.push((Event::new(e.time(), first), x, bases));
                        all.push((Event::new(e.time(), Kind::Rose), x, bases));
                    }
                    _ => all.push((e, x, bases)),
                }
                bases += e.is_basis() as usize;
            }
        }
        // A first event of this kind only stands for one that was forgotten.
        let first = |e: Event, x: u32| self.graph.created(x) == Some(e.time());
        all.retain(|&(e, x, _)| match e.kind() {
            Kind::Moved => false,
            Kind::Restored if first(e, x) => false,
            _ => e.time() >= since,
        });
        all.sort_by_key(|e| (e.0.time(), e.1));
        let line = |&(e, x, basis): &(Event, u32, usize)| {
            let what = match e.kind() {
                Kind::Basis => {
                    let inputs = self.graph.bases(x).nth(basis).unwrap_or_default();
                    format!("was based on {}", self.texts(inputs).join(", "))
                }
                Kind::Source => "was added as a source".into(),
                Kind::Replaced => "was replaced".into(),
                Kind::Removed if self.was_replaced(x, e.time()) => "was replaced".into(),
                Kind::Removed => "was removed".into(),
                Kind::Restored => "was restored".into(),
                Kind::Fell => match self.root(x, e.time()) {
                    Some(root) if !self.graph.past(x, e.time()).removed => {
                        format!("became void, as {root}")
                    }
                    _ => "became void".into(),
                },
                _ => "became valid".into(),
            };
            format!("{} {} {what}", time::format(Graph::ms(e.time())), self.text(x))
        };
        Ok(all.iter().take(limit).map(line).collect())
    }

    /// Numbers about the database, as names and values.
    pub fn info(&self) -> Vec<(&'static str, u64)> {
        let meta = self.names.len()
            + self.keys.len() * size_of::<Key>()
            + self.versions.len() * size_of::<Version>()
            + self.of.bytes()
            + self.known.bytes();
        vec![
            ("items", self.keys.len() as u64),
            ("versions", self.versions.len() as u64),
            ("valid", self.graph.valid() as u64),
            ("shared_sets", self.graph.sets() as u64),
            ("graph_bytes", (self.graph.bytes() - self.graph.history_bytes()) as u64),
            ("history_bytes", self.graph.history_bytes() as u64),
            ("name_bytes", meta as u64),
            ("log_rank", self.rank),
            ("log_bytes", self.log.size()),
        ]
    }

    /// Hands all changes to the operating system, so that they survive the end of this
    /// process.
    pub fn write(&mut self) -> io::Result<()> {
        self.log.write()
    }

    /// Saves all changes, so that they survive a power failure.
    pub fn sync(&mut self) -> io::Result<()> {
        self.write()?;
        self.log.file.as_ref().map_or(Ok(()), |file| file.sync_data())
    }

    /// The log, how much was ever written to it, and where it ends.
    pub(crate) fn file(&self) -> (Option<Arc<std::fs::File>>, u64, u64) {
        (self.log.file.clone(), self.log.total, self.log.size())
    }

    /// The graph below the keys. For tests and measurements.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub(crate) fn graph_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }

    /// Makes the log as short as possible, and frees memory. Deletes what was erased. Without
    /// `keep`, the whole past stays. With it, only that of so many milliseconds until now does,
    /// and versions that were replaced and void before are deleted.
    pub fn compact(&mut self, keep: Option<u64>) -> io::Result<()> {
        let new = self.compacted(keep)?;
        new.take_over()?;
        *self = new;
        Ok(())
    }

    pub(crate) fn take_over(&self) -> io::Result<()> {
        self.log.take_over()
    }

    /// The database as it will be after [`compact`](Self::compact), read back from its new log.
    pub(crate) fn compacted(&self, keep: Option<u64>) -> io::Result<Db> {
        let cut = keep.map_or(0, |ms| self.graph.time(self.now().saturating_sub(ms))).max(self.cut);
        let mut log = self.log.successor()?;
        if log.file.is_some() {
            let old = &self.marks[self.marks.len().saturating_sub(MARKS)..];
            let entry =
                Entry::new(entry::MARK).u128(random()).u64(self.rank + 1).u64(self.log.size());
            let entry = entry.u32(old.len() as u32);
            log.append(&old.iter().fold(entry, |e, m| e.u128(m.0).u64(m.1)).0);
        }
        let mut key_ids = vec![NONE; self.keys.len()];
        let mut n = 0;
        for k in (0..self.keys.len()).filter(|&k| !self.keys[k].erased()) {
            log.append(&Entry::new(entry::KEY).bytes(self.name(k as u32)).0);
            key_ids[k] = n;
            n += 1;
        }
        let mut item_ids = vec![NONE; self.versions.len()];
        n = 0;
        for x in (0..self.versions.len() as u32).filter(|&x| self.keeps(&[x], cut)) {
            item_ids[x as usize] = n;
            n += 1;
            let v = &self.versions[x as usize];
            let keeps: Vec<bool> = self.graph.bases(x).map(|b| self.keeps(b, cut)).collect();
            let (flags, place, events) = self.graph.snapshot(x, cut, &keeps);
            let entry = Entry::new(entry::VERSION).u32(key_ids[v.key as usize]).u32(v.number);
            let entry = entry.u8(flags).u64(place).u32(events.len() as u32);
            let entry = events.iter().fold(entry, |e, v| e.u64(v.0));
            log.append(&entry.bytes(&self.log.read(v.at, v.len as usize)?).0);
            log.write_if_long()?;
        }
        let mut set_ids = vec![NONE; self.graph.sets()];
        let mut sets = 0;
        for x in (0..self.versions.len() as u32).filter(|&x| item_ids[x as usize] != NONE) {
            for &b in self.graph.stored_bases(x) {
                let s = (b ^ SET) as usize;
                if b & SET == 0 || set_ids[s] != NONE {
                    continue;
                }
                let members = self.graph.set(s as u32);
                let members: Vec<u32> = members.iter().map(|&m| item_ids[m as usize]).collect();
                if !members.contains(&NONE) {
                    set_ids[s] = sets;
                    sets += 1;
                    // The first number was the place of the set, which follows from its members.
                    log.append(&Entry::new(entry::SET).u64(0).list(&members).0);
                }
            }
            log.write_if_long()?;
        }
        for x in (0..self.versions.len() as u32).filter(|&x| item_ids[x as usize] != NONE) {
            let bases: Vec<u32> = (self.graph.stored_bases(x).iter())
                .map(|&b| match b & SET {
                    0 => item_ids[b as usize],
                    _ => match set_ids[(b ^ SET) as usize] {
                        NONE => NONE,
                        s => SET | s,
                    },
                })
                .filter(|&b| b != NONE)
                .collect();
            if !bases.is_empty() {
                log.append(&Entry::new(entry::BASES).u32(item_ids[x as usize]).list(&bases).0);
                log.write_if_long()?;
            }
        }
        let long = self.graph.long();
        let entry = Entry::new(entry::END).u64(self.graph.clock()).u64(cut).u32(long.len() as u32);
        log.append(&long.iter().fold(entry, |e, l| e.u64(l.0).u64(l.1)).0);
        let mut new = Db { fixed: self.fixed, generation: self.generation + 1, ..Db::in_memory() };
        log.reread(|at, entry| new.replay(at, entry))?;
        new.own = log.file.is_some();
        new.log = log;
        Ok(new)
    }

    /// Whether all these items stay after a compaction. Those that were replaced and void
    /// until `cut` do not, as they never become valid again. Lean: `forgetting_is_safe`.
    fn keeps(&self, items: &[u32], cut: u64) -> bool {
        items.iter().all(|&x| {
            !self.keys[self.versions[x as usize].key as usize].erased()
                && (self.graph.last_change(x) > cut || !self.was_replaced(x, cut))
        })
    }

    /// Reads an entry of a snapshot. `end` is where it ends in the log.
    fn load(&mut self, kind: u8, end: u64, mut r: Reader) -> Result<(), String> {
        let count =
            |n: usize| if n < SET as usize { Ok(()) } else { Err("too many items".to_string()) };
        match kind {
            entry::KEY => drop(self.new_key(r.0, false)),
            entry::VERSION => {
                let (key, number, flags, place) = (r.u32()?, r.u32()?, r.u8()?, r.u64()?);
                let events =
                    (0..r.u32()?).map(|_| r.u64().map(Event)).collect::<Result<Vec<_>, _>>()?;
                count(self.versions.len() + 1)?;
                let x = self.versions.len() as u32;
                let k = self.keys.get_mut(key as usize).ok_or("unknown key")?;
                self.of.push(&mut k.versions, x);
                let (len, at) = (r.0.len() as u32, end - r.0.len() as u64);
                self.versions.push(Version { key, number, len, at, hash: hash(r.0) as u32 });
                self.graph.load_item(flags, place, &events);
            }
            entry::SET => {
                r.u64()?;
                let members = r.list()?;
                if !members.iter().all(|&m| m & SET == 0 && self.graph.has(m)) {
                    return Err("unknown item".into());
                }
                self.graph.load_set(&members);
            }
            entry::BASES => {
                let x = r.u32()?;
                let bases = r.list()?;
                if x & SET != 0 || !self.graph.has(x) || !bases.iter().all(|&b| self.graph.has(b)) {
                    return Err("unknown item".into());
                }
                self.graph.load_bases(x, &bases);
            }
            entry::END => {
                let (clock, cut) = (r.u64()?, r.u64()?);
                let long = (0..r.u32()?)
                    .map(|_| Ok((r.u64()?, r.u64()?)))
                    .collect::<Result<_, String>>()?;
                self.graph.load_clock(clock, long);
                self.graph.finish();
                self.cut = cut;
            }
            _ => return Err("unknown kind of entry".into()),
        }
        Ok(())
    }
}
