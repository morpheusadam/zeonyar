# WPyar notifications contract (plugin 0.2.0)

What the WordPress plugin sends to the app, and how the site owner configures it. Namespace: `/wp-json/wpyar/v1`. Every route needs the paired-device token (`Authorization: Bearer <token>`); settings routes also need an administrator (`manage_options`).

## 1. Event types

| type | raised when | default severity | default target |
|---|---|---|---|
| `order` | WooCommerce order created or status changed to a selected status | info | `order:<id>` |
| `comment` | new comment (held for moderation by default) | info | `comment:<id>` |
| `form` | new entry in CF7, WPForms, Gravity, Elementor, Fluent, or the generic action | info | `form:<source>:<id>` |
| `low_stock` | product reaches low stock | warning | `product:<id>` |
| `summary` | daily summary | info | `dashboard` |
| `security` | see section 2 | warning (critical for admin changes and URL changes) | `security` |
| `expiry` | domain, hosting, SSL certificate or support contract reminder | info, warning at 7 days or less, critical at 1 day or less and when expired | `expiry:domain`, `expiry:hosting`, `expiry:ssl`, `expiry:support` |
| `reminder` | owner-defined custom rule | info, warning at 1 day or less | `reminder:<rule id>` |
| `work` | checklist items ticked (combined when several land within 60 s) or an invoice sent to the client | info | `work:checklist`, `work:invoice:<id>` |

`expiry`, `reminder` and `security` are visible only to administrators. Events are idempotent: the daily WP-Cron check (`wpyar_notify_daily`) remembers which offsets were sent per item and date. Optional `<item>_provider` and `<item>_link` are appended to the event body (Provider / Renew); the status object returns `domain`, `hosting`, `ssl` and `support`, each with `date`, `days_left`, `source`, `provider`, `link`. Changing the date (a renewal) restarts the reminders. An expired item fires once.

### Security alerts (all can be switched off)

New administrator account; a user's role changed to administrator; administrator sign-in from a new network or country; N failed sign-ins in M minutes (default 10 in 15, once per window); plugin or theme installed, activated, deleted; core or plugin file changes (daily hash check); `siteurl` or `home` changed. IPs are never stored in full: IPv4 is masked to /24 (`203.0.113.0/24`), IPv6 to /48, usernames of failed logins are never stored. Uptime monitoring is not offered (impossible from inside the monitored site).

## 2. Event JSON

`GET /events?since=<last id>` returns `{ "events": [...], "next": <int>, "icon": "<url>" }`. Pass `next` as `since` on the next call.

```json
{
  "id": 541,
  "type": "expiry",
  "category": "expiry",
  "object_id": 0,
  "severity": "warning",
  "title": "Domain expires in 7 days",
  "body": "example.com expires on 2027-03-31.",
  "target": "expiry:domain",
  "i18n": {
    "fa": { "title": "...", "body": "..." },
    "en": { "title": "Domain expires in 7 days", "body": "example.com expires on 2027-03-31." }
  },
  "created_at": "2027-03-24 06:00:12"
}
```

- `severity`: `info`, `warning` or `critical`.
- `category` (plugin 0.3.0, additive): equals `type`, except `chat_message` events which use `chat`. Use it to group notifications; unknown categories must be shown generically.
- `type` `chat_message` (target `chat`, setting `chat.enabled`, default on): a dashboard chat message, see `docs/chat-api.md`.
- `title` and `body` are the site language; `i18n` carries both `fa` and `en` (it may be `null` for events recorded by older plugin versions, then use `title` and `body`). The app should pick the language of its UI.
- `created_at` is the site time (`Y-m-d H:i:s`).
- The feed is filtered per device: the notification-type prefs of the device, the capability rule above, and the owner's "who receives what" list (below).

## 3. Deep-link targets

`order:<id>`, `comment:<id>`, `form:<source>:<id>` (older events: `form:<id>`), `product:<id>`, `security`, `expiry:domain`, `expiry:hosting`, `expiry:ssl`, `expiry:support`, `reminder:<rule id>`, `work:checklist`, `work:invoice:<id>`, `dashboard`, and the list screens `orders`, `comments`, `forms`, `products`. `<source>` is one of `cf7`, `wpforms`, `gravity`, `elementor`, `fluent`, `generic`. Unknown targets must fall back to `dashboard`.

## 4. Settings REST

### GET `/notifications/settings`

```json
{
  "settings": {
    "expiry": { "enabled": true, "offsets": [30,7,1,0], "domain_name": "", "domain_date": "", "hosting_date": "", "ssl_auto": true, "ssl_date": "", "support_date": "", "domain_provider": "", "domain_link": "", "hosting_provider": "", "hosting_link": "", "ssl_provider": "", "ssl_link": "", "support_provider": "", "support_link": "" },
    "orders": { "enabled": true, "statuses": ["pending","processing","on-hold"] },
    "forms": { "enabled": true, "sources": { "cf7": true, "wpforms": true, "gravity": true, "elementor": true, "fluent": true, "generic": true } },
    "comments": { "enabled": true, "held_only": true },
    "security": { "new_admin": true, "role_change": true, "new_login": true, "failed": true, "failed_n": 10, "failed_minutes": 15, "plugins": true, "files": true, "url_change": true },
    "rules": [ { "id": "abcd1234", "title": "Van insurance", "date": "2020-03-15", "repeat": "yearly" } ],
    "recipients": { "expiry": [], "reminder": [], "order": [], "form": [], "comment": [], "security": [] }
  },
  "status": {
    "domain":  { "date": "2027-03-31", "days_left": 101, "source": "manual" },
    "hosting": { "date": "", "days_left": null, "source": "none" },
    "ssl":     { "date": "2027-02-01", "days_left": 43, "source": "auto" }
  },
  "options": {
    "order_statuses": { "processing": "Processing" },
    "users": { "3": "Ann" },
    "form_sources": ["cf7","wpforms","gravity","elementor","fluent","generic"],
    "recipients": ["expiry","reminder","order","form","comment","security"],
    "repeats": ["none","monthly","yearly"]
  }
}
```

`status.*.source` is `auto` (read from the certificate or RDAP), `manual` or `none`. `recipients.<type>` is a list of user ids; an empty list means every paired user who may see that type.

### PUT `/notifications/settings`

Partial update: send only the sections or fields that change; everything else is kept. `rules` replaces the whole list (a rule without `id` gets one). Response on success: `200` with the same body as GET.

Validation is strict. Nothing is saved when any field is invalid:

```json
{
  "code": "wpyar_invalid",
  "message": "Some settings are invalid.",
  "data": { "status": 400, "errors": { "expiry.domain_date": "...", "security.failed_n": "..." } }
}
```

Error keys: `expiry.domain_date`, `expiry.hosting_date`, `expiry.ssl_date`, `expiry.support_date` (`YYYY-MM-DD`), `expiry.<item>_link` (full https:// address), `expiry.domain_name` (host name), `expiry.offsets` (up to 8 whole numbers, 0-365), `orders.statuses`, `forms.sources`, `security.failed_n` (whole number 3-100), `security.failed_minutes` (1-1440), `rules` or `rules.<n>` (title required, valid date, repeat in `none|monthly|yearly`), `recipients.<type>`, `body`. Other codes: `401` missing or revoked token, `403` not an administrator.

### POST `/notifications/detect`

Body: `{ "what": "domain" | "ssl", "domain": "example.com" }`. Domain uses RDAP (free, public), SSL reads the certificate of the site over a 5-second socket. Returns `200 { "ok": true|false, "date": "YYYY-MM-DD"|"", "message": "..." }`; a failure is never an HTTP error, the owner then enters the date by hand.

## 5. Extension points

- Filter `wpyar_push_dispatch( bool $use_builtin_relay, array $event, array $devices )` runs for every event (the `$event` is the JSON of section 2, `$devices` the eligible devices, each `{id, platform, push_token}`; it runs even when there are none). Return `false` to take over delivery and skip the built-in relay.
- Filter `wpyar_ssl_expiry( string|null $date )` lets a host supply the certificate expiry date (`YYYY-MM-DD`).
- Action `wpyar_form_submitted( string $source, string $form_name, int $entry_id )` lets any other form plugin raise a `form` event (use `generic` as `$source` when unsure).

## 6. WP-admin

WPyar > Notifications tab holds the same settings (nonce plus capability protected, admin-post action `wpyar_notify_save`). Uninstall removes the options `wpyar_notify`, `wpyar_notify_sent`, the certificate cache, the `wpyar_known_ips` user meta and the cron hook.
