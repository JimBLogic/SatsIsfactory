//! B5: offline, synthetic scheduling and local persistent reservation research.
//! No networking, keys, real money or production randomness.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::Path,
};

pub mod recovery;

pub const SHIFTS: u32 = 6;
pub const POPULATION: u32 = 500;
pub const CREDIT: u64 = 250;
// One shared storage envelope for the local writer and read-only inspector.
// A full healthy registry remains readable and replayable, but cannot grow.
const MAX_RECORDS: usize = 4096;
const MAX_RECORD_BYTES: u64 = 8192;

// Stable fixture generator; not suitable for real jury selection.
pub fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Case {
    pub id: u32,
    pub arrival: u32,
    pub cancel: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Reserved { slot: u32, seats: Vec<u32> },
    Cancelled { slot: u32 },
    Expired { slot: u32 },
}

pub fn schedule(
    cases: &[Case],
    slots: &[Vec<u32>],
    n: usize,
    max_wait: u32,
) -> BTreeMap<u32, Outcome> {
    assert!(n > 0);
    let mut sorted = cases.to_vec();
    sorted.sort_by_key(|c| (c.arrival, c.id));
    assert_eq!(
        sorted.iter().map(|c| c.id).collect::<BTreeSet<_>>().len(),
        cases.len()
    );
    let mut outcomes = BTreeMap::new();
    for (t, pool) in slots.iter().enumerate() {
        let t = t as u32;
        // Availability has been confirmed before selection. Duplicates cannot
        // inflate capacity; order is the fixture's deterministic lottery.
        let mut seen = BTreeSet::new();
        let unique: Vec<_> = pool.iter().copied().filter(|p| seen.insert(*p)).collect();
        let mut free = unique.chunks_exact(n);
        for c in &sorted {
            if c.arrival > t || outcomes.contains_key(&c.id) {
                continue;
            }
            if c.cancel.is_some_and(|at| at <= t) {
                outcomes.insert(c.id, Outcome::Cancelled { slot: t });
            } else if t > c.arrival + max_wait {
                outcomes.insert(c.id, Outcome::Expired { slot: t });
            } else if let Some(seats) = free.next() {
                outcomes.insert(
                    c.id,
                    Outcome::Reserved {
                        slot: t,
                        seats: seats.to_vec(),
                    },
                );
            } else if t == c.arrival + max_wait {
                outcomes.insert(c.id, Outcome::Expired { slot: t });
            }
        }
    }
    assert_eq!(outcomes.len(), cases.len(), "fixture must drain the queue");
    outcomes
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reservation {
    pub case: u64,
    pub slot: u32,
    pub seats: Vec<u32>,
}

impl Reservation {
    fn normalized(mut self) -> io::Result<Self> {
        if self.seats.is_empty()
            || self.seats.len() > POPULATION as usize
            || self.seats.iter().any(|&p| p >= POPULATION)
        {
            return Err(invalid("invalid roster"));
        }
        self.seats.sort_unstable();
        if self.seats.windows(2).any(|p| p[0] == p[1]) {
            return Err(invalid("duplicate seat"));
        }
        Ok(self)
    }
    fn encode(&self) -> String {
        format!(
            "{};{};{}\n",
            self.case,
            self.slot,
            self.seats
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(",")
        )
    }
    fn decode(s: &str) -> io::Result<Self> {
        let parts: Vec<_> = s.trim_end().split(';').collect();
        if parts.len() != 3 {
            return Err(invalid("invalid journal record"));
        }
        let r = Self {
            case: parts[0].parse().map_err(|_| invalid("case"))?,
            slot: parts[1].parse().map_err(|_| invalid("slot"))?,
            seats: parts[2]
                .split(',')
                .map(|s| s.parse().map_err(|_| invalid("seat")))
                .collect::<io::Result<_>>()?,
        }
        .normalized()?;
        if r.encode() != s {
            return Err(invalid("noncanonical or incomplete record"));
        }
        Ok(r)
    }
}
fn invalid(s: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s)
}

// Both journal paths read the same bounded canonical record format. The file
// size check avoids needless allocation for ordinary damaged/oversized files;
// the read bound also covers a changed size between metadata and open.
fn read_record(path: &Path) -> io::Result<Reservation> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.file_type().is_file() || metadata.len() > MAX_RECORD_BYTES {
        return Err(invalid("unexpected or oversized record"));
    }
    let mut bytes = String::new();
    fs::File::open(path)?
        .take(MAX_RECORD_BYTES + 1)
        .read_to_string(&mut bytes)?;
    if bytes.len() as u64 > MAX_RECORD_BYTES {
        return Err(invalid("oversized record"));
    }
    Reservation::decode(&bytes)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Committed,
    AlreadyCommitted,
    Conflict,
    Busy,
    CapacityReached,
}

// Local shared-directory registry. Atomic directory creation serializes writers.
// A crash leaves a lock; never auto-clear or infer that a write did not happen.
// On uncertain I/O, fail closed. No lease, network FS, multi-host or adversarial writer guarantee.
pub fn reserve(root: &Path, request: Reservation) -> io::Result<Decision> {
    let request = request.normalized()?;
    fs::create_dir_all(root)?;
    let lock = root.join("writer.lock");
    match fs::create_dir(&lock) {
        Ok(()) => (),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(Decision::Busy),
        Err(e) => return Err(e),
    }
    #[cfg(test)]
    recovery::test_checkpoint("lock");
    let result = reserve_locked(root, request);
    // Any I/O or validation failure leaves the lock in place deliberately.
    if result.is_ok() {
        fs::remove_dir(&lock)?;
    }
    result
}

fn reserve_locked(root: &Path, request: Reservation) -> io::Result<Decision> {
    let mut records = Vec::new();
    let mut occupied = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_name() == "writer.lock" {
            continue;
        }
        if records.len() == MAX_RECORDS {
            return Err(invalid("record limit"));
        }
        let old = read_record(&entry.path())?;
        if entry.file_name() != format!("{:020}.record", old.case).as_str() || !ids.insert(old.case)
        {
            return Err(invalid("journal identity mismatch"));
        }
        if old.seats.iter().any(|&p| !occupied.insert((old.slot, p))) {
            return Err(invalid("journal contains overlap"));
        }
        records.push(old);
    }
    for old in &records {
        if old.case == request.case {
            return Ok(if *old == request {
                Decision::AlreadyCommitted
            } else {
                Decision::Conflict
            });
        }
    }
    if request
        .seats
        .iter()
        .any(|p| occupied.contains(&(request.slot, *p)))
    {
        return Ok(Decision::Conflict);
    }
    if records.len() == MAX_RECORDS {
        return Ok(Decision::CapacityReached);
    }
    let pending = root.join("pending.record");
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&pending)?;
    #[cfg(test)]
    recovery::test_checkpoint("empty-pending");
    file.write_all(request.encode().as_bytes())?;
    file.sync_all()?;
    drop(file);
    #[cfg(test)]
    recovery::test_checkpoint("synced-pending");
    fs::rename(&pending, root.join(format!("{:020}.record", request.case)))?;
    // Directory fsync is supported on Unix. Windows uses file sync + rename;
    // power-loss durability is not claimed on either platform by this experiment.
    #[cfg(unix)]
    fs::File::open(root)?.sync_all()?;
    #[cfg(test)]
    recovery::test_checkpoint("committed-before-unlock");
    Ok(Decision::Committed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(id: u32, arrival: u32, cancel: Option<u32>) -> Case {
        Case {
            id,
            arrival,
            cancel,
        }
    }
    #[test]
    fn fifo_older_first() {
        let r = schedule(
            &[c(2, 1, None), c(1, 0, None)],
            &[vec![], vec![0, 1], vec![]],
            2,
            1,
        );
        assert!(matches!(r[&1], Outcome::Reserved { slot: 1, .. }));
        assert!(matches!(r[&2], Outcome::Expired { .. }));
    }
    #[test]
    fn equal_arrival_id_tie() {
        let r = schedule(&[c(9, 0, None), c(2, 0, None)], &[vec![0]], 1, 0);
        assert!(matches!(r[&2], Outcome::Reserved { .. }));
    }
    #[test]
    fn cancellation_precedes_booking() {
        let r = schedule(&[c(1, 0, Some(1))], &[vec![], vec![0]], 1, 1);
        assert_eq!(r[&1], Outcome::Cancelled { slot: 1 });
    }
    #[test]
    fn no_reservation_after_expiry() {
        let r = schedule(&[c(1, 0, None)], &[vec![], vec![], vec![0]], 1, 1);
        assert_eq!(r[&1], Outcome::Expired { slot: 1 });
    }
    #[test]
    fn adjacent_slots_reuse() {
        let r = schedule(&[c(1, 0, None), c(2, 1, None)], &[vec![0], vec![0]], 1, 0);
        assert!(r.values().all(|v| matches!(v, Outcome::Reserved { .. })));
    }
    #[test]
    fn no_double_booking() {
        let r = schedule(&[c(1, 0, None), c(2, 0, None)], &[vec![0, 1]], 2, 0);
        assert!(matches!(r[&2], Outcome::Expired { .. }));
    }
    #[test]
    fn no_duplicate_capacity() {
        let r = schedule(&[c(1, 0, None)], &[vec![0, 0]], 2, 0);
        assert!(matches!(r[&1], Outcome::Expired { .. }));
    }
    #[test]
    fn cancellation_cannot_reverse_booking() {
        let r = schedule(&[c(1, 0, Some(1))], &[vec![0], vec![1]], 1, 1);
        assert!(matches!(r[&1], Outcome::Reserved { slot: 0, .. }));
    }
    #[test]
    fn no_future_admission() {
        let r = schedule(&[c(1, 1, None)], &[vec![0], vec![]], 1, 0);
        assert_eq!(r[&1], Outcome::Expired { slot: 1 });
    }
    #[test]
    fn malformed_journal_rejected() {
        assert!(Reservation::decode("1;0;1").is_err());
        assert!(Reservation::decode("1;0;2,1\n").is_err());
    }
    #[test]
    fn duplicate_journal_seat_rejected() {
        assert!(Reservation::decode("1;0;1,1\n").is_err());
    }
}
