package org.openmountain.signal

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Build
import android.telephony.CellInfoLte
import android.telephony.CellInfoNr
import android.telephony.CellInfoWcdma
import android.telephony.CellSignalStrengthLte
import android.telephony.CellSignalStrengthNr
import android.telephony.CellSignalStrengthWcdma
import android.telephony.TelephonyManager
import androidx.core.content.ContextCompat
import expo.modules.kotlin.exception.Exceptions
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition

class OmsCellSignalModule : Module() {
  private val context: Context
    get() = appContext.reactContext ?: throw Exceptions.ReactContextLost()

  @SuppressLint("MissingPermission")
  override fun definition() = ModuleDefinition {
    Name("OmsCellSignal")

    AsyncFunction("getSnapshotAsync") {
      val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
      val activeNetwork = cm?.activeNetwork
      val caps = if (activeNetwork != null) cm.getNetworkCapabilities(activeNetwork) else null

      val isCellular = caps?.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) == true
      val isWifi = caps?.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) == true
      val reachable = caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) == true &&
        caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)

      val tm = context.getSystemService(Context.TELEPHONY_SERVICE) as? TelephonyManager
      val rawMccMnc = tm?.networkOperator?.takeIf { it.isNotBlank() } ?: tm?.simOperator
      val rawName = tm?.networkOperatorName?.takeIf { it.isNotBlank() } ?: tm?.simOperatorName
      val carrier = CellSignalNormalizer.normalizeCarrier(rawMccMnc, rawName)

      var dbm: Int? = null
      var level: Int? = null
      var radio = "unknown"

      if (tm != null) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
          try {
            val strengths = tm.signalStrength?.cellSignalStrengths.orEmpty()
            val primary = strengths.firstOrNull { it is CellSignalStrengthNr }
              ?: strengths.firstOrNull { it is CellSignalStrengthLte }
              ?: strengths.firstOrNull { it is CellSignalStrengthWcdma }
              ?: strengths.firstOrNull()
            if (primary != null) {
              dbm = CellSignalNormalizer.clampDbm(primary.dbm)
              level = CellSignalNormalizer.clampLevel(primary.level)
              radio = when (primary) {
                is CellSignalStrengthNr -> "5g"
                is CellSignalStrengthLte -> "lte"
                is CellSignalStrengthWcdma -> "3g"
                else -> radio
              }
            }
          } catch (_: Throwable) {
            // Keep graceful null values on restricted devices.
          }
        }

        val hasFineLocation =
          ContextCompat.checkSelfPermission(context, Manifest.permission.ACCESS_FINE_LOCATION) ==
            PackageManager.PERMISSION_GRANTED
        if (hasFineLocation && (dbm == null || radio == "unknown")) {
          try {
            val registered = tm.allCellInfo?.firstOrNull { it.isRegistered }
            if (registered != null) {
              when {
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && registered is CellInfoNr -> {
                  radio = "5g"
                  if (dbm == null) dbm = CellSignalNormalizer.clampDbm(registered.cellSignalStrength.dbm)
                  if (level == null) level = CellSignalNormalizer.clampLevel(registered.cellSignalStrength.level)
                }
                registered is CellInfoLte -> {
                  radio = "lte"
                  if (dbm == null) dbm = CellSignalNormalizer.clampDbm(registered.cellSignalStrength.dbm)
                  if (level == null) level = CellSignalNormalizer.clampLevel(registered.cellSignalStrength.level)
                }
                registered is CellInfoWcdma -> {
                  radio = "3g"
                  if (dbm == null) dbm = CellSignalNormalizer.clampDbm(registered.cellSignalStrength.dbm)
                  if (level == null) level = CellSignalNormalizer.clampLevel(registered.cellSignalStrength.level)
                }
              }
            }
          } catch (_: SecurityException) {
            // Permission revoked dynamically.
          } catch (_: Throwable) {
            // Non-fatal vendor Telephony quirks.
          }
        }
      }

      if (!reachable && !isWifi) {
        radio = "none"
      }

      mapOf<String, Any?>(
        "platform" to "android",
        "reachable" to reachable,
        "isCellular" to isCellular,
        "isWifi" to isWifi,
        "carrier" to carrier,
        "radio" to radio,
        "dbm" to dbm,
        "level" to level,
      )
    }
  }
}
