# ZeonYar palette

Brand colours: flat orange `#F87B16` and charcoal `#363636`.
All ratios are WCAG 2.x contrast ratios computed by `build.py` (same folder).

## Light

| Token | Hex | Use |
|---|---|---|
| `--zeo-orange` | `#F87B16` | Brand orange: icon background, banners, fills, large graphics. NOT for small text on white |
| `--zeo-orange-text` | `#BA5C10` | Orange text/links/outline buttons on white, and the fill of buttons with white label (>= 4.5:1) |
| `--zeo-orange-hover` | `#A5520F` | Hover / pressed state of the above |
| `--zeo-orange-tint` | `#FEF2E8` | Soft backgrounds, selected rows, badges |
| `--zeo-ink` | `#363636` | Logo mark, headings, body text |
| `--zeo-muted` | `#625C56` | Secondary text |
| `--zeo-bg` | `#FFFFFF` | Page |
| `--zeo-bg-warm` | `#FBF8F5` | Cards, panels |
| `--zeo-border` | `#E7E0D9` | Hairlines |

## Dark mode

| Token | Hex |
|---|---|
| `--zeo-bg` | `#1B1A19` |
| `--zeo-surface` | `#262422` |
| `--zeo-border` | `#3B3834` |
| `--zeo-text` | `#F3EFEB` |
| `--zeo-muted` | `#A8A29B` |
| `--zeo-orange` (text, links, accents) | `#F87B16` (primary orange passes on dark, no variant needed) |
| Button fill | `#F87B16` with ink `#363636` label |

## Contrast ratios

| Pairing (foreground on background) | Ratio | Result |
|---|---|---|
| Ink on white (body text) (`#363636` on `#FFFFFF`) | 12.08:1 | AAA |
| Ink on warm bg (`#363636` on `#FBF8F5`) | 11.42:1 | AAA |
| Muted on white (`#625C56` on `#FFFFFF`) | 6.59:1 | AA |
| Muted on warm bg (`#625C56` on `#FBF8F5`) | 6.23:1 | AA |
| Primary orange on white (FAILS for text) (`#F87B16` on `#FFFFFF`) | 2.68:1 | FAIL |
| Orange-text on white (links, labels) (`#BA5C10` on `#FFFFFF`) | 4.54:1 | AA |
| Orange-text on warm bg (`#BA5C10` on `#FBF8F5`) | 4.29:1 | AA large / UI only |
| Orange-text on orange tint (`#BA5C10` on `#FEF2E8`) | 4.12:1 | AA large / UI only |
| White on orange-text (button) (`#FFFFFF` on `#BA5C10`) | 4.54:1 | AA |
| White on orange-hover (button hover) (`#FFFFFF` on `#A5520F`) | 5.51:1 | AA |
| White on primary orange (FAILS for small text) (`#FFFFFF` on `#F87B16`) | 2.68:1 | FAIL |
| Ink on primary orange (button / banner) (`#363636` on `#F87B16`) | 4.51:1 | AA |
| Black-ish #1D1D1D on primary orange (`#1D1D1D` on `#F87B16`) | 6.29:1 | AA |
| Primary orange on ink (logo on dark) (`#F87B16` on `#363636`) | 4.51:1 | AA |
| Dark: text on dark bg (`#F3EFEB` on `#1B1A19`) | 15.19:1 | AAA |
| Dark: muted on dark bg (`#A8A29B` on `#1B1A19`) | 6.87:1 | AA |
| Dark: text on dark surface (`#F3EFEB` on `#262422`) | 13.52:1 | AAA |
| Dark: muted on dark surface (`#A8A29B` on `#262422`) | 6.12:1 | AA |
| Dark: orange on dark bg (links, text) (`#F87B16` on `#1B1A19`) | 6.48:1 | AA |
| Dark: orange on dark surface (`#F87B16` on `#262422`) | 5.77:1 | AA |
| Dark: ink on orange (button) (`#363636` on `#F87B16`) | 4.51:1 | AA |

## Rules
- Orange `#F87B16` on white fails 4.5:1 (2.68:1). For orange text on light surfaces use `#BA5C10`.
- White text on brand orange also fails. Buttons: either white on `#BA5C10`, or ink `#363636` on `#F87B16` (4.51:1, passes AA for large/bold labels, use for 18px+ or 14px bold only if >= 4.5; otherwise prefer the first).
- Logo mark is always ink on orange, ink on white, or white on ink / dark.
