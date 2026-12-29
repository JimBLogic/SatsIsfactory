//! B6: read-only local reconciliation evidence. Never unlocks, retries, or pays.
//! Requires a quiescent, trusted local directory; cannot establish writer liveness.
use super::{invalid, Reservation};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::Path,
};

const MAX_RECORDS: usize = 4096;
const MAX_RECORD_BYTES: u64 = 8192;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Observation {
    LockNotObserved,
    AmbiguousNoMatchingRecord,
    PendingMatchingIntent,
    CommittedMatchingRecord,
    ConflictingEvidence,
}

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

/// Inspect a copied or quiescent trusted B5 journal after an observed interruption.
/// Caller must establish that no writer can change the directory during inspection.
/// A matching record is an observation of local bytes, not a payment, durability
/// guarantee, or permission to remove the lock. Errors also mean stop.
pub fn inspect_interrupted(root: &Path, expected: Reservation) -> io::Result<Observation> {
    let expected = expected.normalized()?;
    if !fs::symlink_metadata(root)?.file_type().is_dir() {
        return Err(invalid("unexpected registry root"));
    }
    let lock = root.join("writer.lock");
    match fs::symlink_metadata(&lock) {
        Ok(meta) if meta.file_type().is_dir() => {
            if fs::read_dir(&lock)?.next().is_some() {
                return Err(invalid("unexpected lock contents"));
            }
        }
        Ok(_) => return Err(invalid("unexpected lock type")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Observation::LockNotObserved),
        Err(e) => return Err(e),
    }
    let mut records = BTreeMap::new();
    let mut occupied = BTreeSet::new();
    let mut pending = None;
    for (count, entry) in fs::read_dir(root)?.enumerate() {
        if count > MAX_RECORDS + 1 {
            return Err(invalid("record limit"));
        }
        let entry = entry?;
        let name = entry.file_name();
        if name == "writer.lock" {
            continue;
        }
        let r = read_record(&entry.path())?;
        if name == "pending.record" {
            pending = Some(r);
            continue;
        }
        if name != format!("{:020}.record", r.case).as_str()
            || r.seats.iter().any(|&p| !occupied.insert((r.slot, p)))
            || records.insert(r.case, r).is_some()
        {
            return Err(invalid("inconsistent committed journal"));
        }
    }
    if records.len() > MAX_RECORDS {
        return Err(invalid("record limit"));
    }
    // A pending file must never coexist with a committed conflicting case or seat.
    if let Some(p) = pending {
        if p != expected
            || records.contains_key(&p.case)
            || p.seats.iter().any(|s| occupied.contains(&(p.slot, *s)))
        {
            return Ok(Observation::ConflictingEvidence);
        }
        return Ok(Observation::PendingMatchingIntent);
    }
    if let Some(r) = records.get(&expected.case) {
        return Ok(if *r == expected {
            Observation::CommittedMatchingRecord
        } else {
            Observation::ConflictingEvidence
        });
    }
    if expected
        .seats
        .iter()
        .any(|s| occupied.contains(&(expected.slot, *s)))
    {
        return Ok(Observation::ConflictingEvidence);
    }
    Ok(Observation::AmbiguousNoMatchingRecord)
}

// Only compiled in the unit-test executable. No fault injection in the CLI build.
#[cfg(test)]
thread_local! {
    static OWNED_CHILD_HOOK: std::cell::RefCell<Option<(String, std::path::PathBuf)>> =
        const { std::cell::RefCell::new(None) };
}
#[cfg(test)]
pub(crate) fn test_checkpoint(stage: &str) {
    OWNED_CHILD_HOOK.with(|hook| {
        let hook = hook.borrow();
        if let Some((wanted, marker)) = hook.as_ref() {
            if wanted == stage {
                fs::write(marker, stage).expect("signal parent");
                loop {
                    std::thread::park_timeout(std::time::Duration::from_secs(60));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{reserve, Decision};
    use std::{
        path::PathBuf,
        process::{Child, Command},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    fn intent() -> Reservation {
        Reservation {
            case: 7,
            slot: 2,
            seats: vec![1, 3, 5],
        }
    }
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "satsisfactory-b6-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn root(&self) -> PathBuf {
            self.0.join("journal")
        }
        fn locked(&self) -> PathBuf {
            let root = self.root();
            fs::create_dir_all(root.join("writer.lock")).unwrap();
            root
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct OwnedChild(Child);
    impl Drop for OwnedChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    fn snapshot(root: &Path) -> BTreeMap<String, Option<Vec<u8>>> {
        fs::read_dir(root)
            .unwrap()
            .map(|e| {
                let e = e.unwrap();
                (
                    e.file_name().to_string_lossy().into_owned(),
                    if e.file_type().unwrap().is_dir() {
                        None
                    } else {
                        Some(fs::read(e.path()).unwrap())
                    },
                )
            })
            .collect()
    }
    #[test]
    fn child_writer_fixture() {
        let Some(root) = std::env::var_os("B6_OWNED_CHILD_ROOT") else {
            return;
        };
        let root = PathBuf::from(root);
        let marker =
            PathBuf::from(std::env::var_os("B6_OWNED_CHILD_MARKER").expect("child marker"));
        let stage = std::env::var("B6_OWNED_CHILD_STAGE").expect("child stage");
        assert!([
            "lock",
            "empty-pending",
            "synced-pending",
            "committed-before-unlock"
        ]
        .contains(&stage.as_str()));
        assert_eq!(root.file_name().unwrap(), "journal");
        assert_eq!(root.parent(), marker.parent());
        let parent = root.parent().unwrap();
        assert_eq!(parent.parent(), Some(std::env::temp_dir().as_path()));
        assert!(parent
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("satsisfactory-b6-"));
        assert!(!marker.exists());
        fs::create_dir(&root).expect("fresh synthetic registry");
        OWNED_CHILD_HOOK.with(|hook| *hook.borrow_mut() = Some((stage, marker)));
        reserve(&root, intent()).unwrap();
        panic!("child should stop at the controlled checkpoint");
    }
    #[test]
    fn four_real_owned_process_interruptions_are_read_only() {
        let cases = [
            ("lock", Some(Observation::AmbiguousNoMatchingRecord)),
            ("empty-pending", None),
            ("synced-pending", Some(Observation::PendingMatchingIntent)),
            (
                "committed-before-unlock",
                Some(Observation::CommittedMatchingRecord),
            ),
        ];
        for (stage, expected) in cases {
            let f = Fixture::new();
            let root = f.root();
            let marker = f.0.join("ready");
            let mut child = OwnedChild(
                Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "recovery::tests::child_writer_fixture",
                        "--nocapture",
                    ])
                    .env("B6_OWNED_CHILD_ROOT", &root)
                    .env("B6_OWNED_CHILD_STAGE", stage)
                    .env("B6_OWNED_CHILD_MARKER", &marker)
                    .spawn()
                    .unwrap(),
            );
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                if fs::read_to_string(&marker).ok().as_deref() == Some(stage) {
                    break;
                }
                assert!(
                    child.0.try_wait().unwrap().is_none(),
                    "writer ended before {stage}"
                );
                assert!(Instant::now() < deadline, "writer timeout {stage}");
                std::thread::sleep(Duration::from_millis(10));
            }
            child.0.kill().unwrap();
            assert!(!child.0.wait().unwrap().success());
            let before = snapshot(&root);
            let actual = inspect_interrupted(&root, intent());
            assert_eq!(actual.ok(), expected, "{stage}");
            assert_eq!(snapshot(&root), before, "read-only inspect: {stage}");
            assert_eq!(reserve(&root, intent()).unwrap(), Decision::Busy);
            assert_eq!(
                snapshot(&root),
                before,
                "busy retry must not change state: {stage}"
            );
            assert!(root.join("writer.lock").is_dir());
            println!(
                "B6 stage={stage} observed={expected:?} lock_preserved=true bytes_unchanged=true"
            );
        }
    }
    #[test]
    fn absent_lock_is_not_authority() {
        let f = Fixture::new();
        fs::create_dir(f.root()).unwrap();
        assert_eq!(
            inspect_interrupted(&f.root(), intent()).unwrap(),
            Observation::LockNotObserved
        );
    }
    #[test]
    fn conflicting_pending_or_committed_record_stops() {
        let f = Fixture::new();
        let root = f.locked();
        fs::write(root.join("pending.record"), "7;2;1,3,6\n").unwrap();
        assert_eq!(
            inspect_interrupted(&root, intent()).unwrap(),
            Observation::ConflictingEvidence
        );
        fs::remove_file(root.join("pending.record")).unwrap();
        fs::write(root.join("00000000000000000007.record"), "7;2;1,3,6\n").unwrap();
        assert_eq!(
            inspect_interrupted(&root, intent()).unwrap(),
            Observation::ConflictingEvidence
        );
    }
    #[test]
    fn duplicate_or_overlapping_journal_blocks() {
        let f = Fixture::new();
        let root = f.locked();
        fs::write(root.join("00000000000000000007.record"), "7;2;1,3,5\n").unwrap();
        fs::write(root.join("00000000000000000008.record"), "8;2;5,6\n").unwrap();
        assert!(inspect_interrupted(&root, intent()).is_err());
    }
    #[test]
    fn pending_record_is_not_commit_and_cannot_override_one() {
        let f = Fixture::new();
        let root = f.locked();
        fs::write(root.join("00000000000000000007.record"), intent().encode()).unwrap();
        fs::write(root.join("pending.record"), intent().encode()).unwrap();
        assert_eq!(
            inspect_interrupted(&root, intent()).unwrap(),
            Observation::ConflictingEvidence
        );
    }
    #[test]
    fn truncated_or_unknown_records_block() {
        let f = Fixture::new();
        let root = f.locked();
        fs::write(root.join("pending.record"), "7;2;1,3").unwrap();
        assert!(inspect_interrupted(&root, intent()).is_err());
        fs::remove_file(root.join("pending.record")).unwrap();
        fs::write(root.join("wrong-name.record"), intent().encode()).unwrap();
        assert!(inspect_interrupted(&root, intent()).is_err());
    }
    #[test]
    fn oversized_record_blocks() {
        let f = Fixture::new();
        let root = f.locked();
        fs::write(
            root.join("pending.record"),
            vec![b'x'; MAX_RECORD_BYTES as usize + 1],
        )
        .unwrap();
        assert!(inspect_interrupted(&root, intent()).is_err());
    }
}
