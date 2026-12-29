use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{SystemTime, UNIX_EPOCH},
};
fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "b5-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&p).unwrap();
    p
}
fn child(dir: &Path, case: &str, slot: &str, seats: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_satsisquorum-fair-queue"))
        .arg("reserve")
        .arg(dir)
        .args([case, slot])
        .args(seats)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap()
}
fn result(c: Child) -> String {
    let o = c.wait_with_output().unwrap();
    assert!(o.status.success(), "{:?}", o);
    String::from_utf8(o.stdout).unwrap().trim().to_owned()
}
#[test]
fn concurrent_local_coordinators_and_replay() {
    for _ in 0..32 {
        let d = temp("race");
        let a = child(&d, "1", "0", &["1", "2"]);
        let b = child(&d, "2", "0", &["2", "3"]);
        let ra = result(a);
        let rb = result(b);
        println!("race: coordinator_a={ra}, coordinator_b={rb}");
        assert_eq!(
            [&ra, &rb]
                .iter()
                .filter(|r| r.as_str() == "Committed")
                .count(),
            1
        );
        assert!([&ra, &rb]
            .iter()
            .any(|r| matches!(r.as_str(), "Conflict" | "Busy")));
        let (winner, loser, ws, ls) = if ra == "Committed" {
            ("1", "2", ["1", "2"], ["2", "3"])
        } else {
            ("2", "1", ["2", "3"], ["1", "2"])
        };
        assert_eq!(result(child(&d, winner, "0", &ws)), "AlreadyCommitted");
        assert_eq!(result(child(&d, loser, "0", &ls)), "Conflict");
        assert_eq!(result(child(&d, winner, "1", &ws)), "Conflict");
        assert_eq!(result(child(&d, loser, "1", &ls)), "Committed");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        fs::remove_dir_all(d).unwrap();
    }
}
#[test]
fn stale_lock_is_fail_closed() {
    let d = temp("busy");
    fs::create_dir(d.join("writer.lock")).unwrap();
    assert_eq!(result(child(&d, "1", "0", &["1"])), "Busy");
    assert_eq!(fs::read_dir(&d).unwrap().count(), 1);
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn partial_record_is_fail_closed() {
    let d = temp("partial");
    fs::write(d.join("pending.record"), "1;0;1").unwrap();
    assert!(!child(&d, "2", "0", &["2"])
        .wait_with_output()
        .unwrap()
        .status
        .success());
    assert_eq!(result(child(&d, "2", "0", &["2"])), "Busy");
    assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn duplicate_seat_rejected_without_state() {
    let d = temp("invalid");
    assert!(!child(&d, "1", "0", &["1", "1"])
        .wait_with_output()
        .unwrap()
        .status
        .success());
    assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn full_registry_cli_reports_capacity_without_creating_a_record() {
    let d = temp("capacity");
    for n in 0..4096_u32 {
        fs::write(d.join(format!("{n:020}.record")), format!("{n};{n};1\n")).unwrap();
    }
    assert_eq!(
        result(child(&d, "4095", "4095", &["1"])),
        "AlreadyCommitted"
    );
    assert_eq!(result(child(&d, "4096", "4096", &["1"])), "CapacityReached");
    assert_eq!(fs::read_dir(&d).unwrap().count(), 4096);
    assert!(!d.join("writer.lock").exists());
    assert!(!d.join("pending.record").exists());
    assert!(!d.join("00000000000000004096.record").exists());
    fs::remove_dir_all(d).unwrap();
}
