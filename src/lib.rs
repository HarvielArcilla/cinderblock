//! Cinderblock is a database that knows what everything is based on. When something is
//! removed or replaced, all that has no basis left becomes void, and nothing else changes.
//!
//! ```
//! use cinderblock::Db;
//!
//! let mut db = Db::in_memory();
//! db.add("scan", None, &[])?;
//! db.add("advisory", None, &[])?;
//! db.add("vulnerable", None, &["scan"])?;
//! db.add("vulnerable", None, &["advisory"])?;
//! db.add("ticket", None, &["vulnerable"])?;
//! // The advisory is still a basis.
//! assert_eq!(db.remove(&["scan"], false)?, ["scan@1"]);
//! assert_eq!(db.remove(&["advisory"], false)?.len(), 3);
//! assert_eq!(db.is_valid("ticket"), Some(false));
//! # Ok::<(), cinderblock::Error>(())
//! ```

mod db;
pub mod graph;
mod lists;
mod log;
mod protocol;
pub mod server;
mod table;

pub use db::{Added, Db, Error};
