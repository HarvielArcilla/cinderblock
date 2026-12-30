//! Turns the crates.io index and the RustSec advisories into a graph for the
//! benchmark: which versions of which packages can still be built?
//!
//! A version can be built if each of its required dependencies can be met. A
//! dependency can be met by any matching version that can itself be built. So
//! versions are items with one basis, and requirements such as `serde ^1.0.100` are
//! items with a basis for each version that matches.
//!
//! Usage: extract INDEX ADVISORIES DIRECTORY NAME [DAY]
use semver::{Version, VersionReq};
use std::collections::{HashMap, HashSet};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

#[derive(serde::Deserialize)]
struct Dep {
    name: String,
    req: String,
    #[serde(default)]
    optional: bool,
    kind: Option<String>,
    target: Option<String>,
    package: Option<String>,
}
#[derive(serde::Deserialize)]
struct Line {
    name: String,
    vers: String,
    deps: Vec<Dep>,
    yanked: bool,
    #[serde(default)]
    pubtime: String,
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with('.') || name == "config.json" {
            continue;
        }
        if e.file_type().unwrap().is_dir() {
            files(&e.path(), out);
        } else {
            out.push(e.path());
        }
    }
}

/// `patched` and `unaffected` of an advisory, which is TOML in a Markdown file.
fn ranges(text: &str, key: &str) -> Vec<VersionReq> {
    let Some(at) = text.find(&format!("\n{key} =")) else { return Vec::new() };
    let rest = &text[at..];
    let (Some(a), Some(b)) = (rest.find('['), rest.find(']')) else { return Vec::new() };
    rest[a..b].split('"').skip(1).step_by(2).filter_map(|r| VersionReq::parse(r).ok()).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Only what was published before a day such as 2021-01-01.
    let before = args.get(5).map_or("9", |a| a.as_str());
    let mut paths = Vec::new();
    files(Path::new(&args[1]), &mut paths);
    // Versions that are not yanked, in the order of the index, which is that of publication.
    let mut packages: HashMap<String, Vec<(Version, u32)>> = HashMap::new();
    // Requirements by number, as there are few different ones.
    let mut reqs: HashMap<(String, String), u32> = HashMap::new();
    let mut names: Vec<(String, String)> = Vec::new();
    let mut versions: Vec<Box<[u32]>> = Vec::new();
    let out = |kind: &str| BufWriter::new(std::fs::File::create(format!("{}/{}.{kind}", args[3], args[4])).unwrap());
    let mut list = out("names");
    let (mut yanked, mut odd) = (0, 0);
    for p in &paths {
        for line in std::fs::read_to_string(p).unwrap().lines() {
            let Ok(l) = serde_json::from_str::<Line>(line) else { odd += 1; continue };
            let Ok(v) = Version::parse(&l.vers) else { odd += 1; continue };
            if l.pubtime.as_str() >= before {
                continue;
            }
            if l.yanked {
                yanked += 1;
                continue;
            }
            // Dependencies for tests, optional ones and those of single platforms are not
            // needed in general.
            let deps: Vec<_> = l.deps.into_iter()
                .filter(|d| !d.optional && d.target.is_none() && d.kind.as_deref() != Some("dev"))
                .map(|d| (d.package.unwrap_or(d.name).to_lowercase(), d.req)).collect();
            let mut deps: Vec<u32> = deps.into_iter().map(|d| match reqs.get(&d) {
                Some(&r) => r,
                None => {
                    names.push(d.clone());
                    reqs.insert(d, names.len() as u32 - 1);
                    names.len() as u32 - 1
                }
            }).collect();
            deps.sort();
            deps.dedup();
            packages.entry(l.name.to_lowercase()).or_default().push((v, versions.len() as u32));
            versions.push(deps.into());
            writeln!(list, "{}@{}", l.name, l.vers).unwrap();
        }
    }
    eprintln!("{} packages, {} versions, {yanked} yanked, {odd} not readable", packages.len(), versions.len());
    let n = versions.len() as u32;
    // Items: versions first, then requirements.
    names.iter().for_each(|(name, req)| writeln!(list, "{name} {req}").unwrap());
    let mut graph = out("graph");
    writeln!(graph, "{}", n as usize + names.len()).unwrap();
    let (mut bases, mut inputs) = (versions.len(), 0);
    for (i, deps) in versions.iter().enumerate() {
        inputs += deps.len();
        write!(graph, "{i}").unwrap();
        deps.iter().for_each(|d| write!(graph, " {}", n + d).unwrap());
        writeln!(graph).unwrap();
    }
    for (id, (name, req)) in names.iter().enumerate() {
        let Ok(r) = VersionReq::parse(req) else { continue };
        for (v, i) in packages.get(name).into_iter().flatten() {
            if r.matches(v) {
                writeln!(graph, "{} {i}", n as usize + id).unwrap();
                bases += 1;
                inputs += 1;
            }
        }
    }
    eprintln!("{} requirements, {bases} bases, {inputs} inputs", names.len());
    // Removals: all versions that an advisory concerns, and all versions of a package.
    let mut out = out("removals");
    let mut found = Vec::new();
    files(&Path::new(&args[2]).join("crates"), &mut found);
    found.sort();
    for p in &found {
        let text = std::fs::read_to_string(p).unwrap();
        if text.contains("\nwithdrawn =") {
            continue;
        }
        let package = p.parent().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        let ok: Vec<_> = ranges(&text, "patched").into_iter().chain(ranges(&text, "unaffected")).collect();
        let informational = text.contains("\ninformational =");
        let hit: Vec<u32> = packages.get(&package).into_iter().flatten()
            .filter(|(v, _)| !ok.iter().any(|r| r.matches(v) )).map(|x| x.1).collect();
        if !hit.is_empty() && !informational {
            write!(out, "advisory {}", p.file_stem().unwrap().to_string_lossy()).unwrap();
            hit.iter().for_each(|i| write!(out, " {i}").unwrap());
            writeln!(out).unwrap();
        }
    }
    let used: HashSet<&String> = names.iter().map(|r| &r.0).collect();
    let mut all: Vec<_> = packages.iter().filter(|p| used.contains(p.0)).collect();
    all.sort_by(|a, b| a.0.cmp(b.0));
    for (name, vs) in all {
        write!(out, "package {name}").unwrap();
        vs.iter().for_each(|i| write!(out, " {}", i.1).unwrap());
        writeln!(out).unwrap();
    }
}
