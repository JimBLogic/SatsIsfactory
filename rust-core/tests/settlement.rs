#![allow(clippy::unwrap_used, clippy::expect_used)]
use bitcoin::secp256k1::{PublicKey, Secp256k1, SecretKey};
use satsisfactory_core::settlement::execute;
use serde_json::{Value, json};

fn request(action: &str, data: Value) -> Result<Value, &'static str> {
    execute(
        &serde_json::to_string(&json!({"network":"OFFLINE_SYNTHETIC","action":action,"data":data}))
            .unwrap(),
    )
}
fn fixture() -> (Value, Value) {
    let secp = Secp256k1::new();
    let keys: Vec<_> = (1u8..=13)
        .map(|k| {
            PublicKey::from_secret_key(&secp, &SecretKey::from_slice(&[k; 32]).unwrap()).to_string()
        })
        .collect();
    let manifest = json!({"commitment":"11".repeat(32),"cooperative_keys":keys[0..2],"template_keys":keys[2..4],
                        "recovery_keys":keys[4..6],"jury_keys":keys[6..13],"quorum":5,"delay":6});
    let tx = json!({"txid":"ab".repeat(32),"vout":0,"sequence":0xffff_fffeu32,"outputs":[[100_000,format!("0014{}","22".repeat(20))]]});
    (manifest, tx)
}
#[test]
fn construct_and_sign_with_upstream_types() {
    let (manifest, tx) = fixture();
    let script = request("script", manifest).unwrap();
    assert!(
        script["script_pub_key"]
            .as_str()
            .unwrap()
            .starts_with("0020")
    );
    let built = request("tx", tx.clone()).unwrap();
    let digest = request(
        "digest",
        json!({"tx":tx,"script":script["script"],"amount":102_000}),
    )
    .unwrap();
    assert_eq!(digest["digest"].as_str().unwrap().len(), 64);
    let signed=request("sign",json!({"tx":tx,"script":script["script"],"amount":102_000,"fixture_secret":"01".repeat(32)})).unwrap();
    assert!(signed["signature"].as_str().unwrap().ends_with("01"));
    let wired = request(
        "wire",
        json!({"tx":tx,"script":script["script"],"stack":["",signed["signature"],"01"]}),
    )
    .unwrap();
    assert_eq!(wired["txid"], built["txid"]);
    assert_ne!(wired["raw"], built["stripped"]);
}
#[test]
fn reject_unsafe_or_malformed_requests() {
    let (mut manifest, mut tx) = fixture();
    let script = request("script", manifest.clone()).unwrap();
    assert!(request("sign",json!({"tx":tx,"script":script["script"],"amount":102_000,"fixture_secret":"55".repeat(32)})).is_err());
    assert!(
        request(
            "digest",
            json!({"tx":tx,"script":script["script"],"amount":100_000})
        )
        .is_err()
    );
    tx["sequence"] = json!(0);
    assert!(request("tx", tx).is_err());
    manifest["quorum"] = json!(3);
    assert!(request("script", manifest.clone()).is_err());
    manifest["quorum"] = json!(5);
    manifest["jury_keys"][0] = manifest["cooperative_keys"][0].clone();
    assert!(request("script", manifest).is_err());
    assert!(execute(r#"{"action":"tx","data":{},"network":"MAINNET"}"#).is_err());
}
