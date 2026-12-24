# SatsIsquorum synthetic review lifecycle

Offline state-machine fixture, not a financial or network implementation. No real CAPTCHA, identity, signature, access proof, subjective verdict or payment is present.

```sh
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --release --locked --offline > report.json
```

Twelve tests, all passing; Clippy with warnings denied and release generation passed.

## What the model checks

- Two free opportunities per pre-commitment checkpoint. Attention, accessibility and technical outcomes are abstract. Free withdrawal or a voluntary temporary eligibility pause never reserves stake or incurs a penalty.
- Explicit commitment is separate from eligibility. The deposit cannot exceed the individual reward; no actual deposit is created.
- A missed obligation requires notice in the half-open logical interval [300,305). Late notice is rejected; an explicit no-notice closure at or after 305 returns the bounded deposit without reward or penalty. Grace lasts 30 logical blocks from actual accepted notice; the appeal interval lasts 30 blocks from actual appeal opening, even if opening was delayed. Remediation remains possible during grace; neither interval can be collapsed by a late action. A hypothetical forfeiture requires abstract objective evidence of missed commitment and access, no technical/accessibility issue, elapsed grace, a resolved appeal and independent evidence. Missing/unconfirmed evidence or an accepted appeal yields refund with no reward. Unresolved appeals remain unresolved, not automatically forfeited.
- Case ID, actor ID, expected state revision and unique action IDs reject wrong binding, duplication, staleness and clock regression. This is a local state-machine guard, not authenticated messaging or a persistent inbox.
- Standby replacement is permitted only before voting opens and requires that an active participant is declared unavailable. The roster then freezes. Duplicate or nonselected completion reports are rejected.
- Completed review eligibility is independent of any outcome. Insufficient modeled completion quorum or zero completed voters triggers referral without guilt, verdict or payment authority.
- Every modeled deposit is conserved as returned, forfeited or locked. No reward is eligible for incomplete work.

The report uses a fixed synthetic 1,000-sat individually eligible reward and 100-sat bounded deposit to make accounting readable. The 100-sat bounded deposit is 10% of the 1,000-sat modeled reward. The review and notice deadlines and the notice-relative grace/appeal intervals are fixture times; 144 logical blocks are not guaranteed 24 hours of wall-clock duration.

## Evidence and limits

The code only verifies consistency of provided abstract state/evidence flags. The flag that objective work, access, independent proof or review completion exists is **not** itself proof. There is no actual CAPTCHA, attention detector, physical evidence inspection, signed jury verdict, Bitcoin or Lightning transaction, stake lock, or payment. No claim is made that this lifecycle can identify rubber-stamping or guarantee truthful subjective judgment.

A production-minded next gate would verify authenticated commitment and case-bound work receipts, independent access/technical evidence, fair review of contradictory claims and durable replay handling before considering a real deposit.

Report SHA-256: `bbaf62e620d267b2580044ee26f775035a4c15078cfd0d4b43ca8c49db11b91f`.
