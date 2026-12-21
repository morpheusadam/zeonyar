package app.wpyar.notify

import android.content.Context
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ProcessLifecycleOwner
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.util.Calendar

/** Result of one pass over all sites. */
enum class PollResult { DONE, RETRY }

/**
 * Reads `GET wpyar/v1/events?since=<cursor>` for every plugin-paired site and posts
 * notifications. All cursor logic lives here, so the background worker and the in-app poll
 * behave the same. A site seen for the first time is baselined silently (cursor moves to the
 * newest id without notifying).
 */
object Poller {
    private const val TIMEOUT_MS = 15_000
    private const val MAX_PAGES = 20
    private const val MAX_BODY = 512 * 1024
    private val lock = Any()

    private class Http(val code: Int, val body: String?)

    fun isForeground(): Boolean = try {
        ProcessLifecycleOwner.get().lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
    } catch (e: Throwable) {
        false
    }

    /** `{site}/wp-json{route}` or, for plain permalinks, `{site}/?rest_route={route}&query`. */
    fun restUrl(site: String, plain: Boolean, route: String, query: String): String {
        val base = site.trimEnd('/')
        return if (plain) {
            "$base/?rest_route=$route" + (if (query.isEmpty()) "" else "&$query")
        } else {
            "$base/wp-json$route" + (if (query.isEmpty()) "" else "?$query")
        }
    }

    private fun get(url: String, token: String): Http {
        if (!url.startsWith("https://")) return Http(0, null)
        var c: HttpURLConnection? = null
        return try {
            c = URL(url).openConnection() as HttpURLConnection
            c.connectTimeout = TIMEOUT_MS
            c.readTimeout = TIMEOUT_MS
            c.instanceFollowRedirects = false
            c.setRequestProperty("Authorization", "Bearer $token")
            c.setRequestProperty("Accept", "application/json")
            val code = c.responseCode
            if (code != 200) {
                Http(code, null)
            } else {
                val bytes = c.inputStream.use { it.readBytes() }
                if (bytes.size > MAX_BODY) Http(0, null) else Http(200, String(bytes, Charsets.UTF_8))
            }
        } catch (e: Exception) {
            Http(0, null)
        } finally {
            c?.disconnect()
        }
    }

    private fun localised(o: JSONObject, lang: String, key: String): String {
        val i18n = o.optJSONObject("i18n")?.optJSONObject(lang)
        val v = i18n?.optString(key, "") ?: ""
        return if (v.isNotBlank()) v else o.optString(key, "")
    }

    private fun minuteNow(): Int {
        val c = Calendar.getInstance()
        return c.get(Calendar.HOUR_OF_DAY) * 60 + c.get(Calendar.MINUTE)
    }

    private fun inQuiet(p: JSONObject, m: Int): Boolean {
        if (!p.optBoolean("quiet", false)) return false
        val from = p.optInt("quiet_from", 22 * 60)
        val to = p.optInt("quiet_to", 7 * 60)
        if (from == to) return false
        return if (from < to) m in from until to else (m >= from || m < to)
    }

    private fun muted(p: JSONObject, site: String, type: String): Boolean {
        val arr = p.optJSONObject("muted")?.optJSONArray(site) ?: return false
        for (i in 0 until arr.length()) if (arr.optString(i) == type) return true
        return false
    }

    /** Fetch every page after `since`; returns (events, newCursor) or null on failure / auth error via [auth]. */
    private class Fetch(val events: List<Ev>, val next: Long, val status: Int)

    private fun fetch(site: JSONObject, lang: String, since: Long, collect: Boolean): Fetch {
        val url0 = site.optString("site")
        val plain = site.optBoolean("plain", false)
        val token = site.optString("token")
        val out = ArrayList<Ev>()
        var cursor = since
        var pages = 0
        while (pages < MAX_PAGES) {
            pages++
            val r = get(restUrl(url0, plain, "/wpyar/v1/events", "since=$cursor"), token)
            if (r.code == 401 || r.code == 403) return Fetch(out, cursor, r.code)
            if (r.code != 200 || r.body == null) return Fetch(out, cursor, if (r.code == 0) -1 else r.code)
            val j = try { JSONObject(r.body) } catch (e: Exception) { return Fetch(out, cursor, -1) }
            val arr: JSONArray = j.optJSONArray("events") ?: JSONArray()
            if (collect) {
                for (i in 0 until arr.length()) {
                    val e = arr.optJSONObject(i) ?: continue
                    out.add(
                        Ev(
                            e.optLong("id"), e.optString("type"), e.optString("object_id", ""),
                            e.optString("target", ""), localised(e, lang, "title"),
                            localised(e, lang, "body"), e.optString("severity", "info")
                        )
                    )
                }
            }
            val next = j.optLong("next", cursor)
            if (arr.length() == 0 || next <= cursor) {
                if (next > cursor) cursor = next
                break
            }
            cursor = next
        }
        return Fetch(out, cursor, 200)
    }

    /**
     * One pass. `force` ignores the "app is open" shortcut (used by the in-app poll, which is
     * the app asking for itself). Returns RETRY on a network/server error so WorkManager backs off.
     */
    fun run(ctx: Context, force: Boolean): PollResult = synchronized(lock) {
        if (!force && isForeground()) return PollResult.DONE
        val doc = BgStore.load(ctx)
        val prefs = doc.optJSONObject("prefs") ?: JSONObject()
        if (!prefs.optBoolean("enabled", false)) return PollResult.DONE
        val sites = doc.optJSONArray("sites") ?: return PollResult.DONE
        val pctx = ctx.applicationContext
        Thread { try { Push.sync(pctx) } catch (e: Exception) { } }.start()
        val lang = doc.optString("lang", "en")
        val cursors = doc.optJSONObject("cursors") ?: JSONObject()
        val needs = doc.optJSONObject("needsLogin") ?: JSONObject()
        var retry = false
        val quiet = inQuiet(prefs, minuteNow()) || prefs.optString("sound", "default") == "silent"
        val newCursors = JSONObject(cursors.toString())
        val newNeeds = JSONObject(needs.toString())
        val reconnect = ArrayList<JSONObject>()

        for (i in 0 until sites.length()) {
            val s = sites.optJSONObject(i) ?: continue
            val site = s.optString("site")
            if (site.isEmpty() || s.optString("token").isEmpty()) continue
            if (needs.optBoolean(site, false)) continue
            val known = cursors.has(site)
            val since = if (known) cursors.optLong(site, 0) else 0L
            val f = fetch(s, lang, since, collect = known)
            when {
                f.status == 401 || f.status == 403 -> {
                    newNeeds.put(site, true)
                    reconnect.add(s)
                }
                f.status != 200 -> retry = true
                else -> {
                    newCursors.put(site, f.next)
                    if (known) {
                        val shown = f.events.filter { !muted(prefs, site, it.type) }
                        val byType = LinkedHashMap<String, MutableList<Ev>>()
                        for (e in shown) byType.getOrPut(e.type) { ArrayList() }.add(e)
                        for ((t, list) in byType) {
                            Notifier.postGroup(ctx, lang, site, s.optString("name"), t, list, quiet)
                        }
                    }
                }
            }
        }
        for (s in reconnect) Notifier.postReconnect(ctx, lang, s.optString("site"), s.optString("name"))

        BgStore.edit(ctx) { d ->
            // keep concurrent changes to sites/prefs made by `configure`; only merge our results
            val cur = d.optJSONObject("cursors") ?: JSONObject()
            val keys = newCursors.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                cur.put(k, maxOf(cur.optLong(k, 0), newCursors.optLong(k, 0)))
            }
            d.put("cursors", cur)
            val nl = d.optJSONObject("needsLogin") ?: JSONObject()
            val nk = newNeeds.keys()
            while (nk.hasNext()) {
                val k = nk.next()
                if (newNeeds.optBoolean(k, false)) nl.put(k, true)
            }
            d.put("needsLogin", nl)
            d.put("lastRunAt", System.currentTimeMillis())
        }
        return if (retry) PollResult.RETRY else PollResult.DONE
    }
}
