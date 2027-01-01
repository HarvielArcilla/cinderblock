//! Who can use a server, and for what.

use argon2::password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::*};
use std::sync::{Mutex, RwLock};

/// What a user can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Ask questions, also with a dry run.
    Read,
    /// Also change items.
    Write,
    /// Everything.
    Admin,
    /// Ask questions, and copy the log: for followers and backups.
    Follow,
}

/// What a command needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    Nothing,
    Read,
    Write,
    Admin,
    Follow,
}

impl Role {
    fn parse(s: &str) -> Option<Role> {
        Some(match s {
            "read" => Role::Read,
            "write" => Role::Write,
            "admin" => Role::Admin,
            "follow" => Role::Follow,
            _ => return None,
        })
    }

    pub(crate) fn can(self, need: Need) -> bool {
        match need {
            Need::Nothing | Need::Read => true,
            Need::Write => matches!(self, Role::Write | Role::Admin),
            Need::Admin => self == Role::Admin,
            Need::Follow => matches!(self, Role::Follow | Role::Admin),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct User {
    name: String,
    role: Role,
    hash: String,
}

/// The users in a file with one line for each: name, role and hash of the password.
pub(crate) struct Users {
    path: PathBuf,
    list: RwLock<(Vec<u8>, Vec<User>)>,
    /// Changes with the file.
    pub version: AtomicU64,
    /// Checks one password at a time, as that takes much memory on purpose.
    one: Mutex<()>,
}

/// The line of the file for a new user.
pub fn line(name: &str, role: &str, password: &str) -> Result<String, String> {
    if name.is_empty() || name.starts_with('#') || name.contains(char::is_whitespace) {
        return Err("a name cannot be empty, start with #, or contain spaces".into());
    }
    Role::parse(role).ok_or("the roles are read, write, admin and follow")?;
    if password.len() < 8 {
        return Err("a password has at least 8 characters".into());
    }
    let hash = Argon2::default().hash_password(password.as_bytes()).map_err(|e| e.to_string())?;
    Ok(format!("{name} {role} {hash}"))
}

fn parse(text: &[u8]) -> Result<Vec<User>, String> {
    let text = std::str::from_utf8(text).map_err(|e| e.to_string())?;
    let mut users: Vec<User> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let words: Vec<&str> = line.split_whitespace().collect();
        let bad = |why: &str| Err(format!("line {}: {why}", i + 1));
        match words[..] {
            [] => {}
            [first, ..] if first.starts_with('#') => {}
            [name, role, hash] => {
                let Some(role) = Role::parse(role) else { return bad("unknown role") };
                if PasswordHash::new(hash).is_err() {
                    return bad("this is not a hash from `cinderblock user`");
                }
                if users.iter().any(|u| u.name == name) {
                    return bad("this user is there already");
                }
                users.push(User { name: name.into(), role, hash: hash.into() });
            }
            _ => return bad("expected a name, a role and a hash"),
        }
    }
    Ok(users)
}

impl Users {
    pub fn open(path: &Path) -> io::Result<Users> {
        let bytes = std::fs::read(path)?;
        let list = parse(&bytes).map_err(io::Error::other)?;
        Ok(Users {
            path: path.into(),
            list: RwLock::new((bytes, list)),
            version: AtomicU64::new(1),
            one: Mutex::new(()),
        })
    }

    /// Reads the file again. If something is wrong with it, all stays as it is.
    pub fn refresh(&self) -> Result<(), String> {
        let bytes = std::fs::read(&self.path).map_err(|e| e.to_string())?;
        if bytes == self.list.read().unwrap().0 {
            return Ok(());
        }
        let list = parse(&bytes)?;
        *self.list.write().unwrap() = (bytes, list);
        self.version.fetch_add(1, SeqCst);
        Ok(())
    }

    /// Checks a password. Takes as long for a name that does not exist.
    pub fn login(&self, name: &str, password: &[u8]) -> Option<User> {
        // The hash of nothing that anyone knows.
        const NOBODY: &str = "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHRzb21lc2FsdA$\
                              AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
        let user = self.list.read().unwrap().1.iter().find(|u| u.name == name).cloned();
        let _one = self.one.lock().unwrap();
        let hash = user.as_ref().map_or(NOBODY, |u| &u.hash);
        let hash = PasswordHash::new(hash).ok()?;
        let right = Argon2::default().verify_password(password, &hash).is_ok();
        user.filter(|_| right)
    }

    /// What a user that has logged in can do now, which is nothing if the password has changed.
    pub fn still(&self, user: &User) -> Option<User> {
        let list = self.list.read().unwrap();
        list.1.iter().find(|u| u.name == user.name && u.hash == user.hash).cloned()
    }
}

impl User {
    pub fn role(&self) -> Role {
        self.role
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logins() {
        let path = std::env::temp_dir().join(format!("cinderblock-users-{}", std::process::id()));
        let ann = line("ann", "write", "correct horse").unwrap();
        std::fs::write(&path, format!("# People\n\n{ann}\n")).unwrap();
        let users = Users::open(&path).unwrap();
        let user = users.login("ann", b"correct horse").unwrap();
        assert_eq!(user.role(), Role::Write);
        assert!(users.login("ann", b"correct horsf").is_none());
        assert!(users.login("ann", b"").is_none());
        assert!(users.login("bob", b"correct horse").is_none());
        // Another role counts at once, and another password ends the login.
        std::fs::write(&path, ann.replace(" write ", " read ")).unwrap();
        users.refresh().unwrap();
        assert_eq!(users.still(&user).unwrap().role(), Role::Read);
        std::fs::write(&path, "nonsense").unwrap();
        assert!(users.refresh().is_err());
        assert!(users.still(&user).is_some());
        std::fs::write(&path, line("ann", "write", "another horse").unwrap()).unwrap();
        users.refresh().unwrap();
        assert!(users.still(&user).is_none());
        std::fs::remove_file(&path).unwrap();
        for bad in [("", "read", "12345678"), ("a", "root", "12345678"), ("a", "read", "1234567")] {
            assert!(line(bad.0, bad.1, bad.2).is_err());
        }
    }
}
