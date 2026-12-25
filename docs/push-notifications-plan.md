# Background notifications plan (MVP = WorkManager polling)

Date: 2026-12-20. Status: proposal, nothing implemented. Scope: Android shade notifications while the app is closed.

## 1. What the repo already has (so we reuse it)
- Plugin: `GET /wp-json/wpyar/v1/events?since=<id>` (class-wpyar-rest-core.php `events`, class-wpyar-events.php `since`). Bearer auth `Authorization: Bearer wpy_<48 hex>`. Returns `{events:[{id,type,object_id,title,body,created_at}], next}`, max 100, already filtered by the device's own prefs (`device_prefs`) and by user capability. The cursor is `next` (advances even when events are filtered out).
- Plugin also has `ZeonYar_Push_Relay_Http` + `relay/` (HMAC-signed, FCM key only inside the relay, generic payload, replay protection). Tested in dry-run only. Docs/STATUS lists "Firebase project + relay deploy" as open. This is the already-built upgrade path (option b).
- `app/core/src/notify.rs`: `NotifyPrefs` = per-site muted types (order, comment, form, low_stock, summary, security), quiet hours (minutes after midnight, may cross midnight), sound (default/chime/silent), `allows(site, kind)`. Marked "used by the notifications centre now and the push receiver later". Pure logic; UI toggles exist or are trivial.
- `app/native`: `FileSecrets` = ChaCha20-Poly1305 file store, its 32-byte key wrapped by an Android Keystore AES-GCM key (plugin `app/plugins/keystore`, `KeystorePlugin.kt`, alias `wpyar_secrets_wrap`). So the token lives in a Rust-only encrypted file: Kotlin cannot read it directly.
- Android project (`app/src-tauri/gen/android`): minSdk 24, targetSdk 37, manifest has only `INTERNET`. No notification code, no WorkManager, no `tauri-plugin-notification` yet. Local plugins pattern exists (`app/plugins/keystore`, `biometric`) with `@TauriPlugin` Kotlin classes: copy it.
- Capabilities: `capabilities/mobile.json` (opener, barcode-scanner). New plugin needs its permission entries added here.

## 2. Comparison
| | (a) WorkManager poll | (b) FCM + self-hosted relay | (c) UnifiedPush / ntfy | (d) Foreground service |
|---|---|---|---|---|
| Cost | 0 | 0 money, but Firebase project (a Google account owned by the developer, not the site owner) + a relay host | 0 (ntfy.sh free, or self-host) | 0 |
| Site owner needs Google account | no | no (app uses Play services token; owner needs nothing) | no | no |
| Works in Iran | yes: plain HTTPS to the owner's own site | risky: FCM/fcm.googleapis.com is often throttled or blocked; relay in Iran/abroad adds a hop; token registration may fail | ntfy.sh (abroad) may be blocked; self-hosted ntfy needs a server reachable by phones; needs a distributor app (ntfy app) installed | yes |
| Latency | 15 min minimum, Doze/App Standby can stretch to 30-60+ min | seconds (high-priority FCM) | seconds | seconds-30 s |
| Battery | very low (one tiny GET per site per run) | lowest | low (one persistent connection, owned by the distributor app) | highest: permanent notification, constant wakeups |
| Xiaomi/MIUI | works but MIUI may kill/defer unless autostart + "No restrictions" battery | same problem for killed apps; FCM is also dropped when app is force-stopped or autostart off | distributor app has the same problem | needs persistent notification; still killed by MIUI "battery saver" |
| Server change | none | relay deploy + Firebase + plugin config + token plumbing | plugin must publish to a topic; topic = secret; privacy of event text | none |
| Complexity | small | large (google-services.json, FCM service, relay ops, key rotation) | medium + extra app for user | small, but bad UX and Play policy friction (FGS types on Android 14+) |
| Verdict | MVP | later upgrade | optional later, as a second transport | rejected |

(d) rejected: permanent ongoing notification, worst battery, Android 14 foreground-service-type rules, and MIUI kills it anyway. Play review also questions a `dataSync`/`specialUse` service for plain polling.

## 3. Recommendation: (a) WorkManager periodic polling in a small Kotlin plugin, local notifications posted natively
Reason: zero cost, zero new accounts, no third-party reachability issues in Iran (only the owner's own site, which the app already needs), reuses the existing `/events` contract and `notify.rs` prefs. Accept the 15-minute floor for MVP and say so in the UI ("up to ~15-30 min delay"). Real push (b) later fixes latency without changing the event model.

Decision on the notifier: do NOT use `tauri-plugin-notification` for the worker. The worker runs with no WebView and no Rust runtime, so it must post the notification with plain `NotificationManagerCompat` from Kotlin. `tauri-plugin-notification` is only useful for in-app (foreground) toasts and for the `requestPermission` JS call; we can skip it entirely and implement `request_permission` ourselves (5 lines, see 4.4). Fewer deps, fewer moving parts.

## 4. Implementation steps

### 4.1 New local plugin `app/plugins/notify` (copy layout of `app/plugins/keystore`)
Files:
- `Cargo.toml`, `build.rs`, `src/lib.rs` (Tauri plugin `wpyar-notify`, registers Kotlin class `app.wpyar.notify.NotifyPlugin`), `permissions/` (autogenerated: `allow-configure`, `allow-request-permission`, `allow-status`, `allow-clear`).
- `android/build.gradle.kts` (same as keystore) with extra deps:
  - `implementation("androidx.work:work-runtime-ktx:2.9.1")`
  - `implementation("androidx.core:core-ktx:1.13.1")` (NotificationManagerCompat; bump from 1.9.0)
  - `implementation("androidx.security:security-crypto:1.1.0-alpha06")` only if EncryptedSharedPreferences is chosen (see 4.3); otherwise raw Keystore AES-GCM like KeystorePlugin (no new dep, preferred).
- `android/src/main/java/NotifyPlugin.kt`, `PollWorker.kt`, `Notifier.kt`, `BgStore.kt`.
- Register in `app/src-tauri/Cargo.toml` (`tauri-plugin-wpyar-notify = { path = "../plugins/notify" }` under the mobile-only deps table) and in `lib.rs` `run()` next to the keystore plugin; add `wpyar-notify:default` to `capabilities/mobile.json`.
- `AndroidManifest.xml` (in `gen/android`, so keep the change in the tauri template/`tauri.conf.json` android overrides so regeneration does not drop it): add
  `<uses-permission android:name="android.permission.POST_NOTIFICATIONS"/>`.
  Do NOT add `SCHEDULE_EXACT_ALARM`, `USE_EXACT_ALARM`, `RECEIVE_BOOT_COMPLETED` (WorkManager re-schedules itself after reboot), `FOREGROUND_SERVICE`, or `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS` (Play restricts that one).

### 4.2 Rust side (`app/src-tauri/src/lib.rs`, plus `app/core`)
New commands (thin; logic in `core` so it stays host-testable):
- `notify_sync()` : called by the UI after login, on site switch/remove, on prefs change, and on app start. Builds a snapshot `{sites:[{url, token, cursor}], prefs:<NotifyPrefs json>, lang}` from the secret store + `NotifyPrefs::to_json()` and hands it to the Kotlin plugin `configure`. If no site is connected or the user turned the master toggle off, it calls `clear` (cancels the work + wipes the BG store).
- `notify_permission()` : returns `granted | denied | unsupported` and, when the UI asks, triggers the system dialog (see 4.4).
- `notify_cursor_update(site, id)` : when the app is open and its own poller advances the cursor, push it to the BG store so the worker does not re-notify the same events (and the open app suppresses duplicates the other way: app foreground => worker skips posting if `ProcessLifecycleOwner` state is STARTED; `androidx.lifecycle:lifecycle-process` is already a dependency).
- Core: add `NotifyPrefs::export_for_worker()` that emits a compact JSON the Kotlin side can parse without the Rust code: `{muted:{site:[types]},quiet,quiet_from,quiet_to,sound}`. The Kotlin worker re-implements only two tiny functions (`allows`, `inQuietHours`); add a shared test vector file (`app/core/tests/notify_vectors.json`) used by a Rust test and a Kotlin unit test so both agree.

### 4.3 Token handling in the background (the safe way)
Problem: the Rust secret file is ChaCha20 with a key wrapped by the Keystore; the worker has no Rust. Do not expose the Rust store to Kotlin and do not put the token in plain SharedPreferences or in WorkManager `Data` (Data is stored unencrypted in the work DB).
Plan:
- `BgStore.kt`: keeps one JSON blob (sites + tokens + cursors + prefs) in a private file `filesDir/bg.bin`, encrypted with a SEPARATE non-exportable Keystore AES-256-GCM key (alias `wpyar_bg_wrap`, same code as `KeystorePlugin.key()`, `setUserAuthenticationRequired(false)` so it works while the phone is locked/Doze; do not use the biometric key). Backup excluded (`android:allowBackup="false"` or `dataExtractionRules` exclude `bg.bin`).
- The token is copied there only by `configure` (called from the app, after the user unlocked the app lock). The same token is already usable by the app, so no new privilege. Copy is wiped by `clear` on disconnect/site_remove/revoke and when the worker receives 401 (see below).
- Prefer a dedicated, narrower device token: when pairing, the plugin already issues per-device tokens (`/devices`, revoke supported). Server side keep `/events` read-only: the same bearer can already do more, so add (small plugin change, optional for MVP) an `events:read` scope check or a second token. Until then document that the BG copy equals the app token and is protected by Keystore + app-private storage.
- The worker never logs the token or URL query; HTTPS only (reject `http://` unless the site is already allowed cleartext by the app); `HttpsURLConnection` with 15 s connect/read timeouts; no redirects to other hosts (`instanceFollowRedirects=false`, then follow only same-host).
- 401/403 => token revoked: post ONE notification "Reconnect <site>", mark that site `needs_login` in BgStore, stop polling it (avoids lockout loops). 5xx/timeout => `Result.retry()` with the default exponential backoff; never more than one request per site per run.
- App lock (12b-1): the notification text is the generic event title/body the plugin already provides; honour a "hide content on lock screen" setting by using `VISIBILITY_PRIVATE` with a public version ("New order") while locked. The plugin payload is already generic unless filter `wpyar_push_full_text` is set, which also applies to polling.

### 4.4 Kotlin sketches
```kotlin
// PollWorker.kt
class PollWorker(ctx: Context, p: WorkerParameters) : CoroutineWorker(ctx, p) {
  override suspend fun doWork(): Result {
    val st = BgStore.load(applicationContext) ?: return Result.success()
    if (st.sites.isEmpty() || !Notifier.canPost(applicationContext)) return Result.success()
    val inForeground = ProcessLifecycleOwner.get().lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
    var retry = false
    for (s in st.sites.filter { !it.needsLogin }) {
      try {
        val r = Http.get("${s.url}/wp-json/wpyar/v1/events?since=${s.cursor}", s.token)
        when (r.code) {
          200 -> {
            val (events, next) = parse(r.body)
            if (!inForeground && !st.prefs.inQuietHours(nowMinutes())) {
              events.filter { st.prefs.allows(s.url, it.type) }.groupBy { it.type }
                .forEach { (t, l) -> Notifier.post(applicationContext, s, t, l, st.prefs.sound) }
            }
            BgStore.setCursor(applicationContext, s.url, next) // advance even when muted / quiet
          }
          401, 403 -> { BgStore.markNeedsLogin(applicationContext, s.url); Notifier.reconnect(applicationContext, s) }
          else -> retry = true
        }
      } catch (e: IOException) { retry = true }
    }
    return if (retry) Result.retry() else Result.success()
  }
}
// Scheduling (in NotifyPlugin.configure)
val req = PeriodicWorkRequestBuilder<PollWorker>(15, TimeUnit.MINUTES, 5, TimeUnit.MINUTES)
  .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
  .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 1, TimeUnit.MINUTES).build()
WorkManager.getInstance(ctx).enqueueUniquePeriodicWork("wpyar-poll", ExistingPeriodicWorkPolicy.UPDATE, req)
```
Notes: first run after `configure` should set each cursor to the current `next` WITHOUT notifying (avoid a flood of history); use a one-time `OneTimeWorkRequest` right after configure for that. Quiet-hours events are dropped (not queued) in MVP; optional later: collapse into one "N events while you slept" at quiet end.
Notifier: channels `events` (default sound), `events_silent` (importance LOW), `alerts` (security, IMPORTANCE_HIGH); created at plugin load (channel sound cannot change after creation, so pick the channel per `prefs.sound`). One notification per type per site (inbox style when >1) plus a summary group; `setContentIntent` opens `MainActivity` with extras `site`, `type`, `object_id` so the UI deep-links (`order`->orders, `comment`->moderation). Use `NotificationManagerCompat.notify(id = hash(site,type))`. Icon: monochrome small icon resource. Do not use `setOnlyAlertOnce` for different events.
Permission:
```kotlin
@Command fun requestPermission(invoke: Invoke) {
  if (Build.VERSION.SDK_INT < 33) { invoke.resolve(JSObject().put("state","granted")); return }
  if (ContextCompat.checkSelfPermission(activity, POST_NOTIFICATIONS) == GRANTED) { ...resolve("granted") }
  else ActivityCompat.requestPermissions(activity, arrayOf(POST_NOTIFICATIONS), 7101) // result via onRequestPermissionsResult / Tauri @PermissionCallback
}
```
Use Tauri's `@Permission`/`@PermissionCallback` annotations (as barcode-scanner does) so the result resolves the invoke.

### 4.5 Permission and OS behaviour
- Android 13+ (API 33): runtime `POST_NOTIFICATIONS`. Ask in context, not at startup: a Settings toggle "Notifications when app is closed" and an onboarding card after the first successful connect ("Get notified about new orders and comments"). If the user denied twice, Android will not show the dialog again: open `Settings.ACTION_APP_NOTIFICATION_SETTINGS` instead and show a hint. Below 33 no prompt is needed (granted by default); also check `NotificationManagerCompat.areNotificationsEnabled()` each run (user may disable per channel).
- Exact alarms: not used and not needed. `PeriodicWorkRequest` is inexact by design (15 min min, flex window, Doze maintenance windows). Do not request `SCHEDULE_EXACT_ALARM` (Android 14 denies by default, Play restricts `USE_EXACT_ALARM` to alarm/calendar apps); promising "instant" delivery requires push (b), not alarms.
- Doze / App Standby: work runs in maintenance windows; with the app unused for days the standby bucket becomes "rare" and delays grow (up to hours). Mitigation: bucket improves whenever the owner opens the app; tell the user. Do not use `setExpedited` (needs quota, shows nothing useful here).
- Xiaomi/MIUI/HyperOS: the biggest practical risk. MIUI "Autostart" off or battery saver "Restrict" can stop WorkManager entirely, and swiping the app from recents can kill (not just stop) it. Mitigation in Settings screen, shown only when `Build.MANUFACTURER` is xiaomi/redmi/poco (also Huawei/Oppo/Vivo/Samsung variants): a "Reliable notifications" card with a short checklist and two buttons using intents with fallback to app settings:
  1. Autostart: `Intent().setComponent(ComponentName("com.miui.securitycenter","com.miui.permcenter.autostart.AutoStartManagementActivity"))`, wrap in try/catch, fallback `ACTION_APPLICATION_DETAILS_SETTINGS`.
  2. Battery: set "No restrictions" (MIUI: Battery saver -> App battery saver -> ZeonYar) and "Lock" the app in recents. Standard `ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS` opens the list (no direct-request permission needed).
  Add a self-check: store `lastRunAt` in BgStore; on app open, if `now - lastRunAt > 2h` while the master toggle is on, show "Background checks seem blocked on this phone" with those buttons. This detection is the most valuable MIUI mitigation and it is free.
- Iran/Play services: nothing in (a) needs Play services (WorkManager falls back to AlarmManager/JobScheduler), so it works on devices without GMS too.

### 4.6 Settings UI (Leptos, `app/ui`)
Section "Notifications" (extends the existing notifications centre; data from `notify.rs`):
- Master switch "Notify me when the app is closed" (on => permission flow + `notify_sync`; off => `clear`).
- Per site, per type switches (order, comment, form, low_stock, summary, security) = `NotifyPrefs::set_type`. Also sync the same choice to the server prefs (`/devices/current/prefs`) so the server stops creating work for muted types (already supported); keep the local mute as the second filter.
- Quiet hours: switch + two time pickers (`parse_hhmm`/`hhmm`), cross-midnight allowed, and a "Security alerts bypass quiet hours" switch (default on).
- Sound: default / chime / silent (maps to channels).
- Status row: "Last background check: HH:MM", permission state, and the MIUI card (4.5). A "Check now" button that enqueues a one-time worker.
- Honest copy: "Delivery can take up to 15-30 minutes. Open the app to see the latest instantly."
Every change calls `notify_sync`. All strings go through `core/i18n.rs` (Persian + English).

### 4.7 Tests (one full run at the end)
- core: vectors test for `allows`/quiet window (cross-midnight, boundaries); `export_for_worker` round trip.
- Kotlin unit test (JUnit, no device): parsing + prefs filter against the same vectors; cursor logic (no re-notify, advance on muted).
- Device test on a Redmi (MIUI): grant, background 30 min, create an order on a test site, observe notification; revoke token => single "Reconnect" notification; deny permission => no crash and UI explains; reboot => work still scheduled; app force-stopped => documented as not delivered (Android rule for all apps).
- Plugin tests: none needed for the poll path; reuse existing `/events` tests.

## 5. Upgrade path to real push (b) / (c) without rework
1. Keep the event model, `NotifyPrefs`, channels and `Notifier.post` unchanged: push only replaces the trigger. A push message is a "wake + fetch" signal: payload `{site, hint_id}`; the app/worker then calls `/events?since=cursor` (so tokens never travel through FCM and cursor dedupe stays the single source of truth; the already-built generic payload fits this).
2. Add FCM: Firebase project owned by the app publisher (not the site owner), `google-services.json`, a `FirebaseMessagingService` that enqueues a one-time `PollWorker` (expedited). Register the device token via the existing `devices` endpoint (`push_token`, `platform`); deploy `relay/` (already built, HMAC + replay protection) on a host that can reach FCM; set the plugin's `wpyar_push_relay` filter. Keep WorkManager polling at 60 min as a safety net, and drop it to "off" only where FCM registration succeeds.
3. Iran: FCM can fail registration; detect (`onNewToken` never fires or `GoogleApiAvailability` not SUCCESS) and keep polling as the fallback automatically. Optionally add UnifiedPush as a second transport behind the same "wake + fetch" interface, with the distributor chosen by the user (self-hosted ntfy on the owner's own server if they want it): no change to the worker.
4. iOS later: polling is not possible in the background (BGAppRefresh is best effort), so APNs through the same relay is the only real option; the "wake + fetch" contract is reusable.

## 6. Key risks
1. MIUI/HyperOS killing background work: mitigated by detection ("last run" watchdog) plus guided autostart/battery steps; cannot be fully solved without push.
2. Latency 15 min to hours (Doze/standby): set expectations in the UI; push is the real fix.
3. Token duplicated into a second encrypted store: use a separate Keystore key, wipe on logout/revoke/401, consider an `events:read` scoped token server-side.
4. Duplicate or flood notifications: cursor sync between app poller and worker, silent first-run baseline, grouping.
5. `gen/android` is generated: keep manifest/Gradle edits in the plugin and tauri config so `tauri android init` regeneration does not erase them (verify after regeneration).
6. User denies POST_NOTIFICATIONS (or per-channel off): detect every run and surface a fix button.
7. Quiet-hours dropped events are never shown as notifications (still visible in the in-app list): acceptable for MVP, document it.
