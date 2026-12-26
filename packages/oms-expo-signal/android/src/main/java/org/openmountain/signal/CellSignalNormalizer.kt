package org.openmountain.signal

object CellSignalNormalizer {
  fun normalizeCarrier(mccMnc: String?, operatorName: String?): String {
    val code = mccMnc?.trim()?.replace(Regex("[^0-9]"), "") ?: ""
    when (code) {
      "44010" -> return "docomo"
      "44011" -> return "rakuten"
      "44020", "44021" -> return "softbank"
      "44050", "44051", "44052", "44053", "44054" -> return "au"
    }

    val name = operatorName?.trim()?.lowercase()?.replace(Regex("[\\s_-]+"), "") ?: ""
    if (name.isNotEmpty()) {
      when {
        name.contains("docomo") || name.contains("ntt") || name.contains("ahamo") || name.contains("iijmio") -> return "docomo"
        name == "au" || name.contains("kddi") || name.contains("povo") || name.contains("uq") -> return "au"
        name.contains("softbank") || name.contains("ymobile") || name.contains("y!mobile") || name.contains("linemo") -> return "softbank"
        name.contains("rakuten") -> return "rakuten"
      }
    }
    return if (code.matches(Regex("^\\d{5,6}$"))) "mccmnc:$code" else "unknown"
  }

  fun clampDbm(raw: Int): Int? = if (raw in -140..-44) raw else null
  fun clampLevel(raw: Int): Int? = if (raw in 0..4) raw else null
}
