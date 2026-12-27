# Security Policy

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for suspected security vulnerabilities.

Instead, report vulnerabilities privately through one of the following channels:

1. **GitHub Security Advisories** (preferred): Open a private advisory on this repository (`Security` → `Report a vulnerability`).
2. **Email**: Contact the maintainers at `security@openmountain.org`.

Please include:
- A clear description of the vulnerability and affected component (OMS hub API, OMB E2EE relay, SDKs, or privacy protections).
- Steps to reproduce or a minimal proof of concept.
- Potential impact (e.g. location re-identification, E2EE weakening, auth bypass, DoS).

We aim to acknowledge reports within **72 hours** and coordinate disclosure responsibly after a fix is available.

## Scope

In scope:
- **OMB v0.1 cryptography & relay** (`src/omb.rs`, `sdk/swift`, `sdk/kotlin`, `sdk/typescript`): X25519 / HKDF-SHA256 / AES-256-GCM handling, AAD binding, 72-hour TTL expiry, issuer auth isolation.
- **OMS v0.1 privacy invariants**: ensuring zero user/device/activity IDs, 200m endpoint trimming, date coarsening (`YYYY-MM-DD`), and `<=3` samples per cell caps.
- **Hub API & server hardening**: authentication, rate limiting, SSRF guards on federation sync, and resource exhaustion.

Out of scope:
- The intentionally public sandbox keypair for issuer `0001` (`sandbox-k1`), which exists solely for interoperability testing and must never carry real user locations.

## Supported Versions

| Version | Supported |
| --- | --- |
| `main` / `0.1.x` | Yes |
