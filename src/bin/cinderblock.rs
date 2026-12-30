//! The server.
use cinderblock::server::{serve, Sync};
use cinderblock::Db;
use std::net::TcpListener;

const HELP: &str = "Usage: cinderblock [options]

  --dir PATH     where to keep the data (default: cinderblock-data)
  --listen ADDR  address and port (default: 127.0.0.1:7500)
  --sync WHEN    always (default) or everysec

Any Redis client works: redis-cli -p 7500 ADD report VALUE text BASED ON scan
There is no password. Listen only where every client is trusted.";

fn fail(why: impl std::fmt::Display) -> ! {
    eprintln!("cinderblock: {why}");
    std::process::exit(1);
}

fn main() {
    let (mut dir, mut listen) = ("cinderblock-data".to_string(), "127.0.0.1:7500".to_string());
    let mut sync = Sync::Always;
    let mut args = std::env::args().skip(1);
    while let Some(option) = args.next() {
        if option == "--help" {
            return println!("{HELP}");
        }
        let value = args.next().unwrap_or_else(|| fail(format!("no value for {option}\n\n{HELP}")));
        match (&option[..], &value[..]) {
            ("--dir", _) => dir = value,
            ("--listen", _) => listen = value,
            ("--sync", "always") => sync = Sync::Always,
            ("--sync", "everysec") => sync = Sync::EverySecond,
            _ => fail(format!("unknown option {option} {value}\n\n{HELP}")),
        }
    }
    let db = Db::open(&dir).unwrap_or_else(|e| fail(format!("cannot open {dir}: {e}")));
    let listener = TcpListener::bind(&listen).unwrap_or_else(|e| fail(format!("{listen}: {e}")));
    eprintln!("Cinderblock is listening on {listen} with {} items", db.graph().len());
    serve(listener, db, sync).unwrap_or_else(|e| fail(e));
}
