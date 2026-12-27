# Open Mountain Network

Neutral, open-source hub, SDKs, and specifications for living mountain safety layers:

- **Open Mountain Signal (OMS v0.1)** — Real-world mountain cellular reception mesh (`0.0001°`, ~11m × 9m) published under **CC BY 4.0** (credit: `© Open Mountain Signal`, short: `© OMS`), with pre-aggregated ZXY zoom pyramid tiles (`z2` / `z5` / `z8` / `z11` / `z13+`) in both styled Retina `.png` and lean point-only `.mvt` formats.
- **Open Mountain Beacon (OMB v0.1)** — Off-grid BLE encounter relay ("Blind Post Office") using 15-minute rotating ephemeral IDs and X25519 / AES-256-GCM end-to-end encryption (`omb-x25519-aes256gcm-v1`, 72h auto-expiry).
- Static trail geometry belongs in **OpenStreetMap (OSM)**.

## Developer Quickstart (3-Level Adoption)

Full guide: **https://openmountain.org/developers**

1. **Level 1 (5 min · No Auth)** — Overlay OMS ZXY tiles (`/api/v1/oms/tiles/{z}/{x}/{y}.geojson`) in MapLibre GL JS or Leaflet using [`examples/web/`](./examples/web).
2. **Level 2 (30 min · API Key)** — Push anonymized `0.0001°` cell deltas (`200m` endpoint trim, max `3/cell`).
3. **Level 3 (OMB v0.1 · E2EE)** — Seal/relay sightings with zero-dependency implementations verified against [`docs/test-vectors/omb-v0.1.json`](./docs/test-vectors/omb-v0.1.json).

### Packages & Drop-Ins

| Platform | Location | Install / Use |
| --- | --- | --- |
| **iOS / macOS (SwiftPM)** | [`Package.swift`](./Package.swift) / [`sdk/swift`](./sdk/swift) | Xcode → Add Package: `https://github.com/ondinc/open-mountain` (`OpenMountainKit`) |
| **Android / Kotlin** | [`sdk/kotlin`](./sdk/kotlin) | Copy `OmbPacket.kt`, `OmbCrypto.kt`, `OmsGrid.kt` |
| **TypeScript / Node.js 22+** | [`sdk/typescript`](./sdk/typescript) | Copy `open-mountain.ts` (`node sdk/typescript/verify-vectors.mjs`) |
| **React Native / Expo** | [`packages/oms-expo-signal`](./packages/oms-expo-signal) | `READ_PHONE_STATE`-free Android/iOS cellular capture |
| **Web (MapLibre / Leaflet)** | [`examples/web`](./examples/web) | Copy-paste HTML overlays |

### Machine-Readable Contracts

- OpenAPI 3.1.0: [`docs/openapi.yaml`](./docs/openapi.yaml) (`https://openmountain.org/openapi.yaml`)
- Shared Conformance Vectors: [`docs/test-vectors/omb-v0.1.json`](./docs/test-vectors/omb-v0.1.json) (`https://openmountain.org/test-vectors/omb-v0.1.json`)

## Hub Architecture (v0.2 — Rust + PostgreSQL 17 / SQLite)

- **Runtime**: Single-binary Rust (`Tokio` + `Axum` + `sqlx`)
- **Storage**: Dual backend — **PostgreSQL 17** (`DATABASE_URL=postgresql://...`) for stateless multi-replica production deployments, or **SQLite** (`OMS_DB_PATH`) for zero-config self-hosting
- **Write throughput**: Group-commit MPSC write batchers coalescing concurrent OMS cell updates and OMB sighting submissions into bulk transactions
- **Read throughput**: Pre-aggregated ZXY tile rollups (`/api/v1/oms/tiles/{z}/{x}/{y}.geojson|.json`), bounded LRU response cache with `ETag` (`304`) & pre-compressed `gzip`, SQL-level stats aggregation, and constant-memory streaming NDJSON exports (`?stream=1`)

## Local Verification

```bash
swift test
node sdk/typescript/verify-vectors.mjs
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

## Licenses

- Hub source code, SDKs, and Expo module: **Apache-2.0** (`LICENSE`)
- Aggregated OMS data: **CC BY 4.0** (`DATA-LICENSE`, credit: `© Open Mountain Signal`, short: `© OMS`)
