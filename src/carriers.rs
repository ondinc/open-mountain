use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CarrierRegionId {
    #[serde(rename = "jp")]
    Jp,
    #[serde(rename = "north-america")]
    NorthAmerica,
    #[serde(rename = "europe")]
    Europe,
    #[serde(rename = "oceania")]
    Oceania,
    #[serde(rename = "asia")]
    Asia,
}

#[derive(Debug, Clone, Copy)]
pub struct CarrierEntry {
    pub code: &'static str,
    pub label: &'static str,
    pub region: CarrierRegionId,
    pub country: &'static str,
    pub mcc_mncs: &'static [&'static str],
    pub aliases: &'static [&'static str],
}

#[derive(Debug, Clone)]
pub struct CarrierGroup {
    pub id: CarrierRegionId,
    pub label_ja: &'static str,
    pub label_en: &'static str,
    pub carriers: Vec<&'static CarrierEntry>,
}

pub const GLOBAL_CARRIERS: &[CarrierEntry] = &[
    // Japan (backward-compatible legacy slugs preserved verbatim)
    CarrierEntry {
        code: "docomo",
        label: "NTT docomo",
        region: CarrierRegionId::Jp,
        country: "JP",
        mcc_mncs: &["44010"],
        aliases: &["docomo", "ntt", "ahamo", "iijmio", "ocn", "ドコモ"],
    },
    CarrierEntry {
        code: "au",
        label: "au (KDDI)",
        region: CarrierRegionId::Jp,
        country: "JP",
        mcc_mncs: &["44050", "44051", "44052", "44053", "44054"],
        aliases: &["au", "kddi", "povo", "uq"],
    },
    CarrierEntry {
        code: "softbank",
        label: "SoftBank",
        region: CarrierRegionId::Jp,
        country: "JP",
        mcc_mncs: &["44020", "44021"],
        aliases: &[
            "softbank",
            "ymobile",
            "y!mobile",
            "linemo",
            "ソフトバンク",
            "ワイモバイル",
        ],
    },
    CarrierEntry {
        code: "rakuten",
        label: "Rakuten Mobile",
        region: CarrierRegionId::Jp,
        country: "JP",
        mcc_mncs: &["44011"],
        aliases: &["rakuten", "楽天"],
    },
    // North America
    CarrierEntry {
        code: "us-verizon",
        label: "Verizon (US)",
        region: CarrierRegionId::NorthAmerica,
        country: "US",
        mcc_mncs: &["311480", "310004", "310012"],
        aliases: &["verizon", "vzw"],
    },
    CarrierEntry {
        code: "us-att",
        label: "AT&T (US)",
        region: CarrierRegionId::NorthAmerica,
        country: "US",
        mcc_mncs: &["310410", "310070", "310150", "310170", "310560", "310680"],
        aliases: &["at&t", "att", "firstnet"],
    },
    CarrierEntry {
        code: "us-tmobile",
        label: "T-Mobile (US)",
        region: CarrierRegionId::NorthAmerica,
        country: "US",
        mcc_mncs: &["310260", "310240", "310310"],
        aliases: &["tmobile", "t-mobile"],
    },
    CarrierEntry {
        code: "ca-telus",
        label: "TELUS (CA)",
        region: CarrierRegionId::NorthAmerica,
        country: "CA",
        mcc_mncs: &["302220", "302221"],
        aliases: &["telus", "koodo"],
    },
    CarrierEntry {
        code: "ca-bell",
        label: "Bell (CA)",
        region: CarrierRegionId::NorthAmerica,
        country: "CA",
        mcc_mncs: &["302610", "302640"],
        aliases: &["bellmobility", "bellca"],
    },
    CarrierEntry {
        code: "ca-rogers",
        label: "Rogers (CA)",
        region: CarrierRegionId::NorthAmerica,
        country: "CA",
        mcc_mncs: &["302720"],
        aliases: &["rogers", "fido"],
    },
    // Europe / Alps
    CarrierEntry {
        code: "ch-swisscom",
        label: "Swisscom (CH)",
        region: CarrierRegionId::Europe,
        country: "CH",
        mcc_mncs: &["22801"],
        aliases: &["swisscom"],
    },
    CarrierEntry {
        code: "ch-sunrise",
        label: "Sunrise (CH)",
        region: CarrierRegionId::Europe,
        country: "CH",
        mcc_mncs: &["22802"],
        aliases: &["sunrise"],
    },
    CarrierEntry {
        code: "ch-salt",
        label: "Salt (CH)",
        region: CarrierRegionId::Europe,
        country: "CH",
        mcc_mncs: &["22803"],
        aliases: &["saltmobile", "saltch"],
    },
    CarrierEntry {
        code: "fr-orange",
        label: "Orange (FR)",
        region: CarrierRegionId::Europe,
        country: "FR",
        mcc_mncs: &["20801", "20802"],
        aliases: &["orangefr", "orangef"],
    },
    CarrierEntry {
        code: "fr-sfr",
        label: "SFR (FR)",
        region: CarrierRegionId::Europe,
        country: "FR",
        mcc_mncs: &["20810", "20811"],
        aliases: &["sfr"],
    },
    CarrierEntry {
        code: "fr-bouygues",
        label: "Bouygues (FR)",
        region: CarrierRegionId::Europe,
        country: "FR",
        mcc_mncs: &["20820", "20821"],
        aliases: &["bouygues"],
    },
    CarrierEntry {
        code: "fr-free",
        label: "Free Mobile (FR)",
        region: CarrierRegionId::Europe,
        country: "FR",
        mcc_mncs: &["20815"],
        aliases: &["freemobile"],
    },
    CarrierEntry {
        code: "it-tim",
        label: "TIM (IT)",
        region: CarrierRegionId::Europe,
        country: "IT",
        mcc_mncs: &["22201"],
        aliases: &["timit", "telecomitalia"],
    },
    CarrierEntry {
        code: "it-vodafone",
        label: "Vodafone (IT)",
        region: CarrierRegionId::Europe,
        country: "IT",
        mcc_mncs: &["22210"],
        aliases: &["vodafoneit"],
    },
    CarrierEntry {
        code: "it-windtre",
        label: "WINDTRE (IT)",
        region: CarrierRegionId::Europe,
        country: "IT",
        mcc_mncs: &["22288", "22299"],
        aliases: &["windtre"],
    },
    CarrierEntry {
        code: "it-iliad",
        label: "Iliad (IT)",
        region: CarrierRegionId::Europe,
        country: "IT",
        mcc_mncs: &["22250"],
        aliases: &["iliad"],
    },
    CarrierEntry {
        code: "at-a1",
        label: "A1 (AT)",
        region: CarrierRegionId::Europe,
        country: "AT",
        mcc_mncs: &["23201"],
        aliases: &["a1telekom", "a1at"],
    },
    CarrierEntry {
        code: "at-magenta",
        label: "Magenta (AT)",
        region: CarrierRegionId::Europe,
        country: "AT",
        mcc_mncs: &["23203"],
        aliases: &["magentaat", "tmobileat"],
    },
    CarrierEntry {
        code: "at-drei",
        label: "Drei (AT)",
        region: CarrierRegionId::Europe,
        country: "AT",
        mcc_mncs: &["23205", "23210"],
        aliases: &["dreiat", "hutchisonat"],
    },
    CarrierEntry {
        code: "de-telekom",
        label: "Telekom (DE)",
        region: CarrierRegionId::Europe,
        country: "DE",
        mcc_mncs: &["26201"],
        aliases: &["telekomde", "deutschetelekom"],
    },
    CarrierEntry {
        code: "de-vodafone",
        label: "Vodafone (DE)",
        region: CarrierRegionId::Europe,
        country: "DE",
        mcc_mncs: &["26202"],
        aliases: &["vodafonede"],
    },
    CarrierEntry {
        code: "de-o2",
        label: "O2 (DE)",
        region: CarrierRegionId::Europe,
        country: "DE",
        mcc_mncs: &["26203", "26207"],
        aliases: &["o2de", "telefonicade"],
    },
    CarrierEntry {
        code: "gb-ee",
        label: "EE (UK)",
        region: CarrierRegionId::Europe,
        country: "GB",
        mcc_mncs: &["23430", "23433"],
        aliases: &["eeuk", "everythingeverywhere"],
    },
    CarrierEntry {
        code: "gb-o2",
        label: "O2 (UK)",
        region: CarrierRegionId::Europe,
        country: "GB",
        mcc_mncs: &["23410"],
        aliases: &["o2uk"],
    },
    CarrierEntry {
        code: "gb-vodafone",
        label: "Vodafone (UK)",
        region: CarrierRegionId::Europe,
        country: "GB",
        mcc_mncs: &["23415"],
        aliases: &["vodafoneuk"],
    },
    CarrierEntry {
        code: "gb-three",
        label: "Three (UK)",
        region: CarrierRegionId::Europe,
        country: "GB",
        mcc_mncs: &["23420"],
        aliases: &["threeuk"],
    },
    CarrierEntry {
        code: "es-movistar",
        label: "Movistar (ES)",
        region: CarrierRegionId::Europe,
        country: "ES",
        mcc_mncs: &["21407"],
        aliases: &["movistar"],
    },
    CarrierEntry {
        code: "es-orange",
        label: "Orange (ES)",
        region: CarrierRegionId::Europe,
        country: "ES",
        mcc_mncs: &["21403"],
        aliases: &["orangees"],
    },
    CarrierEntry {
        code: "es-vodafone",
        label: "Vodafone (ES)",
        region: CarrierRegionId::Europe,
        country: "ES",
        mcc_mncs: &["21401"],
        aliases: &["vodafonees"],
    },
    CarrierEntry {
        code: "no-telenor",
        label: "Telenor (NO)",
        region: CarrierRegionId::Europe,
        country: "NO",
        mcc_mncs: &["24201"],
        aliases: &["telenor"],
    },
    CarrierEntry {
        code: "no-telia",
        label: "Telia (NO)",
        region: CarrierRegionId::Europe,
        country: "NO",
        mcc_mncs: &["24202"],
        aliases: &["teliano"],
    },
    // Oceania
    CarrierEntry {
        code: "au-telstra",
        label: "Telstra (AU)",
        region: CarrierRegionId::Oceania,
        country: "AU",
        mcc_mncs: &["50501"],
        aliases: &["telstra"],
    },
    CarrierEntry {
        code: "au-optus",
        label: "Optus (AU)",
        region: CarrierRegionId::Oceania,
        country: "AU",
        mcc_mncs: &["50502"],
        aliases: &["optus"],
    },
    CarrierEntry {
        code: "au-vodafone",
        label: "Vodafone (AU)",
        region: CarrierRegionId::Oceania,
        country: "AU",
        mcc_mncs: &["50503"],
        aliases: &["vodafoneau"],
    },
    CarrierEntry {
        code: "nz-spark",
        label: "Spark (NZ)",
        region: CarrierRegionId::Oceania,
        country: "NZ",
        mcc_mncs: &["53005"],
        aliases: &["sparknz"],
    },
    CarrierEntry {
        code: "nz-one",
        label: "One NZ (NZ)",
        region: CarrierRegionId::Oceania,
        country: "NZ",
        mcc_mncs: &["53001"],
        aliases: &["onenz", "vodafonenz"],
    },
    CarrierEntry {
        code: "nz-2degrees",
        label: "2degrees (NZ)",
        region: CarrierRegionId::Oceania,
        country: "NZ",
        mcc_mncs: &["53024"],
        aliases: &["2degrees"],
    },
    // Asia (Outside Japan)
    CarrierEntry {
        code: "kr-skt",
        label: "SK Telecom (KR)",
        region: CarrierRegionId::Asia,
        country: "KR",
        mcc_mncs: &["45005"],
        aliases: &["sktelecom", "skt"],
    },
    CarrierEntry {
        code: "kr-kt",
        label: "KT (KR)",
        region: CarrierRegionId::Asia,
        country: "KR",
        mcc_mncs: &["45008"],
        aliases: &["ktolleh", "ktcorp"],
    },
    CarrierEntry {
        code: "kr-lgu",
        label: "LG U+ (KR)",
        region: CarrierRegionId::Asia,
        country: "KR",
        mcc_mncs: &["45006"],
        aliases: &["lguplus", "lgu+"],
    },
    CarrierEntry {
        code: "tw-cht",
        label: "Chunghwa Telecom (TW)",
        region: CarrierRegionId::Asia,
        country: "TW",
        mcc_mncs: &["46692"],
        aliases: &["chunghwa"],
    },
    CarrierEntry {
        code: "tw-taiwanmobile",
        label: "Taiwan Mobile (TW)",
        region: CarrierRegionId::Asia,
        country: "TW",
        mcc_mncs: &["46697"],
        aliases: &["taiwanmobile"],
    },
    CarrierEntry {
        code: "tw-fet",
        label: "Far EasTone (TW)",
        region: CarrierRegionId::Asia,
        country: "TW",
        mcc_mncs: &["46601"],
        aliases: &["fareastone"],
    },
    CarrierEntry {
        code: "np-ntc",
        label: "Nepal Telecom (NP)",
        region: CarrierRegionId::Asia,
        country: "NP",
        mcc_mncs: &["42901"],
        aliases: &["nepaltelecom", "ntcnp", "namaste"],
    },
    CarrierEntry {
        code: "np-ncell",
        label: "Ncell (NP)",
        region: CarrierRegionId::Asia,
        country: "NP",
        mcc_mncs: &["42902"],
        aliases: &["ncell"],
    },
];

struct CarrierIndex {
    code_to_entry: HashMap<&'static str, &'static CarrierEntry>,
    mccmnc_to_code: HashMap<&'static str, &'static str>,
    exact_aliases: HashMap<String, &'static str>,
    substring_aliases: Vec<(String, &'static str)>,
}

fn compact_alias(value: &str) -> String {
    value
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
        .collect()
}

fn carrier_index() -> &'static CarrierIndex {
    static IDX: OnceLock<CarrierIndex> = OnceLock::new();
    IDX.get_or_init(|| {
        let mut code_to_entry = HashMap::new();
        let mut mccmnc_to_code = HashMap::new();
        let mut exact_aliases = HashMap::new();
        let mut substring_aliases = Vec::new();

        for entry in GLOBAL_CARRIERS {
            code_to_entry.insert(entry.code, entry);
            for mcc in entry.mcc_mncs {
                mccmnc_to_code.insert(*mcc, entry.code);
            }
            for raw_alias in entry.aliases {
                let alias = compact_alias(raw_alias);
                if alias.is_empty() {
                    continue;
                }
                exact_aliases.insert(alias.clone(), entry.code);
                let is_non_ascii = !alias.is_ascii();
                let char_len = alias.chars().count();
                if char_len >= 4 || (is_non_ascii && char_len >= 2) {
                    substring_aliases.push((alias, entry.code));
                }
            }
        }
        substring_aliases.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()));
        CarrierIndex {
            code_to_entry,
            mccmnc_to_code,
            exact_aliases,
            substring_aliases,
        }
    })
}

pub fn carrier_groups() -> Vec<CarrierGroup> {
    let meta = [
        (CarrierRegionId::Jp, "日本", "Japan"),
        (
            CarrierRegionId::Europe,
            "ヨーロッパ・アルプス",
            "Europe / Alps",
        ),
        (CarrierRegionId::NorthAmerica, "北米", "North America"),
        (
            CarrierRegionId::Asia,
            "アジア（ヒマラヤ・台湾・韓国）",
            "Asia (Himalaya / TW / KR)",
        ),
        (CarrierRegionId::Oceania, "オセアニア", "Oceania"),
    ];
    meta.into_iter()
        .map(|(id, label_ja, label_en)| CarrierGroup {
            id,
            label_ja,
            label_en,
            carriers: GLOBAL_CARRIERS.iter().filter(|c| c.region == id).collect(),
        })
        .collect()
}

fn is_valid_custom_region_slug(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 5 || bytes.len() > 27 {
        return false;
    }
    if bytes[2] != b'-' {
        return false;
    }
    let cc_ok = bytes[0].is_ascii_lowercase() && bytes[1].is_ascii_lowercase();
    let rest_ok = bytes[3..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    cc_ok && rest_ok
}

fn parse_raw_mccmnc(s: &str) -> Option<String> {
    if let Some(rest) = s.strip_prefix("mccmnc:") {
        if (rest.len() == 5 || rest.len() == 6) && rest.bytes().all(|b| b.is_ascii_digit()) {
            return Some(rest.to_string());
        }
        return None;
    }
    let bytes = s.as_bytes();
    if (bytes.len() == 5 || bytes.len() == 6) && bytes.iter().all(|b| b.is_ascii_digit()) {
        return Some(s.to_string());
    }
    if let Some((a, b)) = s.split_once('-').or_else(|| s.split_once(' ')) {
        if a.len() == 3
            && (b.len() == 2 || b.len() == 3)
            && a.bytes().all(|c| c.is_ascii_digit())
            && b.bytes().all(|c| c.is_ascii_digit())
        {
            return Some(format!("{a}{b}"));
        }
    }
    None
}

pub fn normalize_carrier(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return "unknown".to_string();
    };
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() || trimmed == "unknown" {
        return "unknown".to_string();
    }

    let idx = carrier_index();

    // 1. Canonical catalog code
    if idx.code_to_entry.contains_key(trimmed.as_str()) {
        return trimmed;
    }

    // 2. Universal ITU E.212 MCC/MNC
    if let Some(digits) = parse_raw_mccmnc(&trimmed) {
        if let Some(code) = idx.mccmnc_to_code.get(digits.as_str()) {
            return (*code).to_string();
        }
        return format!("mccmnc:{digits}");
    }

    // 3. Valid custom regional slug (e.g. "cl-entel")
    if is_valid_custom_region_slug(&trimmed) {
        return trimmed;
    }

    // 4. Compact alias matching (exact first, then distinctive substring)
    let compact = compact_alias(&trimmed);
    if compact.is_empty() {
        return "unknown".to_string();
    }
    if let Some(code) = idx.exact_aliases.get(&compact) {
        return (*code).to_string();
    }
    for (alias, code) in &idx.substring_aliases {
        if compact.contains(alias.as_str()) {
            return (*code).to_string();
        }
    }

    "unknown".to_string()
}

pub fn format_carrier_label(code: &str) -> String {
    if code.is_empty() || code == "unknown" {
        return "unknown".to_string();
    }
    if let Some(entry) = carrier_index().code_to_entry.get(code) {
        return entry.label.to_string();
    }
    if let Some(digits) = code.strip_prefix("mccmnc:") {
        return format!("MCC/MNC {digits}");
    }
    code.to_string()
}
