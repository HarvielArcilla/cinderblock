//! Every change, in one file that only grows. It also holds the content of all versions.
//!
//! The file starts with [`MAGIC`]. Then come entries: `length u32 | crc32 u32 | bytes`.

use std::fs::{File, OpenOptions};
use std::io::{self, BufReader, Read, Write};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"CINDER01";
const HEAD: u64 = 8;

const TABLE: [u32; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |c, b| TABLE[(c as u8 ^ b) as usize] ^ (c >> 8))
}

pub(crate) struct Log {
    pub file: Arc<File>,
    /// Entries that are not in the file yet.
    waiting: Vec<u8>,
    /// Where the file ends once they are.
    end: u64,
}

fn bad(what: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what)
}

impl Log {
    /// Opens the log and calls `each` with the position and content of every entry. An
    /// entry at the end that was not written in full is dropped, as nobody was told
    /// that it succeeded. Any other damage is an error.
    pub fn open(
        dir: &Path,
        mut each: impl FnMut(u64, &[u8]) -> Result<(), String>,
    ) -> io::Result<Log> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join("log");
        let file = OpenOptions::new().read(true).append(true).create(true).open(&path)?;
        file.try_lock().map_err(|_| io::Error::other("another process uses this directory"))?;
        let size = file.metadata()?.len();
        let mut end = MAGIC.len() as u64;
        if size < end {
            file.set_len(0)?;
            (&file).write_all(MAGIC)?;
            file.sync_all()?;
            File::open(dir)?.sync_all()?;
        } else {
            let mut input = BufReader::with_capacity(1 << 20, &file);
            let mut magic = [0; 8];
            input.read_exact(&mut magic)?;
            if &magic != MAGIC {
                return Err(bad(format!("{} is not a log of this version", path.display())));
            }
            let mut bytes = Vec::new();
            while end < size {
                let mut head = [0; HEAD as usize];
                if size - end < HEAD {
                    break;
                }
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
                    return Err(bad(format!("{} is damaged at byte {end}", path.display())));
                }
                each(end + HEAD, &bytes).map_err(|e| bad(format!("at byte {end}: {e}")))?;
                end = next;
            }
            if end < size {
                file.set_len(end)?;
                file.sync_all()?;
            }
        }
        Ok(Log { file: Arc::new(file), waiting: Vec::new(), end })
    }

    /// Adds an entry and returns where its content starts.
    pub fn append(&mut self, entry: &[u8]) -> u64 {
        self.waiting.extend((entry.len() as u32).to_le_bytes());
        self.waiting.extend(crc32(entry).to_le_bytes());
        self.waiting.extend(entry);
        let at = self.next();
        self.end = at + entry.len() as u64;
        at
    }

    /// Where the content of the next entry will start.
    pub fn next(&self) -> u64 {
        self.end + HEAD
    }

    /// Hands everything to the operating system. Returns the size of the file.
    pub fn write(&mut self) -> io::Result<u64> {
        if !self.waiting.is_empty() {
            (&*self.file).write_all(&self.waiting)?;
            self.waiting.clear();
        }
        Ok(self.end)
    }

    pub fn read(&self, at: u64, len: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; len];
        let written = self.end - self.waiting.len() as u64;
        if at >= written {
            let from = (at - written) as usize;
            bytes.copy_from_slice(&self.waiting[from..from + len]);
        } else {
            self.file.read_exact_at(&mut bytes, at)?;
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn checksum() {
        assert_eq!(super::crc32(b"123456789"), 0xCBF4_3926);
    }
}
