//! Every change, in one file that only grows. It also holds the content of all versions.
//!
//! The file starts with [`MAGIC`]. Then come entries: `length u32 | crc32 u32 | bytes`.

use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const MAGIC: &[u8; 8] = b"CINDER02";
pub(crate) const HEAD: u64 = 8;

/// The name of a file that a promotion leaves.
pub(crate) const PROMOTED: &str = "promoted";

/// `TABLES[n]` is for a byte that `n` more bytes follow.
const TABLES: [[u32; 256]; 8] = {
    let mut t = [[0; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut n = 1;
    while n < 8 {
        i = 0;
        while i < 256 {
            let c = t[n - 1][i];
            t[n][i] = t[0][(c & 255) as usize] ^ (c >> 8);
            i += 1;
        }
        n += 1;
    }
    t
};

pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let (eights, rest) = bytes.as_chunks::<8>();
    let mut c = !0u32;
    for e in eights {
        let word = u64::from_le_bytes(*e) ^ c as u64;
        c = (0..8).fold(0, |c, i| c ^ TABLES[7 - i][(word >> (8 * i)) as usize & 255]);
    }
    !rest.iter().fold(c, |c, b| TABLES[0][(c as u8 ^ b) as usize] ^ (c >> 8))
}

/// The log, in a file or only in memory.
pub(crate) struct Log {
    pub file: Option<Arc<File>>,
    dir: PathBuf,
    /// Entries that are not in the file yet, or all of them if there is no file.
    waiting: Vec<u8>,
    /// Where the file ends once they are.
    end: u64,
    /// Bytes that were ever handed over. Goes on when a compacted log takes over.
    pub total: u64,
}

fn bad(what: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

fn lock(file: &File) -> io::Result<()> {
    file.try_lock().map_err(|_| io::Error::other("another process uses this directory"))
}

impl Log {
    pub fn in_memory() -> Log {
        Log {
            file: None,
            dir: PathBuf::new(),
            waiting: MAGIC.to_vec(),
            end: MAGIC.len() as u64,
            total: 0,
        }
    }

    /// Opens the log and calls `each` with the position and content of every entry. An
    /// entry at the end that was not written in full is dropped, as nobody was told
    /// that it succeeded. Any other damage is an error.
    pub fn open(dir: &Path, each: impl FnMut(u64, &[u8]) -> Result<(), String>) -> io::Result<Log> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("log");
        let file = OpenOptions::new().read(true).append(true).create(true).open(&path)?;
        lock(&file)?;
        let size = file.metadata()?.len();
        let mut end = MAGIC.len() as u64;
        if size < end {
            file.set_len(0)?;
            (&file).write_all(MAGIC)?;
            file.sync_all()?;
            File::open(dir)?.sync_all()?;
        } else {
            let input = BufReader::with_capacity(1 << 20, &file);
            end = read(input, size, &path.display().to_string(), each)?;
            if end < size {
                file.set_len(end)?;
                file.sync_all()?;
            }
        }
        let file = Some(Arc::new(file));
        Ok(Log { file, dir: dir.into(), waiting: Vec::new(), end, total: end })
    }

    /// An empty log that can [take over](Self::take_over) from this one.
    pub fn successor(&self) -> io::Result<Log> {
        if self.file.is_none() {
            return Ok(Log { total: self.total, ..Log::in_memory() });
        }
        let path = self.dir.join("log.new");
        let _ = std::fs::remove_file(&path);
        let file = OpenOptions::new().read(true).append(true).create_new(true).open(&path)?;
        lock(&file)?;
        (&file).write_all(MAGIC)?;
        Ok(Log {
            file: Some(Arc::new(file)),
            dir: self.dir.clone(),
            waiting: Vec::new(),
            end: MAGIC.len() as u64,
            total: self.total,
        })
    }

    /// Reads all entries again, which also checks them.
    pub fn reread(&mut self, each: impl FnMut(u64, &[u8]) -> Result<(), String>) -> io::Result<()> {
        self.write()?;
        let end = match &self.file {
            Some(file) => {
                file.sync_all()?;
                let mut file = &**file;
                file.seek(SeekFrom::Start(0))?;
                read(BufReader::with_capacity(1 << 20, file), self.end, "the new log", each)?
            }
            None => read(&self.waiting[..], self.end, "the new log", each)?,
        };
        if end == self.end {
            Ok(())
        } else {
            Err(bad("the new log is not whole".into()))
        }
    }

    /// Replaces the log of the directory by this one. A crash leaves one or the other.
    pub fn take_over(&self) -> io::Result<()> {
        if self.file.is_some() {
            std::fs::rename(self.dir.join("log.new"), self.dir.join("log"))?;
            File::open(&self.dir)?.sync_all()?;
        }
        Ok(())
    }

    /// Keeps the file under another name, also once another log has taken over.
    pub fn keep(&self, name: &str) -> io::Result<()> {
        if self.file.is_some() {
            std::fs::hard_link(self.dir.join("log"), self.dir.join(name))?;
        }
        Ok(())
    }

    /// Leaves a note that this server was promoted, so that nobody lets it follow by mistake.
    pub fn note_promotion(&self) -> io::Result<()> {
        if self.file.is_some() {
            std::fs::write(self.dir.join(PROMOTED), "This server took over from its leader.\n")?;
            File::open(&self.dir)?.sync_all()?;
        }
        Ok(())
    }

    /// Adds an entry.
    pub fn append(&mut self, entry: &[u8]) {
        self.waiting.extend((entry.len() as u32).to_le_bytes());
        self.waiting.extend(crc32(entry).to_le_bytes());
        self.waiting.extend(entry);
        self.end = self.next() + entry.len() as u64;
        self.total += HEAD + entry.len() as u64;
    }

    /// Where the content of the next entry will start.
    pub fn next(&self) -> u64 {
        self.end + HEAD
    }

    pub fn size(&self) -> u64 {
        self.end
    }

    /// Hands everything to the operating system.
    pub fn write(&mut self) -> io::Result<()> {
        if let Some(file) = self.file.as_ref().filter(|_| !self.waiting.is_empty()) {
            (&**file).write_all(&self.waiting)?;
            self.waiting.clear();
        }
        Ok(())
    }

    /// The same, but only if it is worth it.
    pub fn write_if_long(&mut self) -> io::Result<()> {
        if self.waiting.len() < 1 << 20 {
            Ok(())
        } else {
            self.write()
        }
    }

    pub fn read(&self, at: u64, len: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; len];
        let written = self.end - self.waiting.len() as u64;
        match &self.file {
            Some(file) if at < written => file.read_exact_at(&mut bytes, at)?,
            _ => bytes.copy_from_slice(&self.waiting[(at - written) as usize..][..len]),
        }
        Ok(bytes)
    }
}

/// Reads entries until `size`, and returns where the last whole one ends.
pub(crate) fn read(
    mut input: impl Read,
    size: u64,
    name: &str,
    mut each: impl FnMut(u64, &[u8]) -> Result<(), String>,
) -> io::Result<u64> {
    let mut magic = [0; 8];
    input.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(bad(format!("{name} is not a log of this version")));
    }
    let mut end = MAGIC.len() as u64;
    let mut bytes = Vec::new();
    while size - end >= HEAD {
        let mut head = [0; HEAD as usize];
        input.read_exact(&mut head)?;
        let len = u32::from_le_bytes(head[..4].try_into().unwrap()) as u64;
        if size - end - HEAD < len {
            break;
        }
        bytes.resize(len as usize, 0);
        input.read_exact(&mut bytes)?;
        let next = end + HEAD + len;
        if crc32(&bytes) != u32::from_le_bytes(head[4..].try_into().unwrap()) {
            if next == size {
                break;
            }
            return Err(bad(format!("{name} is damaged at byte {end}")));
        }
        each(end + HEAD, &bytes).map_err(|e| bad(format!("{name}, at byte {end}: {e}")))?;
        end = next;
    }
    Ok(end)
}

#[cfg(test)]
mod tests {
    #[test]
    fn checksum() {
        assert_eq!(super::crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(super::crc32(b"The quick brown fox jumps over the lazy dog"), 0x414F_A339);
    }
}
