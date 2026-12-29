use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "satsisfactory-b6-cli-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("writer.lock")).unwrap();
        Self(path)
    }
    fn inspect(&self) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_satsisquorum-fair-queue"))
            .arg("inspect-interrupted")
            .arg(&self.0)
            .args(["7", "2", "1", "3", "5"])
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn cli_observes_matching_pending_without_mutation() {
    let f = Fixture::new();
    let pending = f.0.join("pending.record");
    let bytes = b"7;2;1,3,5\n";
    fs::write(&pending, bytes).unwrap();
    let out = f.inspect();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "RESEARCH_ONLY PendingMatchingIntent; no retry, unlock or payment authority"
    );
    assert_eq!(fs::read(&pending).unwrap(), bytes);
    assert!(f.0.join("writer.lock").is_dir());
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 2);
}
#[test]
fn cli_stops_on_truncated_pending_without_mutation() {
    let f = Fixture::new();
    let pending = f.0.join("pending.record");
    let bytes = b"7;2;1,3";
    fs::write(&pending, bytes).unwrap();
    assert!(!f.inspect().status.success());
    assert_eq!(fs::read(&pending).unwrap(), bytes);
    assert!(f.0.join("writer.lock").is_dir());
    assert_eq!(fs::read_dir(&f.0).unwrap().count(), 2);
}
