//! How long others wait while something large happens, with all of crates.io in the server at
//! CINDERBLOCK.
use crate::resp::Resp;
use crate::world::{read_graph, read_removals};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::time::{Duration, Instant};

pub fn run(dir: &str) {
    let address = &std::env::var("CINDERBLOCK").unwrap();
    println!("## Pauses\n");
    // A name can have no @ in it.
    let names: Vec<String> = std::fs::read_to_string(format!("{dir}/crates.names"))
        .unwrap()
        .lines()
        .map(|n| n.replace('@', ":"))
        .collect();
    let mut c = Resp::connect(address);
    let start = Instant::now();
    for part in names.chunks(100) {
        let words: Vec<&str> = ["EXPECT"].into_iter().chain(part.iter().map(|n| &n[..])).collect();
        c.queue(&words);
    }
    let mut n = names.len().div_ceil(100);
    read_graph(&format!("{dir}/crates.graph"), |x, inputs| {
        let mut words = vec!["ADD", &names[x as usize]];
        if !inputs.is_empty() {
            words.extend(["BASED", "ON"]);
            words.extend(inputs.iter().map(|&i| &names[i as usize][..]));
        }
        c.queue(&words);
        n += 1;
    });
    c.flush();
    println!("Loaded with {n} commands in {:.0} s.\n", start.elapsed().as_secs_f64());
    let info = c.ask(&["INFO"]);
    println!("```\n{}```\n", info.text().replace('\r', ""));
    let quote = read_removals(&format!("{dir}/crates.removals"))
        .into_iter()
        .find(|r| r.1 == "quote")
        .unwrap()
        .2;
    let items: Vec<&str> = quote.iter().map(|&x| &names[x as usize][..]).collect();
    let with = |first: &'static str, last: &[&'static str]| {
        let mut words = vec![first];
        words.extend(&items);
        words.extend(last);
        words
    };
    println!("| Meanwhile | Its time, alone | With others | Reads: median | p99.9 | longest | Additions: median | p99.9 | longest |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (what, words) in [
        ("nothing", Vec::new()),
        ("dry run", with("REMOVE", &["DRY", "RUN", "COUNT"])),
        ("removal", with("REMOVE", &["COUNT"])),
        ("restore, all names", with("RESTORE", &[])),
        ("removal, all names", with("REMOVE", &[])),
    ] {
        let alone = Instant::now();
        if !words.is_empty() {
            c.skip(&words);
        }
        let alone = alone.elapsed();
        match words.first() {
            Some(&"REMOVE") if !words.contains(&"DRY") => c.skip(&with("RESTORE", &[])),
            Some(&"RESTORE") => c.skip(&with("REMOVE", &["COUNT"])),
            _ => {}
        }
        std::thread::sleep(Duration::from_secs(2));
        let over = &AtomicBool::new(false);
        let (time, reads, writes) = std::thread::scope(|scope| {
            let read = scope.spawn(|| {
                let mut c = Resp::connect(address);
                let mut i = 0;
                measure(over, || {
                    i = (i + 7_919_113) % names.len();
                    c.ask(&["VALID", &names[i]]);
                })
            });
            let write = scope.spawn(|| {
                let mut c = Resp::connect(address);
                let mut i = 0;
                let tag = format!("{what}{:?}", Instant::now()).replace(' ', "");
                measure(over, || {
                    i += 1;
                    let on = &names[(i * 7_919_113) % names.len()];
                    c.ask(&["ADD", &format!("new-{tag}-{i}"), "BASED", "ON", on]);
                })
            });
            std::thread::sleep(Duration::from_millis(200));
            let start = Instant::now();
            if words.is_empty() {
                std::thread::sleep(Duration::from_secs(1));
            } else {
                c.skip(&words);
            }
            let time = start.elapsed();
            // What is left to do afterwards counts as well.
            std::thread::sleep(Duration::from_millis(800));
            over.store(true, Relaxed);
            (time, read.join().unwrap(), write.join().unwrap())
        });
        println!(
            "| {what} | {:.2} s | {:.2} s | {reads} | {writes} |",
            alone.as_secs_f64(),
            time.as_secs_f64()
        );
    }
    println!();
}

fn measure(over: &AtomicBool, mut one: impl FnMut()) -> String {
    let mut times = Vec::new();
    while !over.load(Relaxed) {
        let start = Instant::now();
        one();
        times.push(start.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    let n = times.len();
    format!("{:.3} ms | {:.1} ms | {:.1} ms", times[n / 2], times[n * 999 / 1000], times[n - 1])
}
