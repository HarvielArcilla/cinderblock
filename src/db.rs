//! Items with keys, versions and content, on top of the graph.

use crate::events::{Event, Kind};
use crate::graph::{Full, Graph, SET};
use crate::lists::{List, Lists};
use crate::log::Log;
use crate::protocol::{array, digits};
use crate::table::Table;
use crate::time;
use std::collections::{HashSet, VecDeque};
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
    /// Content is longer than 1 MiB.
    TooLong,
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
            Error::TooLong => write!(f, "content can have at most 1 MiB"),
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
    /// Where the name is.
    at: u64,
    len: u32,
    erased: bool,
    /// All that are kept, the current one last. Their numbers have no gaps.
    versions: List,
}

/// One version of an item.
#[derive(Clone, Copy)]
struct Version {
    key: u32,
    /// Zero as long as the item is only expected.
    number: u32,
    len: u32,
    /// Where the content is in the log.
    at: u64,
    hash: u64,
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
}

const NONE: u32 = u32::MAX;

/// The first byte of each kind of entry in the log. The time of the change follows. Entries
/// for snapshots come at the start of a compacted log.
mod entry {
    pub const ADD: u8 = 1;
    pub const REMOVE: u8 = 2;
    pub const RESTORE: u8 = 3;
    pub const EXPECT: u8 = 4;
    pub const ERASE: u8 = 5;
    pub const KEY: u8 = 16;
    pub const VERSION: u8 = 17;
    pub const SET: u8 = 18;
    pub const BASES: u8 = 19;
    pub const END: u8 = 20;
}

/// What `ADD` does with content.
#[derive(Clone, Copy, PartialEq)]
enum Content {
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

    fn replay(&mut self, at: u64, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader(bytes);
        let kind = r.u8()?;
        if kind >= entry::KEY {
            return self.load(kind, at + bytes.len() as u64, r);
        }
        self.graph.begin(r.u64()?);
        let known =
            |db: &Db, xs: Vec<u32>| match xs.iter().all(|&x| (x as usize) < db.versions.len()) {
                true => Ok(xs),
                false => Err("unknown item".to_string()),
            };
        match kind {
            entry::ADD => {
                let content = match r.u8()? {
                    0 => Content::Same,
                    1 => Content::New,
                    2 => Content::Fill,
                    _ => return Err("unknown kind of content".into()),
                };
                let inputs = r.list()?;
                let inputs = known(self, inputs)?;
                let key_len = r.u32()? as usize;
                let key = r.take(key_len)?;
                if content != Content::New && self.key(key).is_none() {
                    return Err("unknown key".into());
                }
                let value_at = at + (bytes.len() - r.0.len()) as u64;
                self.apply_add(key, content, r.0, inputs, value_at).map_err(|e| e.to_string())?;
            }
            entry::EXPECT => drop(self.new_version(r.0).map_err(|e| e.to_string())?),
            entry::REMOVE => {
                let xs = r.list()?;
                let xs = known(self, xs)?;
                self.graph.take_away(&xs);
            }
            entry::RESTORE => {
                let xs = r.list()?;
                let xs = known(self, xs)?;
                self.graph.bring_back(&xs);
            }
            entry::ERASE => {
                let k = r.u32()?;
                if k as usize >= self.keys.len() {
                    return Err("unknown key".into());
                }
                self.apply_erase(k);
            }
            _ => return Err("unknown kind of entry".into()),
        }
        Ok(())
    }

    fn name(&self, k: u32) -> &[u8] {
        let key = &self.keys[k as usize];
        &self.names[key.at as usize..][..key.len as usize]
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
        if self.keys[v.key as usize].erased {
            return format!("(erased)@{}", v.number);
        }
        format!("{}@{}", String::from_utf8_lossy(self.name(v.key)), v.number)
    }

    /// Writes the texts of items as an array of the protocol, without a detour.
    pub(crate) fn reply(&self, out: &mut Vec<u8>, xs: &[u32]) {
        array(out, xs.len());
        for &x in xs {
            let v = &self.versions[x as usize];
            let key = &self.keys[v.key as usize];
            let name = if key.erased { b"(erased)" } else { self.name(v.key) };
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

    /// Adds an item, or another basis for it. Without `inputs`, it is a source. If there is
    /// a `value` that differs from the current content, this makes a new version, which
    /// replaces the old one. An item that was removed comes back.
    pub fn add(
        &mut self,
        key: &str,
        value: Option<&[u8]>,
        inputs: &[&str],
    ) -> Result<Added, Error> {
        let (x, void, valid) = self.add_item(key, value, inputs)?;
        Ok(Added { item: self.text(x), void: self.texts(&void), valid: self.texts(&valid) })
    }

    /// [`add`](Self::add), with items as numbers.
    pub(crate) fn add_item(
        &mut self,
        key: &str,
        value: Option<&[u8]>,
        inputs: &[&str],
    ) -> Result<(u32, Vec<u32>, Vec<u32>), Error> {
        check_key(key)?;
        if value.is_some_and(|v| v.len() > 1 << 20) {
            return Err(Error::TooLong);
        }
        let inputs = self.find_all(inputs)?;
        let content = match self.key(key.as_bytes()).map(|k| self.current(k)) {
            None => Content::New,
            Some(x) => {
                let old = self.versions[x as usize];
                let same = |v: &[u8]| {
                    // Different content can have the same hash.
                    Ok::<_, io::Error>(
                        old.len == v.len() as u32
                            && old.hash == hash(v)
                            && self.log.read(old.at, v.len())? == v,
                    )
                };
                if inputs.contains(&x) {
                    return Err(Error::BasedOnReplaced(key.into()));
                }
                match value {
                    _ if old.number == 0 => Content::Fill,
                    Some(v) if !same(v)? => Content::New,
                    _ => Content::Same,
                }
            }
        };
        let value = if content == Content::Same { &[] } else { value.unwrap_or_default() };
        let now = self.now();
        let entry = Entry::new(entry::ADD).u64(now).u8(content as u8).list(&inputs);
        let entry = entry.u32(key.len() as u32).bytes(key.as_bytes());
        let value_at = self.log.next() + entry.0.len() as u64;
        self.graph.begin(now);
        let (x, void, valid) = self.apply_add(key.as_bytes(), content, value, inputs, value_at)?;
        self.log.append(&entry.bytes(value).0);
        Ok((x, void, valid))
    }

    fn apply_add(
        &mut self,
        name: &[u8],
        content: Content,
        value: &[u8],
        mut inputs: Vec<u32>,
        at: u64,
    ) -> Result<(u32, Vec<u32>, Vec<u32>), Error> {
        let before = self.key(name).map(|k| self.current(k));
        self.graph.has_room(4 * inputs.len() + 4)?;
        let x = match before {
            Some(x) if content != Content::New => x,
            _ => self.new_version(name)?,
        };
        if content != Content::Same {
            let version = &mut self.versions[x as usize];
            version.number += 1;
            (version.len, version.at, version.hash) = (value.len() as u32, at, hash(value));
        }
        let mut valid = if inputs.is_empty() {
            self.graph.add_source(x)?
        } else {
            self.graph.add_basis(x, &mut inputs)?
        };
        let mut void = Vec::new();
        match before {
            Some(old) if old != x => {
                void = self.graph.take_away(&[old]);
                // The new version can also rest on the old one through others.
                let brief: HashSet<u32> =
                    valid.iter().copied().filter(|&v| !self.graph.is_valid(v)).collect();
                if !brief.is_empty() {
                    valid.retain(|v| !brief.contains(v));
                    void.retain(|v| !brief.contains(v));
                }
            }
            _ => valid.extend(self.graph.bring_back(&[x])),
        }
        Ok((x, void, valid))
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
        self.versions.push(Version { key: k, number, len: 0, at: 0, hash: hash(b"") });
        Ok(x)
    }

    fn new_key(&mut self, name: &[u8], erased: bool) -> u32 {
        let k = self.keys.len() as u32;
        let at = self.names.len() as u64;
        self.names.extend(name);
        self.keys.push(Key { at, len: name.len() as u32, erased, versions: List::default() });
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
        let now = self.now();
        self.graph.begin(now);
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
        let void = self.remove_items(items, dry)?;
        Ok(self.texts(&void))
    }

    /// The same, but returns only how many became void.
    pub fn remove_count(&mut self, items: &[&str], dry: bool) -> Result<usize, Error> {
        Ok(self.remove_items(items, dry)?.len())
    }

    pub(crate) fn remove_items(&mut self, items: &[&str], dry: bool) -> Result<Vec<u32>, Error> {
        let mut xs = self.find_all(items)?;
        // There is nothing to remove of an item that is only expected.
        xs.retain(|&x| !self.graph.is_removed(x) && self.versions[x as usize].number > 0);
        xs.sort_unstable();
        xs.dedup();
        if xs.is_empty() || dry {
            return Ok(self.graph.dry_remove(&xs));
        }
        let now = self.now();
        self.graph.begin(now);
        let void = self.graph.remove(&xs)?;
        self.save_items(entry::REMOVE, now, &xs);
        Ok(void)
    }

    /// Takes back the removal of items. Returns everything that became valid.
    pub fn restore(&mut self, items: &[&str]) -> Result<Vec<String>, Error> {
        let valid = self.restore_items(items)?;
        Ok(self.texts(&valid))
    }

    pub(crate) fn restore_items(&mut self, items: &[&str]) -> Result<Vec<u32>, Error> {
        let mut xs = self.find_all(items)?;
        if let Some(&x) = xs.iter().find(|&&x| !self.is_current(x)) {
            return Err(Error::Replaced(self.text(x)));
        }
        xs.retain(|&x| self.graph.is_removed(x));
        if xs.is_empty() {
            return Ok(Vec::new());
        }
        let now = self.now();
        self.graph.begin(now);
        let valid = self.graph.restore(&xs)?;
        self.save_items(entry::RESTORE, now, &xs);
        Ok(valid)
    }

    /// Removes all versions of an item for good. Key and content can no longer be read, and
    /// the next [`compact`](Self::compact) deletes them from the disk. Returns everything
    /// that became void.
    pub fn erase(&mut self, key: &str) -> Result<Vec<String>, Error> {
        let k = self.key(key.as_bytes()).ok_or_else(|| Error::Unknown(key.into()))?;
        self.graph.has_room(0)?;
        let now = self.now();
        self.graph.begin(now);
        let void = self.apply_erase(k);
        self.log.append(&Entry::new(entry::ERASE).u64(now).u32(k).0);
        Ok(self.texts(&void))
    }

    fn apply_erase(&mut self, k: u32) -> Vec<u32> {
        let all = self.all_versions(k).to_vec();
        let void = self.graph.take_away(&all);
        if !self.keys[k as usize].erased {
            let name = self.name(k).to_vec();
            self.known.remove(hash(&name) as u32, |other| other == k);
            let key = &mut self.keys[k as usize];
            key.erased = true;
            self.names[key.at as usize..][..key.len as usize].fill(0);
        }
        for x in all {
            self.versions[x as usize].len = 0;
        }
        void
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
        let mut users: Vec<u32> = self.graph.users(self.find(item, u64::MAX)?).collect();
        users.sort_unstable();
        users.dedup();
        Ok(self.texts(&users))
    }

    /// Whether a removed version was replaced by a newer one at the time.
    fn was_replaced(&self, x: u32, t: u64) -> bool {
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
        let state = if self.keys[self.versions[x as usize].key as usize].erased {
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
        let meta = self.names.capacity()
            + self.keys.capacity() * size_of::<Key>()
            + self.versions.capacity() * size_of::<Version>()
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

    /// The log, and how much was ever written to it.
    pub(crate) fn file(&self) -> (Option<Arc<std::fs::File>>, u64) {
        (self.log.file.clone(), self.log.total)
    }

    /// The graph below the keys. For tests and measurements.
    pub fn graph(&self) -> &Graph {
        &self.graph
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
        let mut key_ids = vec![NONE; self.keys.len()];
        let mut n = 0;
        for k in (0..self.keys.len()).filter(|&k| !self.keys[k].erased) {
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
                let (place, members) = self.graph.set(s as u32);
                let members: Vec<u32> = members.iter().map(|&m| item_ids[m as usize]).collect();
                if !members.contains(&NONE) {
                    set_ids[s] = sets;
                    sets += 1;
                    log.append(&Entry::new(entry::SET).u64(place).list(&members).0);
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
        let mut new = Db { fixed: self.fixed, ..Db::in_memory() };
        log.reread(|at, entry| new.replay(at, entry))?;
        new.log = log;
        Ok(new)
    }

    /// Whether all these items stay after a compaction. Those that were replaced and void
    /// until `cut` do not, as they never become valid again. Lean: `forgetting_is_safe`.
    fn keeps(&self, items: &[u32], cut: u64) -> bool {
        items.iter().all(|&x| {
            !self.keys[self.versions[x as usize].key as usize].erased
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
                self.versions.push(Version { key, number, len, at, hash: hash(r.0) });
                self.graph.load_item(flags, place, &events);
            }
            entry::SET => {
                let place = r.u64()?;
                let members = r.list()?;
                if !members.iter().all(|&m| m & SET == 0 && self.graph.has(m)) {
                    return Err("unknown item".into());
                }
                self.graph.load_set(place, &members);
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
