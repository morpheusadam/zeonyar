package app.wpyar.notify

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.TimeUnit

@InvokeArg
class ConfigureArgs {
    var json: String = ""
    var lang: String = "en"
}

@InvokeArg
class SettingsArgs {
    var kind: String = "app"
}

@TauriPlugin(
    permissions = [Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications")]
)
class NotifyPlugin(private val activity: Activity) : Plugin(activity) {
    private var pending: JSObject? = null

    private fun granted(): Boolean {
        if (!NotificationManagerCompat.from(activity).areNotificationsEnabled()) return false
        return Build.VERSION.SDK_INT < 33 ||
            ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
    }

    private fun statusObj(): JSObject {
        val d = BgStore.load(activity)
        val perm = when {
            granted() -> "granted"
            Build.VERSION.SDK_INT < 33 || d.optBoolean("asked", false) -> "denied"
            else -> "prompt"
        }
        val maker = (Build.MANUFACTURER ?: "").lowercase()
        val brand = (Build.BRAND ?: "").lowercase()
        val xiaomi = listOf("xiaomi", "redmi", "poco").any { it == maker || it == brand }
        val need = JSONArray()
        d.optJSONObject("needsLogin")?.let { o ->
            val it = o.keys()
            while (it.hasNext()) {
                val k = it.next()
                if (o.optBoolean(k, false)) need.put(k)
            }
        }
        val o = JSObject()
        o.put("permission", perm)
        o.put("xiaomi", xiaomi)
        o.put("lastRun", d.optLong("lastRunAt", 0L))
        o.put("needsLogin", need)
        return o
    }

    private fun schedule(enabled: Boolean) {
        val wm = WorkManager.getInstance(activity)
        if (!enabled) {
            wm.cancelUniqueWork("wpyar-poll")
            return
        }
        val req = PeriodicWorkRequestBuilder<PollWorker>(15, TimeUnit.MINUTES, 5, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 1, TimeUnit.MINUTES)
            .build()
        wm.enqueueUniquePeriodicWork("wpyar-poll", ExistingPeriodicWorkPolicy.UPDATE, req)
    }

    @Command
    fun configure(invoke: Invoke) {
        val a = invoke.parseArgs(ConfigureArgs::class.java)
        try {
            val incoming = JSONObject(a.json)
            val sites = incoming.optJSONArray("sites") ?: JSONArray()
            val prefs = incoming.optJSONObject("prefs") ?: JSONObject()
            val enabled = prefs.optBoolean("enabled", false) && sites.length() > 0
            var needBaseline = false
            BgStore.edit(activity) { d ->
                val oldTok = HashMap<String, String>()
                d.optJSONArray("sites")?.let { old ->
                    for (i in 0 until old.length()) {
                        val s = old.optJSONObject(i) ?: continue
                        oldTok[s.optString("site")] = s.optString("token")
                    }
                }
                val oldCur = d.optJSONObject("cursors") ?: JSONObject()
                val oldNeeds = d.optJSONObject("needsLogin") ?: JSONObject()
                val cur = JSONObject()
                val needs = JSONObject()
                for (i in 0 until sites.length()) {
                    val s = sites.optJSONObject(i) ?: continue
                    val url = s.optString("site")
                    if (oldCur.has(url)) cur.put(url, oldCur.optLong(url, 0)) else needBaseline = true
                    // a new token (the user signed in again) clears the "reconnect" state
                    if (oldNeeds.optBoolean(url, false) && oldTok[url] == s.optString("token")) {
                        needs.put(url, true)
                    }
                }
                d.put("sites", sites)
                d.put("prefs", prefs)
                d.put("lang", a.lang)
                d.put("cursors", cur)
                d.put("needsLogin", needs)
            }
            Notifier.ensureChannels(activity, a.lang)
            schedule(enabled)
            if (enabled) {
                val pctx = activity.applicationContext
                Thread { try { Push.sync(pctx) } catch (e: Exception) { } }.start()
            }
            if (enabled && needBaseline) {
                val ctx = activity.applicationContext
                Thread { try { Poller.run(ctx, true) } catch (e: Exception) { } }.start()
            }
            invoke.resolve(statusObj())
        } catch (e: Exception) {
            invoke.reject("configure failed")
        }
    }

    @Command
    fun status(invoke: Invoke) {
        invoke.resolve(statusObj())
    }

    @Command
    fun ask(invoke: Invoke) {
        BgStore.edit(activity) { it.put("asked", true) }
        if (granted() || Build.VERSION.SDK_INT < 33) {
            invoke.resolve(statusObj())
            return
        }
        requestPermissionForAlias("notifications", invoke, "permResult")
    }

    @PermissionCallback
    fun permResult(invoke: Invoke) {
        invoke.resolve(statusObj())
    }

    private fun details(): Intent =
        Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + activity.packageName))

    private fun open(vararg intents: Intent): Boolean {
        for (i in intents) {
            try {
                activity.startActivity(i)
                return true
            } catch (e: Exception) {
                // try the next, more generic page
            }
        }
        return false
    }

    @Command
    fun settings(invoke: Invoke) {
        val a = invoke.parseArgs(SettingsArgs::class.java)
        val ok = when (a.kind) {
            "autostart" -> open(
                Intent().setClassName(
                    "com.miui.securitycenter",
                    "com.miui.permcenter.autostart.AutoStartManagementActivity"
                ),
                details()
            )
            "battery" -> open(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS), details())
            else -> if (Build.VERSION.SDK_INT >= 26) {
                open(
                    Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                        .putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName),
                    details()
                )
            } else {
                open(details())
            }
        }
        val o = JSObject()
        o.put("ok", ok)
        invoke.resolve(o)
    }

    @Command
    fun poll(invoke: Invoke) {
        val ctx = activity.applicationContext
        Thread {
            try {
                Poller.run(ctx, true)
            } catch (e: Exception) {
                // next round tries again
            }
            invoke.resolve(statusObj())
        }.start()
    }

    override fun onNewIntent(intent: Intent) {
        val e = Notifier.extrasOf(intent)
        if (e.length() > 0) {
            val o = JSObject()
            val it = e.keys()
            while (it.hasNext()) {
                val k = it.next()
                o.put(k, e.optString(k))
            }
            pending = o
        }
    }

    @Command
    fun launch(invoke: Invoke) {
        var out = pending
        pending = null
        if (out == null) {
            val e = Notifier.extrasOf(activity.intent)
            if (e.length() > 0) {
                val o = JSObject()
                val it = e.keys()
                while (it.hasNext()) {
                    val k = it.next()
                    o.put(k, e.optString(k))
                }
                out = o
                // consume them so a later resume does not replay the same tap
                activity.intent.removeExtra(Notifier.EXTRA_SITE)
                activity.intent.removeExtra(Notifier.EXTRA_TYPE)
                activity.intent.removeExtra(Notifier.EXTRA_OBJECT)
                activity.intent.removeExtra(Notifier.EXTRA_TARGET)
            }
        }
        invoke.resolve(out ?: JSObject())
    }
}
