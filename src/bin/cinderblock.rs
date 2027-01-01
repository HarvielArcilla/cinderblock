//! The server and its command line.
use cinderblock::server::{serve, Config, Sync};
use cinderblock::{backup, client, Db, Target};
use std::net::TcpListener;
use std::path::Path;

const HELP: &str = "Usage: cinderblock [options]                       runs the server
       cinderblock cli [where] [command ...]      sends commands to a server
       cinderblock backup [where] --to PATH       copies the data of a running server
       cinderblock user NAME ROLE                 makes a line for the file with the users

Options of the server:
  --dir PATH           where to keep the data (default: cinderblock-data)
  --listen ADDR        address and port (default: 127.0.0.1:7500)
  --sync WHEN          always (default) or everysec
  --keep-history TIME  how much of the past COMPACT keeps: all (default), or a length of
                       time such as 90d, 12h, 30m or 45s
  --threads N          cores for a large change (default: all)
  --users FILE         who can log in. Without it, everyone can do everything
  --tls-cert FILE      a certificate, for encrypted connections. Needs --tls-key FILE
  --max-clients N      the most connections (default: 10000)
  --metrics ADDR       where to answer requests for /metrics, /health and /ready
  --confirm N          how many followers must save a change before it succeeds (default: 0)
  --follow ADDR        copies the data of another server, and makes no changes until PROMOTE

Where the server is, for cli, backup and --follow:
  --connect ADDR       address and port (default: 127.0.0.1:7500). Not with --follow
  --user NAME          who to log in as. The password is in CINDERBLOCK_PASSWORD
  --trust FILE         use encryption, and accept only servers with a certificate from this file

The roles are read, write, admin, and follow, which is for followers and backups.
`user` reads the password from the standard input.

Without a command, cli reads commands from the keyboard or the standard input:
  ADD report VALUE \"some text\" BASED ON scan";

const ADDRESS: &str = "127.0.0.1:7500";

fn fail(why: impl std::fmt::Display) -> ! {
    eprintln!("cinderblock: {why}");
    std::process::exit(1);
}

/// Takes an option about where a server is. Returns `false` if it is another one.
fn locate(target: &mut Target, option: &str, value: &str) -> bool {
    match option {
        "--connect" => target.address = value.into(),
        "--user" => {
            let password = std::env::var("CINDERBLOCK_PASSWORD")
                .unwrap_or_else(|_| fail("put the password into CINDERBLOCK_PASSWORD"));
            target.login = Some((value.into(), password));
        }
        "--trust" => target.trust = Some(value.into()),
        _ => return false,
    }
    true
}

/// The options at the start, and the rest.
fn target(mut args: &[String]) -> (Target, &[String]) {
    let mut target = Target { address: ADDRESS.into(), ..Target::default() };
    while let [option, value, rest @ ..] = args {
        if !locate(&mut target, option, value) {
            break;
        }
        args = rest;
    }
    (target, args)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    match &words[..] {
        ["--help" | "-h", ..] => println!("{HELP}"),
        ["cli", ..] => {
            let (target, command) = target(&args[1..]);
            match client::run(&target, command) {
                Ok(true) => {}
                Ok(false) => std::process::exit(1),
                Err(e) => fail(format!("{}: {e}", target.address)),
            }
        }
        ["backup", ..] => {
            let (target, rest) = target(&args[1..]);
            let [to, dir] = rest else { fail(format!("where to?\n\n{HELP}")) };
            if to != "--to" {
                fail(format!("unknown option {to}\n\n{HELP}"));
            }
            match backup(&target, Path::new(dir)) {
                Ok((new, all)) => println!("{new} new bytes, {all} in total"),
                Err(e) => fail(format!("{}: {e}", target.address)),
            }
        }
        ["user", name, role] => {
            let mut password = String::new();
            std::io::stdin().read_line(&mut password).unwrap_or_else(|e| fail(e));
            let password = password.trim_end_matches(['\r', '\n']);
            println!(
                "{}",
                cinderblock::user_line(name, role, password).unwrap_or_else(|e| fail(e))
            );
        }
        _ => run(args),
    }
}

/// Runs the server.
fn run(args: Vec<String>) {
    let (mut dir, mut listen) = ("cinderblock-data".to_string(), ADDRESS.to_string());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut config = Config { threads, ..Config::default() };
    let (mut certificate, mut key) = (None, None);
    let mut leader = Target::default();
    let mut args = args.into_iter();
    while let Some(option) = args.next() {
        let value = args.next().unwrap_or_else(|| fail(format!("no value for {option}\n\n{HELP}")));
        let number = value.parse::<usize>().ok().filter(|&n| n > 0);
        match (&option[..], &value[..]) {
            ("--dir", _) => dir = value,
            ("--listen", _) => listen = value,
            ("--sync", "always") => config.sync = Sync::Always,
            ("--sync", "everysec") => config.sync = Sync::EverySecond,
            ("--threads", _) if number.is_some() => config.threads = number.unwrap(),
            ("--max-clients", _) if number.is_some() => config.clients = number.unwrap(),
            ("--confirm", "0") => config.confirm = 0,
            ("--confirm", _) if number.is_some() => config.confirm = number.unwrap(),
            ("--users", _) => config.users = Some(value.into()),
            ("--tls-cert", _) => certificate = Some(value.into()),
            ("--tls-key", _) => key = Some(value.into()),
            ("--metrics", _) => config.metrics = Some(value),
            ("--follow", _) => leader.address = value,
            ("--user" | "--trust", _) => drop(locate(&mut leader, &option, &value)),
            ("--keep-history", "all") => config.keep = None,
            ("--keep-history", t) if cinderblock::duration(t).is_some() => {
                config.keep = cinderblock::duration(t);
            }
            _ => fail(format!("unknown option {option} {value}\n\n{HELP}")),
        }
    }
    config.tls = match (certificate, key) {
        (Some(c), Some(k)) => Some((c, k)),
        (None, None) => None,
        _ => fail("--tls-cert and --tls-key belong together"),
    };
    if !leader.address.is_empty() {
        if Path::new(&dir).join("promoted").exists() {
            fail(format!(
                "the server in {dir} was promoted, so it can have changes that the other server does \
                 not have. To let it follow all the same, delete {dir}/promoted"
            ));
        }
        config.leader = Some(leader);
    } else if leader.login.is_some() || leader.trust.is_some() {
        fail("--user and --trust are for --follow");
    }
    let db = Db::open(&dir).unwrap_or_else(|e| fail(format!("cannot open {dir}: {e}")));
    let listener = TcpListener::bind(&listen).unwrap_or_else(|e| fail(format!("{listen}: {e}")));
    let local = listener.local_addr().is_ok_and(|a| a.ip().is_loopback());
    if config.users.is_none() && !local {
        eprintln!("warning: there are no users, so everyone who can connect can do everything");
    } else if config.tls.is_none() && !local {
        eprintln!("warning: connections are not encrypted");
    }
    eprintln!("Cinderblock is listening on {listen} with {} versions", db.graph().len());
    serve(listener, db, config).unwrap_or_else(|e| fail(e));
}
