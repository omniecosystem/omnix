// SPDX-License-Identifier: Apache-2.0
package xyz.omniecosystem.qualification.omnix_matter_android_app

import android.content.Context
import chip.devicecontroller.DeviceAttestation
import java.security.MessageDigest

// Isolated qualification app only. These public development roots must never
// be added to a consumer app's production trust configuration.
internal class TestAttestationRoots(context: Context) {
    private val certificates = listOf(
        "Chip-Test-PAA-NoVID-Cert.der" to "178632f8f235c0fa6a820de1d4c9b69568e2d16b7c2912b22f056136df75babc",
        "Chip-Test-PAA-FFF1-Cert.der" to "369eef40616645e5bd3e1bc9db70815d6cf93e9a611973ac20c9cd14c8d60c37"
    ).map { (name, expectedHash) ->
        context.assets.open(name).use { it.readBytes() }.also { bytes ->
            val actual = MessageDigest.getInstance("SHA-256").digest(bytes)
                .joinToString("") { "%02x".format(it) }
            check(actual == expectedHash) { "Qualification trust root checksum differs" }
        }
    }

    fun find(skid: ByteArray): ByteArray? = certificates.firstOrNull {
        DeviceAttestation.extractSkidFromPaaCert(it).contentEquals(skid)
    }
}
