//! Runs the same operations on several systems and compares all answers.
//!
//! Usage: cinderblock-bench memory|lineage|crates DATA, with the addresses of the servers in
//! CINDERBLOCK, REDIS, FALKOR and POSTGRES. Or: cinderblock-bench registry DATA
mod clients;
mod dataflow;
mod groups;
mod pauses;
mod published;
mod registry;
mod resp;
mod scale;
mod state;
mod stores;
mod world;

use std::time::{Duration, Instant};
use stores::*;
use world::{Op, World};

/// The kinds of operations, with a change split by how many items it concerns.
const KINDS: [&str; 6] =
    ["Valid?", "Add", "Restore", "Remove, <10", "Remove, 10-999", "Remove, 1000+"];

struct Result {
    name: &'static str,
    load: Duration,
    times: [Vec<Duration>; 6],
    answers: Vec<u64>,
    finished: bool,
}

/// How often the published algorithms are measured, and on workloads that take some of them minutes.
const TURNS: usize = 15;
const FEW_TURNS: usize = 3;

impl Result {
    /// Takes the shorter time of each operation.
    fn shorten(&mut self, other: Result) {
        assert_eq!(self.answers, other.answers);
        self.load = self.load.min(other.load);
        for (a, b) in self.times.iter_mut().flatten().zip(other.times.into_iter().flatten()) {
            *a = b.min(*a);
        }
    }
}

pub fn digest(mut xs: Vec<u32>) -> (usize, u64) {
    xs.sort_unstable();
    let h =
        xs.iter().fold(7u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100_0000_01b3).rotate_left(17));
    (xs.len(), h)
}

fn run(s: &mut dyn Store, w: &World, limit: Duration) -> Result {
    let start = Instant::now();
    s.load(w);
    let load = start.elapsed();
    let mut r =
        Result { name: s.name(), load, times: Default::default(), answers: vec![], finished: true };
    let begin = Instant::now();
    for op in &w.ops {
        if begin.elapsed() > limit {
            r.finished = false;
            break;
        }
        let start = Instant::now();
        let (kind, xs) = match op {
            Op::Valid(x) => (0, vec![s.valid(*x) as u32]),
            Op::Add(x, inputs) => (1, s.add(*x, inputs)),
            Op::Restore(xs) => (2, s.restore(xs)),
            Op::Remove(xs) => (3, s.remove(xs)),
        };
        let time = start.elapsed();
        let (n, h) = digest(xs);
        let kind = if kind == 3 { 3 + (n >= 10) as usize + (n >= 1000) as usize } else { kind };
        r.times[kind].push(time);
        r.answers.push(h);
    }
    eprintln!(
        "{} loaded in {:.1} s, {} operations in {:.1} s",
        r.name,
        load.as_secs_f64(),
        r.answers.len(),
        begin.elapsed().as_secs_f64()
    );
    r
}

fn memory(var: &str) -> String {
    let Ok(pid) = std::env::var(format!("{var}_PID")) else { return "-".into() };
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmRSS")).unwrap_or("VmRSS 0 kB");
    let kb: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
    format!("{} MB", kb / 1024)
}

pub fn show(t: Duration) -> String {
    let us = t.as_secs_f64() * 1e6;
    if us < 10.0 {
        format!("{us:.2} us")
    } else if us < 1e4 {
        format!("{us:.0} us")
    } else {
        format!("{:.1} ms", us / 1e3)
    }
}

/// How many items Cinderblock voids for a moment, although they have another basis.
fn waste(w: &World) {
    let mut e = Embedded::default();
    e.load(w);
    let (mut lost, mut steps, mut brief) = (0, 0, 0);
    for op in &w.ops {
        match op {
            Op::Remove(xs) => {
                (e.0.steps, e.0.brief) = (0, 0);
                lost += e.remove(xs).len();
                steps += e.0.steps;
                brief += e.0.brief;
            }
            Op::Add(x, inputs) => drop(e.add(*x, inputs)),
            Op::Restore(xs) => drop(e.restore(xs)),
            Op::Valid(_) => {}
        }
    }
    println!("Removals: {lost} items void, {brief} more for a moment, {steps} steps.\n");
}

/// The published algorithms, in process, and what they do per item.
fn algorithms(dir: &str) {
    use published::{Published, Way};
    let worlds = [
        (world::agent_memory(), TURNS),
        (world::lineage(), TURNS),
        (world::crates(dir), TURNS),
        (world::references(), FEW_TURNS),
        (world::confirmations(), FEW_TURNS),
    ];
    let only = std::env::var("ONLY").unwrap_or_default();
    for (w, turns) in worlds.into_iter().filter(|w| w.0.name.contains(&only)) {
        println!("## {}\n", w.name);
        let inputs: usize = w.bases.iter().map(|b| b.1.len()).sum();
        println!(
            "{} items, {} bases, {inputs} inputs, {} operations.\n",
            w.items,
            w.bases.len(),
            w.ops.len()
        );
        // Nobody is stopped, as the means would be about other operations then.
        let limit = Duration::MAX;
        waste(&w);
        // Anything after the directory leaves out the others.
        let ours = std::env::args().count() > 3;
        let ways = [Way::DeleteRederive, Way::BackwardForward, Way::Rounds];
        let mut all: Vec<Result> = Vec::new();
        // The systems take turns, and the shortest time of each operation counts, as other work of
        // the machine only makes times longer. All have the same number of turns.
        for turn in 0..turns {
            for i in 0..=if ours { 0 } else { ways.len() } {
                let r = match i {
                    0 => run(&mut Embedded::default(), &w, limit),
                    _ => run(&mut Published::new(ways[i - 1]), &w, limit),
                };
                match turn {
                    0 => all.push(r),
                    _ => all[i].shorten(r),
                }
            }
        }
        table(&mut all, &[]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let w = match &args[1][..] {
        "memory" => world::agent_memory(),
        "lineage" => world::lineage(),
        "crates" => world::crates(&args[2]),
        "algorithms" => return algorithms(&args[2]),
        "groups" => return groups::run(&args[2]),
        "clients" => return clients::run(),
        "registry" => return registry::run(&args[2]),
        "scale" => return scale::run(args[2].parse().unwrap()),
        "pauses" => return pauses::run(&args[2]),
        _ => panic!("unknown workload"),
    };
    let inputs: usize = w.bases.iter().map(|b| b.1.len()).sum();
    println!("## {}\n", w.name);
    println!(
        "{} items, {} bases, {inputs} inputs, {} operations.\n",
        w.items,
        w.bases.len(),
        w.ops.len()
    );
    let limit = Duration::from_secs(300);
    let mut all = Vec::new();
    let mut embedded = Embedded::default();
    all.push(run(&mut embedded, &w, limit));
    embedded.0.check();
    println!(
        "Graph of Cinderblock: {} MB, {} sets of inputs\n",
        embedded.0.bytes() >> 20,
        embedded.0.sets()
    );
    drop(embedded);
    let world = std::sync::Arc::new(w);
    let copy = world.clone();
    all.push(timely::execute_directly(move |worker| {
        run(&mut dataflow::Dataflow::new(worker), &copy, limit)
    }));
    let w = &*world;
    let mut memories = vec!["-".to_string(); 2];
    for var in ["CINDERBLOCK", "REDIS", "FALKOR", "POSTGRES"] {
        let Ok(at) = std::env::var(var) else { continue };
        let mut s: Box<dyn Store> = match var {
            "CINDERBLOCK" => Box::new(Server::new(&at)),
            "REDIS" => Box::new(Redis::new(&at)),
            "FALKOR" => Box::new(Falkor::new(&at)),
            _ => Box::new(Postgres::new(&at)),
        };
        all.push(run(&mut *s, w, limit));
        memories.push(memory(var));
    }
    table(&mut all, &memories);
    recursive(w);
}

/// What the databases can do on their own: find all items downstream with one recursive query. For the
/// first removals, after all operations.
fn recursive(w: &World) {
    let removals: Vec<&[u32]> = w
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Remove(xs) => Some(&xs[..]),
            _ => None,
        })
        .take(300)
        .collect();
    let mut graph = Embedded::default();
    graph.load(w);
    let void: usize = removals.iter().map(|xs| graph.0.dry_remove(xs).len()).sum();
    println!(
        "A recursive query for {} of these removals. On average, {} items become void.\n",
        removals.len(),
        void / removals.len()
    );
    println!(
        "| Mean time | One query | Items that it finds | Stopped after 10 s |\n|---|---|---|---|"
    );
    let ask = |name: &str, find: &mut dyn FnMut(&[u32]) -> Option<usize>| {
        let (begin, mut spent, mut found, mut done, mut late) =
            (Instant::now(), Duration::ZERO, 0, 0, 0);
        for xs in &removals {
            if begin.elapsed().as_secs() > 60 {
                break;
            }
            let start = Instant::now();
            match find(xs) {
                Some(n) => found += n,
                None => late += 1,
            }
            spent += start.elapsed();
            done += 1;
        }
        let mean = found / (done - late).max(1);
        println!("| {name} | {} | {mean} | {late} of {done} |", show(spent / done as u32));
    };
    if let Ok(at) = std::env::var("FALKOR") {
        let mut s = Falkor::new(&at);
        ask("FalkorDB", &mut |xs| s.downstream(xs));
    }
    if let Ok(at) = std::env::var("POSTGRES") {
        let mut s = Postgres::attach(&at);
        ask("PostgreSQL", &mut |xs| Some(s.downstream(xs)));
    }
    println!();
}

/// Compares all answers and prints the times.
fn table(all: &mut [Result], memories: &[String]) {
    for r in &*all {
        let wrong = r.answers.iter().zip(&all[0].answers).position(|(a, b)| a != b);
        assert_eq!(wrong, None, "{} gives another answer", r.name);
        assert!(r.answers.len() == all[0].answers.len() || !r.finished);
    }
    println!("All {} gave the same answers.\n", all.len());
    print!("| Mean time (p99) |");
    let kinds: Vec<usize> = (0..6).filter(|&k| !all[0].times[k].is_empty()).collect();
    kinds.iter().for_each(|&k| print!(" {}, {}x |", KINDS[k], all[0].times[k].len()));
    println!(" Load | Memory |\n|---|{}---|---|", "---|".repeat(kinds.len()));
    for (i, r) in all.iter_mut().enumerate() {
        let m = memories.get(i).map_or("-", |m| m);
        print!("| {}{} |", r.name, if r.finished { "" } else { " (stopped)" });
        for &k in &kinds {
            let t = &mut r.times[k];
            t.sort();
            if t.is_empty() {
                print!(" - |");
                continue;
            }
            let mean = t.iter().sum::<Duration>() / t.len() as u32;
            print!(" {} ({}) |", show(mean), show(t[t.len() * 99 / 100]));
        }
        println!(" {} | {m} |", show(r.load));
    }
    println!();
}
