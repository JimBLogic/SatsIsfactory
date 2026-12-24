//! Exercise the public CLI and real child-process path with a deterministic
//! fake Docker executable. This is a transport smoke test, not a live node test.
#![cfg(unix)]
#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "satsisfactory-rpc-cli-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
    fn put(&self, name: &str, data: impl AsRef<[u8]>) -> std::io::Result<()> {
        fs::write(self.0.join(name), data)
    }
    fn path(&self) -> &Path {
        &self.0
    }
    fn populate(&self) -> Result<(), Box<dyn std::error::Error>> {
        let id = "a".repeat(64);
        let project = "cypherlab-regtest";
        let network = "cypherlab-regtest_labnet";
        let mut members = serde_json::Map::new();
        for (i, service) in ["bitcoin", "buyer", "router", "seller", "adversary"]
            .into_iter()
            .enumerate()
        {
            let container_id = format!("{:064x}", i + 1);
            let image = if service == "bitcoin" {
                "bitcoin/bitcoin:32.1"
            } else {
                "lightninglabs/lnd:v0.21.8-beta"
            };
            let chain_flag = if service == "bitcoin" {
                "-regtest"
            } else {
                "--bitcoin.regtest"
            };
            members.insert(container_id.clone(), json!({"Name":service}));
            self.put(
                &container_id,
                json!([{
                    "Id":container_id, "State":{"Running":true},
                    "Config":{"Image":image,"Cmd":[chain_flag],
                              "Labels":{"com.docker.compose.project":project,
                                        "com.docker.compose.service":service}},
                    "HostConfig":{"Privileged":false,"PublishAllPorts":false,"PortBindings":{}},
                    "NetworkSettings":{"Networks":{network:{"NetworkID":id}}},
                    "Mounts":[{"Type":"volume"}]
                }])
                .to_string(),
            )?;
        }
        self.put("network", json!([{
            "Id":id, "Name":network, "Driver":"bridge","Scope":"local","Internal":true,
            "Labels":{"com.docker.compose.project":project,"com.docker.compose.network":"labnet"},
            "Containers":members
        }]).to_string())?;
        self.put("endpoint", json!("unix:///var/run/docker.sock").to_string())?;
        self.put(
            "chain",
            json!({"chain":"regtest","blocks":105,"headers":105,
                                  "initialblockdownload":false,"bestblockhash":"b".repeat(64)})
            .to_string(),
        )?;
        self.put(
            "genesis",
            bitcoin::blockdata::constants::genesis_block(bitcoin::Network::Regtest)
                .block_hash()
                .to_string(),
        )?;
        self.put(
            "peers",
            json!({"version":320100,"connections":0}).to_string(),
        )?;
        self.put("calls", "")?;
        self.put(
            "docker",
            r#"#!/bin/sh
set -eu
d="$SATS_TEST_DOCKER_FIXTURES"
if [ "$1" = context ]; then
  [ "$*" = "context inspect --format {{json .Endpoints.docker.Host}}" ]
  cat "$d/endpoint"
  exit
fi
[ "$1" = --host ] && [ "$2" = unix:///var/run/docker.sock ]
shift 2
case "$1 $2" in
  'network ls') printf 'aaaaaaaaaaaa\n' ;;
  'network inspect') [ "$3" = aaaaaaaaaaaa ]; cat "$d/network" ;;
  'container inspect') cat "$d/$3" ;;
  'exec 0000000000000000000000000000000000000000000000000000000000000001')
    [ "$3" = bitcoin-cli ]
    [ "$4" = -regtest ]
    [ "$5" = -rpcconnect=127.0.0.1 ]
    [ "$6" = -rpcport=18443 ]
    [ "$7" = -rpcclienttimeout=10 ]
    [ "$8" = -rpcuser=cypherlab ]
    [ "$9" = -rpcpassword=regtest-only-not-a-real-secret ]
    shift 9
    printf '%s\n' "$*" >> "$d/calls"
    case "$*" in
      getblockchaininfo) cat "$d/chain" ;;
      'getblockhash 0') cat "$d/genesis" ;;
      getnetworkinfo) cat "$d/peers" ;;
      *) exit 21 ;;
    esac ;;
  *) exit 22 ;;
esac
"#,
        )?;
        fs::set_permissions(
            self.path().join("docker"),
            fs::Permissions::from_mode(0o700),
        )?;
        Ok(())
    }
    fn cli(&self) -> std::io::Result<Output> {
        // Test harness, not a production command path override. PATH is the
        // operating system's standard executable resolution mechanism.
        let path = format!("{}:/usr/bin:/bin", self.0.display());
        Command::new(env!("CARGO_BIN_EXE_satsisfactory-core"))
            .arg("rpc-doctor")
            .env("PATH", path)
            .env("SATS_TEST_DOCKER_FIXTURES", self.path())
            .env_remove("DOCKER_CONTEXT")
            .env_remove("DOCKER_HOST")
            .output()
    }
    fn calls(&self) -> std::io::Result<String> {
        fs::read_to_string(self.0.join("calls"))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cli_transport_success_and_rejections() -> Result<(), Box<dyn std::error::Error>> {
    let lab = Fixture::new()?;
    lab.populate()?;
    let good = lab.cli()?;
    assert!(
        good.status.success(),
        "{}",
        String::from_utf8_lossy(&good.stderr)
    );
    let out: Value = serde_json::from_slice(&good.stdout)?;
    assert_eq!(out["status"], "PASS_READ_ONLY");
    assert_eq!(out["blocks"], 105);
    assert_eq!(
        lab.calls()?,
        "getblockchaininfo\ngetblockhash 0\ngetnetworkinfo\n"
    );
    assert!(!String::from_utf8(good.stdout)?.contains("rpcpassword"));

    lab.put("calls", "")?;
    lab.put("chain", json!({"chain":"main"}).to_string())?;
    let bad = lab.cli()?;
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    assert!(String::from_utf8(bad.stderr)?.contains("WrongChain"));
    assert_eq!(lab.calls()?, "getblockchaininfo\n");

    lab.put("calls", "")?;
    lab.put("endpoint", json!("ssh://remote-host").to_string())?;
    let bad = lab.cli()?;
    assert!(!bad.status.success());
    assert!(bad.stdout.is_empty());
    assert!(String::from_utf8(bad.stderr)?.contains("RemoteDocker"));
    assert!(lab.calls()?.is_empty());
    Ok(())
}
