package dev.sifttab.browser.core

import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.nio.charset.StandardCharsets
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec
import kotlin.math.log2
import kotlin.math.roundToInt

data class VaultEntry(val site: String, val username: String, val password: String)

/**
 * Matches SiftTab desktop `lite://passwords`:
 * - CSPRNG SecureRandom generator (8-64 chars, toggles, ambiguous exclusion, entropy readout)
 * - AES-256-GCM + PBKDF2WithHmacSHA256 (200,000 iterations) encrypted `vault.enc.json`
 * - Zero plaintext passwords ever touch disk.
 */
object PasswordCrypto {
  private const val ITERATIONS = 200_000
  private const val SALT_LEN = 16
  private const val IV_LEN = 12
  private const val TAG_BITS = 128

  private const val LOWER = "abcdefghijklmnopqrstuvwxyz"
  private const val UPPER = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
  private const val DIGITS = "0123456789"
  private const val SYMBOLS = "!@#\$%^&*()-_=+[]{};:,.?"
  private val rng = SecureRandom()

  data class GeneratedPassword(val value: String, val entropyBits: Int)

  fun generate(
    length: Int,
    useLower: Boolean,
    useUpper: Boolean,
    useDigits: Boolean,
    useSymbols: Boolean,
    excludeAmbiguous: Boolean,
  ): GeneratedPassword {
    val safeLen = length.coerceIn(8, 64)
    val rawSets = buildList {
      if (useLower) add(LOWER)
      if (useUpper) add(UPPER)
      if (useDigits) add(DIGITS)
      if (useSymbols) add(SYMBOLS)
    }.ifEmpty { listOf(LOWER) }

    val sets = rawSets.map { s ->
      if (excludeAmbiguous) s.filterNot { it in "0O1lI" } else s
    }.filter { it.isNotEmpty() }.ifEmpty { listOf(LOWER) }

    val pool = sets.joinToString("")
    val chars = ArrayList<Char>(safeLen)
    for (s in sets) {
      if (chars.size < safeLen) chars.add(s[rng.nextInt(s.length)])
    }
    while (chars.size < safeLen) {
      chars.add(pool[rng.nextInt(pool.length)])
    }
    for (i in chars.lastIndex downTo 1) {
      val j = rng.nextInt(i + 1)
      val tmp = chars[i]
      chars[i] = chars[j]
      chars[j] = tmp
    }
    val bits = (safeLen * log2(pool.length.toDouble())).roundToInt()
    return GeneratedPassword(String(chars.toCharArray()), bits)
  }

  fun deriveKey(passphrase: String, salt: ByteArray): SecretKey {
    val spec = PBEKeySpec(passphrase.toCharArray(), salt, ITERATIONS, 256)
    val factory = SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
    val bytes = factory.generateSecret(spec).encoded
    spec.clearPassword()
    return SecretKeySpec(bytes, "AES")
  }

  fun newSalt(): ByteArray = ByteArray(SALT_LEN).also { rng.nextBytes(it) }

  fun hasVaultFile(file: File): Boolean = file.exists() && file.length() > 20L

  fun saveVault(file: File, key: SecretKey, salt: ByteArray, entries: List<VaultEntry>) {
    val arr = JSONArray()
    entries.forEach { e ->
      arr.put(JSONObject().apply {
        put("site", e.site)
        put("user", e.username)
        put("pass", e.password)
      })
    }
    val plain = arr.toString().toByteArray(StandardCharsets.UTF_8)
    val iv = ByteArray(IV_LEN).also { rng.nextBytes(it) }
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.ENCRYPT_MODE, key, GCMParameterSpec(TAG_BITS, iv))
    val ct = cipher.doFinal(plain)

    val envelope = JSONObject().apply {
      put("v", 1)
      put("kdf", "PBKDF2-SHA256")
      put("iters", ITERATIONS)
      put("enc", "AES-256-GCM")
      put("salt", Base64.encodeToString(salt, Base64.NO_WRAP))
      put("iv", Base64.encodeToString(iv, Base64.NO_WRAP))
      put("ct", Base64.encodeToString(ct, Base64.NO_WRAP))
    }
    val tmp = File(file.parentFile, "${file.name}.tmp")
    tmp.writeText(envelope.toString(), StandardCharsets.UTF_8)
    if (!tmp.renameTo(file)) {
      file.writeText(envelope.toString(), StandardCharsets.UTF_8)
      tmp.delete()
    }
  }

  fun unlockVault(file: File, passphrase: String): Pair<SecretKey, Pair<ByteArray, List<VaultEntry>>> {
    val obj = JSONObject(file.readText(StandardCharsets.UTF_8))
    if (obj.optInt("v", 0) != 1) error("Unsupported vault format")
    val salt = Base64.decode(obj.getString("salt"), Base64.NO_WRAP)
    val iv = Base64.decode(obj.getString("iv"), Base64.NO_WRAP)
    val ct = Base64.decode(obj.getString("ct"), Base64.NO_WRAP)
    val key = deriveKey(passphrase, salt)
    val cipher = Cipher.getInstance("AES/GCM/NoPadding")
    cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, iv))
    val plain = cipher.doFinal(ct)
    val arr = JSONArray(String(plain, StandardCharsets.UTF_8))
    val items = buildList {
      for (i in 0 until arr.length()) {
        val it = arr.getJSONObject(i)
        add(VaultEntry(it.optString("site"), it.optString("user"), it.optString("pass")))
      }
    }
    return key to (salt to items)
  }
}
