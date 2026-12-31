//! Many clients at the same time, on agent memory: 90% ask whether an item is valid, and 10% remove one
//! of their own sources or restore it.
use crate::stores::{Postgres, Redis, Server, Store};
use crate::world::{self, Op, Random, World};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

const TIME: Duration = Duration::from_secs(5);

/// A connection to one of the servers.
type Connect = fn(&str) -> Box<dyn Store + Send>;

/// The times of the reads and the changes of one client, in microseconds.
fn client(
    mut s: Box<dyn Store + Send>,
    w: &World,
    own: &[u32],
    seed: u64,
    go: &Barrier,
) -> [Vec<f64>; 2] {
    let mut r = Random(seed);
    let mut times = [Vec::new(), Vec::new()];
    let mut removed = None;
    go.wait();
    let begin = Instant::now();
    while begin.elapsed() < TIME {
        let start = Instant::now();
        let kind = (r.below(10) == 0) as usize;
        if kind == 0 {
            s.valid(r.below(w.items) as u32);
        } else if let Some(x) = removed.take() {
            s.restore(&[x]);
        } else {
            let x = own[r.below(own.len())];
            s.remove(&[x]);
            removed = Some(x);
        }
        times[kind].push(start.elapsed().as_secs_f64() * 1e6);
    }
    if let Some(x) = removed {
        s.restore(&[x]);
    }
    times
}

pub fn run() {
    let mut w = world::agent_memory();
    w.ops.retain(|op| matches!(op, Op::Valid(_)));
    let w = Arc::new(w);
    let sources: Vec<u32> = w.bases.iter().filter(|b| b.1.is_empty()).map(|b| b.0).collect();
    println!("## Many clients\n");
    println!("| System | Clients | Operations per second | Reads: median | p99 | Changes: median | p99 |");
    println!("|---|---|---|---|---|---|---|");
    let systems: [(&str, &str, Connect, Connect); 3] = [
        ("Cinderblock", "CINDERBLOCK", |a| Box::new(Server::new(a)), |a| Box::new(Server::new(a))),
        ("Redis (script)", "REDIS", |a| Box::new(Redis::new(a)), |a| Box::new(Redis::new(a))),
        (
            "PostgreSQL",
            "POSTGRES",
            |a| Box::new(Postgres::new(a)),
            |a| Box::new(Postgres::attach(a)),
        ),
    ];
    let mut truth: Option<Vec<bool>> = None;
    for (name, var, first, more) in systems {
        let Ok(at) = std::env::var(var) else { continue };
        let mut s = first(&at);
        s.load(&w);
        let mut look = || (0..5_000).map(|i| s.valid(i * 59)).collect::<Vec<bool>>();
        let before = look();
        assert_eq!(*truth.get_or_insert(before.clone()), before);
        for clients in [1, 4, 16, 64] {
            let go = Arc::new(Barrier::new(clients));
            let all: Vec<[Vec<f64>; 2]> = std::thread::scope(|scope| {
                let part = sources.len() / clients;
                let one = |i: usize| {
                    let (s, w, go) = (more(&at), w.clone(), go.clone());
                    let own = &sources[i * part..(i + 1) * part];
                    scope.spawn(move || client(s, &w, own, i as u64 + 1, &go))
                };
                let threads: Vec<_> = (0..clients).map(one).collect();
                threads.into_iter().map(|t| t.join().unwrap()).collect()
            });
            // Everything was restored, so all is as before.
            assert_eq!(look(), before, "{name} with {clients} clients");
            let of = |kind: usize| {
                let mut l: Vec<f64> = all.iter().flat_map(|t| t[kind].iter().copied()).collect();
                l.sort_by(f64::total_cmp);
                l
            };
            let (reads, changes) = (of(0), of(1));
            let rate = (reads.len() + changes.len()) as f64 / TIME.as_secs_f64();
            let at = |l: &[f64], p: f64| l[(l.len() as f64 * p) as usize];
            println!(
                "| {name} | {clients} | {rate:.0} | {:.0} us | {:.0} us | {:.0} us | {:.0} us |",
                at(&reads, 0.5),
                at(&reads, 0.99),
                at(&changes, 0.5),
                at(&changes, 0.99)
            );
        }
    }
    println!();
}
