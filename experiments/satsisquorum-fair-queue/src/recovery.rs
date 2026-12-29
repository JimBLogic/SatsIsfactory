//! B6: read-only local reconciliation evidence. Never unlocks, retries, or pays.
//! Requires a quiescent, trusted local directory; cannot establish writer liveness.
use super::{invalid, read_record, Reservation, MAX_RECORDS};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::Path,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Observation {
    LockNotObserved,
    AmbiguousNoMatchingRecord,
    PendingMatchingIntent,
    CommittedMatchingRecord,
    ConflictingEvidence,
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
    // The bounded writer cannot create a pending record at full capacity.
    // A legacy or incomplete copy might contain one; preserve the evidence
    // but do not describe it as a valid pending intent.
    if records.len() == MAX_RECORDS && pending.is_some() {
        return Err(invalid("pending record exceeds registry capacity"));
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
    use crate::{reserve, Decision, MAX_RECORD_BYTES};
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
        if std::env::var("B6B_SEED_PRIOR").as_deref() == Ok("yes") {
            assert_eq!(reserve(&root, prior_intent()).unwrap(), Decision::Committed);
        }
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
    // B6b deliberately has no public API or CLI. These helpers act only on
    // isolated, owned synthetic fixtures. A copy is NOT a live takeover.
    fn prior_intent() -> Reservation {
        Reservation {
            case: 3,
            slot: 2,
            seats: vec![8, 9],
        }
    }

    // B6c completion gate: trusted, synthetic, quiescent fixtures only.
    // Separate staged directory, external exact-byte receipt, and a lock on the
    // fresh copy until verification completes. The original is never unlocked.
    type FrozenRecords = BTreeMap<String, Option<Vec<u8>>>;
    fn frozen_records(parent: &Path) -> io::Result<FrozenRecords> {
        let root = parent.join("journal");
        if inspect_interrupted(&root, intent())? != Observation::CommittedMatchingRecord {
            return Err(invalid("no exact committed observation"));
        }
        let before = snapshot(&root);
        let mut contents = before.clone();
        if contents.remove("writer.lock") != Some(None) {
            return Err(invalid("missing original lock"));
        }
        for (name, value) in &contents {
            let bytes = value
                .as_ref()
                .ok_or_else(|| invalid("unexpected directory"))?;
            let record = Reservation::decode(
                std::str::from_utf8(bytes).map_err(|_| invalid("invalid UTF-8"))?,
            )?;
            if name != &format!("{:020}.record", record.case) {
                return Err(invalid("uncommitted or unknown entry"));
            }
        }
        if snapshot(&root) != before {
            return Err(invalid("source changed"));
        }
        Ok(contents)
    }
    fn receipt(contents: &FrozenRecords) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut s = String::from("B6C-SYNTHETIC-COPY-1\n");
        for (name, bytes) in contents {
            write!(&mut s, "{name}:").unwrap();
            for byte in bytes.as_ref().expect("verified record") {
                write!(&mut s, "{byte:02x}").unwrap();
            }
            s.push('\n');
        }
        s.into_bytes()
    }
    fn ensure_absent(path: &Path) -> io::Result<()> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
            Ok(_) => Err(invalid("prepared or existing destination; do not retry")),
        }
    }
    fn validate_ready_fixture(parent: &Path) -> io::Result<PathBuf> {
        let dest = parent.join("detached-copy");
        ensure_absent(&parent.join("detached-copy.preparing"))?;
        ensure_absent(&parent.join("copy-ready.pending"))?;
        let expected = frozen_records(parent)?;
        if !fs::symlink_metadata(&dest)?.file_type().is_dir() {
            return Err(invalid("unexpected copy directory"));
        }
        ensure_absent(&dest.join("writer.lock"))?;
        let proof = parent.join("copy-ready.record");
        if !fs::symlink_metadata(&proof)?.file_type().is_file() {
            return Err(invalid("unexpected proof"));
        }
        let expected_receipt = receipt(&expected);
        if fs::metadata(&proof)?.len() != expected_receipt.len() as u64
            || fs::read(&proof)? != expected_receipt
            || snapshot(&dest) != expected
        {
            return Err(invalid("copy or readiness receipt differs"));
        }
        // Inspection only, not payment or transferable authority.
        Ok(dest)
    }
    fn prepare_copy_fixture(parent: &Path, inject_io_failure: bool) -> io::Result<PathBuf> {
        let root = parent.join("journal");
        let before = snapshot(&root);
        let contents = frozen_records(parent)?;
        let stage = parent.join("detached-copy.preparing");
        let dest = parent.join("detached-copy");
        let pending = parent.join("copy-ready.pending");
        let ready = parent.join("copy-ready.record");
        for p in [&stage, &dest, &pending, &ready] {
            ensure_absent(p)?;
        }
        fs::create_dir(&stage)?;
        test_checkpoint("copy-stage-created");
        fs::create_dir(stage.join("writer.lock"))?;
        test_checkpoint("copy-stage-locked");
        for (index, (name, bytes)) in contents.iter().enumerate() {
            let mut file = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(stage.join(name))?;
            std::io::Write::write_all(&mut file, bytes.as_ref().unwrap())?;
            file.sync_all()?;
            if index == 0 {
                test_checkpoint("copy-first-record-synced");
                if inject_io_failure {
                    return Err(io::Error::other("synthetic write failure"));
                }
            }
        }
        let mut staged = snapshot(&stage);
        if staged.remove("writer.lock") != Some(None)
            || staged != contents
            || snapshot(&root) != before
        {
            return Err(invalid("staged records differ"));
        }
        #[cfg(unix)]
        fs::File::open(&stage)?.sync_all()?;
        // Trusted single-writer fixture. No concurrent network FS guarantee.
        ensure_absent(&dest)?;
        fs::rename(&stage, &dest)?;
        test_checkpoint("copy-dir-promoted-locked");
        let bytes = receipt(&contents);
        let mut proof = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&pending)?;
        let midpoint = bytes.len() / 2;
        std::io::Write::write_all(&mut proof, &bytes[..midpoint])?;
        proof.sync_all()?;
        test_checkpoint("copy-receipt-partial");
        std::io::Write::write_all(&mut proof, &bytes[midpoint..])?;
        proof.sync_all()?;
        drop(proof);
        ensure_absent(&ready)?;
        fs::rename(&pending, &ready)?;
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        test_checkpoint("copy-receipt-published-locked");
        let mut staged = snapshot(&dest);
        if staged.remove("writer.lock") != Some(None)
            || staged != contents
            || fs::read(&ready)? != bytes
            || snapshot(&root) != before
        {
            return Err(invalid("pre-ready evidence differs"));
        }
        // Remove ONLY the lock created above on our fresh disposable copy,
        // never the original's lock. No public activation or retry API.
        fs::remove_dir(dest.join("writer.lock"))?;
        #[cfg(unix)]
        fs::File::open(&dest)?.sync_all()?;
        test_checkpoint("copy-ready-before-return");
        validate_ready_fixture(parent)
    }
    fn frozen_copy_for_fixture(f: &Fixture) -> io::Result<PathBuf> {
        prepare_copy_fixture(&f.0, false)
    }

    fn stop_owned_writer(f: &Fixture, stage: &str) {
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
                .env("B6B_SEED_PRIOR", "yes")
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
                "writer ended before checkpoint"
            );
            assert!(Instant::now() < deadline, "writer timeout");
            std::thread::sleep(Duration::from_millis(10));
        }
        child.0.kill().unwrap();
        assert!(!child.0.wait().unwrap().success());
    }

    #[test]
    fn detached_coordinator_child_fixture() {
        let Some(root) = std::env::var_os("B6B_DETACHED_CHILD_ROOT") else {
            return;
        };
        let root = PathBuf::from(root);
        assert_eq!(root.file_name().unwrap(), "detached-copy");
        let parent = root.parent().unwrap();
        assert_eq!(parent.parent(), Some(std::env::temp_dir().as_path()));
        assert!(parent
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("satsisfactory-b6-"));
        assert_eq!(validate_ready_fixture(parent).unwrap(), root);
        assert!(!root.join("writer.lock").exists());
        assert_eq!(
            fs::read(root.join("00000000000000000003.record")).unwrap(),
            prior_intent().encode().as_bytes()
        );
        assert_eq!(
            fs::read(root.join("00000000000000000007.record")).unwrap(),
            intent().encode().as_bytes()
        );
        assert_eq!(
            reserve(&root, intent()).unwrap(),
            Decision::AlreadyCommitted
        );
        assert_eq!(
            reserve(&root, prior_intent()).unwrap(),
            Decision::AlreadyCommitted
        );
        assert_eq!(
            reserve(
                &root,
                Reservation {
                    case: 8,
                    slot: 2,
                    seats: vec![5, 6]
                }
            )
            .unwrap(),
            Decision::Conflict
        );
        assert_eq!(
            reserve(
                &root,
                Reservation {
                    case: 9,
                    slot: 2,
                    seats: vec![9, 10]
                }
            )
            .unwrap(),
            Decision::Conflict
        );
        assert_eq!(
            reserve(
                &root,
                Reservation {
                    case: 10,
                    slot: 3,
                    seats: vec![3, 9]
                }
            )
            .unwrap(),
            Decision::Committed
        );
        println!("B6B detached child: preserved=2 replay_idempotent=2 same_slot_rejected=2 adjacent_slot_committed=1");
    }

    #[test]
    fn actual_interruption_then_detached_local_continuation() {
        let f = Fixture::new();
        stop_owned_writer(&f, "committed-before-unlock");
        let before = snapshot(&f.root());
        let dest = frozen_copy_for_fixture(&f).unwrap();
        let mut expected = before.clone();
        assert!(expected.remove("writer.lock").is_some());
        assert_eq!(snapshot(&dest), expected);
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "recovery::tests::detached_coordinator_child_fixture",
                "--nocapture",
            ])
            .env("B6B_DETACHED_CHILD_ROOT", &dest)
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out);
        let log = String::from_utf8(out.stdout).unwrap();
        assert!(log.contains(
            "preserved=2 replay_idempotent=2 same_slot_rejected=2 adjacent_slot_committed=1"
        ));
        print!("{log}");
        assert_eq!(snapshot(&f.root()), before);
        assert_eq!(reserve(&f.root(), intent()).unwrap(), Decision::Busy);
        assert_eq!(snapshot(&f.root()), before);
        assert_eq!(fs::read_dir(&dest).unwrap().count(), 3);
        assert!(dest.join("00000000000000000010.record").is_file());
        assert!(!dest.join("00000000000000000008.record").exists());
        assert!(!dest.join("00000000000000000009.record").exists());
        println!("B6B original_unchanged=true original_lock_preserved=true detached_records=3 payment_authority=false");
    }

    #[test]
    fn pending_interruption_refuses_copy() {
        let f = Fixture::new();
        stop_owned_writer(&f, "synced-pending");
        let before = snapshot(&f.root());
        assert!(frozen_copy_for_fixture(&f).is_err());
        assert!(!f.0.join("detached-copy").exists());
        assert_eq!(snapshot(&f.root()), before);
        println!("B6B pending intent: refused destination absent original unchanged");
    }

    #[test]
    fn preexisting_destination_refuses_overwrite() {
        let f = Fixture::new();
        let root = f.locked();
        fs::write(root.join("00000000000000000007.record"), intent().encode()).unwrap();
        let dest = f.0.join("detached-copy");
        fs::create_dir(&dest).unwrap();
        fs::write(dest.join("keep"), "existing fixture").unwrap();
        let before = snapshot(&dest);
        assert!(frozen_copy_for_fixture(&f).is_err());
        assert_eq!(snapshot(&dest), before);
        assert!(root.join("writer.lock").is_dir());
    }

    #[test]
    fn ambiguous_and_conflicting_fixtures_refuse_copy() {
        let f = Fixture::new();
        let root = f.locked();
        assert!(frozen_copy_for_fixture(&f).is_err());
        fs::write(root.join("00000000000000000007.record"), "7;2;1,3,6\n").unwrap();
        assert!(frozen_copy_for_fixture(&f).is_err());
        fs::write(root.join("00000000000000000007.record"), intent().encode()).unwrap();
        fs::write(root.join("00000000000000000008.record"), "8;2;5,6\n").unwrap();
        assert!(frozen_copy_for_fixture(&f).is_err());
        assert!(!f.0.join("detached-copy").exists());
    }
    #[test]
    fn copy_preparation_child_fixture() {
        let Some(parent) = std::env::var_os("B6C_CHILD_PARENT") else {
            return;
        };
        let parent = PathBuf::from(parent);
        let stage = std::env::var("B6C_CHILD_STAGE").expect("stage");
        assert_eq!(parent.parent(), Some(std::env::temp_dir().as_path()));
        assert!(parent
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("satsisfactory-b6-"));
        assert!(stage.starts_with("copy-"));
        let marker = parent.join("copy-child-ready");
        assert!(!marker.exists());
        OWNED_CHILD_HOOK.with(|hook| *hook.borrow_mut() = Some((stage, marker)));
        prepare_copy_fixture(&parent, false).unwrap();
        panic!("child should stop at the controlled copy checkpoint");
    }

    fn stop_copy_child(f: &Fixture, stage: &str) {
        let marker = f.0.join("copy-child-ready");
        let mut child = OwnedChild(
            Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "recovery::tests::copy_preparation_child_fixture",
                    "--nocapture",
                ])
                .env("B6C_CHILD_PARENT", &f.0)
                .env("B6C_CHILD_STAGE", stage)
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
                "copy child ended before checkpoint"
            );
            assert!(Instant::now() < deadline, "copy checkpoint timeout");
            std::thread::sleep(Duration::from_millis(10));
        }
        child.0.kill().unwrap();
        assert!(!child.0.wait().unwrap().success());
    }

    #[test]
    fn seven_copy_process_interruptions_fail_closed_until_ready() {
        for (stage, ready) in [
            ("copy-stage-created", false),
            ("copy-stage-locked", false),
            ("copy-first-record-synced", false),
            ("copy-dir-promoted-locked", false),
            ("copy-receipt-partial", false),
            ("copy-receipt-published-locked", false),
            ("copy-ready-before-return", true),
        ] {
            let f = Fixture::new();
            stop_owned_writer(&f, "committed-before-unlock");
            let before = snapshot(&f.root());
            stop_copy_child(&f, stage);
            let observed = validate_ready_fixture(&f.0);
            assert_eq!(observed.is_ok(), ready, "{stage}");
            assert!(
                prepare_copy_fixture(&f.0, false).is_err(),
                "no automatic retry"
            );
            assert_eq!(snapshot(&f.root()), before);
            let dest = f.0.join("detached-copy");
            if dest.exists() && !ready {
                assert!(dest.join("writer.lock").is_dir());
                assert_eq!(reserve(&dest, intent()).unwrap(), Decision::Busy);
            }
            if ready {
                assert_eq!(snapshot(&dest), frozen_records(&f.0).unwrap());
            }
            println!("B6C stage={stage} ready={ready} retry_refused=true original_unchanged=true");
        }
    }

    #[test]
    fn injected_write_failure_leaves_partial_stage_and_blocks_retry() {
        let f = Fixture::new();
        stop_owned_writer(&f, "committed-before-unlock");
        let before = snapshot(&f.root());
        assert_eq!(
            prepare_copy_fixture(&f.0, true).unwrap_err().to_string(),
            "synthetic write failure"
        );
        let stage = f.0.join("detached-copy.preparing");
        assert!(stage.join("writer.lock").is_dir());
        assert!(!f.0.join("detached-copy").exists());
        assert!(validate_ready_fixture(&f.0).is_err());
        assert!(prepare_copy_fixture(&f.0, false).is_err());
        assert_eq!(snapshot(&f.root()), before);
        println!("B6C injected I/O failure: refused, incomplete stage preserved");
    }

    #[test]
    fn ready_gate_rejects_missing_changed_extra_and_lost_receipt() {
        let f = Fixture::new();
        stop_owned_writer(&f, "committed-before-unlock");
        let before = snapshot(&f.root());
        let dest = frozen_copy_for_fixture(&f).unwrap();
        let record = dest.join("00000000000000000007.record");
        let bytes = fs::read(&record).unwrap();
        fs::remove_file(&record).unwrap();
        assert!(validate_ready_fixture(&f.0).is_err());
        fs::write(&record, b"7;2;1,3,6\n").unwrap();
        assert!(validate_ready_fixture(&f.0).is_err());
        fs::write(&record, &bytes).unwrap();
        let extra = dest.join("00000000000000000008.record");
        fs::write(&extra, b"8;3;2\n").unwrap();
        assert!(validate_ready_fixture(&f.0).is_err());
        fs::remove_file(&extra).unwrap();
        let proof = f.0.join("copy-ready.record");
        let proof_bytes = fs::read(&proof).unwrap();
        fs::write(&proof, &proof_bytes[..proof_bytes.len() / 2]).unwrap();
        assert!(validate_ready_fixture(&f.0).is_err());
        fs::remove_file(&proof).unwrap();
        assert!(validate_ready_fixture(&f.0).is_err());
        fs::write(&proof, &proof_bytes).unwrap();
        assert_eq!(validate_ready_fixture(&f.0).unwrap(), dest);
        // Add an unrelated record to a disposable original copy, representing
        // a divergent source snapshot. It must not be accepted by stale proof.
        fs::write(f.root().join("00000000000000000011.record"), b"11;5;4\n").unwrap();
        assert!(validate_ready_fixture(&f.0).is_err());
        fs::remove_file(f.root().join("00000000000000000011.record")).unwrap();
        assert_eq!(snapshot(&f.root()), before);
        println!("B6C six stale/incomplete evidence checks rejected");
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
    fn bounded_healthy_registry_remains_replayable_at_capacity() {
        let f = Fixture::new();
        let root = f.root();
        fs::create_dir(&root).unwrap();
        // Seed ordinary canonical records in distinct time slots; exercise the
        // final append, replay and capacity rejection via the actual writer.
        for n in 0..MAX_RECORDS - 1 {
            let r = Reservation {
                case: n as u64,
                slot: n as u32,
                seats: vec![1],
            };
            fs::write(root.join(format!("{:020}.record", r.case)), r.encode()).unwrap();
        }
        let final_intent = Reservation {
            case: (MAX_RECORDS - 1) as u64,
            slot: (MAX_RECORDS - 1) as u32,
            seats: vec![1],
        };
        assert_eq!(
            reserve(&root, final_intent.clone()).unwrap(),
            Decision::Committed
        );
        let before = snapshot(&root);
        assert_eq!(before.len(), MAX_RECORDS);
        assert_eq!(
            reserve(&root, final_intent.clone()).unwrap(),
            Decision::AlreadyCommitted
        );
        assert_eq!(
            reserve(
                &root,
                Reservation {
                    case: MAX_RECORDS as u64,
                    slot: MAX_RECORDS as u32,
                    seats: vec![1],
                }
            )
            .unwrap(),
            Decision::CapacityReached
        );
        assert_eq!(
            reserve(
                &root,
                Reservation {
                    case: MAX_RECORDS as u64,
                    slot: final_intent.slot,
                    seats: vec![1],
                }
            )
            .unwrap(),
            Decision::Conflict
        );
        assert_eq!(snapshot(&root), before);
        // Model a stopped writer at the full, healthy boundary. The inspector
        // still reads the last valid committed record and leaves the lock.
        fs::create_dir(root.join("writer.lock")).unwrap();
        let before = snapshot(&root);
        assert_eq!(
            inspect_interrupted(&root, final_intent).unwrap(),
            Observation::CommittedMatchingRecord
        );
        assert_eq!(snapshot(&root), before);
    }

    #[test]
    fn pending_record_at_full_capacity_stops_even_if_otherwise_matching() {
        let f = Fixture::new();
        let root = f.locked();
        for n in 0..MAX_RECORDS - 1 {
            let r = Reservation {
                case: n as u64,
                slot: n as u32,
                seats: vec![1],
            };
            fs::write(root.join(format!("{:020}.record", r.case)), r.encode()).unwrap();
        }
        let pending = root.join("pending.record");
        let next = Reservation {
            case: MAX_RECORDS as u64,
            slot: MAX_RECORDS as u32,
            seats: vec![1],
        };
        fs::write(&pending, next.encode()).unwrap();
        let before = snapshot(&root);
        assert_eq!(
            inspect_interrupted(&root, next.clone()).unwrap(),
            Observation::PendingMatchingIntent
        );
        assert_eq!(snapshot(&root), before);

        let last = Reservation {
            case: (MAX_RECORDS - 1) as u64,
            slot: (MAX_RECORDS - 1) as u32,
            seats: vec![1],
        };
        fs::write(
            root.join(format!("{:020}.record", last.case)),
            last.encode(),
        )
        .unwrap();
        for impossible in [
            next,
            last.clone(),
            Reservation {
                case: (MAX_RECORDS + 1) as u64,
                slot: last.slot,
                seats: vec![1],
            },
        ] {
            fs::write(&pending, impossible.encode()).unwrap();
            let before = snapshot(&root);
            assert_eq!(
                inspect_interrupted(&root, impossible.clone())
                    .unwrap_err()
                    .to_string(),
                "pending record exceeds registry capacity"
            );
            assert_eq!(reserve(&root, impossible).unwrap(), Decision::Busy);
            assert_eq!(snapshot(&root), before);
        }
    }

    #[test]
    fn legacy_journal_beyond_capacity_stops_both_paths() {
        let f = Fixture::new();
        let root = f.root();
        fs::create_dir(&root).unwrap();
        // A legacy copy may have grown beyond the supported local envelope.
        // Never truncate the journal or hide the excess records.
        for n in 0..=MAX_RECORDS {
            let r = Reservation {
                case: n as u64,
                slot: n as u32,
                seats: vec![1],
            };
            fs::write(root.join(format!("{:020}.record", r.case)), r.encode()).unwrap();
        }
        let mut before = snapshot(&root);
        assert!(reserve(&root, intent()).is_err());
        before.insert("writer.lock".into(), None);
        assert_eq!(snapshot(&root), before);
        assert!(inspect_interrupted(&root, intent()).is_err());
        assert_eq!(snapshot(&root), before);
        assert_eq!(reserve(&root, intent()).unwrap(), Decision::Busy);
    }

    #[test]
    fn damaged_records_stop_writer_and_inspector_without_changes() {
        for bytes in [
            vec![b'x'; MAX_RECORD_BYTES as usize + 1],
            vec![0xff, 0x0a],
            b"7;2;1,3,5\r\n".to_vec(),
            b"7;2;1,3,5".to_vec(),
        ] {
            let f = Fixture::new();
            let root = f.root();
            fs::create_dir(&root).unwrap();
            let record = root.join("00000000000000000007.record");
            fs::write(&record, &bytes).unwrap();
            assert!(reserve(&root, intent()).is_err());
            assert!(root.join("writer.lock").is_dir());
            assert!(inspect_interrupted(&root, intent()).is_err());
            assert_eq!(reserve(&root, intent()).unwrap(), Decision::Busy);
            assert_eq!(fs::read(&record).unwrap(), bytes);
            assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        }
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
