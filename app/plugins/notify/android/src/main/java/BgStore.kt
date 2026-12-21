package app.wpyar.notify

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Encrypted store the background worker reads (sites, tokens, preferences, cursors).
 * One JSON document: {sites:[{site,name,token,plain}], prefs, lang, cursors{site:id},
 * needsLogin{site:true}, lastRunAt, asked}. AES-GCM with its own Keystore key (no user
 * authentication, so the worker can open it while the phone is locked); the 12-byte IV is
 * prepended to the ciphertext. Writes are atomic (temp file + rename).
 */
object BgStore {
    private const val ALIAS = "wpyar_bg_wrap"
    private const val FILE = "bg.bin"
    private val lock = Any()

    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        gen.init(
            KeyGenParameterSpec.Builder(
                ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return gen.generateKey()
    }

    fun load(ctx: Context): JSONObject = synchronized(lock) {
        val f = File(ctx.filesDir, FILE)
        if (!f.exists()) return@synchronized JSONObject()
        try {
            val raw = f.readBytes()
            if (raw.size < 13) return@synchronized JSONObject()
            val c = Cipher.getInstance("AES/GCM/NoPadding")
            c.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, raw, 0, 12))
            JSONObject(String(c.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8))
        } catch (e: Exception) {
            JSONObject()
        }
    }

    fun save(ctx: Context, doc: JSONObject) = synchronized(lock) {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, key())
        val out = c.iv + c.doFinal(doc.toString().toByteArray(Charsets.UTF_8))
        val tmp = File(ctx.filesDir, "$FILE.tmp")
        tmp.writeBytes(out)
        if (!tmp.renameTo(File(ctx.filesDir, FILE))) {
            File(ctx.filesDir, FILE).writeBytes(out)
            tmp.delete()
        }
    }

    /** Read-modify-write under the lock. */
    fun edit(ctx: Context, f: (JSONObject) -> Unit) = synchronized(lock) {
        val d = load(ctx)
        f(d)
        save(ctx, d)
    }
}
