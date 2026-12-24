// Read-only, dependency-free sizing gate. No mining, channels, processes or funds.
use std::{
    env, fs,
    process::{self, Command},
};
const GIB: u64 = 1024 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const ACTORS: u64 = 500;
const BATCH: u64 = 4;
const RAM: u64 = (ACTORS - BATCH) * 128 * MIB + BATCH * 384 * MIB + 4 * GIB + 2 * GIB;
const DISK: u64 = 10 * GIB;
const NOFILE: u64 = 16_384;
#[derive(Debug, PartialEq, Eq)]
struct Checks {
    memory: bool,
    disk: bool,
    nofile: bool,
}
impl Checks {
    fn passed(&self) -> bool {
        self.memory && self.disk && self.nofile
    }
}
fn evaluate(total: u64, available: u64, disk: u64, nofile: u64) -> Result<(Checks, i128), String> {
    if total == 0 || available > total {
        return Err("invalid resource counters".into());
    }
    let headroom = i128::from(available) - (i128::from(total) * 3 + 9) / 10;
    Ok((
        Checks {
            memory: headroom >= i128::from(RAM),
            disk: disk >= DISK,
            nofile: nofile >= NOFILE,
        },
        headroom,
    ))
}
fn get_mem() -> Result<(u64, u64), String> {
    let s = fs::read_to_string("/proc/meminfo").map_err(|e| e.to_string())?;
    fn read(s: &str, key: &str) -> Result<u64, String> {
        let row = s
            .lines()
            .find(|l| l.starts_with(key))
            .ok_or_else(|| format!("missing {key}"))?;
        let mut f = row.split_whitespace();
        let _ = f.next();
        let n = f
            .next()
            .ok_or("missing value")?
            .parse::<u64>()
            .map_err(|e| e.to_string())?;
        if f.next() != Some("kB") {
            return Err("unexpected memory units".into());
        }
        n.checked_mul(1024)
            .ok_or("memory arithmetic overflow".into())
    }
    Ok((read(&s, "MemTotal:")?, read(&s, "MemAvailable:")?))
}
fn get_disk() -> Result<u64, String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("missing executable directory")?;
    let result = Command::new("/usr/bin/df")
        .arg("-Pk")
        .arg(dir)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err("df failed".into());
    }
    let s = String::from_utf8(result.stdout).map_err(|e| e.to_string())?;
    let free = s
        .lines()
        .last()
        .ok_or("missing df row")?
        .split_whitespace()
        .nth(3)
        .ok_or("missing free disk field")?
        .parse::<u64>()
        .map_err(|e| e.to_string())?;
    free.checked_mul(1024)
        .ok_or("disk arithmetic overflow".into())
}
fn get_nofile() -> Result<u64, String> {
    let s = fs::read_to_string("/proc/self/limits").map_err(|e| e.to_string())?;
    let value = s
        .lines()
        .find_map(|l| l.strip_prefix("Max open files"))
        .ok_or("missing open-file limit")?
        .split_whitespace()
        .next()
        .ok_or("missing open-file limit value")?;
    if value == "unlimited" {
        Ok(u64::MAX)
    } else {
        value.parse::<u64>().map_err(|e| e.to_string())
    }
}
fn run() -> Result<bool, String> {
    if env::args_os().count() != 1 {
        return Err("no parameters accepted".into());
    }
    let (total, available) = get_mem()?;
    let disk = get_disk()?;
    let limit = get_nofile()?;
    let (c, headroom) = evaluate(total, available, disk, limit)?;
    let status = if c.passed() {
        "PREFLIGHT_RESOURCE_ESTIMATE_PASS_EXECUTION_NOT_IMPLEMENTED"
    } else {
        "BLOCKED_RESOURCE_PREFLIGHT"
    };
    println!(
        "{{\n  \"status\": \"{status}\",\n  \"target_participant_nodes\": {ACTORS},\n  \"target_router_nodes\": 1,\n  \"target_core_nodes\": 1,\n  \"target_active_channels\": {ACTORS},\n  \"network\": \"regtest\",\n  \"actual_500_nodes_started\": 0,\n  \"actual_500_channels_opened\": 0,\n  \"real_funds\": false,\n  \"memory_total_bytes\": {total},\n  \"memory_available_bytes\": {available},\n  \"available_for_lab_after_30_percent_reserve_bytes\": {headroom},\n  \"planned_incremental_ram_bytes\": {RAM},\n  \"disk_free_bytes\": {disk},\n  \"open_file_limit\": {limit},\n  \"checks\": {{\n    \"memory\": {},\n    \"disk\": {},\n    \"nofile\": {}\n  }},\n  \"scope\": \"resource-only: no runtime results\"\n}}",
        c.memory, c.disk, c.nofile
    );
    Ok(c.passed())
}
fn main() {
    match run() {
        Ok(passed) => process::exit(if passed { 0 } else { 2 }),
        Err(e) => {
            eprintln!("PREFLIGHT_ERROR: {e}");
            process::exit(1)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_denied() {
        assert!(
            !evaluate(10 * GIB, 6 * GIB, 2 * GIB, NOFILE)
                .unwrap()
                .0
                .passed()
        )
    }
    #[test]
    fn desktop_denied() {
        assert!(
            !evaluate(32 * GIB, 28 * GIB, 50 * GIB, NOFILE)
                .unwrap()
                .0
                .memory
        )
    }
    #[test]
    fn hypothetical_128_pass() {
        assert!(
            evaluate(128 * GIB, 116 * GIB, 50 * GIB, 65_536)
                .unwrap()
                .0
                .passed()
        )
    }
    #[test]
    fn independent_gates() {
        assert_eq!(
            evaluate(128 * GIB, 116 * GIB, 2 * GIB, 1024).unwrap().0,
            Checks {
                memory: true,
                disk: false,
                nofile: false
            }
        )
    }
    #[test]
    fn invalid() {
        assert!(evaluate(1, 2, 1, 1).is_err())
    }
}
