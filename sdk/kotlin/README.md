# Open Mountain Kotlin / Android Drop-In (`sdk/kotlin`)

Copy the 3 zero-dependency Kotlin files under `src/main/kotlin/org/openmountain/sdk/` directly into your Android (API 33+ / JDK 17+ native X25519; or add BouncyCastle/Tink on older API levels) or JVM project:

- `OmbPacket.kt`: Service/Characteristic UUIDs, 12-byte BLE packet encode/decode, `OMB:` LocalName parser, and Kyocera iBeacon (`0xC000..0xFFFF`) mapping.
- `OmbCrypto.kt`: `omb-x25519-aes256gcm-v1` E2EE seal/open matching exact wire layout `ephPub(32) || nonce(12) || tag(16) || ciphertext`.
- `OmsGrid.kt`: `0.0001°` grid quantization, Haversine distance, 200m endpoint trim, and max 3 samples/cell aggregation.

> **Android note**: For Expo / React Native or `READ_PHONE_STATE`-free `TelephonyManager` cellular telemetry collection, see [`packages/oms-expo-signal`](../../packages/oms-expo-signal).

Validate any implementation against the official shared vectors at `docs/test-vectors/omb-v0.1.json`.
