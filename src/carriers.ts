export type CarrierRegionId =
  | 'jp'
  | 'north-america'
  | 'europe'
  | 'oceania'
  | 'asia';

export type CarrierEntry = {
  code: string;
  label: string;
  region: CarrierRegionId;
  country: string;
  mccMncs: string[];
  aliases: string[];
};

export type CarrierGroup = {
  id: CarrierRegionId;
  labelJa: string;
  labelEn: string;
  carriers: CarrierEntry[];
};

export const GLOBAL_CARRIERS: CarrierEntry[] = [
  // Japan (backward-compatible legacy slugs preserved verbatim)
  {
    code: 'docomo',
    label: 'NTT docomo',
    region: 'jp',
    country: 'JP',
    mccMncs: ['44010'],
    aliases: ['docomo', 'ntt', 'ahamo', 'iijmio', 'ocn', 'ドコモ'],
  },
  {
    code: 'au',
    label: 'au (KDDI)',
    region: 'jp',
    country: 'JP',
    mccMncs: ['44050', '44051', '44052', '44053', '44054'],
    aliases: ['au', 'kddi', 'povo', 'uq'],
  },
  {
    code: 'softbank',
    label: 'SoftBank',
    region: 'jp',
    country: 'JP',
    mccMncs: ['44020', '44021'],
    aliases: ['softbank', 'ymobile', 'y!mobile', 'linemo', 'ソフトバンク', 'ワイモバイル'],
  },
  {
    code: 'rakuten',
    label: 'Rakuten Mobile',
    region: 'jp',
    country: 'JP',
    mccMncs: ['44011'],
    aliases: ['rakuten', '楽天'],
  },

  // North America
  {
    code: 'us-verizon',
    label: 'Verizon (US)',
    region: 'north-america',
    country: 'US',
    mccMncs: ['311480', '310004', '310012'],
    aliases: ['verizon', 'vzw'],
  },
  {
    code: 'us-att',
    label: 'AT&T (US)',
    region: 'north-america',
    country: 'US',
    mccMncs: ['310410', '310070', '310150', '310170', '310560', '310680'],
    aliases: ['at&t', 'att', 'firstnet'],
  },
  {
    code: 'us-tmobile',
    label: 'T-Mobile (US)',
    region: 'north-america',
    country: 'US',
    mccMncs: ['310260', '310240', '310310'],
    aliases: ['tmobile', 't-mobile'],
  },
  {
    code: 'ca-telus',
    label: 'TELUS (CA)',
    region: 'north-america',
    country: 'CA',
    mccMncs: ['302220', '302221'],
    aliases: ['telus', 'koodo'],
  },
  {
    code: 'ca-bell',
    label: 'Bell (CA)',
    region: 'north-america',
    country: 'CA',
    mccMncs: ['302610', '302640'],
    aliases: ['bellmobility', 'bellca'],
  },
  {
    code: 'ca-rogers',
    label: 'Rogers (CA)',
    region: 'north-america',
    country: 'CA',
    mccMncs: ['302720'],
    aliases: ['rogers', 'fido'],
  },

  // Europe / Alps
  {
    code: 'ch-swisscom',
    label: 'Swisscom (CH)',
    region: 'europe',
    country: 'CH',
    mccMncs: ['22801'],
    aliases: ['swisscom'],
  },
  {
    code: 'ch-sunrise',
    label: 'Sunrise (CH)',
    region: 'europe',
    country: 'CH',
    mccMncs: ['22802'],
    aliases: ['sunrise'],
  },
  {
    code: 'ch-salt',
    label: 'Salt (CH)',
    region: 'europe',
    country: 'CH',
    mccMncs: ['22803'],
    aliases: ['saltmobile', 'saltch'],
  },
  {
    code: 'fr-orange',
    label: 'Orange (FR)',
    region: 'europe',
    country: 'FR',
    mccMncs: ['20801', '20802'],
    aliases: ['orangefr', 'orangef'],
  },
  {
    code: 'fr-sfr',
    label: 'SFR (FR)',
    region: 'europe',
    country: 'FR',
    mccMncs: ['20810', '20811'],
    aliases: ['sfr'],
  },
  {
    code: 'fr-bouygues',
    label: 'Bouygues (FR)',
    region: 'europe',
    country: 'FR',
    mccMncs: ['20820', '20821'],
    aliases: ['bouygues'],
  },
  {
    code: 'fr-free',
    label: 'Free Mobile (FR)',
    region: 'europe',
    country: 'FR',
    mccMncs: ['20815'],
    aliases: ['freemobile'],
  },
  {
    code: 'it-tim',
    label: 'TIM (IT)',
    region: 'europe',
    country: 'IT',
    mccMncs: ['22201'],
    aliases: ['timit', 'telecomitalia'],
  },
  {
    code: 'it-vodafone',
    label: 'Vodafone (IT)',
    region: 'europe',
    country: 'IT',
    mccMncs: ['22210'],
    aliases: ['vodafoneit'],
  },
  {
    code: 'it-windtre',
    label: 'WINDTRE (IT)',
    region: 'europe',
    country: 'IT',
    mccMncs: ['22288', '22299'],
    aliases: ['windtre'],
  },
  {
    code: 'it-iliad',
    label: 'Iliad (IT)',
    region: 'europe',
    country: 'IT',
    mccMncs: ['22250'],
    aliases: ['iliad'],
  },
  {
    code: 'at-a1',
    label: 'A1 (AT)',
    region: 'europe',
    country: 'AT',
    mccMncs: ['23201'],
    aliases: ['a1telekom', 'a1at'],
  },
  {
    code: 'at-magenta',
    label: 'Magenta (AT)',
    region: 'europe',
    country: 'AT',
    mccMncs: ['23203'],
    aliases: ['magentaat', 'tmobileat'],
  },
  {
    code: 'at-drei',
    label: 'Drei (AT)',
    region: 'europe',
    country: 'AT',
    mccMncs: ['23205', '23210'],
    aliases: ['dreiat', 'hutchisonat'],
  },
  {
    code: 'de-telekom',
    label: 'Telekom (DE)',
    region: 'europe',
    country: 'DE',
    mccMncs: ['26201'],
    aliases: ['telekomde', 'deutschetelekom'],
  },
  {
    code: 'de-vodafone',
    label: 'Vodafone (DE)',
    region: 'europe',
    country: 'DE',
    mccMncs: ['26202'],
    aliases: ['vodafonede'],
  },
  {
    code: 'de-o2',
    label: 'O2 (DE)',
    region: 'europe',
    country: 'DE',
    mccMncs: ['26203', '26207'],
    aliases: ['o2de', 'telefonicade'],
  },
  {
    code: 'gb-ee',
    label: 'EE (UK)',
    region: 'europe',
    country: 'GB',
    mccMncs: ['23430', '23433'],
    aliases: ['eeuk', 'everythingeverywhere'],
  },
  {
    code: 'gb-o2',
    label: 'O2 (UK)',
    region: 'europe',
    country: 'GB',
    mccMncs: ['23410'],
    aliases: ['o2uk'],
  },
  {
    code: 'gb-vodafone',
    label: 'Vodafone (UK)',
    region: 'europe',
    country: 'GB',
    mccMncs: ['23415'],
    aliases: ['vodafoneuk'],
  },
  {
    code: 'gb-three',
    label: 'Three (UK)',
    region: 'europe',
    country: 'GB',
    mccMncs: ['23420'],
    aliases: ['threeuk'],
  },
  {
    code: 'es-movistar',
    label: 'Movistar (ES)',
    region: 'europe',
    country: 'ES',
    mccMncs: ['21407'],
    aliases: ['movistar'],
  },
  {
    code: 'es-orange',
    label: 'Orange (ES)',
    region: 'europe',
    country: 'ES',
    mccMncs: ['21403'],
    aliases: ['orangees'],
  },
  {
    code: 'es-vodafone',
    label: 'Vodafone (ES)',
    region: 'europe',
    country: 'ES',
    mccMncs: ['21401'],
    aliases: ['vodafonees'],
  },
  {
    code: 'no-telenor',
    label: 'Telenor (NO)',
    region: 'europe',
    country: 'NO',
    mccMncs: ['24201'],
    aliases: ['telenor'],
  },
  {
    code: 'no-telia',
    label: 'Telia (NO)',
    region: 'europe',
    country: 'NO',
    mccMncs: ['24202'],
    aliases: ['teliano'],
  },

  // Oceania
  {
    code: 'au-telstra',
    label: 'Telstra (AU)',
    region: 'oceania',
    country: 'AU',
    mccMncs: ['50501'],
    aliases: ['telstra'],
  },
  {
    code: 'au-optus',
    label: 'Optus (AU)',
    region: 'oceania',
    country: 'AU',
    mccMncs: ['50502'],
    aliases: ['optus'],
  },
  {
    code: 'au-vodafone',
    label: 'Vodafone (AU)',
    region: 'oceania',
    country: 'AU',
    mccMncs: ['50503'],
    aliases: ['vodafoneau'],
  },
  {
    code: 'nz-spark',
    label: 'Spark (NZ)',
    region: 'oceania',
    country: 'NZ',
    mccMncs: ['53005'],
    aliases: ['sparknz'],
  },
  {
    code: 'nz-one',
    label: 'One NZ (NZ)',
    region: 'oceania',
    country: 'NZ',
    mccMncs: ['53001'],
    aliases: ['onenz', 'vodafonenz'],
  },
  {
    code: 'nz-2degrees',
    label: '2degrees (NZ)',
    region: 'oceania',
    country: 'NZ',
    mccMncs: ['53024'],
    aliases: ['2degrees'],
  },

  // Asia (Outside Japan)
  {
    code: 'kr-skt',
    label: 'SK Telecom (KR)',
    region: 'asia',
    country: 'KR',
    mccMncs: ['45005'],
    aliases: ['sktelecom', 'skt'],
  },
  {
    code: 'kr-kt',
    label: 'KT (KR)',
    region: 'asia',
    country: 'KR',
    mccMncs: ['45008'],
    aliases: ['ktolleh', 'ktcorp'],
  },
  {
    code: 'kr-lgu',
    label: 'LG U+ (KR)',
    region: 'asia',
    country: 'KR',
    mccMncs: ['45006'],
    aliases: ['lguplus', 'lgu+'],
  },
  {
    code: 'tw-cht',
    label: 'Chunghwa Telecom (TW)',
    region: 'asia',
    country: 'TW',
    mccMncs: ['46692'],
    aliases: ['chunghwa'],
  },
  {
    code: 'tw-taiwanmobile',
    label: 'Taiwan Mobile (TW)',
    region: 'asia',
    country: 'TW',
    mccMncs: ['46697'],
    aliases: ['taiwanmobile'],
  },
  {
    code: 'tw-fet',
    label: 'Far EasTone (TW)',
    region: 'asia',
    country: 'TW',
    mccMncs: ['46601'],
    aliases: ['fareastone'],
  },
  {
    code: 'np-ntc',
    label: 'Nepal Telecom (NP)',
    region: 'asia',
    country: 'NP',
    mccMncs: ['42901'],
    aliases: ['nepaltelecom', 'ntcnp', 'namaste'],
  },
  {
    code: 'np-ncell',
    label: 'Ncell (NP)',
    region: 'asia',
    country: 'NP',
    mccMncs: ['42902'],
    aliases: ['ncell'],
  },
];

const REGION_META: Array<{ id: CarrierRegionId; labelJa: string; labelEn: string }> = [
  { id: 'jp', labelJa: '日本', labelEn: 'Japan' },
  { id: 'europe', labelJa: 'ヨーロッパ・アルプス', labelEn: 'Europe / Alps' },
  { id: 'north-america', labelJa: '北米', labelEn: 'North America' },
  { id: 'asia', labelJa: 'アジア（ヒマラヤ・台湾・韓国）', labelEn: 'Asia (Himalaya / TW / KR)' },
  { id: 'oceania', labelJa: 'オセアニア', labelEn: 'Oceania' },
];

export const CARRIER_GROUPS: CarrierGroup[] = REGION_META.map((meta) => ({
  ...meta,
  carriers: GLOBAL_CARRIERS.filter((c) => c.region === meta.id),
}));

const CODE_TO_ENTRY = new Map<string, CarrierEntry>();
const MCCMNC_TO_CODE = new Map<string, string>();
const EXACT_ALIASES = new Map<string, string>();
const SUBSTRING_ALIASES: Array<{ alias: string; code: string }> = [];

function compactAlias(value: string): string {
  return value.trim().toLowerCase().replace(/[\s_-]+/g, '');
}

for (const entry of GLOBAL_CARRIERS) {
  CODE_TO_ENTRY.set(entry.code, entry);
  for (const mccMnc of entry.mccMncs) {
    MCCMNC_TO_CODE.set(mccMnc, entry.code);
  }
  for (const rawAlias of entry.aliases) {
    const alias = compactAlias(rawAlias);
    if (!alias) continue;
    EXACT_ALIASES.set(alias, entry.code);
    // Only distinctive aliases (length >= 4, or non-ASCII like ドコモ / 楽天) are safe for substring matching.
    // Short tokens like "au", "att", "vzw", "sfr", "skt", "ee", "uq" require exact match to avoid collisions (e.g. "austria" != "au").
    const isNonAscii = /[^\x00-\x7F]/.test(alias);
    if (alias.length >= 4 || (isNonAscii && alias.length >= 2)) {
      SUBSTRING_ALIASES.push({ alias, code: entry.code });
    }
  }
}

SUBSTRING_ALIASES.sort((a, b) => b.alias.length - a.alias.length);

const CUSTOM_REGION_SLUG_RE = /^[a-z]{2}-[a-z0-9]{2,24}$/;
const MCCMNC_PREFIX_RE = /^mccmnc:(\d{5,6})$/;
const MCCMNC_RAW_RE = /^(\d{3})[-\s]?(\d{2,3})$/;

export function normalizeCarrier(raw: unknown): string {
  if (typeof raw !== 'string') return 'unknown';
  const trimmed = raw.trim().toLowerCase();
  if (!trimmed || trimmed === 'unknown') return 'unknown';

  // 1. Canonical catalog code (e.g. "docomo", "ch-swisscom", "us-verizon")
  if (CODE_TO_ENTRY.has(trimmed)) {
    return trimmed;
  }

  // 2. Universal ITU E.212 MCC/MNC ("mccmnc:73001", "228-01", "311480", "44010")
  const prefMatch = MCCMNC_PREFIX_RE.exec(trimmed);
  if (prefMatch?.[1]) {
    const digits = prefMatch[1];
    return MCCMNC_TO_CODE.get(digits) ?? `mccmnc:${digits}`;
  }

  const rawCodeMatch = MCCMNC_RAW_RE.exec(trimmed);
  if (rawCodeMatch?.[1] && rawCodeMatch[2]) {
    const digits = `${rawCodeMatch[1]}${rawCodeMatch[2]}`;
    return MCCMNC_TO_CODE.get(digits) ?? `mccmnc:${digits}`;
  }

  // 3. Valid custom regional slug (e.g. "cl-entel", "ar-personal", "pe-claro")
  if (CUSTOM_REGION_SLUG_RE.test(trimmed)) {
    return trimmed;
  }

  // 4. Compact alias matching (exact first, then distinctive substring)
  const compact = compactAlias(trimmed);
  if (!compact) return 'unknown';
  const exact = EXACT_ALIASES.get(compact);
  if (exact) return exact;

  for (const { alias, code } of SUBSTRING_ALIASES) {
    if (compact.includes(alias)) return code;
  }

  return 'unknown';
}

export function formatCarrierLabel(code: string): string {
  if (!code || code === 'unknown') return 'unknown';
  const entry = CODE_TO_ENTRY.get(code);
  if (entry) return entry.label;
  if (code.startsWith('mccmnc:')) {
    return `MCC/MNC ${code.slice('mccmnc:'.length)}`;
  }
  return code;
}
