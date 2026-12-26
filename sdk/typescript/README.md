# Open Mountain TypeScript Drop-In (`sdk/typescript`)

Zero-dependency single-file client for Node.js 22+ covering:
- **OMS v0.1**: `quantizeOmsGrid`, `fetchOmsTile`, `pushOmsCells`
- **OMB v0.1**: `encodeOmbBlePayload`, `decodeOmbBlePayload`, `deriveKyoceraIBeacon`, `encryptOmbSighting`, `decryptOmbSighting`, `fetchOmbIssuers`, `submitOmbSightings`

Copy `open-mountain.ts` directly into your project or run the conformance check:

```bash
node sdk/typescript/verify-vectors.mjs
```
