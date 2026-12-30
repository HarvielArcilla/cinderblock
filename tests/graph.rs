//! The graph against the proved program and against brute force.
use cinderblock::graph::Graph;

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

fn numbers(line: &str) -> Vec<u32> {
    line.split(' ').skip(1).filter(|w| !w.is_empty()).map(|w| w.parse().unwrap()).collect()
}

/// `lean.trace` is the output of `proofs/Trace.lean`.
#[test]
fn agrees_with_the_proved_program() {
    let (mut g, mut n, mut checked) = (Graph::default(), 0, 0);
    for line in include_str!("lean.trace").lines() {
        let mut v = numbers(line);
        match line.split(' ').next().unwrap() {
            "new" => {
                (g, n) = (Graph::default(), v[0]);
                (0..n).for_each(|_| _ = g.add_item().unwrap());
            }
            "add" if v.len() == 1 => drop(g.add_source(v[0])),
            "add" => drop(g.add_basis(v.remove(0), &mut v).unwrap()),
            "remove" => drop(g.remove(&v)),
            "restore" => drop(g.restore(&v)),
            "valid" => {
                assert_eq!((0..n).filter(|&x| g.is_valid(x)).collect::<Vec<_>>(), v);
                g.check();
                checked += 1;
            }
            _ => panic!("{line}"),
        }
    }
    assert_eq!(checked, 12_000);
}

/// The definition itself: what follows from the sources.
fn truth(sources: &[bool], removed: &[bool], bases: &[(u32, Vec<u32>)]) -> Vec<bool> {
    let mut valid: Vec<bool> = sources.iter().zip(removed).map(|(s, r)| *s && !r).collect();
    loop {
        let mut more = false;
        for (x, inputs) in bases {
            let x = *x as usize;
            if !valid[x] && !removed[x] && inputs.iter().all(|&i| valid[i as usize]) {
                (valid[x], more) = (true, true);
            }
        }
        if !more {
            return valid;
        }
    }
}

/// Larger graphs. `loops` of 0 means that items are only based on earlier ones.
fn random(seed: u64, n: usize, updates: usize, loops: usize) {
    let mut r = Random(seed * 77 + 1);
    let mut g = Graph::default();
    let (mut sources, mut removed) = (vec![false; n], vec![false; n]);
    let mut bases: Vec<(u32, Vec<u32>)> = Vec::new();
    (0..n).for_each(|_| _ = g.add_item().unwrap());
    let mut before = vec![false; n];
    for step in 0..updates {
        let x = r.below(n);
        let mut told: Vec<u32>;
        match r.below(10) {
            _ if step < n && loops == 0 => {
                // Each item gets all its bases at once.
                told = Vec::new();
                for _ in 0..1 + r.below(3) {
                    let mut inputs: Vec<u32> =
                        (0..r.below(4).min(step)).map(|_| r.below(step) as u32).collect();
                    if inputs.is_empty() {
                        sources[step] = true;
                        told.extend(g.add_source(step as u32));
                    } else {
                        bases.push((step as u32, inputs.clone()));
                        told.extend(g.add_basis(step as u32, &mut inputs).unwrap());
                    }
                }
            }
            0..5 if loops > 0 => {
                let k = r.below(4);
                let mut inputs: Vec<u32> = (0..k).map(|_| r.below(n) as u32).collect();
                if k == 0 {
                    sources[x] = true;
                    told = g.add_source(x as u32);
                } else {
                    bases.push((x as u32, inputs.clone()));
                    told = g.add_basis(x as u32, &mut inputs).unwrap();
                }
            }
            0..7 => {
                let xs: Vec<u32> = (0..1 + r.below(4)).map(|_| r.below(n) as u32).collect();
                xs.iter().for_each(|&x| removed[x as usize] = true);
                told = g.remove(&xs);
            }
            _ => {
                let xs: Vec<u32> = (0..1 + r.below(9)).map(|_| r.below(n) as u32).collect();
                xs.iter().for_each(|&x| removed[x as usize] = false);
                told = g.restore(&xs);
            }
        }
        let now = truth(&sources, &removed, &bases);
        let changed: Vec<u32> =
            (0..n as u32).filter(|&x| now[x as usize] != before[x as usize]).collect();
        told.sort_unstable();
        assert_eq!(told, changed, "seed {seed}, step {step}");
        for x in 0..n as u32 {
            assert_eq!(g.is_valid(x), now[x as usize]);
        }
        g.check();
        before = now;
    }
    // Every explanation ends.
    for x in 0..n as u32 {
        let (mut x, mut steps) = (x, 0);
        while let Some(basis) = g.why(x) {
            assert!(basis.iter().all(|&p| g.is_valid(p)) && steps < n);
            (x, steps) = (basis[0], steps + 1);
        }
        assert!(!g.is_valid(x) || g.is_source(x));
    }
}

#[test]
fn agrees_with_the_definition() {
    for seed in 0..60 {
        random(seed, 5 + seed as usize, 300, 1);
        random(seed, 5 + 2 * seed as usize, 400, 0);
    }
}

/// Lean: `no_wasted_work`, `sink_cost`.
#[test]
fn removal_only_follows_what_is_lost() {
    let mut g = Graph::default();
    let n = 100_000;
    (0..n).for_each(|_| _ = g.add_item().unwrap());
    g.add_source(0);
    g.add_source(1);
    for x in 2..n {
        // Everything rests on 0 or 1. Only every hundredth rests on 0 alone.
        g.add_basis(x, &mut vec![0]).unwrap();
        if x % 100 != 0 {
            g.add_basis(x, &mut vec![1]).unwrap();
        }
    }
    g.steps = 0;
    assert_eq!(g.remove(&[0]).len() as u32, 1 + n / 100 - 1);
    assert!(g.steps <= (n + n / 50) as u64);
    g.restore(&[0]);
    // Items with the same inputs share them.
    let mut g = Graph::default();
    (0..1010).for_each(|_| _ = g.add_item().unwrap());
    (0..10).for_each(|x| drop(g.add_source(x)));
    (10..1010).for_each(|x| drop(g.add_basis(x, &mut (0..10).collect()).unwrap()));
    g.steps = 0;
    assert_eq!(
        (g.sets(), g.remove(&(0..10).collect::<Vec<_>>()).len(), g.steps),
        (1, 1010, 1010 + 1000)
    );
}
