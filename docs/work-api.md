# Project API (checklists, done work, invoices)

Read-only routes for the app, namespace `wpyar/v1`, same device-token guard as every other route. The site owner edits everything in WP admin (tab "Project"). Drafts are never returned.

All five routes send `ETag` and `Cache-Control: private, no-cache`. Send `If-None-Match` with the last ETag to get `304` with no body.

| Route | Answer |
|---|---|
| `GET work/summary` | `{"checklists":{"total_items","done_items"},"invoices":{"unpaid_count","unpaid_total","currency"},"rev","updated_at"}` |
| `GET work/checklists` | `{"checklists":[{"id","title","progress":{"done","total"},"items":[{"id","title","note","done","done_at"}]}],"rev","updated_at"}` |
| `GET work/timeline?limit=50` | `{"items":[{"id","title","checklist","done_at"}]}` newest first, `limit` 1 to 200 |
| `GET work/invoices` | `{"invoices":[{"id","number","title","status","currency","total","issued_at","due_at"}]}` status is `sent`, `paid` or `cancelled` |
| `GET work/invoices/<id>` | full invoice: `items[{"desc","qty","price","amount"}]`, `subtotal`, `discount`, `tax_percent`, `tax`, `total`, `note`, `paid_at`, `site{name,logo}`; `404` for drafts |

`rev` is a counter that grows on every change. The app polls `work/summary` every 5 seconds and fetches the heavy lists only when `rev` moved. `unpaid_*` counts invoices in status `sent`, in the currency used by most of them. Times are ISO 8601 UTC (`Z`); `issued_at` and `due_at` are `YYYY-MM-DD`.

## Invoice status

`draft` -> `sent` -> `paid`. `draft` and `sent` can go to `cancelled`; a cancelled invoice can return to `draft`. Paid and cancelled invoices cannot be edited. Sending needs at least one line.

## Events (notification category `work`)

| Event | Title | Text | Target |
|---|---|---|---|
| items ticked | `✓ <item>` (several within 60 s: `✓ N tasks done`) | checklist title(s) | `work:checklist` |
| invoice sent (first time only) | `فاکتور جدید <number>` / `New invoice <number>` | total with currency | `work:invoice:<id>` |

The app notification settings have a `work` toggle, on by default.

## Admin AJAX

`admin-ajax.php?action=wpyar_work`, POST, `nonce` (action `wpyar_work`) and capability `manage_options`; `403` otherwise. Field `op` is one of `load`, `list_add`, `list_rename`, `list_delete`, `list_move`, `item_add`, `item_edit`, `item_delete`, `item_move`, `item_toggle`, `inv_save`, `inv_status`, `inv_delete`. Every answer carries the full admin state. The printable invoice is `action=wpyar_work_print&id=<id>&_wpnonce=<nonce>`.

## Storage

Tables `{prefix}wpyar_checklists`, `wpyar_checklist_items`, `wpyar_invoices` (own version option `wpyar_work_db_version`), removed on uninstall. Default currency: WooCommerce currency when active, else `IRT`; filter `wpyar_work_default_currency`.
