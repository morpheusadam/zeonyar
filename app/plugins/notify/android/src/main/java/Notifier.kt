package app.wpyar.notify

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONObject

/** One event as read from `GET /events`, already localised. */
class Ev(
    val id: Long,
    val type: String,
    val objectId: String,
    val target: String,
    val title: String,
    val body: String,
    val severity: String
)

/** Builds channels and posts notifications; everything user-visible goes through here. */
object Notifier {
    const val EXTRA_SITE = "wpyar_site"
    const val EXTRA_TYPE = "wpyar_type"
    const val EXTRA_OBJECT = "wpyar_object"
    const val EXTRA_TARGET = "wpyar_target"

    private const val CH_EVENTS = "events"
    private const val CH_SILENT = "events_silent"
    private const val CH_ALERTS = "alerts"
    private const val CH_CHAT = "chat"
    private const val CH_WORK = "work"

    /** Event type the site plugin uses for a new chat message. */
    const val TYPE_CHAT = "chat_message"

    /** Event type the site plugin uses for project / invoice updates. */
    const val TYPE_WORK = "work"

    /** Pure routing rule: which channel a group of events is posted to. */
    fun channelFor(type: String, severity: String, quiet: Boolean): String = when {
        quiet -> CH_SILENT
        type == TYPE_CHAT -> CH_CHAT
        type == TYPE_WORK -> CH_WORK
        type == "security" || severity == "critical" -> CH_ALERTS
        else -> CH_EVENTS
    }

    /** Tap target: chat messages always open the chat screen of their site. */
    fun targetFor(type: String, target: String): String = if (type == TYPE_CHAT) "chat" else target

    private fun fa(lang: String) = lang == "fa"

    fun ensureChannels(ctx: Context, lang: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val nm = ctx.getSystemService(NotificationManager::class.java) ?: return
        fun mk(id: String, en: String, faName: String, imp: Int) {
            val ch = NotificationChannel(id, if (fa(lang)) faName else en, imp)
            if (imp <= NotificationManager.IMPORTANCE_LOW) {
                ch.setSound(null, null)
                ch.enableVibration(false)
            }
            nm.createNotificationChannel(ch)
        }
        mk(CH_EVENTS, "Site activity", "فعالیت سایت", NotificationManager.IMPORTANCE_DEFAULT)
        mk(CH_SILENT, "Site activity (quiet)", "فعالیت سایت (بی‌صدا)", NotificationManager.IMPORTANCE_LOW)
        mk(CH_ALERTS, "Security alerts", "هشدارهای امنیتی", NotificationManager.IMPORTANCE_HIGH)
        mk(CH_CHAT, "Chat", "گفتگو", NotificationManager.IMPORTANCE_DEFAULT)
        mk(CH_WORK, "Project", "پروژه", NotificationManager.IMPORTANCE_DEFAULT)
    }

    private fun canPost(ctx: Context): Boolean =
        NotificationManagerCompat.from(ctx).areNotificationsEnabled()

    private fun tap(ctx: Context, key: String, site: String, type: String, obj: String, target: String): PendingIntent? {
        val i = ctx.packageManager.getLaunchIntentForPackage(ctx.packageName) ?: return null
        i.flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        i.putExtra(EXTRA_SITE, site).putExtra(EXTRA_TYPE, type)
            .putExtra(EXTRA_OBJECT, obj).putExtra(EXTRA_TARGET, target)
        return PendingIntent.getActivity(
            ctx, key.hashCode(), i,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    private fun post(
        ctx: Context, key: String, channel: String, title: String, text: String,
        pi: PendingIntent?, high: Boolean
    ) {
        if (!canPost(ctx)) return
        val b = NotificationCompat.Builder(ctx, channel)
            .setSmallIcon(R.drawable.ic_stat_wpyar)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setAutoCancel(true)
            .setPriority(if (high) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT)
        if (pi != null) b.setContentIntent(pi)
        try {
            NotificationManagerCompat.from(ctx).notify(key.hashCode(), b.build())
        } catch (e: SecurityException) {
            // permission revoked between the check and the call: nothing to do
        }
    }

    /**
     * One notification per (site, type): a single event shows its own text, several show the
     * newest plus "+N more". `quiet` picks the silent channel (quiet hours or sound = off).
     */
    fun postGroup(ctx: Context, lang: String, site: String, siteName: String, type: String, evs: List<Ev>, quiet: Boolean) {
        if (evs.isEmpty()) return
        ensureChannels(ctx, lang)
        val last = evs.last()
        val alert = type == "security" || last.severity == "critical"
        val channel = channelFor(type, last.severity, quiet)
        val more = evs.size - 1
        val title = if (siteName.isNotBlank()) "$siteName: ${last.title}" else last.title
        var text = last.body
        if (more > 0) {
            val m = if (fa(lang)) "و $more مورد دیگر" else "+$more more"
            text = if (text.isBlank()) m else "$text ($m)"
        }
        val key = "$site|$type"
        post(ctx, key, channel, title, text, tap(ctx, key, site, type, last.objectId, targetFor(type, last.target)), alert && !quiet)
    }

    /** The single "log in again" notice for a site whose token the server refused. */
    fun postReconnect(ctx: Context, lang: String, site: String, siteName: String) {
        ensureChannels(ctx, lang)
        val name = siteName.ifBlank { site }
        val title = if (fa(lang)) "اتصال دوباره به $name" else "Reconnect $name"
        val text = if (fa(lang)) "دسترسی منقضی شده؛ برای ورود دوباره بزنید."
        else "Access expired. Tap to sign in again."
        val key = "$site|reconnect"
        post(ctx, key, CH_EVENTS, title, text, tap(ctx, key, site, "reconnect", "", "reconnect"), false)
    }

    /** Test/diagnostic helper: the extras of a launch intent as JSON (empty when none). */
    fun extrasOf(i: Intent?): JSONObject {
        val o = JSONObject()
        if (i == null || !i.hasExtra(EXTRA_SITE)) return o
        o.put("site", i.getStringExtra(EXTRA_SITE) ?: "")
        o.put("type", i.getStringExtra(EXTRA_TYPE) ?: "")
        o.put("object_id", i.getStringExtra(EXTRA_OBJECT) ?: "")
        o.put("target", i.getStringExtra(EXTRA_TARGET) ?: "")
        return o
    }
}
