//! Strict offline orchestration only. No public networking, native node, Docker or money.
use serde_json::{Value, json};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const TOOLCHAIN: &str = "1.100.1";
const SUITES: [&str; 8] = [
    "satsisquorum",
    "satsisquorum-fair-policy",
    "satsisquorum-finite-ledger",
    "satsisquorum-commitment-economics",
    "satsisquorum-review-lifecycle",
    "satsisquorum-outage",
    "satsisquorum-settlement-boundary",
    "satsisquorum-case-binding",
];
type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Debug)]
struct Config {
    root: PathBuf,
    output: PathBuf,
}
fn default_root() -> Res<PathBuf> {
    let runner = Path::new(env!("CARGO_MANIFEST_DIR"));
    runner
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or("runner directory missing repository parent".into())
}
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Res<Config> {
    let mut args = args.into_iter();
    let mut root = None;
    let mut output = None;
    while let Some(arg) = args.next() {
        if arg == "--repo-root" && root.is_none() {
            root = Some(PathBuf::from(
                args.next().ok_or("--repo-root requires a path")?,
            ));
        } else if arg == "--output-root" && output.is_none() {
            output = Some(PathBuf::from(
                args.next().ok_or("--output-root requires a path")?,
            ));
        } else {
            return Err(
                "unsupported or duplicate option; use --repo-root PATH or --output-root PATH"
                    .into(),
            );
        }
    }
    let root = fs::canonicalize(root.unwrap_or(default_root()?))?;
    let output = output.unwrap_or_else(|| root.join("results"));
    Ok(Config { root, output })
}

struct Run {
    root: PathBuf,
    out: PathBuf,
    log: File,
    steps: Vec<Value>,
}
fn cargo_command() -> Command {
    let mut c = Command::new("rustup");
    c.args(["run", TOOLCHAIN, "cargo"]);
    c.env("CARGO_NET_OFFLINE", "true");
    c.env("RUSTUP_AUTO_INSTALL", "0");
    c.env("CARGO_TERM_COLOR", "never");
    c
}
impl Run {
    fn new(cfg: Config) -> Res<Self> {
        fs::create_dir_all(&cfg.output)?;
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let out = cfg.output.join(format!(
            "satsisquorum-all-offline-{nanos}-{}",
            std::process::id()
        ));
        fs::create_dir(&out)?;
        let out = fs::canonicalize(out)?;
        let log = File::create(out.join("run.log"))?;
        Ok(Self {
            root: cfg.root,
            out,
            log,
            steps: vec![],
        })
    }
    fn note(&mut self, s: &str) -> Res<()> {
        println!("{s}");
        writeln!(self.log, "{s}")?;
        self.log.flush()?;
        Ok(())
    }
    fn step(&mut self, name: &str, args: &[OsString], report: bool) -> Res<PathBuf> {
        let stdout_path = self
            .out
            .join(format!("{name}.{}", if report { "json" } else { "log" }));
        let stdout = File::create(&stdout_path)?;
        let stderr = if report {
            File::create(self.out.join(format!("{name}.stderr.log")))?
        } else {
            stdout.try_clone()?
        };
        self.note(&format!("RUN {name}"))?;
        let status = cargo_command()
            .args(args)
            .env(
                "SATSISQUORUM_OFFLINE_REPORT",
                self.out.join("offline-report.json"),
            )
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .status();
        match status {
            Ok(status) => {
                let pass = status.success();
                self.steps.push(json!({"step":name,"status":if pass{"PASS"}else{"FAIL"},"exit_code":status.code(),
                    "stdout_file":stdout_path.file_name().and_then(OsStr::to_str),
                    "stderr_file":if report{Some(format!("{name}.stderr.log"))}else{None}}));
                self.note(&format!("{} {name}", if pass { "PASS" } else { "FAIL" }))?;
                if !pass {
                    return Err(format!("{name} exited with {status}").into());
                }
            }
            Err(e) => {
                self.steps
                    .push(json!({"step":name,"status":"FAIL_START","error":e.to_string()}));
                return Err(e.into());
            }
        }
        if report {
            let _: Value = serde_json::from_reader(File::open(&stdout_path)?)?;
        }
        Ok(stdout_path)
    }
    fn manifest(&self, suite: &str) -> PathBuf {
        self.root.join("experiments").join(suite).join("Cargo.toml")
    }
    fn tests(&mut self, suite: &str) -> Res<()> {
        let manifest = self.manifest(suite);
        for (stage, base, tail) in [
            ("fmt", vec!["fmt"], vec!["--", "--check"]),
            (
                "tests",
                vec!["test", "--locked", "--offline", "--all-targets"],
                vec![],
            ),
            (
                "clippy",
                vec!["clippy", "--locked", "--offline", "--all-targets"],
                vec!["--", "-D", "warnings"],
            ),
        ] {
            let mut args: Vec<OsString> = base.into_iter().map(OsString::from).collect();
            args.push("--manifest-path".into());
            args.push(manifest.as_os_str().to_os_string());
            args.extend(tail.into_iter().map(OsString::from));
            self.step(&format!("{suite}-{stage}"), &args, false)?;
        }
        Ok(())
    }
    fn report(
        &mut self,
        suite: &str,
        name: &str,
        bin: Option<&str>,
        input: Option<&Path>,
    ) -> Res<PathBuf> {
        let mut args: Vec<OsString> = [
            "run",
            "--locked",
            "--offline",
            "--release",
            "--quiet",
            "--manifest-path",
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        args.push(self.manifest(suite).into_os_string());
        if let Some(bin) = bin {
            args.push("--bin".into());
            args.push(bin.into());
        }
        if let Some(path) = input {
            args.push("--".into());
            args.push(path.as_os_str().to_os_string());
        }
        self.step(name, &args, true)
    }
    fn verify_manifest(&mut self) -> Res<()> {
        for suite in SUITES {
            let path = self.manifest(suite);
            if !path.is_file() || !path.with_file_name("Cargo.lock").is_file() {
                return Err(format!("missing locked suite: {suite}").into());
            }
        }
        Ok(())
    }
    fn execute(&mut self) -> Res<()> {
        self.verify_manifest()?;
        self.step("toolchain-version", &["--version".into()], false)?;
        self.step(
            "rustfmt-version",
            &["fmt".into(), "--version".into()],
            false,
        )?;
        self.step(
            "clippy-version",
            &["clippy".into(), "--version".into()],
            false,
        )?;
        self.tests(SUITES[0])?;
        let offline = self.report(SUITES[0], "offline-report", Some("satsisquorum"), None)?;
        let receipt = self.report(
            SUITES[0],
            "signed-review-receipt",
            Some("review_receipt"),
            None,
        )?;
        let intent = self.report(
            SUITES[0],
            "signed-settlement-intent",
            Some("settlement_intent"),
            None,
        )?;
        let mut boundary = None;
        for suite in &SUITES[1..] {
            self.tests(suite)?;
            if *suite == "satsisquorum-case-binding" {
                for (name, flag, outcome) in [
                    ("n01-nominal", "--fixture", "seller"),
                    ("n01-referral", "--referral-fixture", "referral"),
                ] {
                    let mut args: Vec<OsString> = [
                        "run",
                        "--locked",
                        "--offline",
                        "--release",
                        "--quiet",
                        "--manifest-path",
                    ]
                    .into_iter()
                    .map(OsString::from)
                    .collect();
                    args.push(self.manifest(suite).into_os_string());
                    args.extend([
                        "--bin".into(),
                        "satsisquorum-case-binding".into(),
                        "--".into(),
                        flag.into(),
                    ]);
                    let bundle = self.step(&format!("{name}-bundle"), &args, true)?;
                    args.pop();
                    args.push("--verify".into());
                    args.push(bundle.into_os_string());
                    let readback = self.step(&format!("{name}-readback"), &args, true)?;
                    let result: Value = serde_json::from_reader(File::open(readback)?)?;
                    if result["status"] != "PASS_OFFLINE_CASE_BOUND_TO_TEMPLATE"
                        || result["outcome"] != outcome
                        || result["review_credit_sats"] != 49994
                        || result["unused_budget_sats"] != 6
                        || result["directional_principal_proposed"] != (outcome == "seller")
                        || result["funding_observed"] != false
                        || result["payment_authorized"] != false
                        || result["actual_payment"] != false
                    {
                        return Err("N01 offline binding fixture mismatch".into());
                    }
                }
                continue;
            }
            if *suite == "satsisquorum-finite-ledger" {
                let args: Vec<OsString> = vec![
                    "test".into(),
                    "--locked".into(),
                    "--offline".into(),
                    "--manifest-path".into(),
                    self.manifest(suite).into_os_string(),
                    "--test".into(),
                    "replay".into(),
                    "--".into(),
                    "--ignored".into(),
                ];
                self.step("finite-ledger-local-replay-test", &args, false)?;
            }
            let input = if *suite == "satsisquorum-finite-ledger" {
                Some(offline.as_path())
            } else {
                None
            };
            let file = self.report(suite, &format!("{suite}-report"), None, input)?;
            if *suite == "satsisquorum-settlement-boundary" {
                boundary = Some(file);
            }
        }
        let receipt: Value = serde_json::from_reader(File::open(receipt)?)?;
        if receipt["synthetic_only"] != true
            || receipt["payment_performed"] != false
            || receipt["public_network_used"] != false
        {
            return Err("signed receipt report safety markers not confirmed".into());
        }
        let offline_json: Value = serde_json::from_reader(File::open(offline)?)?;
        if offline_json["synthetic_only"] != true
            || offline_json["payment_authority"] != false
            || offline_json["real_funds"] != false
        {
            return Err("offline report safety markers not confirmed".into());
        }
        let signed: Value = serde_json::from_reader(File::open(intent)?)?;
        let ledger: Value =
            serde_json::from_reader(File::open(boundary.ok_or("boundary report missing")?)?)?;
        let report = crosscheck(&signed, &ledger)?;
        let file = File::create(self.out.join("crosscheck.json"))?;
        serde_json::to_writer_pretty(file, &report)?;
        self.steps.push(json!({"step":"signed-intent-ledger-arithmetic-crosscheck","status":"PASS","stdout_file":"crosscheck.json"}));
        self.note("PASS signed-intent-ledger-arithmetic-crosscheck")?;
        Ok(())
    }
    fn finish(&mut self, result: &Res<()>) -> Res<()> {
        let status = if result.is_ok() { "PASS" } else { "FAIL" };
        let summary = json!({
            "status":status,"scope":"OFFLINE_LOCKED_SYNTHETIC_ONLY",
            "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
            "wsl_environment_hint":std::env::var_os("WSL_DISTRO_NAME").is_some(),
            "toolchain_requested":TOOLCHAIN,
            "steps":self.steps,"explicitly_not_run":["public relays","wire runtime","native Bitcoin Core/LND","Docker","mined-readback runtime","N01 native session","N01 optional private recorded-evidence regression","GitHub Actions","real funds"],
            "no_real_funds_authorized":true,
            "error":result.as_ref().err().map(|e|e.to_string())
        });
        serde_json::to_writer_pretty(File::create(self.out.join("run-summary.json"))?, &summary)?;
        self.note(&format!(
            "{status}: reports and logs in {}",
            self.out.display()
        ))?;
        Ok(())
    }
}
fn crosscheck(signed: &Value, ledger: &Value) -> Res<Value> {
    if signed["synthetic_only"] != true
        || signed["actual_payment"] != false
        || signed["intent_is_not_authorization"] != true
        || signed["actual_bitcoin_signatures"] != false
        || ledger["mode"] != "OFFLINE_SYNTHETIC_SETTLEMENT_ACCOUNTING_BOUNDARY"
    {
        return Err("signed or ledger report safety marker mismatch".into());
    }
    let mut cases = Vec::new();
    for (signed_name, ledger_name, expected_credit, expected_remaining) in [
        ("7-seat-seller", "seven_seats_50m_all_completed", 49_994, 6),
        ("7-seat-partial-review", "no_quorum", 28_568, 21_432),
        ("10-seat-seller", "ten_seats_100m_all_completed", 100_000, 0),
    ] {
        let s = &signed["cases"][signed_name];
        let l = &ledger[ledger_name]["ledger"];
        if s["review_credit_sats"] != expected_credit
            || s["unused_review_budget_sats"] != expected_remaining
            || l["modeled_review_credit_total_sat"] != expected_credit
            || l["remaining_review_budget_sat"] != expected_remaining
            || l["all_finite_balances_conserved"] != true
            || l["actual_payment_or_principal_authorized"] != false
            || s["bitcoin_spend_authorized"] != false
        {
            return Err(
                format!("arithmetic/safety mismatch: {signed_name} vs {ledger_name}").into(),
            );
        }
        cases.push(json!({"signed_fixture":signed_name,"ledger_fixture":ledger_name,
            "credit_sat":expected_credit,"remaining_budget_sat":expected_remaining,"arithmetic_matches":true}));
    }
    if ledger["no_quorum"]["principal_proposal_blocked"] != true
        || signed["cases"]["7-seat-partial-review"]["principal_intent_accepted"] != false
    {
        return Err("no-quorum principal guard mismatch".into());
    }
    Ok(
        json!({"status":"PASS","scope":"ARITHMETIC_COMPARISON_OF_INDEPENDENT_SYNTHETIC_REPORTS",
       "cases":cases,"no_quorum_principal_blocked":true,
       "integrated_crypto_or_wallet_settlement_verified":false,"actual_payment_authorized":false}),
    )
}
fn main() -> Res<()> {
    if std::env::args_os().nth(1).as_deref() == Some(OsStr::new("--help")) {
        println!("Offline runner [--repo-root PATH] [--output-root PATH]");
        return Ok(());
    }
    let cfg = parse_args(std::env::args_os().skip(1))?;
    let mut run = Run::new(cfg)?;
    run.note("SatsIsquorum offline suite: no network-dependent runners, Docker, real funds, or auto-install.")?;
    let result = run.execute();
    run.finish(&result)?;
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_crosscheck_rejects_tampered_or_missing_numbers() -> Res<()> {
        let mut signed = json!({"synthetic_only":true,"actual_payment":false,"intent_is_not_authorization":true,"actual_bitcoin_signatures":false,
          "cases":{}});
        let mut ledger = json!({"mode":"OFFLINE_SYNTHETIC_SETTLEMENT_ACCOUNTING_BOUNDARY"});
        for (s, l, c, r) in [
            ("7-seat-seller", "seven_seats_50m_all_completed", 49_994, 6),
            ("7-seat-partial-review", "no_quorum", 28_568, 21_432),
            ("10-seat-seller", "ten_seats_100m_all_completed", 100_000, 0),
        ] {
            signed["cases"][s] = json!({"review_credit_sats":c,"unused_review_budget_sats":r,"bitcoin_spend_authorized":false,"principal_intent_accepted":false});
            ledger[l] = json!({"ledger":{"modeled_review_credit_total_sat":c,"remaining_review_budget_sat":r,
                "all_finite_balances_conserved":true,"actual_payment_or_principal_authorized":false}});
        }
        ledger["no_quorum"]["principal_proposal_blocked"] = json!(true);
        assert!(crosscheck(&signed, &ledger).is_ok());
        ledger["no_quorum"]["ledger"]["remaining_review_budget_sat"] = json!(21_431);
        assert!(crosscheck(&signed, &ledger).is_err());
        Ok(())
    }
    #[test]
    fn offline_cli_refuses_unknown_or_duplicate_options() {
        assert!(parse_args(["--wire".into()]).is_err());
        assert!(parse_args(["--repo-root".into()]).is_err());
        assert!(
            parse_args([
                "--repo-root".into(),
                "x".into(),
                "--repo-root".into(),
                "y".into()
            ])
            .is_err()
        );
    }
    #[test]
    fn locked_suite_excludes_network_native_and_docker() {
        assert_eq!(SUITES.len(), 8);
        assert!(
            SUITES
                .iter()
                .all(|s| !s.contains("wire") && !s.contains("native") && !s.contains("docker"))
        );
    }
}
