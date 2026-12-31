//! Many changes at once, which is what differential dataflow is made for.
use crate::dataflow::{Changes, Dataflow};
use crate::published::{Published, Way};
use crate::stores::{Embedded, Store};
use crate::world::{self, Group, World};
use crate::{digest, show};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SIZES: [usize; 4] = [10, 100, 1_000, 10_000];
/// Groups of each size, and how often all of it is measured.
const COUNT: usize = 20;
const TURNS: usize = 3;

/// The times of all groups, and what they changed.
type Run = Vec<(Duration, u64)>;

fn measure(s: &mut dyn Store, w: &World, groups: &[Group]) -> Run {
    s.load(w);
    let one = |g: &Group| {
        let start = Instant::now();
        let mut all = s.group(g);
        let time = start.elapsed();
        // What came up an even number of times is as before.
        all.sort_unstable();
        let odd = all.chunk_by(|a, b| a == b).filter(|c| c.len() % 2 == 1);
        (time, digest(odd.map(|c| c[0]).collect()).1)
    };
    groups.iter().map(one).collect()
}

fn dataflow(w: &Arc<World>, groups: &Arc<Vec<Group>>, workers: usize) -> Run {
    let (w, groups, changes) = (w.clone(), groups.clone(), Changes::default());
    let done = timely::execute(timely::Config::process(workers), move |worker| {
        if worker.index() > 0 {
            Dataflow::help(worker, changes.clone());
            return Run::new();
        }
        measure(&mut Dataflow::with(worker, changes.clone()), &w, &groups)
    });
    done.unwrap().join().into_iter().flat_map(|r| r.unwrap()).collect()
}

fn compare(w: World) {
    println!("## Groups of changes: {}\n", w.name);
    let groups: Vec<Group> = SIZES.iter().flat_map(|&n| w.groups(COUNT, n)).collect();
    let (w, groups) = (Arc::new(w), Arc::new(groups));
    let names = [
        "Cinderblock, in process",
        "Differential dataflow, 1 worker",
        "Differential dataflow, 2 workers",
        "Delete/Rederive",
        "Backward/Forward",
        "Rounds",
    ];
    let mut best: Vec<Run> = Vec::new();
    for turn in 0..TURNS {
        for i in 0..names.len() {
            let r = match i {
                0 => measure(&mut Embedded::default(), &w, &groups),
                1 | 2 => dataflow(&w, &groups, i),
                3 => measure(&mut Published::new(Way::DeleteRederive), &w, &groups),
                4 => measure(&mut Published::new(Way::BackwardForward), &w, &groups),
                _ => measure(&mut Published::new(Way::Rounds), &w, &groups),
            };
            if turn == 0 {
                best.push(r);
            } else {
                best[i].iter_mut().zip(r).for_each(|(a, b)| a.0 = a.0.min(b.0));
            }
        }
    }
    let answers = |r: &Run| -> Vec<u64> { r.iter().map(|e| e.1).collect() };
    assert!(best.iter().all(|r| answers(r) == answers(&best[0])), "answers differ");
    println!("All {} gave the same answers.\n", names.len());
    print!("| Mean time for a group of |");
    SIZES.iter().for_each(|n| print!(" {n} |"));
    println!("\n|---|{}", "---|".repeat(SIZES.len()));
    for (name, r) in names.iter().zip(&best) {
        print!("| {name} |");
        for part in r.chunks(COUNT) {
            print!(" {} |", show(part.iter().map(|e| e.0).sum::<Duration>() / COUNT as u32));
        }
        println!();
    }
    println!();
}

pub fn run(dir: &str) {
    compare(world::agent_memory());
    compare(world::lineage());
    compare(world::crates(dir));
}
