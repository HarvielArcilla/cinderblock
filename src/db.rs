//! Items with keys, versions and content, on top of the graph.

use crate::graph::{Full, Graph};
use crate::log::Log;
use crate::table::Table;
use std::path::Path;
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
    /// The current version.
    item: u32,
}

/// One version of an item.
#[derive(Clone, Copy)]
struct Version {
    key: u32,
    /// Zero as long as the item is only expected.
    number: u32,
    before: u32,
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
pub struct Db {
    graph: Graph,
    names: Vec<u8>,
    keys: Vec<Key>,
    versions: Vec<Version>,
    known: Table,
    log: Option<Log>,
}

const NONE: u32 = u32::MAX;
const ADD: u8 = 1;
const REMOVE: u8 = 2;
const RESTORE: u8 = 3;
const EXPECT: u8 = 4;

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

impl Db {
    /// A database that is not saved.
    pub fn in_memory() -> Db {
        Db {
            graph: Graph::default(),
            names: Vec::new(),
            keys: Vec::new(),
            versions: Vec::new(),
            known: Table::new(),
            log: None,
        }
    }

    /// Opens the database in a directory, or creates it.
    pub fn open(dir: impl AsRef<Path>) -> io::Result<Db> {
        let mut db = Db::in_memory();
        let log = Log::open(dir.as_ref(), |at, entry| db.replay(at, entry))?;
        db.log = Some(log);
        Ok(db)
    }

    fn replay(&mut self, at: u64, entry: &[u8]) -> Result<(), String> {
        let (&kind, mut rest) = entry.split_first().ok_or("empty entry")?;
        if kind == EXPECT {
            return self.apply_expect(rest).map_err(|e| e.to_string());
        }
        let mut number = || {
            let (n, more) = rest.split_first_chunk::<4>().ok_or("entry too short")?;
            rest = more;
            Ok::<u32, String>(u32::from_le_bytes(*n))
        };
        if kind == ADD {
            let (key_len, len, n) = (number()? as usize, number()?, number()? as usize);
            let inputs = (0..n).map(|_| number()).collect::<Result<Vec<_>, _>>()?;
            if inputs.iter().any(|&i| i as usize >= self.versions.len()) {
                return Err("unknown input".into());
            }
            let (key, value) = rest.split_at_checked(key_len).ok_or("entry too short")?;
            let value_at = at + (entry.len() - value.len()) as u64;
            self.apply_add(key, (len != NONE).then_some(value), inputs, value_at)
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        let n = number()? as usize;
        let items = (0..n).map(|_| number()).collect::<Result<Vec<_>, _>>()?;
        if items.iter().any(|&i| i as usize >= self.versions.len()) {
            return Err("unknown item".into());
        }
        match kind {
            REMOVE => drop(self.graph.remove(&items)),
            RESTORE => drop(self.graph.restore(&items)),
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

    /// `key` for the current version, or `key@2` for a certain one.
    fn find(&self, text: &str) -> Result<u32, Error> {
        let unknown = || Error::Unknown(text.into());
        let (name, number) = match text.rsplit_once('@') {
            Some((name, n)) => (name, Some(n.parse::<u32>().map_err(|_| unknown())?)),
            None => (text, None),
        };
        let k = self.key(name.as_bytes()).ok_or_else(unknown)?;
        let mut x = self.keys[k as usize].item;
        while number.is_some_and(|n| n != self.versions[x as usize].number) {
            x = self.versions[x as usize].before;
            if x == NONE {
                return Err(unknown());
            }
        }
        Ok(x)
    }

    fn find_all(&self, texts: &[&str]) -> Result<Vec<u32>, Error> {
        texts.iter().map(|t| self.find(t)).collect()
    }

    /// The key and version of an item, as in `key@2`.
    fn text(&self, x: u32) -> String {
        let v = &self.versions[x as usize];
        format!("{}@{}", String::from_utf8_lossy(self.name(v.key)), v.number)
    }

    fn texts(&self, xs: &[u32]) -> Vec<String> {
        xs.iter().map(|&x| self.text(x)).collect()
    }

    fn is_current(&self, x: u32) -> bool {
        self.keys[self.versions[x as usize].key as usize].item == x
    }

    /// Adds an item, or another basis for it. Without `inputs`, it is a source. If there is
    /// a `value` that differs from the current content, this makes a new version, which
    /// replaces the old one.
    pub fn add(
        &mut self,
        key: &str,
        value: Option<&[u8]>,
        inputs: &[&str],
    ) -> Result<Added, Error> {
        check_key(key)?;
        if value.is_some_and(|v| v.len() > 1 << 20) {
            return Err(Error::TooLong);
        }
        let inputs = self.find_all(inputs)?;
        if let Some(k) = self.key(key.as_bytes()) {
            let now = self.keys[k as usize].item;
            if inputs.contains(&now) {
                return Err(Error::BasedOnReplaced(key.into()));
            }
        }
        let mut entry = vec![ADD];
        let len = value.map_or(NONE, |v| v.len() as u32);
        for n in [key.len() as u32, len, inputs.len() as u32].iter().chain(&inputs) {
            entry.extend(n.to_le_bytes());
        }
        entry.extend(key.as_bytes());
        let head = entry.len() as u64;
        entry.extend(value.unwrap_or_default());
        // Nothing is logged that cannot be done.
        let value_at = self.log.as_ref().map_or(0, |l| l.next() + head);
        let (x, void, valid) = self.apply_add(key.as_bytes(), value, inputs, value_at)?;
        self.save(&entry);
        Ok(Added { item: self.text(x), void: self.texts(&void), valid: self.texts(&valid) })
    }

    fn apply_add(
        &mut self,
        name: &[u8],
        value: Option<&[u8]>,
        mut inputs: Vec<u32>,
        at: u64,
    ) -> Result<(u32, Vec<u32>, Vec<u32>), Error> {
        let before = self.key(name).map(|k| self.keys[k as usize].item);
        let same = before.filter(|&x| {
            let old = &self.versions[x as usize];
            old.number == 0
                || value.is_none_or(|v| old.len == v.len() as u32 && old.hash == hash(v))
        });
        let x = match same {
            Some(x) => x,
            None => self.new_version(name, before)?,
        };
        let version = &mut self.versions[x as usize];
        if same.is_none() || version.number == 0 {
            let value = value.unwrap_or_default();
            version.number += 1;
            (version.len, version.at, version.hash) = (value.len() as u32, at, hash(value));
        }
        let mut valid = if inputs.is_empty() {
            self.graph.add_source(x)
        } else {
            self.graph.add_basis(x, &mut inputs)?
        };
        if same.is_some() {
            valid.extend(self.graph.restore(&[x]));
        }
        let mut void = Vec::new();
        if let (None, Some(old)) = (same, before) {
            void = self.graph.remove(&[old]);
            // The new version can also rest on the old one through others.
            if valid.iter().any(|&v| !self.graph.is_valid(v)) {
                let brief: Vec<u32> =
                    valid.iter().copied().filter(|&v| !self.graph.is_valid(v)).collect();
                valid.retain(|v| !brief.contains(v));
                void.retain(|v| !brief.contains(v));
            }
        }
        Ok((x, void, valid))
    }

    /// A version without content. The first has number 0, others that of the one before.
    fn new_version(&mut self, name: &[u8], before: Option<u32>) -> Result<u32, Error> {
        let x = self.graph.add_item()?;
        let k = match before {
            Some(b) => self.versions[b as usize].key,
            None => {
                let k = self.keys.len() as u32;
                let at = self.names.len() as u64;
                self.names.extend(name);
                self.keys.push(Key { at, len: name.len() as u32, item: x });
                self.known.insert(hash(name) as u32, k);
                k
            }
        };
        self.keys[k as usize].item = x;
        self.versions.push(Version {
            key: k,
            number: before.map_or(0, |b| self.versions[b as usize].number),
            before: before.unwrap_or(NONE),
            len: 0,
            at: 0,
            hash: hash(b""),
        });
        Ok(x)
    }

    /// Creates an item that has no basis yet, so that others can already be based on it. It
    /// is void until it is added. Returns whether it is new.
    pub fn expect(&mut self, key: &str) -> Result<bool, Error> {
        check_key(key)?;
        if self.key(key.as_bytes()).is_some() {
            return Ok(false);
        }
        self.apply_expect(key.as_bytes())?;
        self.save(&[&[EXPECT], key.as_bytes()].concat());
        Ok(true)
    }

    fn apply_expect(&mut self, name: &[u8]) -> Result<(), Error> {
        self.new_version(name, None).map(drop)
    }

    fn save(&mut self, entry: &[u8]) {
        if let Some(log) = &mut self.log {
            log.append(entry);
        }
    }

    fn save_items(&mut self, kind: u8, items: &[u32]) {
        let mut entry = vec![kind];
        entry.extend((items.len() as u32).to_le_bytes());
        items.iter().for_each(|x| entry.extend(x.to_le_bytes()));
        self.save(&entry);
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

    fn remove_items(&mut self, items: &[&str], dry: bool) -> Result<Vec<u32>, Error> {
        let mut xs = self.find_all(items)?;
        xs.retain(|&x| !self.graph.is_removed(x));
        xs.sort_unstable();
        xs.dedup();
        if xs.is_empty() {
            return Ok(Vec::new());
        }
        let void = self.graph.remove(&xs);
        if dry {
            // Bringing them back leaves no trace. Lean: `history_does_not_matter`.
            self.graph.restore(&xs);
        } else {
            self.save_items(REMOVE, &xs);
        }
        Ok(void)
    }

    /// Takes back the removal of items. Returns everything that became valid.
    pub fn restore(&mut self, items: &[&str]) -> Result<Vec<String>, Error> {
        let mut xs = self.find_all(items)?;
        if let Some(&x) = xs.iter().find(|&&x| !self.is_current(x)) {
            return Err(Error::Replaced(self.text(x)));
        }
        xs.retain(|&x| self.graph.is_removed(x));
        if xs.is_empty() {
            return Ok(Vec::new());
        }
        let valid = self.graph.restore(&xs);
        self.save_items(RESTORE, &xs);
        Ok(self.texts(&valid))
    }

    /// Whether an item is valid. `None` if there is no such item.
    pub fn is_valid(&self, item: &str) -> Option<bool> {
        self.find(item).ok().map(|x| self.graph.is_valid(x))
    }

    /// The content of an item, valid or not. `None` if there is no such item.
    pub fn get(&self, item: &str) -> Result<Option<Vec<u8>>, Error> {
        let Ok(x) = self.find(item) else { return Ok(None) };
        let v = &self.versions[x as usize];
        match &self.log {
            _ if v.len == 0 => Ok(Some(Vec::new())),
            Some(log) => Ok(Some(log.read(v.at, v.len as usize)?)),
            None => Err(Error::Io(io::Error::other("content is only kept with a directory"))),
        }
    }

    /// The items that are directly based on an item.
    pub fn uses(&self, item: &str) -> Result<Vec<String>, Error> {
        let mut users: Vec<u32> = self.graph.users(self.find(item)?).collect();
        users.sort_unstable();
        users.dedup();
        Ok(self.texts(&users))
    }

    /// Why an item is valid or void, as lines of text. For a valid item, these lead down to
    /// sources, for at most `limit` items. For a void one, they say what each basis lacks.
    pub fn why(&self, item: &str, limit: usize) -> Result<Vec<String>, Error> {
        let x = self.find(item)?;
        let state = |x: u32| {
            if self.graph.is_valid(x) {
                "is valid"
            } else if self.versions[x as usize].number == 0 {
                "is expected"
            } else if !self.is_current(x) {
                "was replaced"
            } else if self.graph.is_removed(x) {
                "was removed"
            } else {
                "is void"
            }
        };
        let mut out = Vec::new();
        if !self.graph.is_valid(x) {
            out.push(format!("{} {}", self.text(x), state(x)));
            if !self.graph.is_removed(x) {
                for basis in self.graph.bases(x) {
                    let lacks: Vec<String> = basis
                        .iter()
                        .filter(|&&p| !self.graph.is_valid(p))
                        .map(|&p| format!("{} {}", self.text(p), state(p)))
                        .collect();
                    out.push(format!("a basis of {} fails: {}", self.text(x), lacks.join(", ")));
                }
            }
            return Ok(out);
        }
        let mut seen = std::collections::HashSet::from([x]);
        let mut queue = std::collections::VecDeque::from([x]);
        while let Some(x) = queue.pop_front() {
            if out.len() == limit {
                out.push("...".into());
                break;
            }
            match self.graph.why(x) {
                None => out.push(format!("{} is a source", self.text(x))),
                Some(basis) => {
                    out.push(format!(
                        "{} is based on {}",
                        self.text(x),
                        self.texts(basis).join(", ")
                    ));
                    queue.extend(basis.iter().copied().filter(|&p| seen.insert(p)));
                }
            }
        }
        Ok(out)
    }

    /// Numbers about the database, as names and values.
    pub fn info(&self) -> Vec<(&'static str, u64)> {
        let meta = self.names.capacity()
            + self.keys.capacity() * size_of::<Key>()
            + self.versions.capacity() * size_of::<Version>()
            + self.known.bytes();
        vec![
            ("items", self.keys.len() as u64),
            ("versions", self.versions.len() as u64),
            ("valid", self.graph.valid() as u64),
            ("shared_sets", self.graph.sets() as u64),
            ("graph_bytes", self.graph.bytes() as u64),
            ("name_bytes", meta as u64),
            ("log_bytes", self.log.as_ref().map_or(0, Log::next)),
        ]
    }

    /// Hands all changes to the operating system, so that they survive the end of this
    /// process. Returns the size of the log.
    pub fn write(&mut self) -> io::Result<u64> {
        self.log.as_mut().map_or(Ok(0), Log::write)
    }

    /// Saves all changes, so that they survive a power failure.
    pub fn sync(&mut self) -> io::Result<()> {
        self.write()?;
        self.log.as_ref().map_or(Ok(()), |log| log.file.sync_data())
    }

    pub(crate) fn file(&self) -> Option<std::sync::Arc<std::fs::File>> {
        self.log.as_ref().map(|l| l.file.clone())
    }

    /// The graph below the keys. For tests and measurements.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }
}
