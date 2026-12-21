"""ZeonYar brand generator: mark.svg (traced from wp-orange-source.png), lockups, icon PNGs."""
import os, sys, io
import numpy as np
from PIL import Image
import potrace
import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
import cairosvg

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
ORANGE = "#F87B16"      # sampled from wp-orange-source.png
INK = "#363636"
FONT = os.path.join(ROOT, "app/ui/fonts/Vazirmatn-Variable-arabic.woff2")
if not os.path.exists(FONT):
    FONT = os.path.join(ROOT, "design/fonts/Vazirmatn-Variable-arabic.woff2")
NAME = "ZeonYar"

# ---------- mark: ring + W traced from the source ----------
src = Image.open(os.path.join(HERE, "wp-orange-source.png")).convert("RGB")
S = 4
big = src.resize((src.width * S, src.height * S), Image.LANCZOS)
a = np.asarray(big).astype(int)
white = (a[..., 0] > 190) & (a[..., 2] > 150)          # white-ish
H, W = white.shape
yy, xx = np.mgrid[0:H, 0:W]
cx = cy = W / 2
r = np.hypot(xx - cx, yy - cy)
# radii from the middle row
row = white[H // 2]
edges = np.where(np.diff(row.astype(int)) != 0)[0]
R_OUT = None
mid = H // 2
rowo = ~white[mid]
xs = np.where(rowo)[0]
R_OUT = (xs.max() - xs.min()) / 2
# inner disc radius: first orange->white transition going inwards from the ring
col = [(x, white[mid, x]) for x in range(int(xs.min()), int(cx))]
trans = [x for (x, w), (x2, w2) in zip(col, col[1:]) if w != w2]
R_IN = cx - trans[1] if len(trans) > 1 else R_OUT * 0.93
print("R_OUT", R_OUT / S, "R_IN", R_IN / S, "edges", [t / S for t in trans[:4]], file=sys.stderr)
wmask = white & (r < R_IN - 2)                           # the W only
bm = potrace.Bitmap(~wmask)
plist = bm.trace(turdsize=40, alphamax=1.1, opttolerance=0.4)
def pathd(pl, k=1.0):
    d = []
    for c in pl:
        s = c.start_point
        d.append(f"M{s.x*k:.2f},{s.y*k:.2f}")
        for seg in c.segments:
            if seg.is_corner:
                d.append(f"L{seg.c.x*k:.2f},{seg.c.y*k:.2f}L{seg.end_point.x*k:.2f},{seg.end_point.y*k:.2f}")
            else:
                d.append(f"C{seg.c1.x*k:.2f},{seg.c1.y*k:.2f} {seg.c2.x*k:.2f},{seg.c2.y*k:.2f} {seg.end_point.x*k:.2f},{seg.end_point.y*k:.2f}")
        d.append("Z")
    return "".join(d)
WPATH = pathd(plist, 1.0 / S)          # in 400x400 space
RO, RI = R_OUT / S, R_IN / S
def ring_d(cx0, r_out, r_in):
    def circ(r):
        return f"M{cx0-r:.2f},{cx0:.2f}a{r:.2f},{r:.2f} 0 1 0 {2*r:.2f},0a{r:.2f},{r:.2f} 0 1 0 {-2*r:.2f},0Z"
    return circ(r_out) + circ(r_in)
def mark_inner(fill=ORANGE, wfill="#FFFFFF"):
    return (f'<path fill="{fill}" fill-rule="evenodd" d="{ring_d(200, RO, RO - (RO-RI) * 0.0 - 0 if False else RO)}"/>')
# ring geometry: outer ring band between RO and RB (white gap) then disc RI
gap_in = RI + (RO - RI) * 0.0
def mark_group(fill=ORANGE, wfill="#FFFFFF"):
    # outer orange band: from RO down to (white gap outer edge); gap; inner disc radius RI
    # measured: ring band RO..RG, gap RG..RI, disc 0..RI  (RG found below)
    return (f'<path fill="{fill}" fill-rule="evenodd" d="{ring_d(200, RO, RG)}"/>'
            f'<circle cx="200" cy="200" r="{RI:.2f}" fill="{fill}"/>'
            f'<path fill="{wfill}" d="{WPATH}"/>')
# ring/gap: transitions list: [outer band->gap, gap->disc]
RG = cx / S - trans[0] / S
RI = cx / S - trans[1] / S
print("RO %.1f RG %.1f RI %.1f" % (RO / S * S, RG, RI), file=sys.stderr)
RO = RO / 1.0
def svg_mark(fill=ORANGE, wfill="#FFFFFF"):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 400" width="400" height="400" role="img" aria-label="ZeonYar">{mark_group(fill, wfill)}</svg>'

# ---------- wordmark: "ZeonYar" in Bitter Bold (serif, echoes the WordPress W), WP ink + yar orange ----------
EN_FONT = os.path.join(ROOT, "design/fonts/Bitter-Variable.ttf")
EN_NAME = "ZeonYar"
tt = TTFont(EN_FONT)
tt = instancer.instantiateVariableFont(tt, {"wght": 700})
buf = io.BytesIO(); tt.flavor = None; tt.save(buf)
face = hb.Face(buf.getvalue()); font = hb.Font(face)
upem = face.upem
CAP = tt["OS/2"].sCapHeight or upem * 0.7
b = hb.Buffer(); b.add_str(EN_NAME); b.guess_segment_properties()
hb.shape(font, b, {"kern": True, "liga": True})
gs = tt.getGlyphSet(); order = tt.getGlyphOrder()
x = 0; parts = []
for info, pos in zip(b.glyph_infos, b.glyph_positions):
    pen = SVGPathPen(gs)
    tp = TransformPen(pen, (1, 0, 0, -1, x + pos.x_offset, -pos.y_offset))
    gs[order[info.codepoint]].draw(tp)
    parts.append((info.cluster, pen.getCommands()))
    x += pos.x_advance
ADV = x
D_WP = "".join(c for cl, c in parts if cl < 2)
D_YAR = "".join(c for cl, c in parts if cl >= 2)

def lockup(ink, fill=ORANGE, wfill="#FFFFFF"):
    # LTR lockup: mark on the left (400 high), "ZeonYar" right of it, caps centred on the mark.
    k = 196 / CAP                     # cap height ~half the mark
    gap = 96
    tw = ADV * k
    total = 400 + gap + tw
    base = 200 + CAP * k / 2
    tr = f'translate({400 + gap:.2f} {base:.2f}) scale({k:.5f})'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total:.0f} 400" width="{total:.0f}" height="400" role="img" aria-label="ZeonYar">'
            f'<g>{mark_group(fill, wfill)}</g>'
            f'<path fill="{ink}" transform="{tr}" d="{D_WP}"/>'
            f'<path fill="{fill}" transform="{tr}" d="{D_YAR}"/></svg>')
out = lambda n, s: open(os.path.join(HERE, n), "w").write(s)
out("mark.svg", svg_mark())
out("mark-mono-white.svg", svg_mark("#FFFFFF", ORANGE))
out("lockup.svg", lockup(INK))
out("lockup-light.svg", lockup("#FFFFFF"))

def png(svg, path, size, bg=None):
    cairosvg.svg2png(bytestring=svg.encode(), write_to=path, output_width=size, output_height=size, background_color=bg)

# ---------- icons ----------
def mark_on_canvas(canvas, frac, bg=None, fill=ORANGE, wfill="#FFFFFF", radius=0):
    m = canvas * frac; o = (canvas - m) / 2
    bgr = ""
    if bg:
        bgr = f'<rect width="{canvas}" height="{canvas}" rx="{radius}" fill="{bg}"/>'
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {canvas} {canvas}" width="{canvas}" height="{canvas}">{bgr}'
            f'<g transform="translate({o:.2f} {o:.2f}) scale({m/400:.5f})">{mark_group(fill, wfill)}</g></svg>')

BG = "#FBF8F5"
if len(sys.argv) > 1 and sys.argv[1] == "icons":
    tmp = os.path.join(ROOT, "design/logo/icon-1024.png")
    png(mark_on_canvas(1024, 0.80, BG), tmp, 1024)
    fg = os.path.join(ROOT, "design/logo/icon-fg-1024.png")
    png(mark_on_canvas(1024, 0.56), fg, 1024)       # adaptive fg (safe zone 66/108)
    out("icon.svg", mark_on_canvas(1024, 0.80, BG))
    out("splash.svg", svg_mark())
    print("icons ok")

# ---------- in-app inline assets (text colour follows the theme) ----------
import re as _re
d = os.path.join(ROOT, "app/ui/src/brand"); os.makedirs(d, exist_ok=True)
def strip(s):
    return _re.sub(r' width="\d+" height="\d+"', "", s, count=1)
open(os.path.join(d, "lockup.svg"), "w").write(strip(lockup("currentColor")))
open(os.path.join(d, "mark.svg"), "w").write(strip(svg_mark()))

