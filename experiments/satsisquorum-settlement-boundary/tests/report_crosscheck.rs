//! Cross-check independently generated synthetic aggregate reports, not a
//! cryptographic execution adapter and not a payment authorization.
use serde_json::Value;

#[test]
fn signed_intent_and_finite_accounting_agree_on_three_fixture_totals()
-> Result<(), Box<dyn std::error::Error>> {
    let signed: Value = serde_json::from_str(include_str!(
        "../../../docs/evidence/satsisquorum-settlement-intent.json"
    ))?;
    let ledger: Value = serde_json::from_str(include_str!(
        "../../../docs/evidence/satsisquorum-settlement-boundary.json"
    ))?;
    let fixtures = [
        (
            "7-seat-seller",
            "seven_seats_50m_all_completed",
            49_994,
            6,
            true,
        ),
        ("7-seat-partial-review", "no_quorum", 28_568, 21_432, false),
        (
            "10-seat-seller",
            "ten_seats_100m_all_completed",
            100_000,
            0,
            true,
        ),
    ];
    for (signed_id, ledger_id, credit, unused, directional) in fixtures {
        let a = &signed["cases"][signed_id];
        let b = &ledger[ledger_id]["ledger"];
        assert_eq!(a["review_credit_sats"].as_u64(), Some(credit));
        assert_eq!(b["modeled_review_credit_total_sat"].as_u64(), Some(credit));
        assert_eq!(a["unused_review_budget_sats"].as_u64(), Some(unused));
        assert_eq!(b["remaining_review_budget_sat"].as_u64(), Some(unused));
        assert_eq!(a["completion_count"], b["completed_review_count"]);
        assert_eq!(a["threshold"], b["quorum_required"]);
        assert_eq!(a["principal_intent_accepted"].as_bool(), Some(directional));
        assert_eq!(
            b["principal_reserve_sat"].as_u64(),
            if directional {
                Some(0)
            } else {
                a["principal_sats"].as_u64()
            }
        );
        assert_eq!(a["bitcoin_spend_authorized"].as_bool(), Some(false));
        assert_eq!(
            b["actual_payment_or_principal_authorized"].as_bool(),
            Some(false)
        );
        assert_eq!(b["all_finite_balances_conserved"].as_bool(), Some(true));
    }
    Ok(())
}
