# N02 design: physical delivery evidence and typed contracts

**Design and planned synthetic tests only.** N01 confirms a single synthetic
seller-verdict case; it does not establish real physical delivery, identity,
legal compliance or evidence truth.

## From delivery to an allowed outcome

[![Proposed contract lifecycle: agree permitted outputs before funding, certify receipt, capture the opening, review the minimized dossier, and choose a permitted outcome or referral.](../assets/diagrams/learn-n02-evidence-flow.svg)](../assets/diagrams/learn-n02-evidence-flow.svg)

1. Before funding, buyer and seller choose a reviewed contract template,
   signed exact price in integer sats, buyer and seller payout destinations,
   maximum review budget, permitted outcomes and case-specific recovery.
   A change to financial terms, conditions, addresses or deadlines creates
   a new version that both parties must approve before funding. After
   funding, no silent edit to authorized outputs or payout rules.
2. Either party may submit proof of receipt when it comes from an authentic
   carrier or independently verifiable issuer; the record must be related to
   the same case and package. Report whether it is authenticated or merely
   an assertion. Receipt records arrival, not conformity or acceptance.
3. At delivery, the buyer may record a continuous opening video on the
   device, showing seal and item, agreed inspection criteria and any damage.
   Register original bytes and the separate redacted reviewer derivative.
   A hash protects the recorded bytes from unnoticed alteration after the
   commitment; it cannot detect staged footage, pre-upload edits or prove
   that the parcel contained the agreed goods.
4. Only when a sufficient, case-bound minimized dossier is available should
   the review window start. Provide an accessible alternative for someone
   unable to record; unresolved evidence must allow referral or appeal.
5. The panel evaluates the evidence and signs a recommendation according to
   the contract. The confirmed funding output can be spent only through an
   authorized Bitcoin script/template with the required signatures. Nostr
   statements and Lightning payments do not themselves unlock Bitcoin.
   Review compensation is a separate, bounded obligation. No automatic
   allocation for missing evidence or absent quorum. Details of appeal and
   no-quorum recovery require their own next actual test.

## A simple contract designer, without arbitrary scripts

A future offline UI can show a human-readable summary and a canonical
machine-checked record in parallel. Three initial templates: full payment
after mutual acceptance, full buyer refund or seller payment after a
permitted directional verdict, and a specific agreed partial allocation
as a separate versioned template once it is verified. Joint recovery or
referral must be explicit, not inferred as a default winner. Keep free-text
descriptions/evidence checklist as signed text, never executable policy.
Custom conditions should use reviewed typed fields with bounded values and
known combinations, not user-supplied scripts.

| Input | Planned fail-closed validation |
|---|---|
| Principal, fee and reward budget | Exact integer sats; reject decimals, negative values, blank/ambiguous text and overflow. Separate principal, fees and refundable reserves. |
| Payout destinations | Verify Bitcoin address decoding, checksum, expected network (Regtest), script type, role assignment and party confirmation. Reject duplicates or inconsistent destinations. |
| Panel | Fixed approved template, 5/7 or 7/10; reject unsupported or inconsistent seat/quorum selections. |
| Split | Explicit approved integer shares, each nonnegative, exact sum equals principal; no arithmetic ambiguity or silent rounding. |
| Evidence and deadlines | Explicit receipt vs acceptance, finite windows, verifiable issuer or unverified label, accessible fallback, and procedure for inconclusive cases. |
| Review/recovery | No arbitrary recipient or unilateral operator release; pre-agreed conditions, separate review compensation, appeal and joint recovery. |
| Contract edit | Recompute preview and commitment; require both signatures on exact changed terms before funding. No editable economic condition in an already-funded contract. |

Persist validation errors as readable reasons (no jargon-only code), highlight
which field needs correction, and prevent funding when anything is unclear.
No real addresses or IDs in synthetic fixtures. A small UI remains a
candidate; no new contract or settlement path has been implemented here.

## Privacy and legal boundary

Clinical wording matters: target **privacy by minimization and case-specific
pseudonymity**, not universal anonymity. A carrier or merchant may need a
delivery address or identity. Legally required identity verification must
remain in a separate compliant workflow when applicable; no bypass, fake
identity or promise that Bitcoin/Nostr eliminate legal obligations. See
[privacy roundtable and test matrix](satsisquorum-physical-evidence-privacy.md).
