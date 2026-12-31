//! The workloads. Two are simulated, and one is real: the packages of crates.io.
use std::collections::HashMap;

pub enum Op {
    /// A new item, or another basis for an old one. Without inputs, a source.
    Add(u32, Vec<u32>),
    Remove(Vec<u32>),
    Restore(Vec<u32>),
    Valid(u32),
}
/// Changes that are made at once.
pub struct Group {
    pub take: Vec<u32>,
    pub back: Vec<u32>,
    pub new: Vec<(u32, Vec<u32>)>,
}

impl World {
    /// Groups of so many changes: a quarter removals, a quarter restores of what the group before has
    /// removed, and half new bases.
    pub fn groups(&self, count: usize, size: usize) -> Vec<Group> {
        let mut r = Random(size as u64);
        let mut last = Vec::new();
        let group = |_| {
            let some = |r: &mut Random, n: usize| -> Vec<u32> {
                (0..n).map(|_| r.below(self.items) as u32).collect()
            };
            let mut take = some(&mut r, size.div_ceil(4));
            take.sort();
            take.dedup();
            take.retain(|x| !last.contains(x));
            let back = std::mem::replace(&mut last, take.clone());
            let new = (0..size / 2).map(|_| {
                let x = r.below(self.items) as u32;
                let k = r.range((1, 3));
                let mut inputs = some(&mut r, k);
                inputs.sort();
                inputs.dedup();
                (x, inputs)
            });
            Group { take, back, new: new.collect() }
        };
        (0..count).map(group).collect()
    }
}

pub struct World {
    pub name: &'static str,
    /// Items that exist at the start. More can come with `Op::Add`.
    pub items: usize,
    /// Bases at the start. Without inputs, the item is a source.
    pub bases: Vec<(u32, Vec<u32>)>,
    pub ops: Vec<Op>,
}

pub struct Random(pub u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// From `a` to `b`, both included.
    pub fn range(&mut self, (a, b): (usize, usize)) -> usize {
        a + self.below(b - a + 1)
    }
}

/// Facts, conclusions and conclusions from those, by an agent that goes on working. Items
/// mostly rest on recent ones, and some on popular ones.
pub fn agent_memory() -> World {
    let mut r = Random(1);
    let start = 300_000;
    fn basis(r: &mut Random, x: usize) -> Vec<u32> {
        let k = r.range((1, 4));
        let mut v: Vec<u32> = (0..k)
            .map(|_| {
                if r.unit() < 0.7 {
                    x - 1 - r.below(x.min(20_000))
                } else {
                    (x as f64 * r.unit().powi(3)) as usize
                }
            } as u32)
            .collect();
        v.sort();
        v.dedup();
        v
    }
    let mut bases = Vec::new();
    for x in 0..start {
        // 40% documents and tool results, 60% conclusions, some with a second basis.
        if x < 100 || r.unit() < 0.4 {
            bases.push((x as u32, vec![]));
        } else {
            for _ in 0..1 + (r.unit() < 0.4) as usize {
                bases.push((x as u32, basis(&mut r, x)));
            }
        }
    }
    let sources: Vec<u32> = bases.iter().filter(|b| b.1.is_empty()).map(|b| b.0).collect();
    let (mut ops, mut n, mut removed) = (Vec::new(), start, Vec::new());
    for _ in 0..50_000 {
        ops.push(match r.below(100) {
            0..70 => Op::Valid(r.below(n) as u32),
            70..76 => {
                n += 1;
                Op::Add(n as u32 - 1, vec![])
            }
            76..91 => {
                n += 1;
                Op::Add(n as u32 - 1, basis(&mut r, n - 1))
            }
            91..95 => {
                // An old conclusion is confirmed by something that can be newer.
                let mut x = 100 + r.below(n - 100);
                // Not one that was removed, as Cinderblock would bring it back.
                while removed.contains(&(x as u32)) {
                    x = 100 + r.below(n - 100);
                }
                let y = r.below(n);
                Op::Add(x as u32, vec![if x == y { 0 } else { y as u32 }])
            }
            95..99 => {
                let x = sources[r.below(sources.len())];
                if !removed.contains(&x) {
                    removed.push(x);
                }
                Op::Remove(vec![x])
            }
            _ if removed.is_empty() => Op::Valid(0),
            _ => {
                let i = r.below(removed.len());
                Op::Restore(vec![removed.swap_remove(i)])
            }
        });
    }
    World { name: "AI agent memory", items: start, bases, ops }
}

/// Data sets, features, models and reports. Then data sets turn out to be corrupt.
pub fn lineage() -> World {
    let mut r = Random(2);
    let layers = [
        (2_500, (1, 1), (0, 0), 0.0),
        (50_000, (1, 1), (1, 3), 1.5),
        (150_000, (1, 1), (1, 4), 1.3),
        (150_000, (1, 2), (1, 2), 1.3),
    ];
    let mut order: Vec<(f64, usize)> = Vec::new();
    for (l, layer) in layers.iter().enumerate() {
        order.extend((0..layer.0).map(|_| (r.unit() + 0.05 * l as f64, l)));
    }
    order.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut by: Vec<Vec<u32>> = vec![Vec::new(); layers.len()];
    let mut bases = Vec::new();
    for (x, &(_, l)) in order.iter().enumerate() {
        let l = if l > 0 && by[l - 1].is_empty() { 0 } else { l };
        if l == 0 {
            bases.push((x as u32, vec![]));
        } else {
            let (_, count, inputs, skew) = layers[l];
            for _ in 0..r.range(count) {
                let pool = &by[l - 1];
                let mut v: Vec<u32> = (0..r.range(inputs))
                    .map(|_| pool[(pool.len() as f64 * r.unit().powf(skew)) as usize])
                    .collect();
                v.sort();
                v.dedup();
                bases.push((x as u32, v));
            }
        }
        by[l].push(x as u32);
    }
    let mut ops = Vec::new();
    for _ in 0..300 {
        let x = by[0][r.below(by[0].len())];
        ops.push(Op::Remove(vec![x]));
        ops.push(Op::Restore(vec![x]));
    }
    World { name: "Data and ML lineage", items: order.len(), bases, ops }
}

/// What can be reached from some roots by following references, as in a web of pages or
/// objects in memory. Full of loops: most items can reach most others.
pub fn references() -> World {
    let mut r = Random(4);
    let n = 200_000;
    let mut bases: Vec<(u32, Vec<u32>)> = (0..1_000).map(|x| (x, vec![])).collect();
    for x in 0..n {
        for _ in 0..3 {
            // Half of the references stay close.
            let y = if r.unit() < 0.5 { (x + n - 50 + r.below(100)) % n } else { r.below(n) };
            if x != y {
                bases.push((y as u32, vec![x as u32]));
            }
        }
    }
    let mut ops = Vec::new();
    for i in 0..2_000 {
        let k = if i % 10 == 0 { 1_000 } else { 1 };
        let xs: Vec<u32> = (0..k).map(|_| r.below(n) as u32).collect();
        ops.push(Op::Remove(xs.clone()));
        ops.push(Op::Restore(xs));
    }
    World { name: "References (full of loops)", items: n, bases, ops }
}

/// Claims that confirm each other, in no order of time: the worst for an algorithm that
/// relies on what was there first.
pub fn confirmations() -> World {
    let mut r = Random(5);
    let n = 200_000;
    let mut bases: Vec<(u32, Vec<u32>)> = Vec::new();
    for x in 0..n {
        if r.unit() < 0.2 {
            bases.push((x as u32, vec![]));
        }
    }
    for _ in 0..2 * n {
        let x = r.below(n);
        let mut v: Vec<u32> = (0..1 + r.below(3)).map(|_| r.below(n) as u32).collect();
        v.retain(|&y| y != x as u32);
        v.sort();
        v.dedup();
        if !v.is_empty() {
            bases.push((x as u32, v));
        }
    }
    let sources: Vec<u32> = bases.iter().filter(|b| b.1.is_empty()).map(|b| b.0).collect();
    let mut ops = Vec::new();
    for i in 0..2_000 {
        let k = if i % 10 == 0 { 400 } else { 1 };
        let xs: Vec<u32> = (0..k).map(|_| sources[r.below(sources.len())]).collect();
        ops.push(Op::Remove(xs.clone()));
        ops.push(Op::Restore(xs));
    }
    World { name: "Confirmations (in no order)", items: n, bases, ops }
}

pub fn read_graph(path: &str, mut each: impl FnMut(u32, Vec<u32>)) -> usize {
    use std::io::BufRead;
    let mut lines = std::io::BufReader::new(std::fs::File::open(path).unwrap()).lines();
    let n = lines.next().unwrap().unwrap().parse().unwrap();
    for line in lines {
        let line = line.unwrap();
        let mut v = line.split(' ').map(|w| w.parse().unwrap());
        each(v.next().unwrap(), v.collect());
    }
    n
}
/// Kind, name and versions.
pub fn read_removals(path: &str) -> Vec<(String, String, Vec<u32>)> {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines()
        .map(|l| {
            let mut w = l.split(' ');
            let (kind, name) = (w.next().unwrap().into(), w.next().unwrap().into());
            (kind, name, w.map(|x| x.parse().unwrap()).collect())
        })
        .collect()
}

/// The packages of crates.io on a day. Versions are withdrawn: single ones, all that a
/// security advisory concerns, and whole packages.
pub fn crates(dir: &str) -> World {
    let mut bases = Vec::new();
    let items = read_graph(&format!("{dir}/crates2020.graph"), |x, inputs| bases.push((x, inputs)));
    let mut r = Random(3);
    let removals = read_removals(&format!("{dir}/crates2020.removals"));
    let packages: Vec<_> = removals.iter().filter(|x| x.0 == "package").collect();
    let versions: usize = packages.iter().map(|p| p.2.len()).sum();
    let mut sets: Vec<Vec<u32>> = Vec::new();
    for _ in 0..500 {
        let mut i = r.below(versions);
        let p = packages
            .iter()
            .find(|p| {
                p.2.len() > i || {
                    i -= p.2.len();
                    false
                }
            })
            .unwrap();
        sets.push(vec![p.2[i]]);
    }
    sets.extend(removals.iter().filter(|x| x.0 == "advisory").map(|x| x.2.clone()));
    let some: HashMap<&str, ()> = [
        "libc",
        "serde",
        "log",
        "rand",
        "lazy_static",
        "syn",
        "bitflags",
        "time",
        "regex",
        "tokio",
    ]
    .iter()
    .map(|&n| (n, ()))
    .collect();
    sets.extend(packages.iter().filter(|p| some.contains_key(&p.1[..])).map(|p| p.2.clone()));
    for _ in 0..200 {
        sets.push(packages[r.below(packages.len())].2.clone());
    }
    let ops = sets.into_iter().flat_map(|s| [Op::Remove(s.clone()), Op::Restore(s)]).collect();
    World { name: "Rust packages (real)", items, bases, ops }
}
