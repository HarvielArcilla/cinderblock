//! All of crates.io today, only in Cinderblock.
use crate::stores::now;
use crate::world::{read_graph, read_removals};
use cinderblock::graph::Graph;
use std::time::Instant;

pub fn run(dir: &str) {
    println!("## All of crates.io today\n");
    let mut g = Graph::default();
    let (mut inputs, mut bases, mut spent) = (0, 0, std::time::Duration::ZERO);
    let n = std::fs::read_to_string(format!("{dir}/crates.names")).unwrap().lines().count();
    (0..n).for_each(|_| _ = g.add_item().unwrap());
    read_graph(&format!("{dir}/crates.graph"), |x, mut v| {
        bases += 1;
        inputs += v.len();
        let start = Instant::now();
        g.begin(now());
        if v.is_empty() {
            g.add_source(x).unwrap();
        } else {
            g.add_basis(x, &mut v).unwrap();
        }
        spent += start.elapsed();
    });
    println!(
        "{n} items ({} valid), {bases} bases, {inputs} inputs, {} shared sets. Built in {:.1} s, {} MB, {} bytes per item, {} per item or basis.\n",
        g.valid(), g.sets(), spent.as_secs_f64(), g.bytes() >> 20, g.bytes() / n, g.bytes() / (n + bases)
    );
    println!("Of this, history: {} MB\n", g.history_bytes() >> 20);
    let names: Vec<String> = std::fs::read_to_string(format!("{dir}/crates.names"))
        .unwrap()
        .lines()
        .map(Into::into)
        .collect();
    let mut rows = Vec::new();
    for (kind, name, versions) in read_removals(&format!("{dir}/crates.removals")) {
        let start = Instant::now();
        let void = g.dry_remove(&versions);
        let time = start.elapsed();
        // Versions of packages, without requirements and what was removed itself.
        let fell = void.iter().filter(|&&x| !names[x as usize].contains(' ')).count();
        let own = versions.iter().filter(|v| void.contains(v)).count();
        rows.push((time, kind, name, versions.len(), fell - own, void.len()));
    }
    println!("| Removed in a dry run | Versions | Others that can no longer be built | All void items | Time |\n|---|---|---|---|---|");
    let advisories = || rows.iter().filter(|r| r.1 == "advisory");
    let mut top: Vec<_> = advisories().collect();
    top.sort_by_key(|r| std::cmp::Reverse(r.4));
    let mut packages: Vec<_> = rows.iter().filter(|r| r.1 == "package").collect();
    packages.sort_by_key(|r| std::cmp::Reverse(r.4));
    for r in top.iter().take(5).chain(packages.iter().take(8)) {
        println!(
            "| {} {} | {} | {} | {} | {:.1} ms |",
            r.1,
            r.2,
            r.3,
            r.4,
            r.5,
            r.0.as_secs_f64() * 1e3
        );
    }
    for kind in ["advisory", "package"] {
        let mut t: Vec<_> = rows.iter().filter(|r| r.1 == kind).map(|r| r.0).collect();
        t.sort();
        println!(
            "\n{} of kind {kind}: median {:.1} us, p99 {:.1} ms, slowest {:.1} ms",
            t.len(),
            t[t.len() / 2].as_secs_f64() * 1e6,
            t[t.len() * 99 / 100].as_secs_f64() * 1e3,
            t[t.len() - 1].as_secs_f64() * 1e3
        );
    }
    let quote = read_removals(&format!("{dir}/crates.removals"))
        .into_iter()
        .find(|r| r.1 == "quote")
        .unwrap();
    g.begin(now());
    let start = Instant::now();
    let void = g.remove(&quote.2).unwrap().len();
    println!(
        "\nRemoving package quote for real: {void} void items in {:.1} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
}
