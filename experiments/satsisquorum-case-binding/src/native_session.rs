//! One-shot synthetic lab ceremony. Trusted local harness supplies observed
//! Core/LND data; this module verifies binding, not network truth. It never
//! imports keys, dials RPC, broadcasts, or authorizes real payments.
use super::*;
use std::io::{BufRead, Write};

fn input(reader: &mut impl BufRead, stage: &str) -> Res<Value> {
    let mut line = String::new();
    let n = reader.take(MAX_FILE + 1).read_line(&mut line)?;
    check(
        n > 0 && n as u64 <= MAX_FILE,
        "bounded session input required",
    )?;
    let x: Value = serde_json::from_str(&line)?;
    shape(&x, &["stage", "data"])?;
    check(x["stage"] == stage, "unexpected stage; stop without retry")?;
    Ok(x["data"].clone())
}
fn send(stage: &str, data: &Value) -> Res<()> {
    let out = json!({"stage":stage,"data":data}).to_string();
    let mut writer = std::io::stdout().lock();
    writeln!(writer, "{out}")?;
    writer.flush()?;
    Ok(())
}
fn tx(d: &Draft, f: &Value, outcome: &str) -> Res<Value> {
    let t = &d.prefunding["terms"];
    let (outputs, seq) = match outcome {
        "seller" => (json!([[PRINCIPAL, t["seller_output"]]]), 4294967294u32),
        "buyer" => (json!([[PRINCIPAL, t["buyer_output"]]]), 4294967294u32),
        "joint_recovery" => (t["recovery_outputs"].clone(), 6),
        _ => return Err("unknown fixed test outcome".into()),
    };
    Ok(json!({"txid":f["txid"],"vout":f["vout"],"sequence":seq,"outputs":outputs}))
}
fn sig(d: &Draft, t: &Value, k: &Keys) -> Res<Value> {
    // Only ephemeral keys generated inside this exact fixture; no secret input.
    let x = core(
        "sign",
        json!({"tx":t,"amount":PRINCIPAL+FEE,"script":d.prefunding["core_script"]["script"],"fixture_secret":k.secret_key().to_secret_hex()}),
    )?;
    Ok(x["signature"].clone())
}
fn wire(d: &Draft, t: &Value, stack: Vec<Value>) -> Res<Value> {
    core(
        "wire",
        json!({"tx":t,"script":d.prefunding["core_script"]["script"],"stack":stack}),
    )
}
fn template_sigs(d: &Draft, t: &Value) -> Res<Vec<Value>> {
    d.templates.iter().map(|k| sig(d, t, k)).collect()
}
fn prepare(d: &Draft, c: &Value) -> Res<(Vec<Value>, Value)> {
    shape(
        c,
        &["network", "txid", "vout", "amount_sats", "script_pub_key"],
    )?;
    hex32(&c["txid"])?;
    check(
        c["network"] == "regtest"
            && c["vout"].as_u64().is_some_and(|i| i <= u64::from(u32::MAX))
            && c["amount_sats"] == PRINCIPAL + FEE
            && c["script_pub_key"] == d.prefunding["core_script"]["script_pub_key"],
        "wrong fixed local funding candidate",
    )?;
    let seller = tx(d, c, "seller")?;
    let buyer = tx(d, c, "buyer")?;
    let recovery = tx(d, c, "joint_recovery")?;
    let seller_sigs = template_sigs(d, &seller)?;
    let buyer_sigs = template_sigs(d, &buyer)?;
    let recovery_sigs: Vec<_> = d
        .recovery
        .iter()
        .map(|k| sig(d, &recovery, k))
        .collect::<Res<_>>()?;
    let mut recovery_stack = vec![json!("")];
    recovery_stack.extend(recovery_sigs);
    recovery_stack.extend([json!(""), json!("")]);
    let recovery_wire = wire(d, &recovery, recovery_stack)?;
    Ok((
        seller_sigs.clone(),
        json!({"seller_template":core("tx",seller)?,"buyer_template":core("tx",buyer)?,
        "seller_template_signatures":seller_sigs,"buyer_template_signatures":buyer_sigs,
        "joint_recovery":recovery_wire,"recovery_policy":"test-specific jointly pre-agreed; never an inferred verdict"}),
    ))
}
fn payout_assertion(bundle: &Value, p: &Value) -> Res<()> {
    shape(
        p,
        &[
            "network",
            "txid",
            "confirmations",
            "funding_txid",
            "funding_vout",
            "output_sat",
            "output_script",
            "fee_sat",
            "funding_spent",
        ],
    )?;
    let intent: Value = serde_json::from_str(s(&bundle["intent"]["content"])?)?;
    check(
        p["network"] == "regtest"
            && p["txid"] == intent["unsigned_proposal_txid"]
            && p["confirmations"].as_u64().is_some_and(|x| x > 0)
            && p["funding_txid"] == bundle["funding"]["txid"]
            && p["funding_vout"] == bundle["funding"]["vout"]
            && p["output_sat"] == PRINCIPAL
            && p["output_script"] == intent["proposed_output_script"]
            && p["fee_sat"] == FEE
            && p["funding_spent"] == true,
        "payout observation assertion mismatch",
    )
}
fn reward_body(b: &Value, p: &Value, row: &Value, seat: usize) -> Res<Value> {
    shape(row, &["seat", "lnd_key", "payment_hash", "amount_sat"])?;
    let roster = a(&b["prefunding"]["terms"]["roster"], SEATS)?;
    let reviews = a(&b["reviews"], SEATS)?;
    check(
        row["seat"] == seat
            && row["lnd_key"] == roster[seat - 1]["lnd_key"]
            && row["amount_sat"] == BUDGET / SEATS as u64,
        "reward does not match signed seat",
    )?;
    hex32(&row["payment_hash"])?;
    Ok(
        json!({"domain":TAG,"commitment":b["prefunding"]["commitment"],"funding_reference":b["funding"],
        "closure_event":b["closure"]["id"],"payout":p,"review_event":reviews[seat-1]["id"],"seat":seat,
        "lnd_key":row["lnd_key"],"payment_hash":row["payment_hash"],"amount_sat":row["amount_sat"]}),
    )
}
pub(super) fn verify_reward_file(x: &Value) -> Res<Value> {
    shape(
        x,
        &[
            "bundle",
            "payout_observation",
            "invoices",
            "events",
            "lnd_proofs",
        ],
    )?;
    let b = &x["bundle"];
    let p = &x["payout_observation"];
    let checked = verify_bundle(b)?;
    check(
        b["prefunding"]["terms"]["transport_mode"] == "local_regtest_observation"
            && checked["outcome"] == "seller",
        "fixed local seller fixture only",
    )?;
    payout_assertion(b, p)?;
    let invoices = a(&x["invoices"], SEATS)?;
    let events = a(&x["events"], SEATS)?;
    let proofs = a(&x["lnd_proofs"], SEATS)?;
    let roster = a(&b["prefunding"]["terms"]["roster"], SEATS)?;
    let mut ids = BTreeSet::new();
    let mut hashes = BTreeSet::new();
    for i in 0..SEATS {
        let body = reward_body(b, p, &invoices[i], i + 1)?;
        let id = verify(&events[i], REWARD_KIND, s(&roster[i]["review_key"])?, &body)?;
        check(
            ids.insert(id.clone()) && hashes.insert(s(&invoices[i]["payment_hash"])?),
            "duplicate reward link",
        )?;
        shape(&proofs[i], &["event_id", "lnd_pubkey", "signature"])?;
        check(
            proofs[i]["event_id"] == id && proofs[i]["lnd_pubkey"] == invoices[i]["lnd_key"],
            "wrong proof association",
        )?;
        satsisfactory_core::lnd_proof::verify_lnd_proof(
            &id,
            s(&proofs[i]["lnd_pubkey"])?,
            s(&proofs[i]["signature"])?,
        )
        .map_err(|_| "invalid LND key proof")?;
    }
    Ok(
        json!({"status":"PASS_CASE_SCOPED_SIGNED_REWARD_AND_NODE_KEY_PROOFS",
        "commitment":b["prefunding"]["commitment"],"closure_event":b["closure"]["id"],"payout_txid":p["txid"],
        "verified_distinct_reward_bindings":SEATS,"verified_distinct_lnd_key_proofs":SEATS,
        "review_credit_sats":49_994,"unused_budget_sats":6,"network_receipt_verified_by_this_tool":false,
        "actual_payment":false,"payment_authorized":false,"human_review_proven":false}),
    )
}
pub(super) fn run() -> Res<()> {
    let stdin = std::io::stdin();
    let mut r = stdin.lock();
    let init = input(&mut r, "local_regtest_roster")?;
    shape(&init, &["network", "lnd_keys"])?;
    check(
        init["network"] == "regtest",
        "only local synthetic regtest profile",
    )?;
    let d = draft(Some(a(&init["lnd_keys"], SEATS)?))?;
    send("prefunding", &d.prefunding)?;
    let candidate = input(&mut r, "funding_candidate")?;
    let (template, prep) = prepare(&d, &candidate)?;
    send("prefunded_templates", &prep)?;
    let f = input(&mut r, "funding_observation")?;
    verify_funding_reference(&d.prefunding, &f)?;
    for k in ["network", "txid", "vout", "amount_sats", "script_pub_key"] {
        check(
            candidate[k] == f[k],
            "funding differs from preauthorized candidate",
        )?;
    }
    let bundle = finish(&d, &f, 5)?;
    let seller = tx(&d, &f, "seller")?;
    // Five first seat votes in the fixed fixture. The verified signed case
    // determines which seats may sign. No external vote or secret accepted.
    let mut stack = vec![json!("")];
    let votes = a(&bundle["votes"], SEATS)?;
    let mut matched = 0;
    for (i, v) in votes.iter().enumerate() {
        let body: Value = serde_json::from_str(s(&v["content"])?)?;
        if body["vote"] == "seller" && matched < Q {
            stack.push(sig(&d, &seller, &d.onchain[i])?);
            matched += 1;
        }
    }
    check(matched == Q, "actual fixture quorum differs")?;
    stack.push(json!(""));
    stack.extend(template);
    stack.extend([json!("01"), json!("")]);
    let spend = wire(&d, &seller, stack)?;
    let intent: Value = serde_json::from_str(s(&bundle["intent"]["content"])?)?;
    check(
        spend["txid"] == intent["unsigned_proposal_txid"],
        "signed spend differs from closed case proposal",
    )?;
    send(
        "closed_case_and_candidate",
        &json!({"bundle":bundle,"spend":spend}),
    )?;
    let p = input(&mut r, "payout_observation")?;
    payout_assertion(&bundle, &p)?;
    let invoices = input(&mut r, "invoice_references")?;
    let mut events = Vec::new();
    let mut hashes = BTreeSet::new();
    for (i, row) in a(&invoices, SEATS)?.iter().enumerate() {
        let body = reward_body(&bundle, &p, row, i + 1)?;
        check(
            hashes.insert(s(&row["payment_hash"])?),
            "duplicate invoice reference",
        )?;
        events.push(event(&d.jurors[i], REWARD_KIND, &body)?);
    }
    send("case_scoped_reward_events", &json!(events))?;
    let proofs = input(&mut r, "lnd_key_proofs")?;
    let evidence = json!({"bundle":bundle,"payout_observation":p,"invoices":invoices,"events":events,"lnd_proofs":proofs});
    let verified = verify_reward_file(&evidence)?;
    send(
        "reward_binding_readback",
        &json!({"evidence":evidence,"verification":verified}),
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn local_draft() -> Res<Draft> {
        let keys: Vec<_> = (0..SEATS).map(|_| json!(cp(&Keys::generate()))).collect();
        draft(Some(&keys))
    }
    fn candidate(d: &Draft) -> Value {
        json!({"network":"regtest","txid":"11".repeat(32),"vout":0,"amount_sats":PRINCIPAL+FEE,"script_pub_key":d.prefunding["core_script"]["script_pub_key"]})
    }
    fn observed(d: &Draft) -> Value {
        let mut f = candidate(d);
        f["synthetic_not_broadcast"] = json!(false);
        f["confirmations"] = json!(1);
        f
    }
    #[test]
    fn preauthorized_templates_and_bound_observation() -> Res<()> {
        let d = local_draft()?;
        let cand = candidate(&d);
        let (sigs, prep) = prepare(&d, &cand)?;
        assert_eq!(sigs.len(), 2);
        assert!(prep["joint_recovery"]["raw"].is_string());
        let f = observed(&d);
        let b = finish(&d, &f, 5)?;
        let checked = verify_bundle(&b)?;
        assert_eq!(
            checked["status"],
            "PASS_SIGNED_LOCAL_OBSERVATION_ASSERTIONS_ONLY"
        );
        assert_eq!(checked["funding_observed"], false);
        assert_eq!(checked["actual_payment"], false);
        let body: Value = serde_json::from_str(s(&b["intent"]["content"])?)?;
        assert_eq!(
            body["unsigned_proposal_txid"],
            prep["seller_template"]["txid"]
        );
        let p = json!({"network":"regtest","txid":body["unsigned_proposal_txid"],"confirmations":1,
            "funding_txid":f["txid"],"funding_vout":0,"output_sat":PRINCIPAL,"output_script":body["proposed_output_script"],
            "fee_sat":FEE,"funding_spent":true});
        payout_assertion(&b, &p)?;
        let mut invalid = p.clone();
        invalid["confirmations"] = json!(0);
        assert!(payout_assertion(&b, &invalid).is_err());
        let mut invalid = p.clone();
        invalid["output_sat"] = json!(PRINCIPAL + 1);
        assert!(payout_assertion(&b, &invalid).is_err());
        let row = json!({"seat":1,"lnd_key":d.prefunding["terms"]["roster"][0]["lnd_key"],"payment_hash":"22".repeat(32),"amount_sat":7142});
        reward_body(&b, &p, &row, 1)?;
        let mut invalid = row.clone();
        invalid["amount_sat"] = json!(7143);
        assert!(reward_body(&b, &p, &invalid, 1).is_err());
        let mut invalid = row.clone();
        invalid["lnd_key"] = d.prefunding["terms"]["roster"][1]["lnd_key"].clone();
        assert!(reward_body(&b, &p, &invalid, 1).is_err());
        Ok(())
    }
    #[test]
    fn referral_observation_cannot_enter_nominal_reward_path() -> Res<()> {
        let d = local_draft()?;
        let f = observed(&d);
        let b = finish(&d, &f, 4)?;
        let report = verify_bundle(&b)?;
        assert_eq!(report["outcome"], "referral");
        assert_eq!(report["review_credit_sats"], 49_994);
        assert_eq!(report["funding_observed"], false);
        assert_eq!(report["directional_principal_proposed"], false);
        assert!(b["intent"].is_null());
        // Missing payout observation is the expected state for this
        // unresolved case. The existing N01 adapter is deliberately
        // nominal-seller-only; it must not pretend referral is a payout.
        assert!(payout_assertion(&b, &Value::Null).is_err());
        let referral =
            json!({"bundle":b,"payout_observation":null,"invoices":[],"events":[],"lnd_proofs":[]});
        let error = verify_reward_file(&referral)
            .err()
            .ok_or("unexpected referral reward evidence acceptance")?;
        assert_eq!(error.to_string(), "fixed local seller fixture only");
        Ok(())
    }
    #[test]
    fn wrong_network_and_unconfirmed_stop() -> Res<()> {
        let d = local_draft()?;
        let mut c = candidate(&d);
        c["network"] = json!("mainnet");
        assert!(prepare(&d, &c).is_err());
        let mut c = candidate(&d);
        c["amount_sats"] = json!(PRINCIPAL);
        assert!(prepare(&d, &c).is_err());
        let mut f = observed(&d);
        f["confirmations"] = json!(0);
        assert!(finish(&d, &f, 5).is_err());
        Ok(())
    }
}
