//! Test helpers that measure how much memory a running model uses. Models on
//! Apple silicon can sit in memory the usual "resident" figure leaves out (graphics
//! buffers), and files mapped into memory are missed by "footprint", so each process
//! counts as the larger of the two.

use std::process::Command;

/// What `footprint` reports for a process, in megabytes.
fn footprint_mb(pid: u32) -> u64 {
    let out = Command::new("/usr/bin/footprint").arg(pid.to_string()).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(line) = text.lines().find(|l| l.contains("Footprint:")) else { return 0 };
    let mut words = line.split("Footprint:").nth(1).unwrap_or("").split_whitespace();
    let number: f64 = words.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
    match words.next() {
        Some("GB") => (number * 1024.0) as u64,
        Some("MB") => number as u64,
        Some("KB") => (number / 1024.0) as u64,
        _ => 0,
    }
}

/// Memory in use, in megabytes, by a process and everything it started.
pub fn tree_mb(pid: u32) -> u64 {
    let out = Command::new("/bin/ps").args(["-axo", "pid=,ppid=,rss="]).output().unwrap();
    let rows: Vec<(u32, u32, u64)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace().map(|x| x.parse::<u64>().ok());
            Some((f.next()?? as u32, f.next()?? as u32, f.next()??))
        })
        .collect();
    let mut family = vec![pid];
    let mut total = 0;
    let mut i = 0;
    while i < family.len() {
        let me = family[i];
        let resident = rows.iter().find(|r| r.0 == me).map_or(0, |r| r.2 / 1024);
        total += resident.max(footprint_mb(me));
        for &(p, parent, _) in &rows {
            if parent == me && !family.contains(&p) {
                family.push(p);
            }
        }
        i += 1;
    }
    total
}
