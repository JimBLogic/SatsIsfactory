//! Read-only Bitcoin Core diagnostics for the original isolated Docker lab.
//! No wallet RPCs, arbitrary methods, funding, mining, signing or broadcasting.
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const NETWORK: &str = "cypherlab-regtest_labnet";
const PROJECT: &str = "cypherlab-regtest";
const SERVICES: [&str; 5] = ["adversary", "bitcoin", "buyer", "router", "seller"];
const MAX_RESPONSE: u64 = 1024 * 1024;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    RemoteDocker,
    DockerUnavailable,
    Timeout,
    ResponseOversize,
    MalformedResponse,
    UnsafeNetwork,
    UnsafeContainer,
    WrongChain,
    WrongGenesis,
    UnexpectedPeers,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Deliberately omit command arguments, stderr, raw JSON and credentials.
        write!(f, "RPC doctor: {self:?}")
    }
}
impl std::error::Error for Error {}

fn docker_command(args: &[&str]) -> Result<String, Error> {
    let mut child = Command::new("docker")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::DockerUnavailable)?;
    let stdout = child.stdout.take().ok_or(Error::DockerUnavailable)?;
    // Drain concurrently so a large response cannot deadlock the wait.
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(MAX_RESPONSE + 1).read_to_end(&mut bytes)?;
        Ok::<_, std::io::Error>(bytes)
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return Err(Error::DockerUnavailable);
                }
                // A replaced docker executable could leave its stdout inherited
                // by a different process; never wait forever for that pipe.
                while !reader.is_finished() {
                    if started.elapsed() >= COMMAND_TIMEOUT {
                        return Err(Error::Timeout);
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                let bytes = reader
                    .join()
                    .map_err(|_| Error::DockerUnavailable)?
                    .map_err(|_| Error::DockerUnavailable)?;
                if bytes.len() as u64 > MAX_RESPONSE {
                    return Err(Error::ResponseOversize);
                }
                return String::from_utf8(bytes).map_err(|_| Error::MalformedResponse);
            }
            Ok(None) if started.elapsed() < COMMAND_TIMEOUT => {
                thread::sleep(Duration::from_millis(10));
            }
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Timeout);
            }
        }
    }
}

fn local_endpoint(endpoint: &str) -> bool {
    if endpoint.is_empty() || endpoint.len() > 1024 || endpoint.chars().any(char::is_control) {
        return false;
    }
    if let Some(path) = endpoint.strip_prefix("unix:///") {
        return !path.is_empty()
            && !path.contains(['?', '#', '@', '\\', ':', '%'])
            && path
                .split('/')
                .all(|c| !c.is_empty() && c != "." && c != "..");
    }
    // Docker Desktop's local named pipe, never a remote Windows server.
    let lower = endpoint.to_ascii_lowercase();
    lower.strip_prefix("npipe:////./pipe/").is_some_and(|name| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            && name != "."
            && name != ".."
    })
}

fn parse_json(raw: &str) -> Result<Value, Error> {
    if raw.len() as u64 > MAX_RESPONSE {
        return Err(Error::ResponseOversize);
    }
    crate::json_guard::parse_unique(raw.as_bytes(), MAX_RESPONSE as usize)
        .map_err(|_| Error::MalformedResponse)
}

fn hex_id(id: &str, min: usize) -> bool {
    (min..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn one(raw: &str) -> Result<Value, Error> {
    let value = parse_json(raw)?;
    let values = value.as_array().ok_or(Error::MalformedResponse)?;
    if values.len() != 1 || !values[0].is_object() {
        return Err(Error::MalformedResponse);
    }
    Ok(values[0].clone())
}

fn empty_port_bindings(value: &Value) -> bool {
    value.is_null() || value.as_object().is_some_and(|m| m.is_empty())
}

fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Error> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or(Error::MalformedResponse)
}

// The generic transport is private and only injectable from unit tests. The
// production caller cannot supply endpoints, container IDs or RPC methods.
fn diagnose(
    transport: impl Fn(&[&str]) -> Result<String, Error>,
    has_override: bool,
) -> Result<Value, Error> {
    if has_override {
        return Err(Error::RemoteDocker);
    }
    // Reading the context descriptor uses local Docker metadata only. Every
    // daemon call thereafter uses this exact validated socket explicitly.
    let raw = transport(&[
        "context",
        "inspect",
        "--format",
        "{{json .Endpoints.docker.Host}}",
    ])?;
    let endpoint_value = parse_json(&raw)?;
    let endpoint = endpoint_value.as_str().ok_or(Error::RemoteDocker)?;
    if !local_endpoint(endpoint) {
        return Err(Error::RemoteDocker);
    }
    let local = |args: &[&str]| {
        let mut pinned = vec!["--host", endpoint];
        pinned.extend_from_slice(args);
        transport(&pinned)
    };
    let networks = local(&[
        "network",
        "ls",
        "--filter",
        "label=com.docker.compose.project=cypherlab-regtest",
        "--filter",
        "label=com.docker.compose.network=labnet",
        "--format",
        "{{.ID}}",
    ])?;
    let selected: Vec<&str> = networks.lines().filter(|s| !s.is_empty()).collect();
    if selected.len() != 1 || !hex_id(selected[0], 12) {
        return Err(Error::UnsafeNetwork);
    }
    let network = one(&local(&["network", "inspect", selected[0]])?)?;
    let network_id = string(&network, "Id")?;
    if network["Name"].as_str() != Some(NETWORK)
        || network["Driver"].as_str() != Some("bridge")
        || network["Scope"].as_str() != Some("local")
        || network["Internal"].as_bool() != Some(true)
        || network["Labels"]["com.docker.compose.project"].as_str() != Some(PROJECT)
        || network["Labels"]["com.docker.compose.network"].as_str() != Some("labnet")
        || !hex_id(network_id, 64)
        || !network_id.starts_with(selected[0])
    {
        return Err(Error::UnsafeNetwork);
    }
    let members = network["Containers"]
        .as_object()
        .ok_or(Error::UnsafeNetwork)?;
    if members.len() != SERVICES.len() || !members.keys().all(|id| hex_id(id, 64)) {
        return Err(Error::UnsafeNetwork);
    }
    let mut seen = BTreeSet::new();
    let mut bitcoin_id = None;
    for id in members.keys() {
        let container = one(&local(&["container", "inspect", id])?)?;
        let config = &container["Config"];
        let labels = &config["Labels"];
        let name = labels["com.docker.compose.service"]
            .as_str()
            .ok_or(Error::UnsafeContainer)?;
        let host = &container["HostConfig"];
        let attached = container["NetworkSettings"]["Networks"]
            .as_object()
            .ok_or(Error::UnsafeContainer)?;
        let command = config["Cmd"].as_array().ok_or(Error::UnsafeContainer)?;
        let mounts = container["Mounts"]
            .as_array()
            .ok_or(Error::UnsafeContainer)?;
        let (image, chain_flag) = if name == "bitcoin" {
            ("bitcoin/bitcoin:32.1", "-regtest")
        } else {
            ("lightninglabs/lnd:v0.21.8-beta", "--bitcoin.regtest")
        };
        if !SERVICES.contains(&name)
            || !seen.insert(name.to_owned())
            || labels["com.docker.compose.project"].as_str() != Some(PROJECT)
            || container["Id"].as_str() != Some(id)
            || config["Image"].as_str() != Some(image)
            || container["State"]["Running"].as_bool() != Some(true)
            || host["Privileged"].as_bool() != Some(false)
            || host["PublishAllPorts"].as_bool() != Some(false)
            || !empty_port_bindings(&host["PortBindings"])
            || attached.len() != 1
            || attached.get(NETWORK).and_then(|n| n["NetworkID"].as_str()) != Some(network_id)
            || mounts.iter().any(|m| m["Type"].as_str() != Some("volume"))
            || !command.iter().any(|v| v.as_str() == Some(chain_flag))
            || command.iter().any(|v| {
                v.as_str().is_none_or(|s| {
                    let flag = s.to_ascii_lowercase();
                    flag.contains("mainnet") || flag.contains("testnet") || flag.contains("signet")
                })
            })
        {
            return Err(Error::UnsafeContainer);
        }
        if name == "bitcoin" {
            bitcoin_id = Some(id.as_str());
        }
    }
    if seen.len() != SERVICES.len() {
        return Err(Error::UnsafeContainer);
    }
    let bitcoin_id = bitcoin_id.ok_or(Error::UnsafeContainer)?;
    // No host-accessible RPC port. The client runs inside the pinned Bitcoin
    // container and reaches its own literal IPv4 loopback, not a DNS host.
    let rpc = |method: &[&str]| {
        let mut args = vec![
            "exec",
            bitcoin_id,
            "bitcoin-cli",
            "-regtest",
            "-rpcconnect=127.0.0.1",
            "-rpcport=18443",
            "-rpcclienttimeout=10",
            "-rpcuser=cypherlab",
            "-rpcpassword=regtest-only-not-a-real-secret",
        ];
        args.extend_from_slice(method);
        local(&args)
    };
    let chain = parse_json(&rpc(&["getblockchaininfo"])?)?;
    if chain["chain"].as_str() != Some("regtest") {
        return Err(Error::WrongChain);
    }
    let blocks = chain["blocks"].as_u64().ok_or(Error::MalformedResponse)?;
    let headers = chain["headers"].as_u64().ok_or(Error::MalformedResponse)?;
    let ibd = chain["initialblockdownload"]
        .as_bool()
        .ok_or(Error::MalformedResponse)?;
    let tip = string(&chain, "bestblockhash")?;
    if blocks > u64::from(u32::MAX)
        || headers > u64::from(u32::MAX)
        || headers < blocks
        || !hex_id(tip, 64)
    {
        return Err(Error::MalformedResponse);
    }
    let expected_genesis = bitcoin::blockdata::constants::genesis_block(bitcoin::Network::Regtest)
        .block_hash()
        .to_string();
    let genesis_raw = rpc(&["getblockhash", "0"])?;
    if genesis_raw.trim() != expected_genesis {
        return Err(Error::WrongGenesis);
    }
    let net = parse_json(&rpc(&["getnetworkinfo"])?)?;
    let version = net["version"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= u64::from(u32::MAX))
        .ok_or(Error::MalformedResponse)?;
    if net["connections"].as_u64() != Some(0) {
        return Err(Error::UnexpectedPeers);
    }
    Ok(json!({
        "schema": "satsisfactory-rust-rpc-doctor-v1",
        "status": "PASS_READ_ONLY",
        "chain": "regtest",
        "real_funds": false,
        "docker_internal_network": true,
        "containers": SERVICES.len(),
        "bitcoin_core_version": version,
        "blocks": blocks,
        "headers": headers,
        "bestblockhash": tip,
        "genesis": expected_genesis,
        "initialblockdownload": ibd,
        "connections": 0,
        "wallet_rpc_calls": 0,
        "limits": "Read-only local Bitcoin Core diagnostic; not proof of settlement, LND or production readiness."
    }))
}

/// Run the existing Docker lab diagnostic. Never start, stop, attach networks,
/// provision wallets, authorize transactions or make payments. The user must
/// already have the original five-container laboratory running.
pub fn run() -> Result<Value, Error> {
    // Refuse even explicitly empty overrides; do not silently select a host.
    let overridden = ["DOCKER_HOST", "DOCKER_CONTEXT"]
        .into_iter()
        .any(|k| std::env::var_os(k).is_some());
    diagnose(docker_command, overridden)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Fake {
        endpoint: String,
        network: Value,
        containers: Vec<Value>,
        chain: String,
        genesis: String,
        network_info: String,
        calls: RefCell<Vec<Vec<String>>>,
    }
    impl Fake {
        fn good() -> Self {
            let ids: Vec<String> = (1..=5).map(|i| format!("{i:064x}")).collect();
            let network_id = "a".repeat(64);
            let mut network = json!({
                "Id": network_id,
                "Name": NETWORK,
                "Driver": "bridge",
                "Scope": "local",
                "Internal": true,
                "Labels": {
                    "com.docker.compose.project": PROJECT,
                    "com.docker.compose.network": "labnet"
                },
                "Containers": {}
            });
            let mut containers = Vec::new();
            for (id, name) in ids.iter().zip(SERVICES) {
                network["Containers"][id] = json!({"Name":name});
                let (image, flag) = if name == "bitcoin" {
                    ("bitcoin/bitcoin:32.1", "-regtest")
                } else {
                    ("lightninglabs/lnd:v0.21.8-beta", "--bitcoin.regtest")
                };
                containers.push(json!({
                    "Id":id, "State":{"Running":true},
                    "Config":{"Image":image,"Cmd":[flag],
                              "Labels":{"com.docker.compose.project":PROJECT,
                                        "com.docker.compose.service":name}},
                    "HostConfig":{"Privileged":false,"PublishAllPorts":false,"PortBindings":{}},
                    "NetworkSettings":{"Networks":{NETWORK:{"NetworkID":network_id}}},
                    "Mounts":[{"Type":"volume"}]
                }));
            }
            Self {
                endpoint: "unix:///var/run/docker.sock".to_owned(),
                network,
                containers,
                chain: json!({"chain":"regtest","blocks":105,"headers":105,
                               "initialblockdownload":false,"bestblockhash":"b".repeat(64)})
                .to_string(),
                genesis: bitcoin::blockdata::constants::genesis_block(bitcoin::Network::Regtest)
                    .block_hash()
                    .to_string(),
                network_info: json!({"version":320100,"connections":0}).to_string(),
                calls: RefCell::new(Vec::new()),
            }
        }
        fn run(&self, args: &[&str]) -> Result<String, Error> {
            self.calls
                .borrow_mut()
                .push(args.iter().map(|s| (*s).to_string()).collect());
            if args
                == [
                    "context",
                    "inspect",
                    "--format",
                    "{{json .Endpoints.docker.Host}}",
                ]
            {
                return Ok(json!(self.endpoint).to_string());
            }
            if args.get(..2) != Some(&["--host", self.endpoint.as_str()]) {
                return Err(Error::RemoteDocker);
            }
            match &args[2..] {
                ["network", "ls", ..] => Ok("aaaaaaaaaaaa\n".to_string()),
                ["network", "inspect", "aaaaaaaaaaaa"] => Ok(json!([self.network]).to_string()),
                ["container", "inspect", id] => self
                    .containers
                    .iter()
                    .find(|c| c["Id"].as_str() == Some(id))
                    .map(|c| json!([c]).to_string())
                    .ok_or(Error::UnsafeContainer),
                [
                    "exec",
                    _,
                    "bitcoin-cli",
                    "-regtest",
                    "-rpcconnect=127.0.0.1",
                    "-rpcport=18443",
                    "-rpcclienttimeout=10",
                    "-rpcuser=cypherlab",
                    "-rpcpassword=regtest-only-not-a-real-secret",
                    rest @ ..,
                ] => match rest {
                    ["getblockchaininfo"] => Ok(self.chain.clone()),
                    ["getblockhash", "0"] => Ok(self.genesis.clone()),
                    ["getnetworkinfo"] => Ok(self.network_info.clone()),
                    _ => Err(Error::DockerUnavailable),
                },
                _ => Err(Error::DockerUnavailable),
            }
        }
        fn check(&self) -> Result<Value, Error> {
            diagnose(|args| self.run(args), false)
        }
        fn rpc_count(&self) -> usize {
            self.calls
                .borrow()
                .iter()
                .filter(|a| a.get(2).is_some_and(|s| s == "exec"))
                .count()
        }
    }

    #[test]
    fn exact_loopback_rpc_sequence_and_output() {
        let fake = Fake::good();
        let result = fake.check();
        assert!(result.is_ok(), "{result:?}");
        let Ok(result) = result else { return };
        assert_eq!(result["status"], "PASS_READ_ONLY");
        assert_eq!(result["chain"], "regtest");
        assert_eq!(result["containers"], 5);
        assert_eq!(result["wallet_rpc_calls"], 0);
        assert_eq!(fake.rpc_count(), 3);
        assert!(!result.to_string().contains("rpcpassword"));
        let calls = fake.calls.borrow();
        let methods: Vec<_> = calls
            .iter()
            .filter(|a| a.get(2).is_some_and(|s| s == "exec"))
            .map(|a| a.last().map(String::as_str))
            .collect();
        assert_eq!(
            methods,
            vec![Some("getblockchaininfo"), Some("0"), Some("getnetworkinfo")]
        );
    }

    #[test]
    fn local_named_pipe_and_unix_endpoint_allowlist() {
        for s in [
            "unix:///var/run/docker.sock",
            "unix:///home/name/.docker/desktop/docker.sock",
            "npipe:////./pipe/dockerDesktopLinuxEngine",
        ] {
            assert!(local_endpoint(s), "{s}");
        }
        for s in [
            "tcp://127.0.0.1:2375",
            "ssh://host",
            "http://localhost",
            "npipe:////remote/pipe/docker_engine",
            "unix://hostname/socket",
            "unix:///var/../run/socket",
            "unix:///var/run/docker.sock?host=a",
            "unix:///var/run/docker.sock\n",
            "unix:///",
            "",
        ] {
            assert!(!local_endpoint(s), "{s}");
        }
        let mut fake = Fake::good();
        fake.endpoint = "npipe:////./pipe/dockerDesktopLinuxEngine".into();
        assert!(fake.check().is_ok());
    }

    #[test]
    fn external_endpoint_and_override_fail_before_daemon_connection() {
        let mut fake = Fake::good();
        fake.endpoint = "tcp://1.2.3.4:2375".into();
        assert_eq!(fake.check(), Err(Error::RemoteDocker));
        assert_eq!(fake.calls.borrow().len(), 1);
        fake.calls.borrow_mut().clear();
        assert_eq!(
            diagnose(|args| fake.run(args), true),
            Err(Error::RemoteDocker)
        );
        assert!(fake.calls.borrow().is_empty());
    }

    #[test]
    fn malformed_wrong_chain_and_genesis_are_fail_closed() {
        let mut fake = Fake::good();
        fake.chain = "not json".into();
        assert_eq!(fake.check(), Err(Error::MalformedResponse));
        assert_eq!(fake.rpc_count(), 1);
        fake.calls.borrow_mut().clear();
        fake.chain = json!({"chain":"main"}).to_string();
        assert_eq!(fake.check(), Err(Error::WrongChain));
        assert_eq!(fake.rpc_count(), 1);
        let mut fake = Fake::good();
        fake.genesis = "0".repeat(64);
        assert_eq!(fake.check(), Err(Error::WrongGenesis));
        assert_eq!(fake.rpc_count(), 2);
    }

    #[test]
    fn invalid_numeric_and_tip_fields_fail_before_next_rpc() {
        for mutation in [
            json!({"blocks":-1}),
            json!({"headers":0}),
            json!({"bestblockhash":"x"}),
            json!({"initialblockdownload":"false"}),
        ] {
            let mut fake = Fake::good();
            let mut chain = parse_json(&fake.chain).unwrap_or_default();
            if let Some(m) = mutation.as_object() {
                for (key, value) in m {
                    chain[key] = value.clone();
                }
            }
            fake.chain = chain.to_string();
            assert_eq!(fake.check(), Err(Error::MalformedResponse));
            assert_eq!(fake.rpc_count(), 1);
        }
    }

    #[test]
    fn unsafe_network_fails_before_rpc() {
        let mut fake = Fake::good();
        fake.network["Internal"] = json!(false);
        assert_eq!(fake.check(), Err(Error::UnsafeNetwork));
        assert_eq!(fake.rpc_count(), 0);
        let mut fake = Fake::good();
        fake.network["Containers"]["0".repeat(64)] = json!({});
        assert_eq!(fake.check(), Err(Error::UnsafeNetwork));
        assert_eq!(fake.rpc_count(), 0);
    }

    #[test]
    fn unsafe_container_fails_before_rpc() {
        for mutation in ["port", "privileged", "mount", "chain", "image", "network"] {
            let mut fake = Fake::good();
            let c = &mut fake.containers[1];
            match mutation {
                "port" => c["HostConfig"]["PortBindings"] = json!({"18443/tcp":[{}]}),
                "privileged" => c["HostConfig"]["Privileged"] = json!(true),
                "mount" => c["Mounts"] = json!([{"Type":"bind"}]),
                "chain" => c["Config"]["Cmd"] = json!(["-regtest", "-testnet"]),
                "image" => c["Config"]["Image"] = json!("untrusted"),
                _ => c["NetworkSettings"]["Networks"] = json!({"external":{}}),
            }
            assert_eq!(fake.check(), Err(Error::UnsafeContainer), "{mutation}");
            assert_eq!(fake.rpc_count(), 0);
        }
    }

    #[test]
    fn refuses_peers_and_oversize_responses() {
        let mut fake = Fake::good();
        fake.network_info = json!({"version":320100,"connections":1}).to_string();
        assert_eq!(fake.check(), Err(Error::UnexpectedPeers));
        let raw = " ".repeat((MAX_RESPONSE + 1) as usize);
        assert_eq!(parse_json(&raw), Err(Error::ResponseOversize));
    }
    #[test]
    fn duplicate_json_members_are_rejected() {
        assert_eq!(
            parse_json(r#"{"chain":"main","chain":"regtest"}"#),
            Err(Error::MalformedResponse)
        );
        assert_eq!(
            parse_json(r#"{"Config":{"Image":"wrong","Image":"expected"}}"#),
            Err(Error::MalformedResponse)
        );
    }
}
