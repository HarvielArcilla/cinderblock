//! The server and its command line.
use cinderblock::server::{serve, Config, Sync};
use cinderblock::{client, Db};
use std::net::TcpListener;

const HELP: &str = "Usage: cinderblock [options]                 runs the server
       cinderblock cli [--connect ADDR] [command ...]

  --dir PATH           where to keep the data (default: cinderblock-data)
  --listen ADDR        address and port (default: 127.0.0.1:7500)
  --sync WHEN          always (default) or everysec
  --keep-history TIME  how much of the past COMPACT keeps: all (default), or a length of
                       time such as 90d, 12h, 30m or 45s
  --threads N          cores for a large change (default: all)

Without a command, cli reads commands from the keyboard or the standard input:
  ADD report VALUE \"some text\" BASED ON scan

There is no password. Listen only where every client is trusted.";

const ADDRESS: &str = "127.0.0.1:7500";

fn fail(why: impl std::fmt::Display) -> ! {
    eprintln!("cinderblock: {why}");
    std::process::exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().take(1).any(|a| a == "--help" || a == "-h") {
        return println!("{HELP}");
    }
    if let Some(("cli", rest)) = args.split_first().map(|(a, b)| (&a[..], b)) {
        let (address, command) = match rest {
            [option, address, command @ ..] if option == "--connect" => (&address[..], command),
            command => (ADDRESS, command),
        };
        match client::run(address, command) {
            Ok(true) => return,
            Ok(false) => std::process::exit(1),
            Err(e) => fail(format!("{address}: {e}")),
        }
    }
    let (mut dir, mut listen) = ("cinderblock-data".to_string(), ADDRESS.to_string());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut config = Config { sync: Sync::Always, keep: None, threads };
    let mut args = args.into_iter();
    while let Some(option) = args.next() {
        let value = args.next().unwrap_or_else(|| fail(format!("no value for {option}\n\n{HELP}")));
        match (&option[..], &value[..]) {
            ("--dir", _) => dir = value,
            ("--listen", _) => listen = value,
            ("--sync", "always") => config.sync = Sync::Always,
            ("--sync", "everysec") => config.sync = Sync::EverySecond,
            ("--threads", n) if n.parse().is_ok_and(|n: usize| n > 0) => {
                config.threads = n.parse().unwrap();
            }
            ("--keep-history", "all") => config.keep = None,
            ("--keep-history", t) if cinderblock::duration(t).is_some() => {
                config.keep = cinderblock::duration(t);
            }
            _ => fail(format!("unknown option {option} {value}\n\n{HELP}")),
        }
    }
    let db = Db::open(&dir).unwrap_or_else(|e| fail(format!("cannot open {dir}: {e}")));
    let listener = TcpListener::bind(&listen).unwrap_or_else(|e| fail(format!("{listen}: {e}")));
    eprintln!("Cinderblock is listening on {listen} with {} versions", db.graph().len());
    serve(listener, db, config).unwrap_or_else(|e| fail(e));
}
