# Contributing to Open Mountain Network

Thank you for helping build open, neutral mountain safety infrastructure!

## Core Principles

1. **Neutrality**: The hub server, wire specs, and SDKs must not privilege any single vendor, app, or hosting provider. Provider-specific configuration belongs in environment variables (`OMS_SEED_SOURCES_JSON`, `OMB_SEED_ISSUERS_JSON`, `DATABASE_CA_PEM`).
2. **Privacy First**:
   - **OMS v0.1** aggregates never store user IDs, device IDs, or exact timestamps. Maintain 200m start/end trimming, `0.0001°` cell quantization, `YYYY-MM-DD` date coarsening, and `<=3` samples/cell caps.
   - **OMB v0.1** sightings are end-to-end encrypted (`omb-x25519-aes256gcm-v1`), un-decryptable by the hub, and auto-expired after 72 hours.
3. **Cross-Language Conformance**: Any change to wire formats, grid quantization, or crypto must update [`docs/test-vectors/omb-v0.1.json`](docs/test-vectors/omb-v0.1.json) and pass across Rust, TypeScript, Swift, and Kotlin.

## Local Development & Verification

### Rust Hub & TypeScript SDK

```bash
node sdk/typescript/verify-vectors.mjs
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

### PostgreSQL 17 Integration Test

```bash
export TEST_DATABASE_URL="postgresql://postgres:postgres@127.0.0.1:5432/oms_test"
cargo test --test hub_integration test_postgres_end_to_end_when_configured -- --nocapture
```

### Swift SDK (macOS / Linux Swift 5.9+)

```bash
swift test
```

### Kotlin SDK (JDK 17+ / Gradle 8+)

```bash
gradle -p sdk/kotlin test
```

## Pull Request Checklist

- Keep changes minimal and focused.
- Run all relevant checks above with zero warnings.
- Update `docs/openapi.yaml` and specs if an API contract changes.
- Ensure no secrets, private keys, or vendor-only identifiers are committed.
- All code contributions are licensed under **Apache-2.0**.
