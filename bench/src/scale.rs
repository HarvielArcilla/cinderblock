//! One large graph in process, to see what fits and whether speed holds.
use crate::stores::now;
use cinderblock::graph::Graph;
use std::time::Instant;

fn memory() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("VmRSS")).unwrap();
    line.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap() * 1024.0
}

/// Four of five items have one basis, the others two. One basis in four has three inputs, which
/// eight items share. Inputs are mostly recent, and from the same million items.
const GROUP: u32 = 1_000_000;

pub fn run(n: u32) {
    println!("## A graph with {n} items\n");
    let mut r = 1u64;
    let mut below = move |n: u32| {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        (((r >> 32) * n as u64) >> 32) as u32
    };
    let mut g = Graph::default();
    let before = memory();
    let start = Instant::now();
    let (mut bases, mut inputs) = (0u64, 0u64);
    let mut set = vec![0, 1, 2];
    for x in 0..n {
        g.begin(now());
        g.add_item().unwrap();
        let own = x % GROUP;
        if own < 1000 {
            g.add_source(x).unwrap();
            continue;
        }
        let mut near = || {
            let back = 1 << below(32 - own.leading_zeros());
            x - 1 - below(back.min(own))
        };
        let (a, b, c) = (near(), near(), near());
        if x % 32 == 0 || own == 1000 {
            set = vec![a, b, c];
        }
        let mut basis = if x % 32 < 8 { set.clone() } else { vec![a] };
        inputs += basis.len() as u64;
        g.add_basis(x, &mut basis).unwrap();
        bases += 1;
        if x % 5 == 0 {
            g.add_basis(x, &mut vec![b]).unwrap();
            bases += 1;
            inputs += 1;
        }
    }
    let time = start.elapsed().as_secs_f64();
    let used = memory() - before;
    println!(
        "{bases} bases, {inputs} inputs. Built in {time:.0} s. {:.2} GB of memory, {:.0} bytes per item, {:.0} per item or basis.\n",
        used / 1e9, used / n as f64, used / (n as u64 + bases) as f64
    );
    println!("| Removed | Items that become void | For real | As a plan, 1 core | 2 cores |\n|---|---|---|---|---|");
    let mut small = Vec::new();
    for i in 0..20_000u32 {
        let x = (i as u64 * 2_654_435_761 % n as u64) as u32;
        if x % GROUP < 100_000 {
            continue;
        }
        let start = Instant::now();
        let k = g.dry_remove(&[x]).len();
        if k < 10 {
            small.push(start.elapsed());
        }
    }
    small.sort();
    let us = |d: std::time::Duration| d.as_secs_f64() * 1e6;
    println!(
        "| an item (median, p99) | fewer than 10 | {:.1} us, {:.1} us | | |",
        us(small[small.len() / 2]),
        us(small[small.len() * 99 / 100])
    );
    for groups in [1, 5] {
        if groups * GROUP > n {
            break;
        }
        // Everything that a group rests on.
        let xs: Vec<u32> =
            (0..groups).flat_map(|k| (0..1000).map(move |i| k * GROUP + i)).collect();
        g.begin(now());
        let start = Instant::now();
        let void = g.remove(&xs).unwrap().len();
        let mut times = vec![start.elapsed()];
        g.begin(now());
        g.restore(&xs).unwrap();
        for threads in [1, 2] {
            (g.threads, g.small) = (threads, 0);
            let start = Instant::now();
            assert_eq!(g.dry_remove(&xs).len(), void);
            times.push(start.elapsed());
        }
        g.small = u64::MAX;
        let times: Vec<String> =
            times.iter().map(|t| format!("{:.1} ms", t.as_secs_f64() * 1e3)).collect();
        println!("| all sources of {groups} million items | {void} | {} |", times.join(" | "));
    }
    println!();
}
