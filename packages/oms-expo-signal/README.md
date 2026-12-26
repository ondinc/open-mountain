# `@openmountain/oms-expo-signal`

Brand-neutral Expo / React Native local module for collecting anonymous **Open Mountain Signal (OMS)** cellular reachability and signal strength samples.

- **Android**: Uses `TelephonyManager` / `CellInfo` + `ConnectivityManager` (**no `READ_PHONE_STATE` required**) to read carrier MCC/MNC, radio (`5g` / `lte` / `3g` / `none`), signal level (`0..4`), and `dBm` (`-140..-44`).
- **iOS**: Uses Apple's public `Network.NWPathMonitor` API only (iOS does not expose carrier name or raw dBm to third-party apps; let users optionally select their carrier).
- **License**: Apache-2.0 (code) / CC0-1.0 (recommended for aggregated signal datasets).

## Usage

Copy `packages/oms-expo-signal` into your Expo app's `modules/` directory and run a native prebuild/dev-client build.

```ts
import { requireOptionalNativeModule } from 'expo-modules-core';

export type OmsSignalSnapshot = {
  platform: 'ios' | 'android';
  reachable: boolean;
  isCellular: boolean;
  isWifi: boolean;
  carrier: 'docomo' | 'au' | 'softbank' | 'rakuten' | 'unknown' | null;
  radio: '5g' | 'lte' | '3g' | 'none' | 'unknown';
  dbm: number | null;
  level: number | null;
};

const nativeMod = requireOptionalNativeModule<{
  getSnapshotAsync: () => Promise<OmsSignalSnapshot>;
}>('OmsCellSignal');

export async function readSignalSnapshot() {
  if (!nativeMod) return null;
  return nativeMod.getSnapshotAsync();
}
```

### Privacy Recommendations
- Skip Wi-Fi-only connections when building cellular reception maps.
- Trim samples within 200m of hike start/end points before submitting.
- Submit batches to `POST https://openmountain.org/api/v1/signal/ingest` (or your self-hosted OMS hub).
