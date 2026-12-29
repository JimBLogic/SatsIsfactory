//! Narrow, offline verification of the B6 and F1 research crates.
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const TOOLCHAIN: &str = "1.100.1";
const SUITES: [&str; 2] = [
    "satsisquorum-fair-queue",
    "satsisquorum-payment-observation",
];

type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Debug)]
struct Step {
    name: String,
    args: Vec<OsString>,
}

fn plan(root: &Path) -> Vec<Step> {
    let mut steps = Vec::new();
    for suite in SUITES {
        let manifest = root.join("experiments").join(suite).join("Cargo.toml");
        for (stage, before, after) in [
            ("fmt", vec!["fmt", "--check"], vec![]),
            (
                "debug",
                vec!["test", "--locked", "--offline"],
                vec!["--", "--nocapture"],
            ),
            (
                "clippy",
                vec!["clippy", "--locked", "--offline", "--all-targets"],
                vec!["--", "-D", "warnings"],
            ),
            (
                "release",
                vec!["test", "--release", "--locked", "--offline"],
                vec!["--", "--nocapture"],
            ),
        ] {
            let mut args: Vec<OsString> = before.into_iter().map(OsString::from).collect();
            args.push("--manifest-path".into());
            args.push(manifest.as_os_str().to_os_string());
            args.extend(after.into_iter().map(OsString::from));
            steps.push(Step {
                name: format!("{suite}-{stage}"),
                args,
            });
        }
    }
    steps
}

fn repo_root() -> Res<PathBuf> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest
        .parent()
        .and_then(Path::parent)
        .ok_or("runner directory missing repository parent")?;
    Ok(fs::canonicalize(root)?)
}

fn cargo_command() -> Command {
    let mut cmd = Command::new(env!("CARGO"));
    cmd.env("CARGO_NET_OFFLINE", "true");
    cmd.env("RUSTUP_AUTO_INSTALL", "0");
    cmd.env("CARGO_TERM_COLOR", "never");
    cmd.stdin(Stdio::null());
    cmd
}

fn new_file(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

struct Run {
    root: PathBuf,
    out: PathBuf,
    journal: File,
}

impl Run {
    fn new(root: PathBuf, timestamp: u128, pid: u32) -> Res<Self> {
        let output = root.join("results");
        fs::create_dir_all(&output)?;
        let out = output.join(format!("recovery-offline-{timestamp}-{pid}"));
        // Exclusive directory, never resume or replace an earlier run.
        fs::create_dir(&out)?;
        let journal = new_file(&out.join("run.tsv"))?;
        let mut run = Self { root, out, journal };
        run.record("BEGIN", "offline-b6-f1", "-")?;
        println!("Reports: {}", run.out.display());
        Ok(run)
    }

    fn record(&mut self, status: &str, step: &str, detail: &str) -> Res<()> {
        writeln!(self.journal, "{status}\t{step}\t{detail}")?;
        self.journal.flush()?;
        self.journal.sync_data()?;
        println!("{status} {step}: {detail}");
        Ok(())
    }

    fn verify_manifests(&self) -> Res<()> {
        for suite in SUITES {
            let directory = self.root.join("experiments").join(suite);
            for name in ["Cargo.toml", "Cargo.lock"] {
                if !directory.join(name).is_file() {
                    return Err(format!(
                        "Missing {suite}/{name}; use the complete candidate checkout"
                    )
                    .into());
                }
            }
        }
        Ok(())
    }

    fn source_readback(&self) -> Res<()> {
        let mut f = new_file(&self.out.join("source.txt"))?;
        // Useful for Git clones and intentionally optional for downloaded source.
        // Never contact a remote. The status tracks modifications to source files.
        if self.root.join(".git").exists() {
            for args in [
                &["rev-parse", "HEAD"][..],
                &["status", "--short", "--untracked-files=normal"][..],
            ] {
                writeln!(f, "git {}", args.join(" "))?;
                match Command::new("git")
                    .args(args)
                    .env("GIT_OPTIONAL_LOCKS", "0")
                    .current_dir(&self.root)
                    .stdin(Stdio::null())
                    .output()
                {
                    Ok(output) => {
                        writeln!(f, "exit={}", output.status)?;
                        f.write_all(&output.stdout)?;
                        f.write_all(&output.stderr)?;
                    }
                    Err(e) => writeln!(f, "SOURCE REVISION NOT VERIFIED: {e}")?,
                }
            }
        } else {
            writeln!(
                f,
                "SOURCE REVISION NOT VERIFIED: no .git metadata (ZIP or source copy). Record the downloaded revision manually."
            )?;
        }
        f.sync_data()?;
        Ok(())
    }

    fn step(&mut self, step: &Step) -> Res<()> {
        let stdout = new_file(&self.out.join(format!("{}.stdout.log", step.name)))?;
        let stderr = new_file(&self.out.join(format!("{}.stderr.log", step.name)))?;
        self.record("RUN", &step.name, "-")?;
        let result = cargo_command()
            .args(&step.args)
            .current_dir(&self.root)
            .stdout(Stdio::from(stdout))
            .stderr(Stdio::from(stderr))
            .status();
        match result {
            Ok(status) if status.success() => self.record("PASS", &step.name, "exit=0"),
            Ok(status) => {
                self.record("FAIL", &step.name, &format!("exit={status}"))?;
                Err(format!("{} failed; inspect original logs", step.name).into())
            }
            Err(e) => {
                self.record("FAIL_START", &step.name, "-")?;
                Err(format!("{} could not start: {e}", step.name).into())
            }
        }
    }

    fn versions(&self) -> Res<()> {
        let mut f = new_file(&self.out.join("toolchain.txt"))?;
        // Wrapper checks are informative; capture the actual commands used for
        // reproducibility and repeat the pinned version guard inside the runner.
        let mut cmds = [
            (cargo_command(), vec!["--version"], Some("cargo")),
            (Command::new("rustc"), vec!["--version"], Some("rustc")),
            (cargo_command(), vec!["fmt", "--version"], None),
            (cargo_command(), vec!["clippy", "--version"], None),
        ];
        for (cmd, args, pinned) in &mut cmds {
            let output = cmd
                .args(args.iter().copied())
                .current_dir(&self.root)
                .stdin(Stdio::null())
                .env("RUSTUP_AUTO_INSTALL", "0")
                .env("CARGO_NET_OFFLINE", "true")
                .output()?;
            writeln!(
                f,
                "{:?} {}: {}",
                cmd.get_program(),
                args.join(" "),
                output.status
            )?;
            f.write_all(&output.stdout)?;
            f.write_all(&output.stderr)?;
            f.sync_data()?;
            if !output.status.success() {
                return Err("Toolchain preflight failed. See toolchain.txt".into());
            }
            if let Some(name) = pinned {
                let text = String::from_utf8_lossy(&output.stdout);
                let mut words = text.split_whitespace();
                if words.next() != Some(*name) || words.next() != Some(TOOLCHAIN) {
                    return Err(format!("Expected {name} {TOOLCHAIN}; see toolchain.txt").into());
                }
            }
        }
        Ok(())
    }

    fn execute(&mut self) -> Res<()> {
        self.verify_manifests()?;
        self.source_readback()?;
        self.versions()?;
        let steps = plan(&self.root);
        for step in &steps {
            self.step(step)?;
        }
        self.record("COMPLETE", "offline-b6-f1", "all 8 stages passed")
    }
}

fn main() -> ExitCode {
    if std::env::args_os().len() != 1 {
        eprintln!(
            "Use the RecoveryOffline launcher with --check or --guided; runner accepts no arguments."
        );
        return ExitCode::from(2);
    }
    println!("SatsIsfactory B6/F1 research verification only.");
    println!("Strict locked/offline; no historical suites, payments, Docker, or node access.");
    let run_result = (|| -> Res<()> {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let mut run = Run::new(repo_root()?, timestamp, std::process::id())?;
        if let Err(e) = run.execute() {
            // An interruption may leave only BEGIN or RUN. Absence of COMPLETE
            // is never a successful run. Do not retry an individual stage here.
            let _ = run.record("STOPPED", "offline-b6-f1", "inspect original logs");
            return Err(e);
        }
        Ok(())
    })();
    match run_result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("STOP: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_narrow_plan_and_offline_flags() {
        let root = Path::new("root with spaces");
        let p = plan(root);
        assert_eq!(p.len(), 8);
        for (i, step) in p.iter().enumerate() {
            let suite = SUITES[i / 4];
            let stage = ["fmt", "debug", "clippy", "release"][i % 4];
            assert_eq!(step.name, format!("{suite}-{stage}"));
            let expected = root.join("experiments").join(suite).join("Cargo.toml");
            assert!(step.args.iter().any(|a| a == expected.as_os_str()));
            if stage != "fmt" {
                assert!(step.args.iter().any(|a| a == "--locked"));
                assert!(step.args.iter().any(|a| a == "--offline"));
            }
            assert_eq!(
                step.args.iter().any(|a| a == "--release"),
                stage == "release"
            );
        }
    }

    #[test]
    fn duplicate_run_directory_is_refused_and_original_retained() -> Res<()> {
        let temp = std::env::temp_dir().join(format!(
            "satsisquorum-recovery-runner-test-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        fs::create_dir(&temp)?;
        let first = Run::new(temp.clone(), 42, 17)?;
        let original = fs::read(first.out.join("run.tsv"))?;
        assert!(Run::new(temp.clone(), 42, 17).is_err());
        assert_eq!(fs::read(first.out.join("run.tsv"))?, original);
        drop(first);
        fs::remove_dir_all(temp)?;
        Ok(())
    }
}
