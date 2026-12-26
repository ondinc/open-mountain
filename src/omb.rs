use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce, Tag};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, Utc};
use hkdf::Hkdf;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{EphemeralSecret, PublicKey, StaticSecret};

pub const OMB_SPEC_VERSION: &str = "0.1";
pub const OMB_SERVICE_UUID: &str = "4f4d4201-4f4d-4e00-8000-000000000001";
pub const OMB_CHAR_UUID: &str = "4f4d4201-4f4d-4e00-8000-000000000002";
pub const OMB_LEGACY_IBUKI_IBEACON_UUID: &str = "1571080f-fb18-4dd1-99c0-082cb6cb3d44";
pub const OMB_ENC_SCHEME: &str = "omb-x25519-aes256gcm-v1";
pub const OMB_DEFAULT_TTL_HOURS: i64 = 72;
pub const OMB_MAX_SIGHTINGS_PER_REQUEST: usize = 200;
pub const OMB_MIN_SEALED_BYTES: usize = 60; // ephPub(32) + nonce(12) + tag(16)
pub const OMB_MAX_SEALED_BYTES: usize = 2048;

pub const OMB_SANDBOX_ISSUER_ID: &str = "0001";
pub const OMB_SANDBOX_KEY_ID: &str = "sandbox-k1";
/// Intentionally public test-only X25519 keypair for issuer 0001 (Open Mountain Sandbox).
/// NEVER use this keypair for real hiker locations.
pub const OMB_SANDBOX_PUBLIC_KEY_B64: &str = "2dFAcml9VP1lgY5FkP/HjhWTx7kFujXk3eGdP6pQO2I=";
pub const OMB_SANDBOX_PRIVATE_KEY_B64: &str = "8C/sCzQSy9/+IfC8goUBglIq4vlYPFNYJsh2nuaj0XE=";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OmbPlaintextPayload {
    pub v: u8,
    pub lat: f64,
    pub lon: f64,
    #[serde(rename = "accuracyM", skip_serializing_if = "Option::is_none")]
    pub accuracy_m: Option<f64>,
    #[serde(rename = "observedAtMs")]
    pub observed_at_ms: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rssi: Option<f64>,
    #[serde(rename = "observerKind", skip_serializing_if = "Option::is_none")]
    pub observer_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicOmbIssuer {
    #[serde(rename = "issuerId")]
    pub issuer_id: String,
    pub name: String,
    #[serde(rename = "websiteUrl")]
    pub website_url: Option<String>,
    #[serde(rename = "keyId")]
    pub key_id: String,
    #[serde(rename = "publicKeyB64")]
    pub public_key_b64: String,
    #[serde(rename = "encScheme")]
    pub enc_scheme: String,
    #[serde(rename = "isSandbox")]
    pub is_sandbox: bool,
    pub status: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
}

#[derive(Debug, Clone)]
pub struct OmbIssuerRecord {
    pub issuer_id: String,
    pub name: String,
    pub key_id: String,
    pub public_key_b64: String,
    pub enc_scheme: String,
    pub api_key_hash: Option<String>,
    pub is_sandbox: bool,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OmbSightingInput {
    #[serde(rename = "issuerId")]
    pub issuer_id: String,
    #[serde(rename = "eidHex")]
    pub eid_hex: String,
    #[serde(rename = "keyId")]
    pub key_id: Option<String>,
    #[serde(rename = "encScheme")]
    pub enc_scheme: Option<String>,
    #[serde(rename = "sealedB64")]
    pub sealed_b64: String,
    #[serde(rename = "observedBucket")]
    pub observed_bucket: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OmbSightingRow {
    pub seq: i64,
    #[serde(rename = "issuerId")]
    pub issuer_id: String,
    #[serde(rename = "eidHex")]
    pub eid_hex: String,
    #[serde(rename = "reporterSourceId")]
    pub reporter_source_id: String,
    #[serde(rename = "encScheme")]
    pub enc_scheme: String,
    #[serde(rename = "keyId")]
    pub key_id: String,
    #[serde(rename = "sealedB64")]
    pub sealed_b64: String,
    #[serde(rename = "observedBucket")]
    pub observed_bucket: String,
    #[serde(rename = "receivedAt")]
    pub received_at: String,
    #[serde(rename = "expiresAt")]
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct OmbStats {
    #[serde(rename = "specVersion")]
    pub spec_version: &'static str,
    #[serde(rename = "encScheme")]
    pub enc_scheme: &'static str,
    #[serde(rename = "ttlHours")]
    pub ttl_hours: i64,
    #[serde(rename = "activeIssuers")]
    pub active_issuers: i64,
    #[serde(rename = "sandboxEnabled")]
    pub sandbox_enabled: bool,
    #[serde(rename = "queuedSightings")]
    pub queued_sightings: i64,
    #[serde(rename = "lastReceivedAt")]
    pub last_received_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ValidatedOmbSighting {
    pub issuer_id: String,
    pub eid_hex: String,
    pub reporter_source_id: String,
    pub enc_scheme: String,
    pub key_id: String,
    pub sealed_b64: String,
    pub observed_bucket: String,
    pub dedupe_hash: String,
    pub received_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct OmbIngestResult {
    pub accepted: usize,
    pub deduped: usize,
    pub rejected: usize,
    pub reasons: Vec<String>,
}

pub fn normalize_issuer_id(raw: Option<&str>) -> Option<String> {
    let cleaned = raw?.trim().to_lowercase();
    let cleaned = cleaned.strip_prefix("0x").unwrap_or(&cleaned);
    if cleaned.len() != 4 || !cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let num = u16::from_str_radix(cleaned, 16).ok()?;
    if !(0x0001..=0xfeff).contains(&num) {
        return None;
    }
    Some(cleaned.to_string())
}

pub fn normalize_eid_hex(raw: Option<&str>) -> Option<String> {
    let cleaned = raw?.trim().to_lowercase();
    if cleaned.len() == 16 && cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(cleaned);
    }
    if cleaned.len() == 12 {
        let bytes = cleaned.as_bytes();
        if &bytes[..3] == b"ib:"
            && bytes[7] == b':'
            && bytes[3..7].iter().all(|b| b.is_ascii_hexdigit())
            && bytes[8..12].iter().all(|b| b.is_ascii_hexdigit())
        {
            return Some(cleaned);
        }
    }
    None
}

pub fn decode_raw_x25519_key(b64: &str) -> Option<[u8; 32]> {
    let bytes = B64.decode(b64.trim()).ok()?;
    if bytes.len() != 32 {
        return None;
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Some(out)
}

pub fn is_valid_raw_x25519_key_b64(b64: Option<&str>) -> bool {
    b64.and_then(decode_raw_x25519_key).is_some()
}

pub fn build_omb_aad(issuer_id_hex: &str, eid_hex: &str) -> Vec<u8> {
    format!(
        "omb-v0.1|{}|{}",
        issuer_id_hex.to_lowercase(),
        eid_hex.to_lowercase()
    )
    .into_bytes()
}

pub fn derive_kyocera_app_ibeacon(eid_hex: &str) -> Option<(u16, u16, String, String)> {
    let cleaned = eid_hex.trim().to_lowercase();
    if cleaned.len() != 16 || !cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let b0 = u8::from_str_radix(&cleaned[0..2], 16).ok()?;
    let b1 = u8::from_str_radix(&cleaned[2..4], 16).ok()?;
    let b2 = u8::from_str_radix(&cleaned[4..6], 16).ok()?;
    let b3 = u8::from_str_radix(&cleaned[6..8], 16).ok()?;
    let major = 0xc000u16 | ((((b0 & 0x3f) as u16) << 8) | (b1 as u16));
    let minor = ((b2 as u16) << 8) | (b3 as u16);
    Some((major, minor, format!("{major:04X}"), format!("{minor:04X}")))
}

/// Wire format MUST match Node.js `omb.ts`:
/// `sealed = ephPub(32) || nonce(12) || tag(16) || ciphertext`
pub fn encrypt_omb_sighting(
    issuer_id: &str,
    eid_hex: &str,
    recipient_public_key_b64: &str,
    payload: &OmbPlaintextPayload,
) -> Result<String, String> {
    let issuer_id = normalize_issuer_id(Some(issuer_id))
        .ok_or_else(|| "Invalid issuerId".to_string())?;
    let eid_hex = normalize_eid_hex(Some(eid_hex)).ok_or_else(|| "Invalid eidHex".to_string())?;
    let recipient_pub_raw = decode_raw_x25519_key(recipient_public_key_b64)
        .ok_or_else(|| "recipientPublicKeyB64 must decode to 32 bytes".to_string())?;

    let recipient_pub = PublicKey::from(recipient_pub_raw);
    let eph_priv = EphemeralSecret::random_from_rng(rand::rngs::OsRng);
    let eph_pub = PublicKey::from(&eph_priv);
    let eph_pub_raw = eph_pub.to_bytes();
    let ss = eph_priv.diffie_hellman(&recipient_pub);

    let aad = build_omb_aad(&issuer_id, &eid_hex);
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(&eph_pub_raw);
    salt[32..].copy_from_slice(&recipient_pub_raw);
    let hk = Hkdf::<Sha256>::new(Some(&salt), ss.as_bytes());
    let mut key = [0u8; 32];
    hk.expand(&aad, &mut key)
        .map_err(|_| "HKDF expansion failed".to_string())?;

    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| "AES key error".to_string())?;
    let mut nonce_bytes = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let mut buffer =
        serde_json::to_vec(payload).map_err(|e| format!("Serialize payload failed: {e}"))?;
    let tag = cipher
        .encrypt_in_place_detached(nonce, &aad, &mut buffer)
        .map_err(|_| "AES-GCM encrypt failed".to_string())?;

    let mut out = Vec::with_capacity(32 + 12 + 16 + buffer.len());
    out.extend_from_slice(&eph_pub_raw);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(tag.as_slice());
    out.extend_from_slice(&buffer);
    Ok(B64.encode(out))
}

pub fn decrypt_omb_sighting(
    issuer_id: &str,
    eid_hex: &str,
    recipient_private_key_b64: &str,
    recipient_public_key_b64: &str,
    sealed_b64: &str,
) -> Result<OmbPlaintextPayload, String> {
    let issuer_id = normalize_issuer_id(Some(issuer_id))
        .ok_or_else(|| "Invalid issuerId".to_string())?;
    let eid_hex = normalize_eid_hex(Some(eid_hex)).ok_or_else(|| "Invalid eidHex".to_string())?;
    let blob = B64
        .decode(sealed_b64.trim())
        .map_err(|_| "Invalid base64 sealed payload".to_string())?;
    if blob.len() < OMB_MIN_SEALED_BYTES || blob.len() > OMB_MAX_SEALED_BYTES {
        return Err("Invalid sealed payload length".to_string());
    }

    let mut eph_pub_raw = [0u8; 32];
    eph_pub_raw.copy_from_slice(&blob[0..32]);
    let nonce = Nonce::from_slice(&blob[32..44]);
    let tag = Tag::from_slice(&blob[44..60]);
    let mut ciphertext = blob[60..].to_vec();

    let recipient_priv_raw = decode_raw_x25519_key(recipient_private_key_b64)
        .ok_or_else(|| "recipientPrivateKeyB64 must decode to 32 bytes".to_string())?;
    let recipient_pub_raw = decode_raw_x25519_key(recipient_public_key_b64)
        .ok_or_else(|| "recipientPublicKeyB64 must decode to 32 bytes".to_string())?;

    let recipient_priv = StaticSecret::from(recipient_priv_raw);
    let eph_pub = PublicKey::from(eph_pub_raw);
    let ss = recipient_priv.diffie_hellman(&eph_pub);

    let aad = build_omb_aad(&issuer_id, &eid_hex);
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(&eph_pub_raw);
    salt[32..].copy_from_slice(&recipient_pub_raw);
    let hk = Hkdf::<Sha256>::new(Some(&salt), ss.as_bytes());
    let mut key = [0u8; 32];
    hk.expand(&aad, &mut key)
        .map_err(|_| "HKDF expansion failed".to_string())?;

    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| "AES key error".to_string())?;
    cipher
        .decrypt_in_place_detached(nonce, &aad, &mut ciphertext, tag)
        .map_err(|_| "AES-GCM authentication failed".to_string())?;

    serde_json::from_slice(&ciphertext).map_err(|e| format!("Invalid decrypted JSON: {e}"))
}

pub fn round_to_15min_iso(raw: Option<&str>) -> String {
    let ms = raw
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| Utc::now().timestamp_millis());
    let bucket_ms = ms.div_euclid(900_000) * 900_000;
    DateTime::<Utc>::from_timestamp_millis(bucket_ms)
        .unwrap_or_else(Utc::now)
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn decode_sealed_len(b64: &str) -> Option<usize> {
    B64.decode(b64.trim()).ok().map(|b| b.len())
}
