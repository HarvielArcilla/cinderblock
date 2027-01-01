//! Numbers for monitoring, in the format of Prometheus, over HTTP.
//!
//! `/metrics` has the numbers, `/health` tells whether the server answers, and `/ready` whether it
//! should get questions: a follower is not ready while it has no leader or is getting a full copy.

use crate::server::Shared;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use std::sync::Arc;
use std::time::Duration;

/// How many there were, and how many nanoseconds they took.
#[derive(Default)]
#[repr(align(64))]
pub(crate) struct Count(AtomicU64, AtomicU64);
impl Count {
    pub fn add(&self, n: u64, time: Duration) {
        self.0.fetch_add(n, Relaxed);
        self.1.fetch_add(time.as_nanos() as u64, Relaxed);
    }
}

#[derive(Default)]
pub(crate) struct Metrics {
    pub questions: Count,
    pub changes: Count,
    pub saves: Count,
    pub compactions: Count,
    pub failed_logins: AtomicU64,
    pub unconfirmed: AtomicU64,
    pub clients: AtomicUsize,
}

fn text(shared: &Shared) -> String {
    let mut out = String::new();
    let mut put = |name: &str, kind: &str, help: &str, values: &[(String, f64)]| {
        let _ = writeln!(out, "# HELP cinderblock_{name} {help}\n# TYPE cinderblock_{name} {kind}");
        for (labels, v) in values {
            let _ = writeln!(out, "cinderblock_{name}{labels} {v}");
        }
    };
    let one = |v: f64| [(String::new(), v)];
    let info = shared.db.read().unwrap().info();
    for (name, v) in info {
        let help = match name {
            "items" => "Items.",
            "versions" => "Versions of items.",
            "valid" => "Versions that are valid.",
            "shared_sets" => "Sets of more than one input.",
            "graph_bytes" => "Memory of the graph.",
            "history_bytes" => "Memory of the history.",
            "name_bytes" => "Memory of keys and versions.",
            _ => "Size of the log.",
        };
        put(name, "gauge", help, &one(v as f64));
    }
    let m = &shared.metrics;
    for (name, c, help) in [
        ("questions", &m.questions, "Commands that change nothing."),
        ("changes", &m.changes, "Commands that change something, also if they failed."),
        ("saves", &m.saves, "Times that the log was saved to the disk."),
        ("compactions", &m.compactions, "Compactions."),
    ] {
        put(&format!("{name}_total"), "counter", help, &one(c.0.load(Relaxed) as f64));
        let seconds = c.1.load(Relaxed) as f64 / 1e9;
        put(&format!("{name}_seconds_total"), "counter", "Time that these took.", &one(seconds));
    }
    let count = |c: &AtomicU64| one(c.load(Relaxed) as f64);
    put(
        "failed_logins_total",
        "counter",
        "Logins with a wrong name or password.",
        &count(&m.failed_logins),
    );
    let help = "Times that a client was told that too few followers confirmed in time.";
    put("unconfirmed_total", "counter", help, &count(&m.unconfirmed));
    put("clients", "gauge", "Connections.", &one(m.clients.load(Relaxed) as f64));
    let following = shared.following.load(SeqCst);
    put(
        "following",
        "gauge",
        "1 if this server follows another one.",
        &one(following as u8 as f64),
    );
    if following {
        let connected = shared.leader.connected.load(SeqCst) as u8 as f64;
        put("leader_connected", "gauge", "1 if the leader can be reached.", &one(connected));
        put(
            "lag_bytes",
            "gauge",
            "What the log of the leader has more.",
            &one(shared.lag() as f64),
        );
    }
    let written = shared.saved.lock().unwrap().written;
    let lags = shared.followers.lags(written);
    let lags: Vec<_> =
        lags.iter().map(|(a, n)| (format!("{{follower=\"{a}\"}}"), *n as f64)).collect();
    put("follower_lag_bytes", "gauge", "What each follower has not confirmed.", &lags);
    out
}

/// Answers one request after another.
pub(crate) fn serve(listener: TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        let Ok(mut stream) = stream else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let (mut request, mut len) = ([0; 4096], 0);
        while len < request.len() && !request[..len].windows(4).any(|w| w == b"\r\n\r\n") {
            match stream.read(&mut request[len..]) {
                Ok(n) if n > 0 => len += n,
                _ => break,
            }
        }
        let request = String::from_utf8_lossy(&request[..len]);
        let (status, body) = match request.split(' ').take(2).collect::<Vec<_>>()[..] {
            ["GET", "/metrics"] => ("200 OK", text(shared)),
            ["GET", "/health"] => {
                drop(shared.db.read().unwrap());
                ("200 OK", "ok\n".into())
            }
            ["GET", "/ready"] => match shared.is_ready() {
                true => ("200 OK", "ready\n".into()),
                false => ("503 Service Unavailable", "not ready\n".into()),
            },
            _ => ("404 Not Found", "try /metrics, /health or /ready\n".into()),
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/plain; version=0.0.4\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all((head + &body).as_bytes());
    }
}
