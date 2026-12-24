//! Offline verification of an LND-format recoverable ECDSA proof, restricted
//! to the synthetic reward event-ID domain. No arbitrary message or RPC API.
//! Source: LND v0.21.8-beta rpcserver.go SignMessage/VerifyMessage,
//! keychain/btcwallet.go SignMessageCompact; decred secp256k1/v4.4.0 compact
//! encoding and low-S normalization. The proof does not identify a real daemon.
use bitcoin::hashes::{Hash, sha256d};
use bitcoin::secp256k1::{
    Message, PublicKey, Secp256k1,
    ecdsa::{RecoverableSignature, RecoveryId},
};
use serde_json::{Value, json};

const ALPHABET: &[u8; 32] = b"ybndrfg8ejkmcpqxot1uwisza345h769";
const LND_PREFIX: &str = "Lightning Signed Message:";
pub const PROOF_PREFIX: &str = "SatsIsfactory synthetic Regtest reward proof v1: ";
const COMPACT_BYTES: usize = 65;
const ENCODED_BYTES: usize = 104;

type Result<T> = std::result::Result<T, &'static str>;

fn ensure(ok: bool, why: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(why) }
}

fn lower_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Derive the exact challenge to pass to LND SignMessage (default double hash).
/// The caller must obtain this event ID from an independently verified, unique
/// synthetic reward binding. The function doesn't accept arbitrary messages.
pub fn proof_message(expected_event_id: &str) -> Result<String> {
    ensure(
        lower_hex(expected_event_id, 64) && expected_event_id.bytes().any(|b| b != b'0'),
        "event id encoding",
    )?;
    Ok(format!("{PROOF_PREFIX}{expected_event_id}"))
}

fn digest(expected_event_id: &str) -> Result<Message> {
    let msg = proof_message(expected_event_id)?;
    let prefixed = format!("{LND_PREFIX}{msg}");
    Ok(Message::from_digest(
        sha256d::Hash::hash(prefixed.as_bytes()).to_byte_array(),
    ))
}

fn decode_compact(s: &str) -> Result<[u8; COMPACT_BYTES]> {
    ensure(s.len() == ENCODED_BYTES, "zbase32 length")?;
    let mut out = [0_u8; COMPACT_BYTES];
    let mut acc = 0_u16;
    let mut bits = 0_u32;
    let mut i = 0_usize;
    for b in s.bytes() {
        let v = ALPHABET
            .iter()
            .position(|&a| a == b)
            .ok_or("zbase32 alphabet")?;
        acc = (acc << 5) | v as u16;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            let byte = out.get_mut(i).ok_or("zbase32 length")?;
            *byte = (acc >> bits) as u8;
            i += 1;
            acc &= (1_u16 << bits) - 1;
        }
    }
    ensure(
        i == COMPACT_BYTES && bits == 0 && acc == 0,
        "zbase32 remainder",
    )?;
    Ok(out)
}

/// Verify against the EXPECTED compressed node key, obtained separately from
/// the signed Nostr reward plan. Caller must independently verify that plan,
/// obtain the node's identity from the isolated lab, preserve replay history
/// and never use this signature as a payment or settlement authorization.
///
/// A valid proof demonstrates that the matching EC private key signed the
/// event-ID challenge. It does NOT prove that LND software created it, that a
/// node is on Regtest, that a wallet is funded, that an invoice belongs to
/// this node, or that different keys represent independent humans.
pub fn verify_lnd_proof(
    expected_event_id: &str,
    expected_node_key: &str,
    encoded_signature: &str,
) -> Result<Value> {
    let msg = digest(expected_event_id)?;
    ensure(
        lower_hex(expected_node_key, 66)
            && (expected_node_key.starts_with("02") || expected_node_key.starts_with("03")),
        "node key encoding",
    )?;
    let expected = expected_node_key
        .parse::<PublicKey>()
        .map_err(|_| "invalid node key")?;
    let compact = decode_compact(encoded_signature)?;
    // Upstream compact signer uses compressed header 27 + recid + 4.
    ensure(
        (31..=34).contains(&compact[0]),
        "compressed recovery header",
    )?;
    let recid = RecoveryId::from_i32(i32::from(compact[0] - 31)).map_err(|_| "recovery id")?;
    let recoverable = RecoverableSignature::from_compact(&compact[1..], recid)
        .map_err(|_| "compact signature")?;
    let standard = recoverable.to_standard();
    let mut normalized = standard;
    normalized.normalize_s();
    ensure(standard == normalized, "noncanonical high-S")?;
    let secp = Secp256k1::verification_only();
    let recovered = secp
        .recover_ecdsa(&msg, &recoverable)
        .map_err(|_| "signature recovery")?;
    ensure(recovered == expected, "wrong recovered node key")?;
    secp.verify_ecdsa(&msg, &standard, &expected)
        .map_err(|_| "invalid signature")?;
    Ok(json!({
        "schema":"satsisfactory-lnd-signmessage-proof-v1",
        "status":"PASS_SYNTHETIC_LND_MESSAGE_SIGNATURE",
        "event_id":expected_event_id,
        "node_pubkey":expected_node_key,
        "proof_kind":"LND_COMPACT_ECDSA_SHA256D_ZBASE32",
        "matching_key_signed_event_challenge":true,
        "proves_lnd_daemon":false,
        "proves_regtest":false,
        "proves_invoice_recipient":false,
        "proves_independent_humans":false,
        "proves_payment":false,
        "funds_moved":false,
        "payment_authority":false,
        "limits":"Only matching key signature of a synthetic event-ID challenge. Verify Nostr context, runtime node identity and replay externally; no wallet or RPC contact."
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use bitcoin::hashes::sha256;
    use bitcoin::secp256k1::SecretKey;

    const EVENT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn encode(data: &[u8; COMPACT_BYTES]) -> String {
        let mut out = String::new();
        let mut acc = 0_u16;
        let mut bits = 0;
        for &b in data {
            acc = (acc << 8) | u16::from(b);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(char::from(ALPHABET[((acc >> bits) & 31) as usize]));
            }
            acc &= (1_u16 << bits) - 1;
        }
        assert_eq!(bits, 0);
        out
    }

    fn sign_digest(msg: &Message, key_byte: u8) -> (String, [u8; COMPACT_BYTES]) {
        let secp = Secp256k1::new();
        let secret = SecretKey::from_slice(&[key_byte; 32]).unwrap();
        let (recid, sig) = secp
            .sign_ecdsa_recoverable(msg, &secret)
            .serialize_compact();
        let mut compact = [0_u8; COMPACT_BYTES];
        compact[0] = 31 + recid.to_i32() as u8;
        compact[1..].copy_from_slice(&sig);
        (
            PublicKey::from_secret_key(&secp, &secret).to_string(),
            compact,
        )
    }
    fn good() -> (String, [u8; COMPACT_BYTES]) {
        sign_digest(&digest(EVENT).unwrap(), 18)
    }

    #[test]
    fn exact_domain_and_recoverable_signature() {
        let (key, compact) = good();
        let s = encode(&compact);
        assert_eq!(s.len(), ENCODED_BYTES);
        let proof = verify_lnd_proof(EVENT, &key, &s).unwrap();
        assert_eq!(proof["status"], "PASS_SYNTHETIC_LND_MESSAGE_SIGNATURE");
        assert_eq!(proof["event_id"], EVENT);
        assert_eq!(proof["node_pubkey"], key);
        assert_eq!(proof["proves_lnd_daemon"], false);
        assert_eq!(proof["payment_authority"], false);
        assert_eq!(proof["funds_moved"], false);
        assert_eq!(
            proof_message(EVENT).unwrap(),
            format!("SatsIsfactory synthetic Regtest reward proof v1: {EVENT}")
        );
    }

    #[test]
    fn zbase32_roundtrip_and_reject_noncanonical_inputs() {
        let zero = [0_u8; COMPACT_BYTES];
        assert_eq!(encode(&zero), "y".repeat(ENCODED_BYTES));
        assert_eq!(
            decode_compact(&"9".repeat(ENCODED_BYTES)).unwrap(),
            [255; COMPACT_BYTES]
        );
        let all: [u8; COMPACT_BYTES] = std::array::from_fn(|i| (i * 13) as u8);
        assert_eq!(decode_compact(&encode(&all)).unwrap(), all);
        let (_, compact) = good();
        let s = encode(&compact);
        assert_eq!(decode_compact(&s).unwrap(), compact);
        assert_eq!(decode_compact(&s[..103]), Err("zbase32 length"));
        assert_eq!(decode_compact(&format!("{s}=")), Err("zbase32 length"));
        assert_eq!(decode_compact(&s.to_uppercase()), Err("zbase32 alphabet"));
        assert_eq!(
            decode_compact(&format!("0{}", &s[1..])),
            Err("zbase32 alphabet")
        );
        assert_eq!(
            decode_compact(&format!(" {}", &s[1..])),
            Err("zbase32 alphabet")
        );
    }

    #[test]
    fn wrong_event_key_signature_and_header_fail() {
        let (key, compact) = good();
        let s = encode(&compact);
        let (other, _) = sign_digest(&digest(EVENT).unwrap(), 19);
        assert!(verify_lnd_proof(EVENT, &other, &s).is_err());
        assert!(verify_lnd_proof(&"1".repeat(64), &key, &s).is_err());
        assert_eq!(
            verify_lnd_proof(&"0".repeat(64), &key, &s),
            Err("event id encoding")
        );
        assert_eq!(
            verify_lnd_proof(&EVENT.to_uppercase(), &key, &s),
            Err("event id encoding")
        );
        assert_eq!(
            verify_lnd_proof(EVENT, &key.to_uppercase(), &s),
            Err("node key encoding")
        );
        for header in [0, 27, 30, 35, 255] {
            let mut mutated = compact;
            mutated[0] = header;
            assert_eq!(
                verify_lnd_proof(EVENT, &key, &encode(&mutated)),
                Err("compressed recovery header")
            );
        }
        let mut mutated = compact;
        mutated[64] ^= 1;
        assert!(verify_lnd_proof(EVENT, &key, &encode(&mutated)).is_err());
        mutated[1..].fill(0);
        assert!(verify_lnd_proof(EVENT, &key, &encode(&mutated)).is_err());
    }

    #[test]
    fn wrong_hash_or_message_domain_fails_even_when_correctly_signed() {
        let challenge = proof_message(EVENT).unwrap();
        // LND supports single_hash=true, but this protocol requires default sha256d.
        let single = Message::from_digest(
            sha256::Hash::hash(format!("{LND_PREFIX}{challenge}").as_bytes()).to_byte_array(),
        );
        let (key, compact) = sign_digest(&single, 18);
        assert!(verify_lnd_proof(EVENT, &key, &encode(&compact)).is_err());
        // Also refuse correct double hash without LND prefix and another domain.
        for wrong in [challenge, format!("{LND_PREFIX}OTHER: {EVENT}")] {
            let msg = Message::from_digest(sha256d::Hash::hash(wrong.as_bytes()).to_byte_array());
            let (key, compact) = sign_digest(&msg, 18);
            assert!(verify_lnd_proof(EVENT, &key, &encode(&compact)).is_err());
        }
    }

    #[test]
    fn rejects_high_s_malleated_compact_signature() {
        let (key, mut compact) = good();
        // n - S, big-endian, test-only arithmetic. Flipping the recovery
        // parity preserves the recovered key, but the encoding is malleated.
        const N: [u8; 32] = [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xfe, 0xba, 0xae, 0xdc, 0xe6, 0xaf, 0x48, 0xa0, 0x3b, 0xbf, 0xd2, 0x5e, 0x8c,
            0xd0, 0x36, 0x41, 0x41,
        ];
        let mut borrow = 0_i16;
        for i in (0..32).rev() {
            let d = i16::from(N[i]) - i16::from(compact[33 + i]) - borrow;
            compact[33 + i] = d.rem_euclid(256) as u8;
            borrow = i16::from(d < 0);
        }
        assert_eq!(borrow, 0);
        compact[0] = 31 + ((compact[0] - 31) ^ 1);
        assert_eq!(
            verify_lnd_proof(EVENT, &key, &encode(&compact)),
            Err("noncanonical high-S")
        );
    }
}
