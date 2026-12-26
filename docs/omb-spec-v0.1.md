# Open Mountain Beacon (OMB) v0.1 Technical Specification (Draft)

- **Version**: `0.1` (Working Group Draft, live sandbox hub at `https://openmountain.org/beacon`)
- **Code License**: Apache-2.0
- **Data Model**: Blind Post Office — E2EE sealed single-point sightings with 72-hour automatic TTL

> **Notice**: OMB v0.1 is a live interoperable reference draft operated for technical evaluation and partner onboarding. Formal multi-organization governance, FTO/IP review, and safety certification remain ongoing before general stability (`v1.0`).

---

## 1. Core Principles & Boundaries

1. **No location or trajectory broadcast**: A broadcaster transmits only a short-lived rotating ephemeral identifier (`EID`) plus a 2-byte `issuer_id` prefix. It never transmits GPS coordinates or historical trails over BLE.
2. **Single-point observer sighting only**: An observer (another app, hut receiver, or dedicated gateway) creates a single-point sighting `{ lat, lon, accuracyM, observedAtMs, rssi }` at the moment of reception.
3. **Blind Post Office (E2EE)**: Observers encrypt every sighting directly to the target issuer's X25519 public key before uploading to `openmountain.org`. The hub **cannot decrypt** user locations or resolve identities.
4. **Short TTL, no central registry**: Sightings auto-expire after **72 hours** (`expires_at`). There is no centralized hiker directory or global trail archive.
5. **Clear uncertainty semantics**: Clients MUST distinguish `observedAt` (when the BLE packet was received) from `receivedAt` (when the upload arrived), and must never present a sighting as proof of current location, safety, or distress.

---

## 2. BLE Identifiers & Packet Format

| Constant | Value |
| --- | --- |
| OMB v0.1 Service UUID | `4f4d4201-4f4d-4e00-8000-000000000001` |
| OMB v0.1 GATT Characteristic UUID | `4f4d4201-4f4d-4e00-8000-000000000002` |
| Legacy iBeacon Compatibility UUID (IBUKI Profile) | `1571080f-fb18-4dd1-99c0-082cb6cb3d44` |

### 2.1 Standard 12-byte Payload (Service Data & GATT Read)

| Offset | Length | Field | Description |
| --- | --- | --- | --- |
| `0` | 1 B | `version` | `0x01` (OMB v0.1) |
| `1` | 1 B | `flags` | `0x00` default (`0x01` test/sandbox, bit1+ reserved) |
| `2..3` | 2 B | `issuer_id` | Big-endian unsigned 16-bit issuer prefix |
| `4..11` | 8 B | `eid` | 64-bit rotating ephemeral ID (recommended rotation: 15 min) |

### 2.2 Local Name Fallback (iOS Background / Scan Response)

`OMB:<issuer4hex>:<eid16hex>` — e.g. `OMB:0100:0123456789abcdef` (lowercase hex recommended, case-insensitive parse).

### 2.3 Issuer Prefix Allocation

| Range | Purpose |
| --- | --- |
| `0x0000` | Reserved (invalid) |
| `0x0001` | **Public Sandbox** (unauthenticated test POST/Pull enabled) |
| `0x0002`–`0x00ff` | Reserved for working group / testbeds |
| `0x0100` | **IBUKI (OND Inc.)** — first live reference participant |
| `0x0101`–`0xfeff` | Participating apps, hut networks, race timing orgs, hardware vendors |
| `0xff00`–`0xffff` | Local-only experiments (never relayed to the public hub) |

### 2.4 Legacy Fixed-Gateway iBeacon Profile (Example: Major `0xC000..0xFFFF`)

Legacy hardware gateways that only scan standard iBeacon frames cannot read custom GATT characteristics. Issuers MAY map the first 4 bytes of an `eid` (`b0, b1, b2, b3`) deterministically into a dedicated Major range:

```
major = 0xC000 | (((b0 & 0x3F) << 8) | b1)   // 49152..65535 (14 bits)
minor = (b2 << 8) | b3                        // 0..65535     (16 bits)
```

---

## 3. End-to-End Encryption (`omb-x25519-aes256gcm-v1`)

Uses only standard primitives available in Node.js 22+ `node:crypto`, WebCrypto/libsodium, Swift CryptoKit, and Kotlin/Android:

1. Generate an ephemeral X25519 key pair `(ephPriv, ephPub[32])`.
2. Compute shared secret `ss = X25519(ephPriv, issuerPub)`.
3. Build Associated Data: `aad = UTF8("omb-v0.1|" + issuerIdLowerHex4 + "|" + eidLowerHex16)`.
4. Derive symmetric key: `key = HKDF-SHA256(ikm=ss, salt=ephPub[32] || issuerPub[32], info=aad, len=32)`.
5. Generate random 12-byte `nonce`.
6. Encrypt UTF-8 JSON plaintext with `AES-256-GCM(key, nonce, aad)` producing `ciphertext` and 16-byte `tag`.
7. Encode wire blob as Base64: `ephPub(32) || nonce(12) || tag(16) || ciphertext`.

Plaintext JSON schema (`v: 1`):

```json
{
  "v": 1,
  "lat": 35.0262,
  "lon": 135.7985,
  "accuracyM": 12,
  "observedAtMs": 1766740000000,
  "rssi": -72,
  "observerKind": "app"
}
```

---

## 4. Hub HTTP API (`https://openmountain.org`)

| Method | Path | Auth | Description |
| --- | --- | --- | --- |
| `GET` | `/api/v1/omb/issuers` | Public | Directory of active issuers & X25519 public keys (ETag cached) |
| `GET` | `/api/v1/omb/stats` | Public | Anonymous operational stats (active issuers, queued ciphertexts, TTL) |
| `POST` | `/api/v1/omb/sightings` | Bearer (or none for `0001` only) | Submit E2EE-sealed sightings (`{ sightings: [...] }`, max 200/req) |
| `GET` | `/api/v1/omb/issuers/:issuerId/sightings` | Issuer Bearer (or none for `0001`) | Cursor-based pull (`?after=0&limit=200`) returning `{ sightings, nextCursor }` |
| `POST` | `/api/v1/omb/admin/issuers` | Admin Bearer | Register or rotate an issuer's public key |

---

## 5. Public Sandbox (`0001`) Test Keypair

For immediate zero-registration interoperability testing against `https://openmountain.org`:

- `issuerId`: `0001`
- `keyId`: `sandbox-k1`
- `publicKeyB64`: `2dFAcml9VP1lgY5FkP/HjhWTx7kFujXk3eGdP6pQO2I=`
- `privateKeyB64`: `8C/sCzQSy9/+IfC8goUBglIq4vlYPFNYJsh2nuaj0XE=`

*(Do NOT use `0001` for real user location data — anyone can pull and decrypt sandbox messages.)*
