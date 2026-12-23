# Research validation

The initial v2 lab was exercised with Python 3.12 and pinned coincurve 21.0.0
and qrcode 8.2. The Windows run reported **288 PASS, zero FAIL, SKIP or NOT
TESTED** and included 14 real local Regtest checks. Source fingerprints
matched the internally verified code. The run lasted about four minutes.
No raw private run artifacts, payment hashes, node keys or TXIDs are published
here. Every reproduction regenerates independent synthetic values and its
own evidence.

Core observed nine confirmed funding/payout pairs with 5/7 and 7/10, including
cooperation, buyer/seller, partial outcome and pre-agreed delayed fallback.
45 negative signature/output/timelock checks were rejected and 41 expected
positive checks were accepted. Seven 10,000 sat Lightning test invoices
settled in the same receiving node, plus a two-hop baseline test payment.
All amounts were fictional Regtest units.

A separate cloud run measured 300 PASS and 14 NOT TESTED (Docker unavailable),
including 26 independent offline candidate decodes using Bitcoin Core 32.1
bitcoin-tx. The Core offline distribution checksum matched the signed manifest;
two builder signatures were verified. Independent decoding is not consensus
validation.

No production certification. The community Core Docker image and LND image
tags are fixed by version for this test; the first real run recorded releases
and network, not the image digest or independently attested running binaries.
Independent voters and real-world proofs are not established.

## Public-source release candidate

Clean export with live progress/provenance and the process-isolated actor
experiment: **295 PASS, 0 FAIL, 0 SKIP, 14 NOT TESTED** in the offline Linux
suite. The 14 optional real Regtest checks were not repeated from this export;
the previous Windows run is the validated baseline. New actor tests use actual
local subprocesses and real BIP340 keys, not independent hosts or people.
