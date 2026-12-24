# Privacy roundtable: real-world delivery, opening video and identity

**Research design, 24 December 2026.** N01 proved a fixed synthetic
case-bound local Regtest settlement, not privacy of actual deliveries.
Three reviewers (privacy/accessibility, protocol evidence, independent
critic) agree on a two-layer evidence dossier and strict separation of
identity information. No real identity verification or media was processed.

[![Proposed role-separated evidence: local originals, redacted jury dossier, exception and independent compliance path. Design only.](../assets/diagrams/learn-n02-evidence-flow.svg)](../assets/diagrams/learn-n02-evidence-flow.svg)

## Who should know what?

| Actor | Necessary information | Should not receive by default |
|---|---|---|
| Buyer and seller | Their contract terms, necessary delivery/return information and disclosed evidence | Other unrelated identity records or payment history |
| Carrier | Address/name/contact needed for shipment and their delivery record | On-chain balances, Nostr history, unrelated case evidence |
| Juror | Case-specific pseudonym, agreed item criteria, authenticated delivery status where available, minimized opening evidence | Precise address, private name, document IDs, GPS, faces/voice or identifiable background unless necessary and justified |
| Restricted evidence specialist (exception) | A narrowly scoped original only when needed to adjudicate under disclosed lawful access | Entire case vault or KYC records as a default |
| Identity/compliance service, where legally required | Necessary identity information in a separate lawful workflow | Jury material unless independently necessary and lawful |
| Public relays or public GitHub | Public documentation, synthetic aggregate counts | Personal data, order/tracking identifiers, real video/photos, case IDs and correlations |

Neither case-specific pseudonyms nor encryption can guarantee anonymity
from a seller, carrier, device, platform, network or recipients. Bitcoin
transactions are public and can be correlated with other information. A
recipient may retain a copy after legitimate disclosure. The future service
must disclose these limits before accepting evidence.

## Practical implementation candidates

**A. First prototype: local originals plus separate redacted dossier.**
Record the exact original bytes locally in a case-scoped encrypted vault,
with owner-only default access and clear retention/appeal policy. When
practical, frame parcel and hands without exposing a shipping label, faces,
voices, reflections or the room. Include a separate case/package reference
and agreed seal/serial or condition where available. Review the derivative
locally prior to submission; address, name, tracking number/barcode/QR,
identifying audio, surroundings, filename and EXIF/GPS must not inadvertently
reach jurors. Redaction produces different bytes, so commit both originals
and derivatives separately and sign the linkage and declared transformation.
Never label the derivative hash proof that the redaction is faithful.
This is immediately testable using fictional media and human-visible
inspection; automated redaction alone cannot prove absence of all PII.

**B. Carrier-supported minimal attestation, when actually available.**
A verifiable issuer might attest a case-bound delivery event, time interval,
package or seal reference, without giving jurors a precise address. Do not
assume today that every carrier supplies a signed credential or supports
selective disclosure. The full machine-readable certificate or queried
original stays restricted. A photo of a receipt is an unverified assertion
unless an authorized method genuinely verifies its source and linkage.
Use a case-specific random reference; never publish a plain hash of a
low-entropy address or tracking number that could reveal the original.

**C. Narrow evidence-review exception.** If the redacted material removes
something indispensable, ask for a specific lawful, purpose-limited view
by a designated role, with transparent reason, scope, expiry and audit.
Control access to one artifact rather than exposing the entire vault. A
denied, expired or withdrawn grant prevents new access but cannot retract
copies previously obtained. If additional disclosure would be
disproportionate, refer or appeal. Do not manufacture a guilty verdict or
confiscate funds because a person protects their privacy. Offer an
accessible inspection alternative (e.g. checklist, still evidence and
independent confirmation when sufficient) without punishing a person for
being unable to record continuous video.

**Recommendation:** A first. B only where real carrier interoperability
supports it. C is a cautious, explicitly authorized exception, not the
default. Selective-disclosure cryptography may later help issuer-backed
structured claims but cannot prove truth of arbitrary physical video.
Do not implement picture-hash scoring as automatic adjudication.

## Receipt and acceptance are separate

- The delivery claim can establish that a party or authenticated carrier
  asserted arrival of the identified parcel, not that contents are as agreed.
- A continuous opening recording provides a useful inspection record. A
  signed reference, hash or recording metadata cannot rule out staging,
  substitution, deceptive scenes or editing before the original commitment.
- A complete dossier permits a review, not a financial outcome by itself.
  If material evidence is unverified, conflicting or unavailable, explicitly
  hold, refer or appeal. Honor the pre-agreed contract rather than inventing
  a winner or transferring a different amount.
- Signed events bind canonical case and round, issuer/role, purpose, artifact
  commitment, consent/access decision and expiry. Keep original media off
  public relays, public GitHub and general chat. Any storage/transport
  implementation needs actual access control and verified encryption; an
  audience tag or hash alone is not protection.

## Compliance boundary (Spain / EU)

The relevant product and service classification still needs competent legal
and compliance review before any real-world deployment. Pseudonymization
reduces linkability, but is not the same as true anonymization; it can remain
personal data. Data minimization, purpose limitation, security and retention
must be considered under the applicable GDPR rules (notably Articles 5 and
25). EU transfer-of-funds/crypto-asset rules have specific scope for service
providers; the existence of a peer-to-peer or self-hosted protocol does not
establish an exemption for this service. Do not use pseudonymity to evade
required KYC or AML controls, falsify information, or bypass a lawful check.
If identity verification applies, perform it through a separate compliant
process and do not distribute its records to the jury or public. This
research design does not determine the project's regulatory status.

Primary references: [GDPR, Articles 5 and 25](https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng);
[EDPB on anonymisation and pseudonymisation](https://www.edpb.europa.eu/topics/ai-and-technology/anonymisation-pseudonymisation_en);
[Regulation (EU) 2023/1113, scope and definitions](https://eur-lex.europa.eu/eli/reg/2023/1113/oj/eng).

## Proposed synthetic acceptance tests (not yet run)

| Test | Required outcome |
|---|---|
| Authenticated mock carrier claim + correct case reference | RECEIVED only; inspection and principal decision unset. |
| Screenshot, unknown issuer, mismatched parcel/order or conflicting record | Label unverified or inconclusive; no automatic guilt. |
| Continuous fictional opening, cut or absent recording, seal/serial mismatch | Record inspection evidence quality; no automatic authenticity conclusion. Offer referral/accessible alternative. |
| Two synthetic cases for the same fictional person | New case keys/references, no stable fake name/address/phone/tracking canaries in other-case, reviewer or public logs/exports. |
| Role and consent matrix | Case/round/recipient-specific grant; reject wrong recipient, expired/revoked access, unauthorized disclosure; acknowledge previous copies cannot be recalled. |
| Original vs derivative | Independent integrity commitments; fake label, metadata, reflection or audio identifier requires review before release. Never infer faithful redaction from hashes alone. |
| Evidence insufficient after redaction | Limited exceptional review if necessary and lawful; otherwise pause/referral. |
| Retention and appeal | Documented limited retention and lawful preservation exception; no unnecessary copies in exported records; deletion does not promise erasure of previously delivered copies. |
| Compliance status | Required verification unresolved: stop before any actual service. No real KYC records in research fixtures. |

Measure disclosure fields, expected access decisions and referral outcomes,
not imagined fraud probabilities. The tests will use fictional subjects,
case references, receipts and media surrogates only. Real carrier
interoperability, video authenticity, E2EE implementation, actual human
privacy and legal compliance all remain separate validation gates.

## Media transport without a project-owned file server

**Proposed, not tested.** Nostr can carry encrypted file references, not
necessarily the actual media bytes. [NIP-17](https://github.com/nostr-protocol/nips/blob/master/17.md)
defines private file messages (kind 15), with encrypted file metadata, key
material and a URL inside individually wrapped messages. Use a reviewed
client supporting the required schemes; do not assume every client or relay
supports them. [NIP-11](https://github.com/nostr-protocol/nips/blob/master/11.md)
advertises relay-specific limits, including event size and written-event
policy. Avoid sending large videos as relay events.

A replaceable, separately selected storage provider can hold an encrypted
redacted artifact. [Blossom](https://github.com/hzrd149/blossom) is a candidate
for content-addressed transfer; addressability is not access control.
Verify actual provider policy, encrypted binary size limits, retention,
availability and charges before using it. Upload only an encrypted derivative,
never plain personal media or private regulatory records. Download and
integrity-check against the signed case manifest, then decrypt locally.
Encryption and individual grants do not retract recipient copies. Avoid
thumbnails or previews that reveal evidence unintentionally. The original
remains local by default. [NIP-44](https://github.com/nostr-protocol/nips/blob/master/44.md)
does not provide forward secrecy, and a relay or storage provider may still
observe access metadata. A higher-risk deployment requires independent
privacy/security review of the entire transport, not only its primitives.

Illustrative sizing only: a two-minute recording at 2–4 Mbps is roughly
30–60 MB before other overhead. Seven downloads total 210–420 MB; ten
total 300–600 MB. Actual limits, bandwidth and retention differ by provider.
No project-owned server does not mean no infrastructure or no cost:
someone supplies relay storage, media bandwidth and coordinator uptime.

### Interchangeable coordination as a separate experiment

Either party can propose an agreement; both explicitly sign the same terms
and select one compatible coordinator. A community operator can run the
same open-source coordinator and advertise its terms and identity. The
protocol should not require one centrally controlled account or one
mandatory operator. The coordinator needs availability, scoped admission
and an auditable state machine, not authority to decrypt original evidence
or unilaterally spend the principal.

- Generic public opt-in recruitment notice: category, participation window,
  review budget and eligibility; no named party, delivery record, item
  serial, address, payment history or private case evidence.
- At cutoff, freeze the eligible roster with a reproducible commitment and
  use an independently sourced unpredictable draw, auditable by the parties.
  Select only consenting qualified reviewers and agreed standbys; do not
  let a single coordinator privately change the roster.
- Send only the selected reviewers' scoped task privately. Each reviewer
  receives the evidence needed to evaluate their assignment, not all case
  files or KYC records. Human-presence and review checks help deter basic
  automation but cannot prove a unique human or truth. Provide accessible
  alternatives, informed withdrawal and a fair challenge process.
- The client's signed state and its pre-agreed settlement paths must survive
  coordinator loss. Test transfer of coordination, evidence availability,
  missed notifications, inconsistent or late ballots, and referral where
  the required quorum or evidence cannot be established. Do not retry
  uncertain payments.

First test with two distinct local coordinators, private synthetic relay
messages and local encrypted fictional files. Exercise opt-in, deliberate
replacement, expired grant, wrong-recipient refusal, unavailable storage,
and consistent signed roster replay. No public social accounts, fabricated
engagement, real identity documents, or funds. The ability to replace a
coordinator remains a testable hypothesis; open source by itself does not
prove decentralization.

**Subsequent N02-A evidence:** [Synthetic media redaction](satsisquorum-n02-redaction.md) passed known opaque masks, EXIF/GPS controls, 48 video frames and strict stream checks on Linux. No automatic detection, actual transport or real-world privacy proved.

## Optional witness-assisted live opening and immutable VOD reference

**Proposed (not a streaming test).** Before a live session, the buyer covers
private labels, faces, addresses, barcodes, incidental background and
identifying audio physically where practical. Show the agreed parcel
reference and seal, all relevant sides and the item opening in one
continuous session; use a random contract reference instead of exposing a
full shipping/tracking code to a whole jury. If carrier verification needs
the full tracking number, disclose only to an authorized verification
role and keep it separate from the public record.

A consenting reviewer may witness the opening and request a relevant check
during the session. Preserve a local recording and, where allowed, a
complete recording received by an authorized endpoint, each with its own
hash, provenance and access decision. Other selected jurors may review
afterward. A dropped connection or missing portion is explicitly logged;
it is not treated as guilt or silently edited into continuous evidence.
A live session is stronger contextual evidence, but video and signatures
alone cannot prove the parcel had never been opened or that its visible
contents represent all relevant facts.

- [NIP-53](https://github.com/nostr-protocol/nips/blob/master/53.md) carries
  live event metadata and can reference a recording. It is not a private
  media transport or authenticity guarantee. [Zap.stream core](https://github.com/v0l/zap-stream-core)
  is a Nostr-native candidate; current public API documentation did not
  establish individual private VOD access, end-to-end media encryption
  and immutable recording. These remain unverified, not presumed absent.
- [LiveKit](https://github.com/livekit/livekit) is an open-source WebRTC
  alternative with room authorization and an
  [E2EE option](https://docs.livekit.io/transport/encryption/). It is not
  a Nostr-native streaming protocol; Nostr can deliver scoped invitations.
  Capture at an authorized endpoint if relying on end-to-end confidentiality;
  server recording entails a separate trust/consent boundary. Hosted
  service still entails infrastructure, availability and metadata exposure.
- [YouTube's no-listing setting](https://support.google.com/youtube/answer/157177)
  allows anyone holding a link to view/share; [automatic archive](https://support.google.com/youtube/answer/6247592)
  is available for streams under 12 hours. Useful for entirely synthetic
  demonstrations, but not a confidentiality control for real buyer
  information and not decentralized or end-to-end private.

For N02-B, test a local fictional opening session and recorded frame
sequence, authorized vs unauthorized replay, interruption and missing
segment referral. No public live broadcast, real identities, external
uploads, actual financial settlement, or proof of authentic shipping.
A link alone is not proof of authorized access. Recipient copies cannot
be recalled; follow explicit retention and disclosure rules.

**Subsequent N02-B:** [offline continuity, local NIP-17 private envelope and encrypted file tests](satsisquorum-n02b-continuity.md) passed 45/45 fixture assertions; actual relay delivery, private streaming/VOD, hosting and real-world consent remain unverified.
