//! Public deterministic synthetic fixtures, never real keys or payments.
use satsisfactory_core::beneficiary_proofs::verify_beneficiary_proofs;
use serde_json::Value;
const CONTEXT: &str = include_str!("fixtures/reward-binding-context.json");
const EVENTS: &str = include_str!("fixtures/reward-binding-events.json");
const PROOFS: &str = include_str!("fixtures/reward-binding-lnd-proofs.json");
#[test]
fn combined_batch_is_complete() {
    let r = verify_beneficiary_proofs(CONTEXT, EVENTS, PROOFS)
        .unwrap_or_else(|e| panic!("fixture: {e}"));
    assert_eq!(r["status"], "PASS_SYNTHETIC_DUAL_KEY_BINDING");
    assert_eq!(r["recipient_count"], 2);
    assert_eq!(r["total_reward_sat"], 20000);
    assert_eq!(r["payment_authority"], false);
}
#[test]
fn missing_duplicate_wrong_node_event_or_signature_rejected() {
    let p: Value = serde_json::from_str(PROOFS).unwrap_or_default();
    let mut cases = Vec::new();
    let mut a = p.clone();
    a.as_array_mut().unwrap_or_else(|| panic!("fixture")).pop();
    cases.push(a);
    let mut a = p.clone();
    a[1] = a[0].clone();
    cases.push(a);
    for k in ["event_id", "lnd_pubkey", "signature"] {
        let mut a = p.clone();
        a[0][k] = a[1][k].clone();
        cases.push(a);
    }
    let mut a = p.clone();
    a[0]["unexpected"] = Value::Bool(true);
    cases.push(a);
    for b in cases {
        assert!(
            verify_beneficiary_proofs(
                CONTEXT,
                EVENTS,
                &serde_json::to_string(&b).unwrap_or_default()
            )
            .is_err()
        );
    }
    assert!(verify_beneficiary_proofs(CONTEXT, EVENTS, &format!("{PROOFS}\n")).is_err());
}
