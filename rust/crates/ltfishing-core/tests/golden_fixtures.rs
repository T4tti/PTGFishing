use ltfishing_core::config::PRIVATE_KEY_PEM;
use ltfishing_core::crypto::{
    decrypt_response_json, encrypt_request, encrypt_request_with_key, is_new_version_released,
};
use rsa::pkcs8::{DecodePrivateKey, EncodePublicKey};
use rsa::RsaPrivateKey;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct CryptoFixtures {
    version_cases: Vec<VersionCase>,
    envelopes: Vec<EnvelopeCase>,
}

#[derive(Deserialize)]
struct VersionCase {
    current: String,
    latest: String,
    expected: bool,
}

#[derive(Deserialize)]
struct EnvelopeCase {
    envelope: Value,
    expected: Value,
}

#[test]
fn test_version_comparison_against_python_vectors() {
    let raw = include_str!("../../../fixtures/crypto_vectors.json");
    let fixtures: CryptoFixtures = serde_json::from_str(raw).expect("parse crypto_vectors.json");

    for case in fixtures.version_cases {
        assert_eq!(
            is_new_version_released(&case.current, &case.latest),
            case.expected,
            "version mismatch for {} vs {}",
            case.current,
            case.latest
        );
    }
    assert!(!is_new_version_released("3.1.0", "invalid.version"));
}

#[test]
fn test_decrypt_python_envelopes() {
    let raw = include_str!("../../../fixtures/crypto_vectors.json");
    let fixtures: CryptoFixtures = serde_json::from_str(raw).expect("parse crypto_vectors.json");

    for (idx, case) in fixtures.envelopes.iter().enumerate() {
        let env_str = serde_json::to_string(&case.envelope).expect("serialize envelope");
        let decrypted =
            decrypt_response_json(&env_str).unwrap_or_else(|e| panic!("case {idx} failed: {e}"));
        assert_eq!(decrypted, case.expected, "envelope {idx} mismatch");
    }
}

#[test]
fn test_rust_encrypt_decrypt_roundtrip() {
    let priv_key = RsaPrivateKey::from_pkcs8_pem(PRIVATE_KEY_PEM).expect("parse private key");
    let pub_pem = priv_key
        .to_public_key()
        .to_public_key_pem(rsa::pkcs8::LineEnding::LF)
        .expect("encode pub pem");

    let payload = r#"{"data":{"tagName":"3.2.0","name":"Tiếng Việt 🎣"}}"#;
    let env = encrypt_request_with_key(payload, &pub_pem).expect("encrypt_request_with_key");
    let env_str = serde_json::to_string(&env).expect("serialize");
    let decrypted = decrypt_response_json(&env_str).expect("decrypt");
    let expected: Value = serde_json::from_str(payload).expect("parse payload");
    assert_eq!(decrypted, expected);

    // Also verify encrypt_request using app PUBLIC_KEY_PEM produces well-formed envelope
    let req_env = encrypt_request(payload).expect("encrypt_request");
    assert!(req_env.get("data").and_then(Value::as_str).is_some());
    assert!(req_env.get("privateKey").and_then(Value::as_str).is_some());
    assert!(req_env.get("iv").and_then(Value::as_str).is_some());
}
