//! Offline construction and signing of the isolated Regtest escrow fixtures.
//! Uses upstream rust-bitcoin types/BIP143 and libsecp256k1. No RPC, wallet,
//! networking or real-funds capabilities are provided by this module.
use bitcoin::absolute;
use bitcoin::consensus::serialize;
use bitcoin::hashes::Hash;
use bitcoin::hex::FromHex;
use bitcoin::opcodes::all::*;
use bitcoin::script::Builder;
use bitcoin::secp256k1::{Message, PublicKey as SecpPublicKey, Secp256k1, SecretKey};
use bitcoin::sighash::{EcdsaSighashType, SighashCache};
use bitcoin::{
    Amount, OutPoint, PublicKey, ScriptBuf, Sequence, Transaction, TxIn, TxOut, Txid, Witness,
    transaction,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const MAX_REQUEST_BYTES: usize = 128 * 1024;
type Result<T> = std::result::Result<T, &'static str>;
fn guard(ok: bool, error: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(error) }
}
fn num(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("integer")
}
fn st(v: &Value) -> Result<&str> {
    v.as_str().ok_or("string")
}
fn arr(v: &Value, max: usize) -> Result<&[Value]> {
    let a = v.as_array().ok_or("array")?;
    guard(a.len() <= max, "array limit")?;
    Ok(a)
}
fn shape(v: &Value, fields: &[&str]) -> Result<()> {
    let m = v.as_object().ok_or("object")?;
    guard(
        m.len() == fields.len() && fields.iter().all(|f| m.contains_key(*f)),
        "object shape",
    )
}
fn decode(v: &Value, max: usize) -> Result<Vec<u8>> {
    let s = st(v)?;
    guard(
        s.len() <= 2 * max
            && s.len() % 2 == 0
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "hex",
    )?;
    Vec::<u8>::from_hex(s).map_err(|_| "hex")
}
fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}
fn keys(v: &Value, max: usize) -> Result<Vec<PublicKey>> {
    arr(v, max)?
        .iter()
        .map(|v| {
            let b = decode(v, 33)?;
            guard(b.len() == 33, "compressed key")?;
            PublicKey::from_slice(&b).map_err(|_| "public key")
        })
        .collect()
}
fn multisig(mut b: Builder, threshold: u8, pubs: &[PublicKey], verify: bool) -> Builder {
    b = b.push_int(i64::from(threshold));
    for p in pubs {
        b = b.push_key(p);
    }
    b.push_int(i64::try_from(pubs.len()).unwrap_or_default())
        .push_opcode(if verify {
            OP_CHECKMULTISIGVERIFY
        } else {
            OP_CHECKMULTISIG
        })
}
fn script(v: &Value) -> Result<Value> {
    shape(
        v,
        &[
            "commitment",
            "cooperative_keys",
            "template_keys",
            "recovery_keys",
            "jury_keys",
            "quorum",
            "delay",
        ],
    )?;
    let commit: [u8; 32] = decode(&v["commitment"], 32)?
        .try_into()
        .map_err(|_| "commitment")?;
    let coop = keys(&v["cooperative_keys"], 2)?;
    let templates = keys(&v["template_keys"], 2)?;
    let recovery = keys(&v["recovery_keys"], 2)?;
    let jury = keys(&v["jury_keys"], 10)?;
    let m = u8::try_from(num(&v["quorum"])?).map_err(|_| "quorum")?;
    let delay = num(&v["delay"])?;
    guard(
        coop.len() == 2
            && templates.len() == 2
            && recovery.len() == 2
            && matches!((jury.len(), m), (7, 5) | (10, 7))
            && (2..=144).contains(&delay),
        "script parameters",
    )?;
    // Require distinct x coordinates, not only distinct compressed byte strings.
    let distinct: BTreeSet<_> = coop
        .iter()
        .chain(&templates)
        .chain(&recovery)
        .chain(&jury)
        .map(|p| p.inner.x_only_public_key().0)
        .collect();
    guard(
        distinct.len() == jury.len() + 6,
        "purpose keys must be distinct",
    )?;
    let b = Builder::new()
        .push_slice(commit)
        .push_opcode(OP_DROP)
        .push_opcode(OP_IF);
    let b = multisig(b, 2, &coop, false)
        .push_opcode(OP_ELSE)
        .push_opcode(OP_IF);
    let b = multisig(b, 2, &templates, true);
    let b = multisig(b, m, &jury, false)
        .push_opcode(OP_ELSE)
        .push_int(i64::try_from(delay).map_err(|_| "delay")?)
        .push_opcode(OP_CSV)
        .push_opcode(OP_DROP);
    let s = multisig(b, 2, &recovery, false)
        .push_opcode(OP_ENDIF)
        .push_opcode(OP_ENDIF)
        .into_script();
    Ok(json!({"script":hex(s.as_bytes()),"script_pub_key":hex(s.to_p2wsh().as_bytes())}))
}
fn build_tx(v: &Value) -> Result<Transaction> {
    shape(v, &["txid", "vout", "sequence", "outputs"])?;
    let txid = st(&v["txid"])?;
    guard(decode(&v["txid"], 32)?.len() == 32, "prevout")?;
    let txid = txid.parse::<Txid>().map_err(|_| "prevout")?;
    let vout = u32::try_from(num(&v["vout"])?).map_err(|_| "vout")?;
    let sequence = u32::try_from(num(&v["sequence"])?).map_err(|_| "sequence")?;
    guard(
        sequence == 0xffff_fffe || (2..=144).contains(&sequence),
        "script lab sequence",
    )?;
    let outs = arr(&v["outputs"], 2)?;
    guard(!outs.is_empty(), "outputs")?;
    let mut output = Vec::new();
    let mut seen = BTreeSet::new();
    for row in outs {
        let pair = arr(row, 2)?;
        guard(pair.len() == 2, "output shape")?;
        let amount = num(&pair[0])?;
        let spk = ScriptBuf::from_bytes(decode(&pair[1], 22)?);
        guard(
            (1_000..=1_000_000_000).contains(&amount)
                && spk.is_p2wpkh()
                && seen.insert(spk.clone()),
            "output restrictions",
        )?;
        output.push(TxOut {
            value: Amount::from_sat(amount),
            script_pubkey: spk,
        });
    }
    let principal = output.iter().map(|o| o.value.to_sat()).sum::<u64>();
    guard((10_000..=1_000_000_000).contains(&principal), "principal")?;
    Ok(Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint { txid, vout },
            script_sig: ScriptBuf::new(),
            sequence: Sequence(sequence),
            witness: Witness::new(),
        }],
        output,
    })
}
fn witness_script(v: &Value) -> Result<ScriptBuf> {
    let s = ScriptBuf::from_bytes(decode(v, 3600)?);
    guard(!s.is_empty(), "script required")?;
    for op in s.instructions_minimal() {
        let op = op.map_err(|_| "invalid script")?;
        guard(op.opcode() != Some(OP_CODESEPARATOR), "no CODESEPARATOR")?;
    }
    Ok(s)
}
fn digest(tx: &Transaction, amount: u64, script: &ScriptBuf) -> Result<[u8; 32]> {
    let principal = tx.output.iter().map(|o| o.value.to_sat()).sum::<u64>();
    let fee = amount.checked_sub(principal).ok_or("funding amount")?;
    guard(
        (1_000..=100_000.min(principal / 5)).contains(&fee),
        "spend fee",
    )?;
    let hash = SighashCache::new(tx)
        .p2wsh_signature_hash(0, script, Amount::from_sat(amount), EcdsaSighashType::All)
        .map_err(|_| "sighash")?;
    Ok(hash.to_byte_array())
}
pub fn execute(input: &str) -> Result<Value> {
    guard(input.len() <= MAX_REQUEST_BYTES, "request size")?;
    let v: Value = serde_json::from_str(input).map_err(|_| "invalid JSON")?;
    guard(
        serde_json::to_string(&v).map_err(|_| "JSON")? == input,
        "noncanonical JSON",
    )?;
    shape(&v, &["network", "action", "data"])?;
    guard(v["network"] == "OFFLINE_SYNTHETIC", "synthetic lab only")?;
    let d = &v["data"];
    match st(&v["action"])? {
        "script" => script(d),
        "tx" => {
            let tx = build_tx(d)?;
            Ok(json!({"txid":tx.compute_txid().to_string(),"stripped":hex(&serialize(&tx))}))
        }
        "digest" | "sign" => {
            let signing = v["action"] == "sign";
            if signing {
                shape(d, &["tx", "amount", "script", "fixture_secret"])?;
            } else {
                shape(d, &["tx", "amount", "script"])?;
            }
            let tx = build_tx(&d["tx"])?;
            let s = witness_script(&d["script"])?;
            let h = digest(&tx, num(&d["amount"])?, &s)?;
            if !signing {
                return Ok(json!({"digest":hex(&h)}));
            }
            let raw = decode(&d["fixture_secret"], 32)?;
            let sk = SecretKey::from_slice(&raw).map_err(|_| "invalid fixture key")?;
            let secp = Secp256k1::new();
            let pubkey = SecpPublicKey::from_secret_key(&secp, &sk).serialize();
            // The fixture signer must be one of the script's actual push items.
            guard(
                s.instructions_minimal().any(|op| {
                    op.ok()
                        .and_then(|op| op.push_bytes())
                        .is_some_and(|p| p.as_bytes() == pubkey)
                }),
                "key not in fixture script",
            )?;
            let sig = secp.sign_ecdsa(&Message::from_digest(h), &sk);
            let mut out = sig.serialize_der().to_vec();
            out.push(EcdsaSighashType::All as u8);
            Ok(json!({"signature":hex(&out)}))
        }
        "wire" => {
            shape(d, &["tx", "script", "stack"])?;
            let mut tx = build_tx(&d["tx"])?;
            let s = witness_script(&d["script"])?;
            let mut stack: Vec<Vec<u8>> = arr(&d["stack"], 19)?
                .iter()
                .map(|v| decode(v, 520))
                .collect::<Result<_>>()?;
            stack.push(s.into_bytes());
            tx.input[0].witness = Witness::from_slice(&stack);
            Ok(json!({"txid":tx.compute_txid().to_string(),"raw":hex(&serialize(&tx))}))
        }
        _ => Err("unsupported synthetic action"),
    }
}
