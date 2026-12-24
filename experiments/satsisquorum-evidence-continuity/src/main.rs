//! Local synthetic research. A signed frame manifest is not proof of
//! uninterrupted physical capture. No relay, stream, storage service or
//! payment is contacted. Only a fixed previously generated fixture is used.
use chacha20poly1305::{
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
    XChaCha20Poly1305,
};
use nostr::{Event, EventBuilder, Keys, Kind, PublicKey, Tag};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const DOMAIN: &str = "satsisfactory/n02b/synthetic-only/v1";
const FRAME: usize = 640 * 360 * 3;
const FRAMES_PER_SEGMENT: usize = 12;
const SEGMENT: usize = FRAME * FRAMES_PER_SEGMENT;
const SEGMENTS: usize = 4;
const TOTAL: usize = SEGMENT * SEGMENTS;

fn require(ok: bool, message: &str) -> Result<()> {
    if !ok {
        return Err(message.to_owned().into());
    }
    Ok(())
}
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn signed(keys: &Keys, body: &Value) -> Result<Event> {
    Ok(EventBuilder::new(Kind::Custom(30078), body.to_string())
        .tag(Tag::identifier(DOMAIN))
        .sign_with_keys(keys)?)
}
fn verify_public(event: &Event, key: PublicKey, expected: &Value) -> bool {
    let canonical = expected.to_string();
    event.verify().is_ok()
        && event.kind == Kind::Custom(30078)
        && event.pubkey == key
        && event.content == canonical
        && serde_json::to_value(event).is_ok_and(|v| v["tags"] == json!([["d", DOMAIN]]))
}
fn verify(event: &Event, keys: &Keys, expected: &Value) -> bool {
    verify_public(event, keys.public_key(), expected)
}
fn manifest(case: &str, media: &str, known: &[&[u8]]) -> Value {
    let chunks: Vec<_> = known
        .iter()
        .enumerate()
        .map(|(i, b)| {
            json!({"index":i,"first_frame":i*FRAMES_PER_SEGMENT,
               "frame_count":FRAMES_PER_SEGMENT,"decoded_sha256":sha(b)})
        })
        .collect();
    json!({"domain":DOMAIN,"case":case,"type":"local-decoded-manifest",
           "derivative_sha256":media,"width":640,"height":360,"fps":12,
           "expected_frames":48,"segments":chunks,
           "physical_continuity_proven":false})
}
fn complete(source: &[u8], segments: &[&[u8]], expected: &Value) -> bool {
    if source.len() != TOTAL || segments.len() != SEGMENTS {
        return false;
    }
    let Some(rows) = expected["segments"].as_array() else {
        return false;
    };
    if rows.len() != SEGMENTS {
        return false;
    }
    segments.iter().enumerate().all(|(i, bytes)| {
        bytes.len() == SEGMENT
            && *bytes == &source[i * SEGMENT..(i + 1) * SEGMENT]
            && rows[i]["index"] == i
            && rows[i]["first_frame"] == i * FRAMES_PER_SEGMENT
            && rows[i]["frame_count"] == FRAMES_PER_SEGMENT
            && rows[i]["decoded_sha256"] == sha(bytes)
    })
}
fn witness_body(case: &str, manifest_id: &str, row: &Value) -> Value {
    json!({"domain":DOMAIN,"case":case,"type":"simulated-witness-observation",
           "manifest":manifest_id,"segment":row,"independent_human":false})
}
fn witness_complete(
    receipts: &[Event],
    signer: &Keys,
    case: &str,
    manifest_id: &str,
    expected: &Value,
) -> bool {
    let Some(rows) = expected["segments"].as_array() else {
        return false;
    };
    receipts.len() == SEGMENTS
        && rows.len() == SEGMENTS
        && receipts
            .iter()
            .zip(rows)
            .all(|(event, row)| verify(event, signer, &witness_body(case, manifest_id, row)))
}
fn grant_body(case: &str, manifest_id: &str, recipient: &Keys) -> Value {
    json!({"domain":DOMAIN,"type":"synthetic-grant","case":case,"manifest":manifest_id,
           "recipient":recipient.public_key().to_hex(),"not_before":10,"expires":20,
           "purpose":"review-minimized-derivative","consent":true})
}
fn grant_allows(
    event: &Event,
    owner: &Keys,
    expected: &Value,
    tick: u64,
    revoked: bool,
    consent: bool,
) -> bool {
    !revoked
        && consent
        && expected["consent"] == true
        && expected["not_before"].as_u64().is_some_and(|t| tick >= t)
        && expected["expires"].as_u64().is_some_and(|t| tick < t)
        && verify(event, owner, expected)
}
fn verdict(integrity: bool, observed: bool) -> &'static str {
    match (integrity, observed) {
        (false, _) => "INCOMPLETE_REFER_NO_AUTOMATIC_OUTCOME",
        (true, false) => "COMPLETE_RECORDED_ONLY_NO_AUTOMATIC_OUTCOME",
        (true, true) => "COMPLETE_SYNTHETIC_WITNESS_FIXTURE_NO_AUTOMATIC_OUTCOME",
    }
}

fn readback(source: &Path, target: &Path) -> Result<()> {
    // Separate process using public synthetic assertions and exact original
    // file hashes. This is not a trusted external attestation; if both the
    // report and public key assertions were replaced, comparing them alone
    // would not establish provenance.
    let report: Value = serde_json::from_slice(&fs::read(target.join("report.json"))?)?;
    require(
        report["status"] == "PASS_SYNTHETIC_CONTINUITY_PRIVACY_FIXTURES",
        "Unexpected recorded report",
    )?;
    let assertions = fs::read(target.join("signed-assertions.json"))?;
    require(
        report["signed_assertions_sha256"] == sha(&assertions),
        "Recorded assertions digest mismatch",
    )?;
    let bundle: Value = serde_json::from_slice(&assertions)?;
    let source_report = fs::read(source.join("report.json"))?;
    require(
        report["source_fixture_report_sha256"] == sha(&source_report),
        "Source report changed",
    )?;
    let media = fs::read(source.join("redacted.mp4"))?;
    let source_report: Value = serde_json::from_slice(&source_report)?;
    require(
        source_report["status"] == "PASS_SYNTHETIC_OFFLINE_MEDIA_REDACTION"
            && source_report["video"]["derivative_sha256"] == sha(&media)
            && report["source_derivative_sha256"] == sha(&media)
            && source_report["video"]["original_sha256"]
                == sha(&fs::read(source.join("original.mkv"))?),
        "Source media changed",
    )?;
    let decoded = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(source.join("redacted.mp4"))
        .args(["-map", "0:v:0", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()?;
    require(
        decoded.status.success() && decoded.stdout.len() == TOTAL,
        "Independent decode failed",
    )?;
    let frames = decoded.stdout;
    let (arrays, remainder) = frames.as_chunks::<SEGMENT>();
    require(remainder.is_empty(), "Unexpected frame sequence")?;
    let chunks: Vec<&[u8]> = arrays.iter().map(|b| b.as_slice()).collect();
    let case = bundle["case"].as_str().ok_or("Missing synthetic case")?;
    let expected = manifest(case, &sha(&media), &chunks);
    let sealed: Event = serde_json::from_value(bundle["manifest"].clone())?;
    let recorder = PublicKey::from_hex(bundle["recorder"].as_str().ok_or("Missing recorder")?)?;
    let observer = PublicKey::from_hex(bundle["witness"].as_str().ok_or("Missing observer")?)?;
    require(
        verify_public(&sealed, recorder, &expected) && complete(&frames, &chunks, &expected),
        "Recorded manifest verification failed",
    )?;
    let receipts: Vec<Event> = serde_json::from_value(bundle["receipts"].clone())?;
    let rows = expected["segments"].as_array().ok_or("Missing segments")?;
    require(
        receipts.len() == SEGMENTS
            && rows.len() == SEGMENTS
            && receipts.iter().zip(rows).all(|(e, row)| {
                verify_public(e, observer, &witness_body(case, &sealed.id.to_hex(), row))
            }),
        "Recorded witness assertions verification failed",
    )?;
    println!(
        "{}",
        json!({"status":"PASS_RECORDED_SYNTHETIC_ASSERTIONS_ONLY","decoded_frames":48,"verified_manifest":1,"verified_simulated_receipts":4,"assertions_sha256":sha(&assertions),"envelopes_replayed":false,"live_stream":false,"real_human_witness":false})
    );
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 3 && args[0] == "--readback" {
        return readback(Path::new(&args[1]), Path::new(&args[2]));
    }
    require(
        args.len() == 3 && args[0] == "--synthetic-only",
        "Usage: --synthetic-only N02A_FIXTURE_DIRECTORY FRESH_OUTPUT_DIRECTORY",
    )?;
    let source = Path::new(&args[1]);
    let target = Path::new(&args[2]);
    require(!target.exists(), "Refusing existing output directory")?;
    let source_report = fs::read(source.join("report.json"))?;
    let report: Value = serde_json::from_slice(&source_report)?;
    require(
        report["status"] == "PASS_SYNTHETIC_OFFLINE_MEDIA_REDACTION"
            && report["video"]["frames_total"] == 48
            && report["video"]["correct_frames"] == 48
            && report["video"]["duration_seconds"] == 4.0
            && report["video"]["fps"] == 12,
        "Expected fixed N02-A synthetic report",
    )?;
    let derivative = fs::read(source.join("redacted.mp4"))?;
    let media = sha(&derivative);
    require(
        report["video"]["derivative_sha256"] == media,
        "N02-A fixture hash mismatch",
    )?;
    let original = fs::read(source.join("original.mkv"))?;
    require(
        report["video"]["original_sha256"] == sha(&original),
        "N02-A original fixture hash mismatch",
    )?;
    fs::create_dir(target)?;
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(source.join("redacted.mp4"))
        .args(["-map", "0:v:0", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()?;
    require(
        output.status.success() && output.stdout.len() == TOTAL,
        "Failed decode of fixed 48 frame fixture",
    )?;
    let frames = output.stdout;
    let (arrays, remainder) = frames.as_chunks::<SEGMENT>();
    require(
        remainder.is_empty() && arrays.len() == SEGMENTS,
        "Unexpected decoded timeline",
    )?;
    let chunks: Vec<&[u8]> = arrays.iter().map(|b| b.as_slice()).collect();
    let owner = Keys::generate();
    let witness = Keys::generate();
    let juror = Keys::generate();
    let another = Keys::generate();
    let case = Keys::generate().public_key().to_hex();
    let expected = manifest(&case, &media, &chunks);
    let sealed = signed(&owner, &expected)?;
    let manifest_id = sealed.id.to_hex();
    let receipts: Vec<_> = expected["segments"]
        .as_array()
        .ok_or("missing rows")?
        .iter()
        .map(|r| signed(&witness, &witness_body(&case, &manifest_id, r)))
        .collect::<Result<_>>()?;
    let mut cases = Vec::new();
    let mut check = |name: &str, actual: bool, wanted: bool| -> Result<()> {
        require(actual == wanted, &format!("Case failed: {name}"))?;
        cases.push(json!({"case":name,"observed":actual,"expected":wanted,"pass":true}));
        Ok(())
    };
    check(
        "signed manifest and all four decoded chunks",
        verify(&sealed, &owner, &expected) && complete(&frames, &chunks, &expected),
        true,
    )?;
    check(
        "simulated signed witness receipt for each chunk",
        witness_complete(&receipts, &witness, &case, &manifest_id, &expected),
        true,
    )?;
    check(
        "no witness remains locally complete but uncorroborated",
        verdict(
            true,
            witness_complete(&[], &witness, &case, &manifest_id, &expected),
        ) == "COMPLETE_RECORDED_ONLY_NO_AUTOMATIC_OUTCOME",
        true,
    )?;
    let missing = vec![chunks[0], chunks[1], chunks[3]];
    check(
        "middle chunk absent",
        complete(&frames, &missing, &expected),
        false,
    )?;
    check(
        "last chunk absent",
        complete(&frames, &chunks[..3], &expected),
        false,
    )?;
    let swapped = vec![chunks[0], chunks[2], chunks[1], chunks[3]];
    check(
        "reordered chunks",
        complete(&frames, &swapped, &expected),
        false,
    )?;
    let duplicated = vec![chunks[0], chunks[1], chunks[1], chunks[3]];
    check(
        "duplicated chunk replacing another",
        complete(&frames, &duplicated, &expected),
        false,
    )?;
    let mut changed = chunks[2].to_vec();
    changed[137] ^= 1;
    let edited = vec![chunks[0], chunks[1], changed.as_slice(), chunks[3]];
    check(
        "one altered decoded byte",
        complete(&frames, &edited, &expected),
        false,
    )?;
    let truncated = vec![
        chunks[0],
        chunks[1],
        &chunks[2][..SEGMENT - FRAME],
        chunks[3],
    ];
    check(
        "one missing frame in a chunk",
        complete(&frames, &truncated, &expected),
        false,
    )?;
    let wrong_case = manifest("different-synthetic-case", &media, &chunks);
    check(
        "wrong case even with valid signer",
        verify(&signed(&owner, &wrong_case)?, &owner, &expected),
        false,
    )?;
    check(
        "wrong manifest signer",
        verify(&signed(&another, &expected)?, &owner, &expected),
        false,
    )?;
    check(
        "missing witness receipt",
        witness_complete(&receipts[..3], &witness, &case, &manifest_id, &expected),
        false,
    )?;
    let mut foreign_receipts = receipts.clone();
    foreign_receipts[2] = signed(
        &another,
        &witness_body(&case, &manifest_id, &expected["segments"][2]),
    )?;
    check(
        "wrong witness signer",
        witness_complete(&foreign_receipts, &witness, &case, &manifest_id, &expected),
        false,
    )?;
    check(
        "incomplete footage maps to referral",
        verdict(false, true) == "INCOMPLETE_REFER_NO_AUTOMATIC_OUTCOME",
        true,
    )?;
    let mut reordered_receipts = receipts.clone();
    reordered_receipts.swap(1, 2);
    check(
        "reordered witness receipts",
        witness_complete(
            &reordered_receipts,
            &witness,
            &case,
            &manifest_id,
            &expected,
        ),
        false,
    )?;
    let mut repeated_receipts = receipts.clone();
    repeated_receipts[2] = receipts[1].clone();
    check(
        "duplicated witness receipt",
        witness_complete(&repeated_receipts, &witness, &case, &manifest_id, &expected),
        false,
    )?;
    let mut different_manifest = expected.clone();
    different_manifest["derivative_sha256"] = json!("different-digest");
    check(
        "same-case different manifest",
        verify(&signed(&owner, &different_manifest)?, &owner, &expected),
        false,
    )?;
    check(
        "complete simulated witness still never authorizes payout",
        verdict(true, true) == "COMPLETE_SYNTHETIC_WITNESS_FIXTURE_NO_AUTOMATIC_OUTCOME",
        true,
    )?;
    // One ordinary library AEAD roundtrip, bound to the exact synthetic
    // case and manifest. This is not a deployed file-delivery protocol.
    let key = XChaCha20Poly1305::generate_key(&mut OsRng);
    let wrong_key = XChaCha20Poly1305::generate_key(&mut OsRng);
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let alg = XChaCha20Poly1305::new(&key);
    let aad = json!({"domain":DOMAIN,"case":case,"manifest":manifest_id,"media_sha256":media})
        .to_string();
    let encrypted = alg
        .encrypt(
            &nonce,
            Payload {
                msg: &derivative,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "AEAD encrypt")?;
    let decoded = alg
        .decrypt(
            &nonce,
            Payload {
                msg: &encrypted,
                aad: aad.as_bytes(),
            },
        )
        .map_err(|_| "AEAD decrypt")?;
    check(
        "encrypted derivative local roundtrip exact",
        decoded == derivative,
        true,
    )?;
    check(
        "wrong key cannot open ciphertext",
        XChaCha20Poly1305::new(&wrong_key)
            .decrypt(
                &nonce,
                Payload {
                    msg: &encrypted,
                    aad: aad.as_bytes(),
                },
            )
            .is_ok(),
        false,
    )?;
    check(
        "wrong case associated metadata",
        alg.decrypt(
            &nonce,
            Payload {
                msg: &encrypted,
                aad: b"different case",
            },
        )
        .is_ok(),
        false,
    )?;
    let mut tampered = encrypted.clone();
    tampered[0] ^= 1;
    check(
        "modified ciphertext rejected",
        alg.decrypt(
            &nonce,
            Payload {
                msg: &tampered,
                aad: aad.as_bytes(),
            },
        )
        .is_ok(),
        false,
    )?;
    // This signed grant model is deliberately separate from encryption.
    // It does not claim that a real remote recipient received or erased a key.
    let grant = grant_body(&case, &manifest_id, &juror);
    let grant_event = signed(&owner, &grant)?;
    check(
        "valid scoped reviewer grant",
        grant_allows(&grant_event, &owner, &grant, 12, false, true),
        true,
    )?;
    check(
        "copied grant for wrong reviewer",
        grant_allows(
            &grant_event,
            &owner,
            &grant_body(&case, &manifest_id, &another),
            12,
            false,
            true,
        ),
        false,
    )?;
    check(
        "wrong-case grant",
        grant_allows(
            &grant_event,
            &owner,
            &grant_body("other-case", &manifest_id, &juror),
            12,
            false,
            true,
        ),
        false,
    )?;
    check(
        "grant before activation",
        grant_allows(&grant_event, &owner, &grant, 9, false, true),
        false,
    )?;
    check(
        "grant expires at agreed tick",
        grant_allows(&grant_event, &owner, &grant, 20, false, true),
        false,
    )?;
    check(
        "withdrawn consent",
        grant_allows(&grant_event, &owner, &grant, 12, false, false),
        false,
    )?;
    check(
        "revoked grant",
        grant_allows(&grant_event, &owner, &grant, 12, true, true),
        false,
    )?;
    check(
        "grant valid immediately before expiry",
        grant_allows(&grant_event, &owner, &grant, 19, false, true),
        true,
    )?;
    // Local NIP-17/NIP-59 library envelope. This is a private message
    // carrying a *laboratory-specific* file descriptor, not NIP-17's
    // kind-15 AES-GCM file format or a public relay interoperability test.
    let mut selected = vec![juror];
    selected.extend((1..7).map(|_| Keys::generate()));
    for (i, recipient) in selected.iter().enumerate() {
        let scoped = grant_body(&case, &manifest_id, recipient);
        let scoped_event = signed(&owner, &scoped)?;
        require(
            grant_allows(&scoped_event, &owner, &scoped, 12, false, true),
            "Modeled grant rejected",
        )?;
        let descriptor = json!({"domain":DOMAIN,"case":case,"manifest":manifest_id,
            "ciphertext_sha256":sha(&encrypted),"recipient":recipient.public_key().to_hex(),
            "format":"local XChaCha20-Poly1305 fixture, not NIP-17 kind 15",
            "key":hex::encode(key),"nonce":hex::encode(nonce)});
        let message = futures_executor::block_on(EventBuilder::private_msg(
            &owner,
            recipient.public_key(),
            descriptor.to_string(),
            [],
        ))?;
        require(
            message.verify().is_ok() && message.kind == Kind::GiftWrap,
            "Invalid outer wrap",
        )?;
        let outer = serde_json::to_string(&message)?;
        require(
            !outer.contains(&hex::encode(key)) && !outer.contains(&case),
            "Outer wrap contained descriptor plaintext",
        )?;
        let gift =
            futures_executor::block_on(nostr::nips::nip59::extract_rumor(recipient, &message))?;
        let got: Value = serde_json::from_str(&gift.rumor.content)?;
        require(
            gift.sender == owner.public_key()
                && gift.rumor.kind == Kind::PrivateDirectMessage
                && got == descriptor,
            "Recipient, sender or descriptor mismatch",
        )?;
        let key_bytes = hex::decode(got["key"].as_str().ok_or("Missing synthetic key")?)?;
        let nonce_bytes = hex::decode(got["nonce"].as_str().ok_or("Missing synthetic nonce")?)?;
        require(
            key_bytes.len() == 32 && nonce_bytes.len() == 24,
            "Incorrect synthetic descriptor key length",
        )?;
        let cipher = XChaCha20Poly1305::new_from_slice(&key_bytes)
            .map_err(|_| "Synthetic descriptor key")?;
        let opened = cipher
            .decrypt(
                chacha20poly1305::XNonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &encrypted,
                    aad: aad.as_bytes(),
                },
            )
            .map_err(|_| "Recipient local decrypt")?;
        check(
            &format!(
                "selected reviewer {} private envelope + local file decrypt",
                i + 1
            ),
            opened == derivative,
            true,
        )?;
        check(
            &format!("unselected reviewer rejected for envelope {}", i + 1),
            futures_executor::block_on(nostr::nips::nip59::extract_rumor(&another, &message))
                .is_ok(),
            false,
        )?;
    }
    // A previous recipient holding plaintext is not remotely erased by
    // revocation. Test records that limitation explicitly.
    check(
        "prior decrypted copy remains readable after model revocation",
        decoded == derivative,
        true,
    )?;
    require(
        fs::read(source.join("report.json"))? == source_report
            && fs::read(source.join("redacted.mp4"))? == derivative
            && fs::read(source.join("original.mkv"))? == original,
        "Source fixture changed",
    )?;
    let public_assertions = json!({"domain":DOMAIN,"case":case,"recorder":owner.public_key().to_hex(),"witness":witness.public_key().to_hex(),"manifest":sealed,"receipts":receipts});
    let public_bytes = serde_json::to_vec(&public_assertions)?;
    fs::write(target.join("signed-assertions.json"), &public_bytes)?;
    let output = json!({
        "status":"PASS_SYNTHETIC_CONTINUITY_PRIVACY_FIXTURES",
        "scope":"Actual local decode, synthetic signed manifests/receipts, actual local AEAD, local NIP-17 library envelopes, modeled grant lifecycle. No live stream, Nostr relay, real storage or external access.",
        "source_fixture_report_sha256":sha(&source_report),"source_derivative_sha256":media,"source_original_unchanged":true,
        "decoded_frame_count":48,"decoded_chunks":4,"decoded_frames_per_chunk":12,
        "signature_algorithm":"Nostr library event signatures, local keys",
        "encrypted_blob_bytes":encrypted.len(),"encrypted_blob_sha256":sha(&encrypted),"plaintext_bytes":derivative.len(),
        "aead":"XChaCha20-Poly1305, one randomly generated local key and nonce, case+manifest associated data",
        "case_count":cases.len(),"cases":cases,"signed_assertions_sha256":sha(&public_bytes),"local_nip17_envelopes":7,"local_nip17_selected_recipient_decryptions":7,"local_nip17_unselected_recipient_rejections":7,
        "missing_or_conflicting_evidence":"REFER_OR_REVIEW; no automatic fault or principal transfer",
        "human_witness":false,"actual_live_recording":false,"actual_access_control_service":false,"physical_continuity_proven":false,"real_funds":false,"payment_authority":false,
        "limitations":["Manifest integrity is measured against the supplied, known synthetic sequence, never a camera or real opening.","Witness receipts are local signed modeled assertions, not independent human observations.","Seven local NIP-17 library envelopes carry a laboratory descriptor; no relay delivery, remote recipient, kind-15 file format, hosted service, cross-platform or PII guarantee.","Grant checks are a policy model. Revocation cannot retract previously shared plain data."]
    });
    fs::write(
        target.join("report.json"),
        serde_json::to_string_pretty(&output)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_integrity_never_yields_outcome() {
        assert_eq!(
            verdict(false, false),
            "INCOMPLETE_REFER_NO_AUTOMATIC_OUTCOME"
        );
        assert_eq!(
            verdict(false, true),
            "INCOMPLETE_REFER_NO_AUTOMATIC_OUTCOME"
        );
        assert_eq!(
            verdict(true, false),
            "COMPLETE_RECORDED_ONLY_NO_AUTOMATIC_OUTCOME"
        );
    }
}
