"""ZeonYar brand generator. Draws the ZeonYar mark, writes SVG/PNG brand files + palette.
Usage: python3 build.py <logo.png> <repo-root>
"""
import os, sys, io, json
import numpy as np
from PIL import Image, ImageDraw
import potrace
import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
import cairosvg

LOGO, ROOT = sys.argv[1], sys.argv[2]
OUT = os.path.join(ROOT, "docs/brand/zeonyar")
os.makedirs(OUT + "/wporg", exist_ok=True)
BITTER = os.path.join(ROOT, "design/fonts/Bitter-Variable.ttf")

# ---------------- 1. sample colours ----------------
im = Image.open(LOGO).convert("RGB")
a = np.asarray(im).astype(float)
gray = a @ np.array([0.299, 0.587, 0.114])
bg_gray, ink_gray = np.median(gray[:20, :20]), np.median(gray[gray < 80])
thr = (bg_gray + ink_gray) / 2
mask = gray < thr
def hexc(c): return "#%02X%02X%02X" % tuple(int(round(x)) for x in c)
ORANGE = hexc(np.median(a[gray > bg_gray - 6], axis=0))
INK = hexc(np.median(a[gray < ink_gray + 6], axis=0))
print("sampled", ORANGE, INK)

def lum(h):
    c = [int(h[i:i+2], 16) / 255 for i in (1, 3, 5)]
    c = [x / 12.92 if x <= .03928 else ((x + .055) / 1.055) ** 2.4 for x in c]
    return .2126 * c[0] + .7152 * c[1] + .0722 * c[2]
def cr(f, b):
    l1, l2 = sorted([lum(f), lum(b)], reverse=True)
    return (l1 + .05) / (l2 + .05)
def mix(h, k, to=(0, 0, 0)):
    c = [int(h[i:i+2], 16) for i in (1, 3, 5)]
    return hexc([x * (1 - k) + t * k for x, t in zip(c, to)])
def darken_to(h, target, bg="#FFFFFF"):
    k = 0
    while cr(mix(h, k), bg) < target: k += .005
    return mix(h, k)

# ---------------- 2. trace polygons ----------------
S = 4
big = np.asarray(Image.fromarray((mask * 255).astype(np.uint8)).resize((1080 * S, 1080 * S), Image.BICUBIC)) > 127
bm = potrace.Bitmap(~big)
plist = bm.trace(turdsize=200, alphamax=0.0, opticurve=False, turnpolicy=potrace.POTRACE_TURNPOLICY_MINORITY)
def rdp(p, eps):
    p = np.asarray(p, float)
    if len(p) < 3: return p
    s, e = p[0], p[-1]; d = e - s; n = np.hypot(*d)
    dist = np.abs(d[0]*(p-s)[:,1]-d[1]*(p-s)[:,0]) / n if n else np.hypot(*(p - s).T)
    i = int(np.argmax(dist))
    if dist[i] > eps:
        l = rdp(p[:i+1], eps); r = rdp(p[i:], eps)
        return np.vstack([l[:-1], r])
    return np.vstack([s, e])
polys = []
for c in plist:
    pts = [(c.start_point.x, c.start_point.y)]
    for sg in c.segments:
        pts.append((sg.c.x, sg.c.y) if sg.is_corner else (sg.end_point.x, sg.end_point.y))
    pts = np.array(pts) / S
    # rotate so start is a real vertex, simplify as closed polygon
    pts = pts[:-1] if np.allclose(pts[0], pts[-1]) else pts
    k = int(np.argmax(pts[:, 0] + 0.0001 * pts[:, 1]))   # extreme point = definitely a vertex
    pts = np.vstack([pts[k:], pts[:k], pts[k:k+1]])
    half = len(pts) // 2
    far = int(np.argmax(np.hypot(*(pts - pts[0]).T)))
    simp = np.vstack([rdp(pts[:far+1], 2.2)[:-1], rdp(pts[far:], 2.2)[:-1]])
    polys.append(simp)
polys = [p for p in polys if len(p) >= 3]
polys.sort(key=lambda p: -abs(((p[:, 0] * np.roll(p[:, 1], -1)) - (np.roll(p[:, 0], -1) * p[:, 1])).sum()))
print("traced polygons:", [len(p) for p in polys])
# Hand-regularised vertices (original 1080 px coords), fitted to the traced outline: straight edges, shared slope.
CLEAN = [
 [(533,115),(915,328),(915,463),(413,742),(533,809),(790,668),(907,735),(907,757),(533,963),(163,757),(163,733),(765,395),(533,268),(445,316),(310,241)],
 [(260,270),(392,346),(276,409),(163,347),(163,322)],
]
chk = Image.new("L", (1080, 1080), 0); dr = ImageDraw.Draw(chk)
for q in CLEAN: dr.polygon(q, fill=255)
cm = np.asarray(chk) > 127
print("IoU clean vs original: %.4f" % ((cm & mask).sum() / (cm | mask).sum()))
polys = [np.array(q, float) for q in CLEAN]

allp = np.vstack(polys)
x0, y0 = allp.min(0); x1, y1 = allp.max(0)
W, H = x1 - x0, y1 - y0
print("bbox", x0, y0, x1, y1)
def d_for(tx, ty, sc):
    out = []
    for p in polys:
        q = (p - [x0, y0]) * sc + [tx, ty]
        out.append("M" + " L".join("%.2f %.2f" % tuple(v) for v in q) + "Z")
    return "".join(out)

def svg(w, h, body, extra=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"{extra}>{body}</svg>\n'
def write(name, s): open(os.path.join(OUT, name), "w").write(s)
def png(name_svg, name_png, w=None, h=None, bg=None):
    cairosvg.svg2png(url=os.path.join(OUT, name_svg), write_to=os.path.join(OUT, name_png), output_width=w, output_height=h, background_color=bg)

# mark.svg / mark-white.svg (tight viewBox, 0 padding)
for name, col in (("mark.svg", INK), ("mark-white.svg", "#FFFFFF")):
    write(name, svg("%.1f" % W, "%.1f" % H, f'<path fill="{col}" fill-rule="evenodd" d="{d_for(0, 0, 1)}"/>').replace('width="%.1f" height="%.1f"' % (W, H), 'width="%d" height="%d"' % (round(W), round(H))))

# icon.svg master: rounded square + mark
def icon_body(size=1024, rx=0.2237, mark_h=0.58, bg=ORANGE, fg=INK, round_shape=False, bleed=False):
    sc = size * mark_h / H
    tx = (size - W * sc) / 2; ty = (size - H * sc) / 2
    if round_shape: shape = f'<circle cx="{size/2}" cy="{size/2}" r="{size/2}" fill="{bg}"/>'
    elif bleed: shape = f'<rect width="{size}" height="{size}" fill="{bg}"/>'
    else: shape = f'<rect width="{size}" height="{size}" rx="{size*rx:.1f}" fill="{bg}"/>'
    return shape + f'<path fill="{fg}" d="{d_for(tx, ty, sc)}"/>'
write("icon.svg", svg(1024, 1024, icon_body()))
png("icon.svg", "icon-1024.png", 1024, 1024)

# ---------------- text as paths ----------------
_fonts = {}
def font_at(wght):
    if wght not in _fonts:
        f = instancer.instantiateVariableFont(TTFont(BITTER), {"wght": wght})
        buf = io.BytesIO(); f.save(buf); buf.seek(0)
        _fonts[wght] = (TTFont(buf), hb.Face(buf.getvalue()))
    return _fonts[wght]
def text_path(s, size, x, baseline, wght=700, spacing=0):
    tt, face = font_at(wght)
    font = hb.Font(face); buf = hb.Buffer(); buf.add_str(s); buf.guess_segment_properties()
    hb.shape(font, buf, {"kern": True})
    upm = tt["head"].unitsPerEm; k = size / upm
    gs = tt.getGlyphSet(); order = tt.getGlyphOrder()
    d = ""; cx = x
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
        pen = SVGPathPen(gs)
        tp = TransformPen(pen, (k, 0, 0, -k, cx + pos.x_offset * k, baseline - pos.y_offset * k))
        gs[order[info.codepoint]].draw(tp)
        d += pen.getCommands(); cx += pos.x_advance * k + spacing
    return d, cx - x
def cap_h(wght=700):
    tt, _ = font_at(wght)
    return tt["OS/2"].sCapHeight / tt["head"].unitsPerEm

# lockup: mark + ZeonYar
def lockup(fg=INK, txt=INK, pad=24, mh=200):
    sc = mh / H; mw = W * sc
    size = mh * 0.78
    gap = mh * 0.30
    base = pad + mh * 0.5 + cap_h() * size * 0.5      # centre cap-height on mark
    d, tw = text_path("ZeonYar", size, pad + mw + gap, base, 700)
    w = pad * 2 + mw + gap + tw; h = pad * 2 + mh
    return svg("%d" % round(w), "%d" % round(h), f'<path fill="{fg}" d="{d_for(pad, pad, sc)}"/><path fill="{txt}" d="{d}"/>')
write("lockup.svg", lockup(INK, INK))
write("lockup-white.svg", lockup("#FFFFFF", "#FFFFFF"))
png("lockup.svg", "lockup.png", h=None, w=None, bg=None)
# 3x render for crispness
tmp = svg_w = None
cairosvg.svg2png(url=os.path.join(OUT, "lockup.svg"), write_to=os.path.join(OUT, "lockup.png"), scale=3)

# ---------------- palette ----------------
DARK_ORANGE = darken_to(ORANGE, 4.5)           # text/links/buttons-with-white-text on white
DARK_ORANGE2 = darken_to(ORANGE, 5.5)          # hover / pressed
TINT = mix(ORANGE, .90, (255, 255, 255))
BG_WARM = "#FBF8F5"; BORDER = "#E7E0D9"; MUTED = "#625C56"
D_BG = "#1B1A19"; D_SURF = "#262422"; D_BORDER = "#3B3834"; D_TEXT = "#F3EFEB"; D_MUTED = "#A8A29B"
D_ORANGE = ORANGE            # primary reads fine on dark
pal = {
 "orange": ORANGE, "orange_text": DARK_ORANGE, "orange_hover": DARK_ORANGE2, "orange_tint": TINT,
 "ink": INK, "bg": "#FFFFFF", "bg_warm": BG_WARM, "border": BORDER, "muted": MUTED,
 "dark_bg": D_BG, "dark_surface": D_SURF, "dark_border": D_BORDER, "dark_text": D_TEXT, "dark_muted": D_MUTED,
}
pairs = [
 ("Ink on white (body text)", INK, "#FFFFFF"), ("Ink on warm bg", INK, BG_WARM), ("Muted on white", MUTED, "#FFFFFF"),
 ("Muted on warm bg", MUTED, BG_WARM), ("Primary orange on white (FAILS for text)", ORANGE, "#FFFFFF"),
 ("Orange-text on white (links, labels)", DARK_ORANGE, "#FFFFFF"), ("Orange-text on warm bg", DARK_ORANGE, BG_WARM),
 ("Orange-text on orange tint", DARK_ORANGE, TINT), ("White on orange-text (button)", "#FFFFFF", DARK_ORANGE),
 ("White on orange-hover (button hover)", "#FFFFFF", DARK_ORANGE2), ("White on primary orange (FAILS for small text)", "#FFFFFF", ORANGE),
 ("Ink on primary orange (button / banner)", INK, ORANGE), ("Black-ish #1D1D1D on primary orange", "#1D1D1D", ORANGE),
 ("Primary orange on ink (logo on dark)", ORANGE, INK),
 ("Dark: text on dark bg", D_TEXT, D_BG), ("Dark: muted on dark bg", D_MUTED, D_BG), ("Dark: text on dark surface", D_TEXT, D_SURF),
 ("Dark: muted on dark surface", D_MUTED, D_SURF), ("Dark: orange on dark bg (links, text)", D_ORANGE, D_BG),
 ("Dark: orange on dark surface", D_ORANGE, D_SURF), ("Dark: ink on orange (button)", INK, ORANGE),
]
def verdict(r): return "AAA" if r >= 7 else "AA" if r >= 4.5 else "AA large / UI only" if r >= 3 else "FAIL"
md = [f"""# ZeonYar palette

Brand colours: flat orange `{ORANGE}` and charcoal `{INK}`.
All ratios are WCAG 2.x contrast ratios computed by `build.py` (same folder).

## Light

| Token | Hex | Use |
|---|---|---|
| `--zeo-orange` | `{ORANGE}` | Brand orange: icon background, banners, fills, large graphics. NOT for small text on white |
| `--zeo-orange-text` | `{DARK_ORANGE}` | Orange text/links/outline buttons on white, and the fill of buttons with white label (>= 4.5:1) |
| `--zeo-orange-hover` | `{DARK_ORANGE2}` | Hover / pressed state of the above |
| `--zeo-orange-tint` | `{TINT}` | Soft backgrounds, selected rows, badges |
| `--zeo-ink` | `{INK}` | Logo mark, headings, body text |
| `--zeo-muted` | `{MUTED}` | Secondary text |
| `--zeo-bg` | `#FFFFFF` | Page |
| `--zeo-bg-warm` | `{BG_WARM}` | Cards, panels |
| `--zeo-border` | `{BORDER}` | Hairlines |

## Dark mode

| Token | Hex |
|---|---|
| `--zeo-bg` | `{D_BG}` |
| `--zeo-surface` | `{D_SURF}` |
| `--zeo-border` | `{D_BORDER}` |
| `--zeo-text` | `{D_TEXT}` |
| `--zeo-muted` | `{D_MUTED}` |
| `--zeo-orange` (text, links, accents) | `{D_ORANGE}` (primary orange passes on dark, no variant needed) |
| Button fill | `{ORANGE}` with ink `{INK}` label |

## Contrast ratios

| Pairing (foreground on background) | Ratio | Result |
|---|---|---|
"""]
for n, f, b in pairs:
    r = cr(f, b); md.append(f"| {n} (`{f}` on `{b}`) | {r:.2f}:1 | {verdict(r)} |\n")
md.append(f"""
## Rules
- Orange `{ORANGE}` on white fails 4.5:1 ({cr(ORANGE, '#FFFFFF'):.2f}:1). For orange text on light surfaces use `{DARK_ORANGE}`.
- White text on brand orange also fails. Buttons: either white on `{DARK_ORANGE}`, or ink `{INK}` on `{ORANGE}` ({cr(INK, ORANGE):.2f}:1, passes AA for large/bold labels, use for 18px+ or 14px bold only if >= 4.5; otherwise prefer the first).
- Logo mark is always ink on orange, ink on white, or white on ink / dark.
""")
open(os.path.join(OUT, "palette.md"), "w").write("".join(md))
json.dump(pal, open(os.path.join(OUT, "palette.json"), "w"), indent=1)
for n, f, b in pairs: print("%5.2f" % cr(f, b), n)

# ---------------- icon renders for platforms ----------------
def render(svgtxt, size, path):
    cairosvg.svg2png(bytestring=svgtxt.encode(), write_to=path, output_width=size, output_height=size)
ICON = svg(1024, 1024, icon_body())
ROUND = svg(1024, 1024, icon_body(round_shape=True, mark_h=0.54))
BLEED = svg(1024, 1024, icon_body(bleed=True, mark_h=0.60))            # iOS: opaque full square
# adaptive foreground: mark inside the 66% safe zone (circle diameter 0.66; mark diagonal <= 0.62)
diag = np.hypot(W, H)
fg_h = 0.62 * H / diag
FG = svg(1024, 1024, f'<path fill="{INK}" d="{d_for((1024 - W * (1024 * fg_h / H)) / 2, 1024 * (1 - fg_h) / 2, 1024 * fg_h / H)}"/>')
open(os.path.join(OUT, "icon-fg-1024.svg"), "w").write(FG)
render(ICON, 1024, OUT + "/icon-1024.png")
render(FG, 1024, OUT + "/icon-fg-1024.png")
render(ROUND, 1024, OUT + "/icon-round-1024.png")
render(BLEED, 1024, OUT + "/icon-ios-1024.png")

# ---------------- wporg + social ----------------
TAG = "Manage your WordPress and WooCommerce store from your phone."
def banner(w, h, dark=False):
    bg = INK if dark else ORANGE; fg = "#FFFFFF" if dark else INK; mk = ORANGE if dark else INK
    s = h / 250
    # big faint mark on the right
    bh = h * 1.15; sc = bh / H
    faint = mix(ORANGE, .12, (0, 0, 0)) if not dark else "#2B2A29"
    body = f'<rect width="{w}" height="{h}" fill="{bg}"/>'
    body += f'<path fill="{faint}" d="{d_for(w - W*sc*0.85, -h*0.1, sc)}"/>'
    msc = (h * 0.40) / H
    body += f'<path fill="{mk}" d="{d_for(w*0.06, h*0.20, msc)}"/>'
    tx = w * 0.06 + W * msc + h * 0.10
    fs = h * 0.30
    d, tw = text_path("ZeonYar", fs, tx, h * 0.20 + h * 0.40 / 2 + cap_h() * fs / 2, 700)
    body += f'<path fill="{fg}" d="{d}"/>'
    # tagline in two lines
    ts = h * 0.092
    l1, l2 = "Manage your WordPress and WooCommerce", "store from your phone."
    d1, _ = text_path(l1, ts, w * 0.06, h * 0.72, 500); d2, _ = text_path(l2, ts, w * 0.06, h * 0.72 + ts * 1.35, 500)
    body += f'<path fill="{fg}" d="{d1}{d2}"/>'
    return svg(w, h, body)
for (w, h) in ((772, 250), (1544, 500)):
    open(os.path.join(OUT, f"wporg/banner-{w}x{h}.svg"), "w").write(banner(w, h))
    cairosvg.svg2png(bytestring=banner(w, h).encode(), write_to=os.path.join(OUT, f"wporg/banner-{w}x{h}.png"))
for sz in (128, 256):
    render(ICON, sz, os.path.join(OUT, f"wporg/icon-{sz}x{sz}.png"))
for name, (w, h), dark in (("social-preview.png", (1280, 640), False), ("readme-hero.png", (1600, 640), True)):
    s = banner(w, h, dark)
    cairosvg.svg2png(bytestring=s.encode(), write_to=os.path.join(OUT, name))
    open(os.path.join(OUT, name.replace(".png", ".svg")), "w").write(s)

# plugin menu icon (single colour, 20x20)
msc = 18 / H
mi = svg(20, 20, f'<path fill="#a7aaad" fill-rule="evenodd" d="{d_for((20 - W*msc)/2, 1, msc)}"/>')
open(os.path.join(ROOT, "plugin/wpyar/assets/menu-icon.svg"), "w").write(mi)
# favicon for UI
fav = svg(64, 64, icon_body(64))
open(os.path.join(ROOT, "app/ui/favicon.svg"), "w").write(fav)
render(ICON, 32, os.path.join(ROOT, "app/ui/favicon-32.png"))
render(ICON, 180, os.path.join(ROOT, "app/ui/apple-touch-icon.png"))
print("done")
