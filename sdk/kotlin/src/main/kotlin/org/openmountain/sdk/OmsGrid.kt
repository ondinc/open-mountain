package org.openmountain.sdk

import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

data class OmsSample(
    val lat: Double,
    val lon: Double,
    val reachable: Boolean,
    val carrier: String = "unknown",
    val radio: String = "unknown",
    val dbm: Int? = null,
    val level: Int? = null,
    val rttMs: Int? = null,
    val observedDate: String,
)

data class OmsCellDelta(
    val latIdx: Int,
    val lonIdx: Int,
    val carrier: String,
    var sampleCount: Int = 0,
    var reachableCount: Int = 0,
    var offlineCount: Int = 0,
    var dbmSum: Int = 0,
    var dbmCount: Int = 0,
    var levelSum: Int = 0,
    var levelCount: Int = 0,
    var rttMsSum: Int = 0,
    var rttCount: Int = 0,
    var radio5gCount: Int = 0,
    var radioLteCount: Int = 0,
    var radio3gCount: Int = 0,
    var lastObservedDate: String,
)

object OmsGrid {
    const val SCALE = 10_000.0
    const val DEFAULT_TRIM_RADIUS_M = 200.0
    const val DEFAULT_MAX_PER_CELL = 3

    fun quantize(lat: Double, lon: Double): Pair<Int, Int> =
        (lat * SCALE).roundToInt() to (lon * SCALE).roundToInt()

    fun cellId(latIdx: Int, lonIdx: Int): String = "oms:$latIdx:$lonIdx"

    fun lonLatToTile(lon: Double, lat: Double, zoom: Int): Pair<Int, Int> {
        val n = (1 shl zoom).toDouble()
        val x = floor(((lon + 180.0) / 360.0) * n).toInt()
        val clamped = lat.coerceIn(-85.0511, 85.0511)
        val rad = Math.toRadians(clamped)
        val y = floor(((1.0 - ln(kotlin.math.tan(rad) + 1.0 / cos(rad)) / Math.PI) / 2.0) * n).toInt()
        return x to y
    }

    fun haversineMeters(lat1: Double, lon1: Double, lat2: Double, lon2: Double): Double {
        val r = 6_371_000.0
        val dLat = Math.toRadians(lat2 - lat1)
        val dLon = Math.toRadians(lon2 - lon1)
        val a = sin(dLat / 2.0) * sin(dLat / 2.0) +
            cos(Math.toRadians(lat1)) * cos(Math.toRadians(lat2)) *
            sin(dLon / 2.0) * sin(dLon / 2.0)
        return 2.0 * r * atan2(sqrt(a), sqrt((1.0 - a).coerceAtLeast(0.0)))
    }

    fun aggregateRawSamples(
        samples: List<OmsSample>,
        trimRadiusM: Double = DEFAULT_TRIM_RADIUS_M,
        maxPerCell: Int = DEFAULT_MAX_PER_CELL,
    ): List<OmsCellDelta> {
        val valid = samples.filter {
            it.lat.isFinite() && it.lon.isFinite() &&
                it.lat in -90.0..90.0 && it.lon in -180.0..180.0
        }
        if (valid.isEmpty()) return emptyList()
        val start = if (trimRadiusM > 0 && valid.size >= 2) valid.first() else null
        val end = if (trimRadiusM > 0 && valid.size >= 2) valid.last() else null
        val map = LinkedHashMap<String, OmsCellDelta>()

        for (s in valid) {
            if (start != null && haversineMeters(start.lat, start.lon, s.lat, s.lon) < trimRadiusM) continue
            if (end != null && haversineMeters(end.lat, end.lon, s.lat, s.lon) < trimRadiusM) continue
            val (latIdx, lonIdx) = quantize(s.lat, s.lon)
            val carrier = s.carrier.trim().lowercase().ifEmpty { "unknown" }
            val key = "$latIdx:$lonIdx:$carrier"
            val existing = map[key]
            if (existing != null && existing.sampleCount >= maxPerCell) continue

            val delta = existing ?: OmsCellDelta(
                latIdx = latIdx,
                lonIdx = lonIdx,
                carrier = carrier,
                lastObservedDate = s.observedDate.take(10),
            ).also { map[key] = it }

            delta.sampleCount += 1
            if (s.reachable) delta.reachableCount += 1 else delta.offlineCount += 1
            s.dbm?.takeIf { it in -140..-44 }?.let { delta.dbmSum += it; delta.dbmCount += 1 }
            s.level?.takeIf { it in 0..4 }?.let { delta.levelSum += it; delta.levelCount += 1 }
            s.rttMs?.takeIf { it in 0..60_000 }?.let { delta.rttMsSum += it; delta.rttCount += 1 }
            when (s.radio.lowercase()) {
                "5g", "nr" -> delta.radio5gCount += 1
                "lte", "4g" -> delta.radioLteCount += 1
                "3g" -> delta.radio3gCount += 1
            }
            val date = s.observedDate.take(10)
            if (date > delta.lastObservedDate) delta.lastObservedDate = date
        }
        return map.values.toList()
    }
}
