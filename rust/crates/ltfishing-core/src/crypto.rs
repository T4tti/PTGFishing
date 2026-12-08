use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey};
use rsa::{Oaep, RsaPrivateKey, RsaPublicKey};
use serde_json::{json, Value};
use sha2::Sha256;
use thiserror::Error;

use crate::config::{PRIVATE_KEY_PEM, PUBLIC_KEY_PEM};

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("invalid PEM key: {0}")]
    InvalidKey(String),
    #[error("base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("RSA error: {0}")]
    Rsa(#[from] rsa::Error),
    #[error("AES-GCM error")]
    AesGcm,
    #[error("UTF-8 decode error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("missing envelope field: {0}")]
    MissingField(&'static str),
}

fn parse_version_parts(version: &str) -> Option<Vec<u64>> {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

pub fn is_new_version_released(current: &str, latest: &str) -> bool {
    let (Some(curr_parts), Some(latest_parts)) =
        (parse_version_parts(current), parse_version_parts(latest))
    else {
        return false;
    };
    curr_parts < latest_parts
}

pub fn rsa_encrypt_string(plaintext: &str, public_key_pem: &str) -> Result<String, CryptoError> {
    let pub_key = RsaPublicKey::from_public_key_pem(public_key_pem)
        .map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
    let mut rng = OsRng;
    let padding = Oaep::new::<Sha256>();
    let ciphertext = pub_key.encrypt(&mut rng, padding, plaintext.as_bytes())?;
    Ok(BASE64.encode(ciphertext))
}

pub fn rsa_decrypt_string(
    b64_ciphertext: &str,
    private_key_pem: &str,
) -> Result<String, CryptoError> {
    let priv_key = RsaPrivateKey::from_pkcs8_pem(private_key_pem)
        .map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
    let ciphertext = BASE64.decode(b64_ciphertext.as_bytes())?;
    let padding = Oaep::new::<Sha256>();
    let plaintext = priv_key.decrypt(padding, &ciphertext)?;
    Ok(String::from_utf8(plaintext)?)
}

pub fn rsa_encrypt_bytes(plain_bytes: &[u8], public_key_pem: &str) -> Result<String, CryptoError> {
    let b64_inner = BASE64.encode(plain_bytes);
    rsa_encrypt_string(&b64_inner, public_key_pem)
}

pub fn rsa_decrypt_bytes(
    cipher_bytes: &[u8],
    private_key_pem: &str,
) -> Result<Vec<u8>, CryptoError> {
    let priv_key = RsaPrivateKey::from_pkcs8_pem(private_key_pem)
        .map_err(|e| CryptoError::InvalidKey(e.to_string()))?;
    let padding = Oaep::new::<Sha256>();
    Ok(priv_key.decrypt(padding, cipher_bytes)?)
}

pub fn aes_gcm_encrypt(key: &[u8], iv: &[u8], plaintext: &str) -> Result<String, CryptoError> {
    if iv.len() != 12 {
        return Err(CryptoError::AesGcm);
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::AesGcm)?;
    let nonce = Nonce::from_slice(iv);
    let ciphertext_and_tag = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|_| CryptoError::AesGcm)?;
    Ok(BASE64.encode(ciphertext_and_tag))
}

pub fn aes_gcm_decrypt(
    key: &[u8],
    iv: &[u8],
    b64_ciphertext_and_tag: &str,
) -> Result<String, CryptoError> {
    if iv.len() != 12 {
        return Err(CryptoError::AesGcm);
    }
    let raw = BASE64.decode(b64_ciphertext_and_tag.as_bytes())?;
    if raw.len() < 16 {
        return Err(CryptoError::AesGcm);
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| CryptoError::AesGcm)?;
    let nonce = Nonce::from_slice(iv);
    let plaintext = cipher
        .decrypt(nonce, raw.as_slice())
        .map_err(|_| CryptoError::AesGcm)?;
    Ok(String::from_utf8(plaintext)?)
}

pub fn encrypt_request_with_key(
    plaintext: &str,
    public_key_pem: &str,
) -> Result<Value, CryptoError> {
    let mut key = [0u8; 32];
    let mut iv = [0u8; 12];
    OsRng.fill_bytes(&mut key);
    OsRng.fill_bytes(&mut iv);

    let encrypted_data = aes_gcm_encrypt(&key, &iv, plaintext)?;
    let encrypted_key = rsa_encrypt_bytes(&key, public_key_pem)?;
    let encrypted_iv = rsa_encrypt_bytes(&iv, public_key_pem)?;

    Ok(json!({
        "data": encrypted_data,
        "privateKey": encrypted_key,
        "iv": encrypted_iv,
    }))
}

pub fn encrypt_request(plaintext: &str) -> Result<Value, CryptoError> {
    encrypt_request_with_key(plaintext, PUBLIC_KEY_PEM)
}

pub fn decrypt_response_json(response_json: &str) -> Result<Value, CryptoError> {
    let env: Value = serde_json::from_str(response_json)?;
    let enc_key = env
        .get("privateKey")
        .and_then(Value::as_str)
        .ok_or(CryptoError::MissingField("privateKey"))?;
    let enc_iv = env
        .get("iv")
        .and_then(Value::as_str)
        .ok_or(CryptoError::MissingField("iv"))?;
    let enc_data = env
        .get("data")
        .and_then(Value::as_str)
        .ok_or(CryptoError::MissingField("data"))?;

    let decrypted_key_b64 = rsa_decrypt_string(enc_key, PRIVATE_KEY_PEM)?;
    let decrypted_iv_b64 = rsa_decrypt_string(enc_iv, PRIVATE_KEY_PEM)?;
    let key = BASE64.decode(decrypted_key_b64.as_bytes())?;
    let iv = BASE64.decode(decrypted_iv_b64.as_bytes())?;

    let plaintext = aes_gcm_decrypt(&key, &iv, enc_data)?;
    Ok(serde_json::from_str(&plaintext)?)
}
