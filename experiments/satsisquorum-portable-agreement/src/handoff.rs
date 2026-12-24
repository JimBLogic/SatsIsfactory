//! Separate owned local processes, private in-memory fixture keys, no network.
//! Parent is a synthetic setup/controller, not an external trust authority.
use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};
pub(crate) mod evidence;

const TICK: u64 = 20;
const WAIT: Duration = Duration::from_secs(10);

fn recv_frame(r: &mut impl BufRead) -> Result<Option<Value>> {
    let mut buf = Vec::new();
    let n = r.take(LIMIT as u64 + 2).read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Ok(None);
    }
    require(
        n <= LIMIT + 1 && buf.pop() == Some(b'\n'),
        "invalid frame size",
    )?;
    let v: Value = serde_json::from_slice(&buf)?;
    require(serde_json::to_vec(&v)? == buf, "noncanonical frame")?;
    Ok(Some(v))
}
fn send_frame(w: &mut impl Write, v: &Value) -> Result<()> {
    let data = serde_json::to_vec(v)?;
    require(data.len() <= LIMIT, "frame size")?;
    w.write_all(&data)?;
    w.write_all(b"\n")?;
    w.flush()?;
    Ok(())
}

struct Peer {
    child: Child,
    input: ChildStdin,
    output: Receiver<std::result::Result<Value, String>>,
    public: String,
}
impl Peer {
    fn start(role: &str, dir: &Path) -> Result<Self> {
        fs::create_dir(dir)?;
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--synthetic-worker")
            .arg(role)
            .arg(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let input = child.stdin.take().ok_or("child stdin")?;
        let output = child.stdout.take().ok_or("child stdout")?;
        // Box<dyn Error> is not Send; transport a String on the reader thread.
        let (wire_tx, wire_rx) = mpsc::channel::<std::result::Result<Value, String>>();
        thread::spawn(move || {
            let mut reader = BufReader::new(output);
            loop {
                match recv_frame(&mut reader) {
                    Ok(Some(v)) => {
                        if wire_tx.send(Ok(v)).is_err() {
                            break;
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        let _ = wire_tx.send(Err(e.to_string()));
                        break;
                    }
                }
            }
        });
        let mut peer = Peer {
            child,
            input,
            output: wire_rx,
            public: String::new(),
        };
        let hello = peer.receive()?;
        require(
            hello["status"] == "READY" && hello["role"] == role && hello["pid"] == peer.child.id(),
            "worker hello",
        )?;
        peer.public = hello["public_key"].as_str().ok_or("key")?.to_owned();
        Ok(peer)
    }
    fn receive(&self) -> Result<Value> {
        Ok(self.output.recv_timeout(WAIT)??)
    }
    fn call(&mut self, v: &Value) -> Result<Value> {
        send_frame(&mut self.input, v)?;
        self.receive()
    }
    fn interrupt(&mut self) -> Result<Value> {
        require(self.child.try_wait()?.is_none(), "worker already exited")?;
        self.child.kill()?;
        let s = self.child.wait()?;
        require(!s.success(), "expected interrupted process")?;
        Ok(json!({"pid":self.child.id(),"terminated":true,"exit_code":s.code()}))
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn next_body(t: &Value, ack: &Event) -> Value {
    json!({"domain":DOMAIN,"action":"record-pending-review","terms":t,
        "import_ack":ack.id.to_hex(),"status":"AWAITING_SYNTHETIC_EVIDENCE","payment_authority":false})
}
fn worker_request(
    role: &str,
    dir: &Path,
    key: &Keys,
    anchor: &mut Option<Value>,
    v: &Value,
) -> Result<Value> {
    let own = key.public_key().to_hex();
    match (role, v["op"].as_str()) {
        ("A", Some("export")) => {
            require(!dir.join("export.json").exists(), "export already recorded")?;
            let a = &v["anchor"];
            let mut b = v["bundle"].clone();
            require(
                b.as_object().is_some_and(|o| {
                    o.len() == 4
                        && o.contains_key("listing")
                        && o.contains_key("terms")
                        && o.contains_key("seller_acceptance")
                        && o.contains_key("buyer_acceptance")
                }),
                "unsigned bundle shape",
            )?;
            require(a["terms"]["coordinator_from"] == own, "wrong exporter")?;
            let t = &a["terms"];
            let sa = event(&b["seller_acceptance"])?;
            let ba = event(&b["buyer_acceptance"])?;
            b["coordinator_export"] =
                serde_json::to_value(signed(key, &export_body(t, &sa, &ba))?)?;
            // No signature leaves this process until the entire fixed fixture validates.
            verify_export(a, &b, TICK)?;
            write(&dir.join("export.json"), &b)?;
            Ok(json!({"status":"EXPORT_SYNCED","export_id":b["coordinator_export"]["id"]}))
        }
        ("B", Some("pin")) => {
            require(anchor.is_none(), "anchor already pinned")?;
            let a = v["anchor"].clone();
            require(
                a["terms"]["coordinator_to"] == own,
                "wrong recipient anchor",
            )?;
            write(&dir.join("anchor.json"), &a)?;
            *anchor = Some(a);
            Ok(json!({"status":"PINNED"}))
        }
        ("B", Some("import")) => {
            let a = anchor.as_ref().ok_or("no pinned anchor")?;
            require(
                !dir.join("imported.json").exists() && !dir.join("reservation.json").exists(),
                "import already reserved or recorded; no retry",
            )?;
            let mut b = v["bundle"].clone();
            require(
                b.as_object()
                    .is_some_and(|o| o.len() == 5 && !o.contains_key("coordinator_import")),
                "export must have five fields",
            )?;
            let t = verify_export(a, &b, TICK)?;
            require(t["coordinator_to"] == own, "wrong recipient")?;
            let x = event(&b["coordinator_export"])?;
            // Reserve before signing. An incomplete reservation is deliberately fail-closed.
            write(
                &dir.join("reservation.json"),
                &json!({"export_id":x.id.to_hex(),"recipient":own}),
            )?;
            b["coordinator_import"] = serde_json::to_value(signed(key, &import_body(&t, &x))?)?;
            verify_at(a, &b, TICK)?;
            write(&dir.join("imported.json"), &b)?;
            Ok(json!({"status":"IMPORTED","ack_id":b["coordinator_import"]["id"]}))
        }
        ("B", Some("continue")) => {
            let a = anchor.as_ref().ok_or("no pinned anchor")?;
            let b = read(&dir.join("imported.json"))?;
            let verified = verify_at(a, &b, TICK)?;
            let ack = event(&b["coordinator_import"])?;
            require(
                verified["terms"]["coordinator_to"] == own
                    && read(&dir.join("reservation.json"))?
                        == json!({"export_id":verified["export_event"],"recipient":own}),
                "reservation or recipient mismatch",
            )?;
            require(
                !dir.join("continuation.json").exists(),
                "continuation already recorded",
            )?;
            // Checkpoint is an explicit nonfinancial next state, not evidence acceptance.
            let c = signed(key, &next_body(&verified["terms"], &ack))?;
            write(&dir.join("continuation.json"), &serde_json::to_value(&c)?)?;
            Ok(json!({"status":"AWAITING_SYNTHETIC_EVIDENCE","event_id":c.id.to_hex()}))
        }
        ("B", Some("review-evidence")) => {
            let a = anchor.as_ref().ok_or("no pinned anchor")?;
            evidence::receive(dir, key, a, &v["grant"])
        }
        _ => Err("unsupported synthetic worker request".into()),
    }
}
pub(super) fn worker(role: &str, dir: &Path) -> Result<()> {
    require(role == "A" || role == "B", "synthetic role")?;
    let key = Keys::generate();
    let mut anchor = None;
    let mut output = std::io::stdout().lock();
    send_frame(
        &mut output,
        &json!({"status":"READY","role":role,"pid":std::process::id(),"public_key":key.public_key().to_hex()}),
    )?;
    let mut input = std::io::stdin().lock();
    while let Some(v) = recv_frame(&mut input)? {
        let reply = match worker_request(role, dir, &key, &mut anchor, &v) {
            Ok(reply) => reply,
            Err(e) => json!({"status":"STOP","detail":e.to_string()}),
        };
        send_frame(&mut output, &reply)?;
    }
    Ok(())
}

fn setup(a: &Peer, b: &Peer) -> Result<(Value, Value)> {
    let seller = Keys::generate();
    let buyer = Keys::generate();
    let l = listing(&seller)?;
    let t = terms(
        &l.id.to_hex(),
        &seller.public_key().to_hex(),
        &buyer.public_key().to_hex(),
        &a.public,
        &b.public,
    );
    let initial = json!({"listing":l,"terms":t,"seller_acceptance":signed(&seller,&t)?,"buyer_acceptance":signed(&buyer,&t)?});
    Ok((json!({"terms":t}), initial))
}
fn expect(v: &Value, status: &str) -> Result<()> {
    require(
        v["status"] == status,
        &format!("expected {status}, got {}", v["status"]),
    )
}
fn negative(peer: &mut Peer, request: Value, name: &str, checks: &mut Vec<Value>) -> Result<()> {
    let r = peer.call(&request)?;
    expect(&r, "STOP")?;
    checks.push(json!({"check":name,"result":"EXPECTED_STOP","detail":r["detail"]}));
    Ok(())
}

fn public_readback(dir: &Path) -> Result<Value> {
    let anchor = read(&dir.join("setup-anchor.json"))?;
    let original = read(&dir.join("retained-export.json"))?;
    let b_anchor = read(&dir.join("b/anchor.json"))?;
    require(anchor == b_anchor, "pinned anchor changed")?;
    let b = read(&dir.join("b/imported.json"))?;
    require(
        original.as_object().is_some_and(|o| o.len() == 5),
        "original export shape",
    )?;
    for (field, val) in original.as_object().ok_or("export object")? {
        require(b.get(field) == Some(val), "import changed original field")?;
    }
    let v = verify_at(&anchor, &b, TICK)?;
    let ack = event(&b["coordinator_import"])?;
    let expected = next_body(&v["terms"], &ack);
    let c = check_signature(
        &read(&dir.join("b/continuation.json"))?,
        v["terms"]["coordinator_to"].as_str().ok_or("recipient")?,
        &expected,
    )?;
    let reservation = read(&dir.join("b/reservation.json"))?;
    require(
        reservation
            == json!({"export_id":v["export_event"],"recipient":v["terms"]["coordinator_to"]}),
        "reservation mismatch",
    )?;
    Ok(
        json!({"status":"VERIFIED_SYNTHETIC_HANDOFF","agreement":v,"continuation_id":c.id.to_hex(),
        "next_state":"AWAITING_SYNTHETIC_EVIDENCE","original_fields_unchanged":5,"funds_moved":false}),
    )
}
pub(super) fn readback(dir: &Path) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&public_readback(dir)?)?);
    Ok(())
}

pub(super) fn run(dir: &Path) -> Result<()> {
    fs::create_dir(dir)?;
    let mut a = Peer::start("A", &dir.join("a"))?;
    let mut b = Peer::start("B", &dir.join("b"))?;
    require(
        a.child.id() != b.child.id() && a.public != b.public,
        "distinct local workers",
    )?;
    let (anchor, initial) = setup(&a, &b)?;
    write(&dir.join("setup-anchor.json"), &anchor)?;
    let mut checks = Vec::new();
    negative(
        &mut b,
        json!({"op":"import","bundle":null}),
        "import before pin",
        &mut checks,
    )?;
    expect(&b.call(&json!({"op":"pin","anchor":anchor}))?, "PINNED")?;
    require(read(&dir.join("b/anchor.json"))? == anchor, "pin readback")?;
    negative(
        &mut b,
        json!({"op":"pin","anchor":anchor}),
        "second pin",
        &mut checks,
    )?;
    negative(
        &mut b,
        json!({"op":"continue"}),
        "continue before import",
        &mut checks,
    )?;
    expect(
        &a.call(&json!({"op":"export","anchor":anchor,"bundle":initial}))?,
        "EXPORT_SYNCED",
    )?;
    let original_bytes = fs::read(dir.join("a/export.json"))?;
    let export = read(&dir.join("a/export.json"))?;
    verify_export(&anchor, &export, TICK)?;
    require(!dir.join("b/imported.json").exists(), "premature import")?;
    // Retention is an explicit prerequisite. A is stopped after its complete
    // export is copied, and its original working directory is removed from the
    // active path without deleting the historical fixture.
    write(&dir.join("retained-export.json"), &export)?;
    require(
        fs::read(dir.join("retained-export.json"))? == original_bytes,
        "retained copy differs",
    )?;
    let a_exit = a.interrupt()?;
    fs::rename(dir.join("a"), dir.join("a-retired"))?;
    require(!dir.join("a").exists(), "A still at active path")?;
    let export = read(&dir.join("retained-export.json"))?;
    // Only now can B receive the already-synced export.
    let mut altered = export.clone();
    altered["terms"]["price_sats"] = json!(AMOUNT + 1);
    negative(
        &mut b,
        json!({"op":"import","bundle":altered}),
        "changed price",
        &mut checks,
    )?;
    let mut prefilled = export.clone();
    prefilled["coordinator_import"] = json!(null);
    negative(
        &mut b,
        json!({"op":"import","bundle":prefilled}),
        "prefilled acknowledgment",
        &mut checks,
    )?;
    require(
        !dir.join("b/reservation.json").exists(),
        "invalid import created reservation",
    )?;
    expect(
        &b.call(&json!({"op":"import","bundle":export}))?,
        "IMPORTED",
    )?;
    let imported_bytes = fs::read(dir.join("b/imported.json"))?;
    negative(
        &mut b,
        json!({"op":"import","bundle":export}),
        "repeat import",
        &mut checks,
    )?;
    require(
        fs::read(dir.join("b/imported.json"))? == imported_bytes,
        "replay modified result",
    )?;
    expect(
        &b.call(&json!({"op":"continue"}))?,
        "AWAITING_SYNTHETIC_EVIDENCE",
    )?;
    let continuation_bytes = fs::read(dir.join("b/continuation.json"))?;
    negative(
        &mut b,
        json!({"op":"continue"}),
        "repeat continuation",
        &mut checks,
    )?;
    require(
        fs::read(dir.join("b/continuation.json"))? == continuation_bytes,
        "repeat changed continuation",
    )?;
    require(
        fs::read(dir.join("a-retired/export.json"))? == original_bytes
            && fs::read(dir.join("retained-export.json"))? == original_bytes,
        "export bytes changed",
    )?;
    let b_pid = b.child.id();
    let b_exit = b.interrupt()?;
    let result = public_readback(dir)?;
    // Second scenario: A interrupted before exporting. B cannot continue.
    let mut pre_a = Peer::start("A", &dir.join("early-a"))?;
    let mut pre_b = Peer::start("B", &dir.join("early-b"))?;
    let (pre_anchor, _) = setup(&pre_a, &pre_b)?;
    expect(
        &pre_b.call(&json!({"op":"pin","anchor":pre_anchor}))?,
        "PINNED",
    )?;
    let early_exit = pre_a.interrupt()?;
    negative(
        &mut pre_b,
        json!({"op":"import","bundle":null}),
        "missing export after early interruption",
        &mut checks,
    )?;
    negative(
        &mut pre_b,
        json!({"op":"continue"}),
        "no continuation after early interruption",
        &mut checks,
    )?;
    require(
        !dir.join("early-a/export.json").exists()
            && !dir.join("early-b/reservation.json").exists()
            && !dir.join("early-b/imported.json").exists()
            && !dir.join("early-b/continuation.json").exists(),
        "early interruption created state",
    )?;
    pre_b.interrupt()?;
    // Third scenario: a known reservation exists without a recorded ack.
    // Inject only a synthetic reservation record, not a real mid-write crash.
    let mut res_a = Peer::start("A", &dir.join("reserved-a"))?;
    let mut res_b = Peer::start("B", &dir.join("reserved-b"))?;
    let (res_anchor, res_initial) = setup(&res_a, &res_b)?;
    expect(
        &res_b.call(&json!({"op":"pin","anchor":res_anchor}))?,
        "PINNED",
    )?;
    expect(
        &res_a.call(&json!({"op":"export","anchor":res_anchor,"bundle":res_initial}))?,
        "EXPORT_SYNCED",
    )?;
    let res_export = read(&dir.join("reserved-a/export.json"))?;
    res_a.interrupt()?;
    let reservation =
        json!({"export_id":res_export["coordinator_export"]["id"],"recipient":res_b.public});
    write(&dir.join("reserved-b/reservation.json"), &reservation)?;
    negative(
        &mut res_b,
        json!({"op":"import","bundle":res_export}),
        "ambiguous reservation without acknowledgment",
        &mut checks,
    )?;
    require(
        read(&dir.join("reserved-b/reservation.json"))? == reservation
            && !dir.join("reserved-b/imported.json").exists()
            && !dir.join("reserved-b/continuation.json").exists(),
        "ambiguous reservation changed state",
    )?;
    res_b.interrupt()?;
    let report = json!({"status":"PASS_SYNTHETIC_LOCAL_HANDOFF","a_interrupted":a_exit,"b_pid":b_pid,
        "b_interrupted_after_continuation":b_exit,"early_a_interrupted":early_exit,
        "a_key_generated_in_worker":true,"b_key_generated_in_worker":true,"private_keys_serialized_by_program":false,
        "a_exited_before_import":true,"a_original_directory_retired":true,"original_export_bytes_unchanged":true,
        "import_replay_unchanged":true,"continuation_replay_unchanged":true,
        "early_interruption_no_state":true,"synthetic_reservation_only_stop":true,"checks":checks,"readback":result,
        "same_host_and_operator":true,"network":false,"funds_moved":false});
    write(&dir.join("report.json"), &report)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
