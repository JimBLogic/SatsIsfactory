use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
const BIN: &str = env!("CARGO_BIN_EXE_satsisquorum-standby-market");
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "satsis-standby-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn reproducible_logs_and_readback() {
    let tmp = Scratch::new();
    let a = tmp.0.join("case with spaces");
    let b = tmp.0.join("repeat");
    for d in [&a, &b] {
        let r = Command::new(BIN).arg("run").arg(d).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        let v = Command::new(BIN).arg("verify").arg(d).output().unwrap();
        assert!(v.status.success(), "{}", String::from_utf8_lossy(&v.stderr));
    }
    let bytes = fs::read(a.join("cases.jsonl")).unwrap();
    assert_eq!(bytes, fs::read(b.join("cases.jsonl")).unwrap());
    assert_eq!(
        fs::read(a.join("report.json")).unwrap(),
        fs::read(b.join("report.json")).unwrap()
    );
    let report: Value = serde_json::from_slice(&fs::read(a.join("report.json")).unwrap()).unwrap();
    let groups = report["groups"].as_object().unwrap();
    assert_eq!(groups.len(), 32);
    for (_, g) in groups {
        assert_eq!(g["cases"], 250);
    }
    let mut lines = String::from_utf8(bytes.clone())
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 8000);
    let mut corrupt: Value = serde_json::from_str(&lines[0]).unwrap();
    corrupt["earned"] = serde_json::json!(999999);
    lines[0] = corrupt.to_string();
    fs::write(b.join("cases.jsonl"), lines.join("\n") + "\n").unwrap();
    assert!(!Command::new(BIN)
        .arg("verify")
        .arg(&b)
        .output()
        .unwrap()
        .status
        .success());
    assert!(!Command::new(BIN)
        .arg("run")
        .arg(&a)
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(bytes, fs::read(a.join("cases.jsonl")).unwrap());
}
