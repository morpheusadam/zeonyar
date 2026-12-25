# Chat API (plugin 0.3.0)

Two-way chat between the WordPress dashboard owner and the person using the ZeonYar app. Each paired app device is one conversation. Namespace `wpyar/v1`, same device-token auth as every other app route (`Authorization: Bearer wpy_...`). Errors use the usual WP shape `{ "code", "message", "data": { "status" } }`.

## Message object

```json
{
  "id": 41,
  "sender": "site",
  "author": "Alex",
  "type": "update",
  "title": "Shop is back online",
  "body": "Checkout was down for 20 minutes.",
  "file": null,
  "created_at": "2026-12-20T21:04:11Z",
  "deleted": false,
  "read": false
}
```

- `sender`: `site` (written in the dashboard) or `app` (written by the device).
- `type`: `text`, `image`, `file` or `update` (a highlighted card with `title` + `body`; `title` is `null` for the other types). The app may only send `text`.
- `file`: `null` or `{ "name", "mime", "size", "url" }`; `url` is the absolute URL of `GET chat/file/<id>` (needs the device token).
- `created_at`: ISO 8601, UTC.
- `read`: for `site` messages, whether the device has read it; for `app` messages, whether the dashboard has read it.
- A deleted message is a tombstone: `body` is `""`, `file` is `null`, `deleted` is `true` (and `title` is `null`).

## App routes

| Route | Result |
|---|---|
| `GET chat/messages?after_id=0&before_id=&limit=50` | `200 { "messages": [Message...] (ascending id), "unread": int, "site_name": "<blogname>" }`. `limit` max 100. `after_id` fetches newer messages (polling), `before_id` older ones (history). |
| `POST chat/messages` body `{"type":"text","body":"..."}` | `201 Message`. Body max 4000 characters. Any other `type` is `400 wpyar_chat_type`. |
| `POST chat/upload` multipart: `file` (required), `body` (optional caption) | `201 Message`; `type` is `image` when the detected mime is `image/*`, otherwise `file`. |
| `DELETE chat/messages/<id>` | `200 { "deleted": true, "id": <id> }`. Only `app` messages of this device; others are `403 wpyar_chat_forbidden`. The row stays as a tombstone and its stored file is removed. |
| `POST chat/read` body `{"last_id": int}` | `200 { "unread": int }`. Marks `site` messages up to `last_id` as read. |
| `GET chat/file/<id>` | Raw bytes, correct `Content-Type`, `Content-Disposition` inline for images and attachment otherwise, `X-Content-Type-Options: nosniff`. 404 for other devices' files. |

### Deviations from the fixed contract

- `POST chat/read` returns the real remaining unread count (it is `0` whenever `last_id` covers the newest site message, which is the normal case).
- Every feed event now carries an additive `category` field (see below). Existing fields are unchanged.
- The dashboard side uses a separate namespace `wpyar-admin/v1` (below). The app never calls it.

### Errors

`wpyar_chat_empty` 400 (nothing to send), `wpyar_chat_title` 400 (update card without title), `wpyar_chat_type` 400, `wpyar_chat_nofile` 400/404, `wpyar_chat_too_big` 413, `wpyar_chat_bad_type` 415, `wpyar_chat_forbidden` 403, `wpyar_chat_missing` 404, `wpyar_chat_storage` 500, `wpyar_rate` 429 (more than 60 sends per minute per device), `401` missing or revoked token.

## Files

- Stored under `uploads/wpyar-chat/<random>/<random-name>.<ext>`; each folder holds `index.php` and `.htaccess` (`Require all denied`). Files are never served from that path, only through `chat/file/<id>` (device) or the dashboard file route (admin).
- Allowed: images (jpg, png, gif, webp), pdf, doc/docx/xls/xlsx/ppt/pptx, odt/ods, zip, txt, csv. The extension, the declared mime and the detected mime must all agree. Everything else is `415`.
- Max 10 MB (filter `wpyar_chat_max_bytes`), type list filter `wpyar_chat_allowed_types`, capability filter `wpyar_chat_capability` (default `manage_options`).
- Removing (revoking) a device deletes its whole conversation and files; uninstalling the plugin drops the table and the folder.

## Feed event

A message written in the dashboard also appears in `GET /events` (and goes to the push relay) so the app can show a notification:

```json
{
  "id": 1520,
  "type": "chat_message",
  "category": "chat",
  "object_id": 41,
  "severity": "info",
  "title": "Alex",
  "body": "Update: Shop is back online",
  "target": "chat",
  "i18n": {
    "fa": { "title": "Alex", "body": "به‌روزرسانی: Shop is back online" },
    "en": { "title": "Alex", "body": "Update: Shop is back online" }
  },
  "created_at": "2026-12-20 21:04:11"
}
```

- `title` is the author display name, `object_id` the message id, `target` is `chat`.
- `body` preview: the text cut at 140 characters; `📎 <file name>` for files and images; `Update: <title>` for update cards.
- The event is addressed to the one device that owns the conversation (other devices never see it).
- `category` is `chat` here; for every other event type it equals `type`.
- Setting `chat.enabled` (default `true`) in `/notifications/settings` switches the event off. Messages are still stored when it is off.

## Dashboard routes (`wpyar-admin/v1`, cookie auth)

All require the `X-WP-Nonce` REST nonce and the chat capability (`manage_options` by default).

| Route | Purpose |
|---|---|
| `GET chat/devices` | Devices with last message preview and unread count. |
| `GET chat/messages?device_id=&after_id=&before_id=&limit=` | Conversation page (same message shape). |
| `POST chat/messages` `{device_id, type: text or update, title?, body}` | Send. |
| `POST chat/upload` multipart `device_id`, `file`, `body?`, `type?`, `title?` | Send a file or image. |
| `POST chat/read` `{device_id, last_id}` | Mark `app` messages as read. |
| `GET chat/unread` | `{ "total": int }` for the menu badge. |
| `DELETE chat/messages/<id>` | Delete a `site` message (app messages cannot be deleted from the dashboard). |
| `GET chat/file/<id>` | File bytes for the dashboard. |
