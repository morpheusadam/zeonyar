package app.wpyar.notify

import android.content.Context
import android.util.Log
import com.google.firebase.FirebaseApp
import com.google.firebase.FirebaseOptions
import com.google.firebase.messaging.FirebaseMessaging
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * FCM wiring without the google-services Gradle plugin: Firebase is initialised by hand from the
 * public client config below (project ids and the Android API key are not secrets). The push is a
 * "wake + fetch" signal: it only triggers an expedited poll, the poller stays the single source of
 * notifications (deduplicated by cursor). Registration sends the token to every signed-in site.
 */
object Push {
    private const val PROJECT_ID = "zeoyar-78b85"
    private const val APP_ID = "1:827653985128:android:fbe124326bc448a4c2bcdd"
    private val API_KEY: String = app.wpyar.notify.BuildConfig.FCM_API_KEY
    private const val SENDER_ID = "827653985128"
    private const val TIMEOUT_MS = 15000
    private val lock = Any()
    private val running = java.util.concurrent.atomic.AtomicBoolean(false)

    /** Initialises the default FirebaseApp once; false when Firebase is unavailable. */
    fun ensureInit(ctx: Context): Boolean = synchronized(lock) {
        try {
            if (FirebaseApp.getApps(ctx).isNotEmpty()) return true
            val opts = FirebaseOptions.Builder()
                .setProjectId(PROJECT_ID)
                .setApplicationId(APP_ID)
                .setApiKey(API_KEY)
                .setGcmSenderId(SENDER_ID)
                .build()
            FirebaseApp.initializeApp(ctx.applicationContext, opts) != null
        } catch (e: Exception) {
            false
        }
    }

    /** Fetches the current token and registers it on every site that has not got it yet. Blocking; retries with backoff. */
    fun sync(ctx: Context) {
        if (!running.compareAndSet(false, true)) return
        try { syncLoop(ctx) } finally { running.set(false) }
    }

    private fun syncLoop(ctx: Context) {
        if (!ensureInit(ctx)) {
            Log.w("wpyar", "push: firebase init failed")
            return
        }
        val waits = longArrayOf(0, 5000, 15000, 30000, 60000, 120000)
        for (w in waits) {
            if (w > 0) Thread.sleep(w)
            try {
                val token = com.google.android.gms.tasks.Tasks.await(
                    FirebaseMessaging.getInstance().token,
                    20, java.util.concurrent.TimeUnit.SECONDS
                )
                if (token.isNullOrEmpty()) {
                    Log.w("wpyar", "push: empty token")
                    continue
                }
                if (register(ctx, token)) return
            } catch (e: Exception) {
                Log.w("wpyar", "push: token error " + e.javaClass.simpleName + " " + e.message)
            }
        }
    }

    /** PUTs the token to each stored site; remembers which sites accepted it (no repeat PUTs). */
    fun register(ctx: Context, token: String): Boolean {
        val doc = BgStore.load(ctx)
        val sites = doc.optJSONArray("sites") ?: return true
        var allOk = true
        val done = doc.optJSONObject("pushReg") ?: JSONObject()
        val ok = JSONObject()
        for (i in 0 until sites.length()) {
            val s = sites.optJSONObject(i) ?: continue
            val site = s.optString("site")
            val bearer = s.optString("token")
            if (site.isEmpty() || bearer.isEmpty()) continue
            val mark = token.hashCode().toString()
            if (done.optString(site) == mark) {
                ok.put(site, mark)
                continue
            }
            val url = Poller.restUrl(site, s.optBoolean("plain", false), "/wpyar/v1/devices/current/push-token", "")
            if (put(url, bearer, token)) {
                ok.put(site, mark)
                Log.i("wpyar", "push: registered on " + site)
            } else {
                allOk = false
                Log.w("wpyar", "push: register failed on " + site)
            }
        }
        BgStore.edit(ctx) { it.put("pushReg", ok) }
        return allOk
    }

    private fun put(url: String, bearer: String, token: String): Boolean {
        if (!url.startsWith("https://")) return false
        var c: HttpURLConnection? = null
        return try {
            c = URL(url).openConnection() as HttpURLConnection
            c.connectTimeout = TIMEOUT_MS
            c.readTimeout = TIMEOUT_MS
            c.instanceFollowRedirects = false
            c.requestMethod = "PUT"
            c.doOutput = true
            c.setRequestProperty("Authorization", "Bearer $bearer")
            c.setRequestProperty("Content-Type", "application/json")
            c.outputStream.use { it.write(JSONObject().put("push_token", token).toString().toByteArray()) }
            val code = c.responseCode
            if (code !in 200..299) Log.w("wpyar", "push: PUT http " + code)
            code in 200..299
        } catch (e: Exception) {
            Log.w("wpyar", "push: PUT " + e.javaClass.simpleName + " " + e.message)
            false
        } finally {
            c?.disconnect()
        }
    }
}
