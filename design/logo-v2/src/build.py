"""Generate the ZeonYar mark v2 kit. Run:  python build.py <repo_root>
Needs: skia-pathops, resvg_py, fontTools, uharfbuzz, Pillow, numpy.
Mark = open helping hand with a flame (spark) in the palm, drawn from scratch (no tracing)."""
import io, os, re, struct, base64, sys, shutil
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from core import *
import numpy as np
from PIL import Image, ImageDraw, ImageFont
import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools.pens.svgPathPen import SVGPathPen

REPO = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else os.path.abspath(os.path.join(HERE, "..", "..", ".."))
OUT = os.path.join(REPO, "design", "logo-v2")
FONT = os.path.join(REPO, "design", "fonts", "Bitter-Variable.ttf")
WORK_PREVIEW_COPY = os.environ.get("PREVIEW_COPY")  # optional extra destination for preview.png
BROWN = "#2A1B10"     # warm ink used by hero/social
LIGHT_TXT = "#F5EDE6"
MUTED = "#6B5546"


def wr(rel, data):
    p = os.path.join(OUT, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "wb" if isinstance(data, bytes) else "w", **({} if isinstance(data, bytes) else {"encoding": "utf8", "newline": "\n"})) as f:
        f.write(data)
    return p


def save_png(img, rel):
    b = io.BytesIO(); img.save(b, "PNG", optimize=True); return wr(rel, b.getvalue())


# ------------------------------------------------------------------ text outlines
_fonts = {}
def font(w):
    if w not in _fonts:
        tt = instancer.instantiateVariableFont(TTFont(FONT), {"wght": w})
        b = io.BytesIO(); tt.save(b); data = b.getvalue()
        _fonts[w] = (TTFont(io.BytesIO(data)), hb.Font(hb.Face(data)), data)
    return _fonts[w]

def ntos(v): return ("%.2f" % v).rstrip("0").rstrip(".")

def shape(text, size, x0, y0, wght=700):
    tt, hf, _ = font(wght)
    buf = hb.Buffer(); buf.add_str(text); buf.guess_segment_properties(); hb.shape(hf, buf, {"kern": True})
    s = size / tt["head"].unitsPerEm; gs = tt.getGlyphSet(); order = tt.getGlyphOrder()
    x = x0; out = []
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
        pen = SVGPathPen(gs, ntos=ntos)
        gs[order[info.codepoint]].draw(TransformPen(pen, (s, 0, 0, -s, x + pos.x_offset * s, y0 - pos.y_offset * s)))
        out.append((info.cluster, pen.getCommands())); x += pos.x_advance * s
    return out, x

def cap_height(wght=700):
    tt = font(wght)[0]; return tt["OS/2"].sCapHeight / tt["head"].unitsPerEm

def word_paths(text, split, size, x0, y0, c1, c2, wght=700):
    gl, xe = shape(text, size, x0, y0, wght)
    a = "".join(c for k, c in gl if k < split); b = "".join(c for k, c in gl if k >= split)
    s = (f'<path fill="{c1}" d="{a}"/>' if a else "") + (f'<path fill="{c2}" d="{b}"/>' if b else "")
    return s, xe

def lockup_body(x, cy, msize, fsize, c1, c2, kind="grad", i="lk"):
    """mark (height msize) + WPyar wordmark; returns (body, right_edge_x)"""
    mw = HW / HH * msize
    body = mark_body(x + mw / 2, cy, msize, kind, i)
    base = cy + cap_height() * fsize / 2
    tx = x + mw + 0.17 * msize
    t, xe = word_paths("WPyar", 2, fsize, tx, base, c1, c2)
    return body + t, xe

def lockup_svg(wp_col, kind="grad", i="lk"):
    msize, fsize = 216, 158
    body, xe = lockup_body(10, 128, msize, fsize, wp_col, ORANGE, kind, i)
    w = int(round(xe + 10))
    return svg(w, 256, body, grad_defs(i) if kind == "grad" else ""), w


# ------------------------------------------------------------------ plain marks
MARK_SIZE = 224
def mark_svg(kind):
    return svg(256, 256, mark_body(128, 128, MARK_SIZE, kind, "m", INK), grad_defs("m") if kind == "grad" else "")

def build_marks():
    for kind, name in (("grad", "mark"), ("mono", "mark-mono"), ("white", "mark-white")):
        wr(name + ".svg", mark_svg(kind))
    s = mark_svg("grad")
    for n in (1024, 512, 192, 48):
        save_png(png_img(s, n), f"png/mark-{n}.png")
    ls, _ = lockup_svg(BROWN, "grad"); wr("lockup-light.svg", ls)
    ds, _ = lockup_svg(LIGHT_TXT, "grad"); wr("lockup-dark.svg", ds)
    for nm, sv in (("lockup-light", ls), ("lockup-dark", ds)):
        w = int(re.search(r'width="(\d+)"', sv).group(1))
        save_png(png_img(sv, 1200, int(round(1200 * 256 / w))), f"png/{nm}-1200.png")
    return ls, ds


# ------------------------------------------------------------------ Android
def fit_radius(size0=50.0):
    """scale so that the mark lies inside the 66dp (r=33) safe circle of the 108dp grid."""
    s = svg(108, 108, f'<path fill="#000" d="{d(place(HAND, 54, 54, size0))}"/>')
    a = np.array(png_img(s, 1080))[:, :, 3] > 8
    ys, xs = np.nonzero(a)
    r = np.sqrt((xs + .5 - 540) ** 2 + (ys + .5 - 540) ** 2).max() / 10.0
    return size0 * 32.6 / r

def build_android():
    fs = fit_radius()
    fg_grad = svg(108, 108, mark_body(54, 54, fs, "grad", "a"), grad_defs("a"))
    fg_mono = svg(108, 108, mark_body(54, 54, fs, "white"))
    bg = svg(108, 108, f'<rect width="108" height="108" fill="{CREAM}"/>')
    wr("android/ic_launcher_foreground.svg", fg_grad)
    wr("android/ic_launcher_monochrome.svg", fg_mono)
    wr("android/ic_launcher_background.svg", bg)
    dens = {"mdpi": 1, "hdpi": 1.5, "xhdpi": 2, "xxhdpi": 3, "xxxhdpi": 4}
    # legacy icons show the central 72dp; mark a touch smaller there
    ls = fs * 0.9
    leg_mark = mark_body(54, 54, ls, "grad", "l"); gd = grad_defs("l")
    sq = svg(72, 72, f'<rect x="18" y="18" width="72" height="72" rx="16" fill="{CREAM}"/>' + leg_mark, gd, vb="18 18 72 72")
    rd = svg(72, 72, f'<circle cx="54" cy="54" r="36" fill="{CREAM}"/>' + leg_mark, gd, vb="18 18 72 72")
    for dn, k in dens.items():
        px, lp = int(round(108 * k)), int(round(48 * k))
        base = f"android/mipmap-{dn}/"
        save_png(png_img(fg_grad, px), base + "ic_launcher_foreground.png")
        save_png(png_img(fg_mono, px), base + "ic_launcher_monochrome.png")
        save_png(png_img(bg, px), base + "ic_launcher_background.png")
        save_png(png_img(sq, lp), base + "ic_launcher.png")
        save_png(png_img(rd, lp), base + "ic_launcher_round.png")
    wr("android/values/ic_launcher_background.xml",
       '<?xml version="1.0" encoding="utf-8"?>\n<resources>\n  <color name="ic_launcher_background">#FFF7F0</color>\n</resources>\n')
    wr("android/mipmap-anydpi-v26/ic_launcher.xml",
       '<?xml version="1.0" encoding="utf-8"?>\n<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">\n'
       '  <foreground android:drawable="@mipmap/ic_launcher_foreground"/>\n'
       '  <background android:drawable="@color/ic_launcher_background"/>\n'
       '  <monochrome android:drawable="@mipmap/ic_launcher_monochrome"/>\n</adaptive-icon>\n')
    # Play Store 512 (square, full bleed; Play applies its own mask)
    play = svg(512, 512, f'<rect width="512" height="512" fill="{CREAM}"/>' + mark_body(256, 256, 512 * 0.62, "grad", "p"), grad_defs("p"))
    save_png(png_img(play, 512), "android/play-store-512.png")
    return fs, fg_grad, bg


# ------------------------------------------------------------------ iOS, favicon, WP.org, menu icon
def square_icon(n, frac=0.62, bg=CREAM):
    s = svg(n, n, f'<rect width="{n}" height="{n}" fill="{bg}"/>' + mark_body(n / 2, n / 2, n * frac, "grad", "q"), grad_defs("q"))
    return png_img(s, n)

def write_ico(path, imgs):
    blobs = []
    for im in imgs:
        b = io.BytesIO(); im.save(b, "PNG"); blobs.append((im.size[0], b.getvalue()))
    head = struct.pack("<HHH", 0, 1, len(blobs)); off = 6 + 16 * len(blobs); ent = b""; data = b""
    for w, bl in blobs:
        ent += struct.pack("<BBBBHHII", w % 256, w % 256, 0, 0, 1, 32, len(bl), off + len(data)); data += bl
    open(path, "wb").write(head + ent + data)

def build_misc():
    ios = square_icon(1024, 0.64).convert("RGB")
    save_png(ios, "ios/AppIcon-1024.png")
    # favicon: transparent, mark fills the box (small sizes need every pixel)
    fav = svg(256, 256, mark_body(128, 128, 250, "grad", "f"), grad_defs("f"))
    write_ico(os.path.join(OUT, "favicon.ico"), [png_img(fav, n) for n in (16, 32, 48, 64)])
    # WordPress.org icons
    for n in (128, 256):
        save_png(square_icon(n, 0.64), f"wordpress-org/icon-{n}x{n}.png")
    # admin menu icon: 20x20, one path, flame is a hole, black fill (WP re-colours it)
    mp = d(place(CUT, 10, 10, 19), 2)
    menu = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="20" height="20"><path fill="black" fill-rule="evenodd" d="{mp}"/></svg>'
    wr("plugin/menu-icon.svg", menu)
    wr("plugin/menu-icon.base64.txt", "data:image/svg+xml;base64," + base64.b64encode(menu.encode()).decode() + "\n")
    # plugin header / empty-state mark (inlined by logo_svg()) and in-app copies
    wr("plugin/logo-mark.svg", mark_svg("grad"))
    wr("app/mark.svg", mark_svg("grad"))
    cbody, xe = lockup_body(10, 128, 216, 158, "currentColor", ORANGE, "grad", "al")
    wr("app/lockup.svg", svg(int(round(xe + 10)), 256, cbody, grad_defs("al")))
    return menu


# ------------------------------------------------------------------ WordPress.org banners
def banner_svg():
    W, H = 1544, 500
    defs = ('<linearGradient id="bb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFF7F0"/><stop offset="1" stop-color="#FDE7D3"/></linearGradient>'
            + grad_defs("bn"))
    body = f'<rect width="{W}" height="{H}" fill="url(#bb)"/>'
    # faint watermark, cropped on the right
    body += f'<path fill="{ORANGE}" fill-opacity=".10" d="{d(place(CUT, 1330, 270, 560))}"/>'
    lb, xe = lockup_body(96, 190, 180, 128, BROWN, ORANGE, "grad", "bn")
    body += lb
    tag, _ = word_paths("Manage WordPress and WooCommerce from your phone.", 999, 38, 100, 372, MUTED, MUTED, wght=500)
    body += tag
    return svg(W, H, body, defs)

def build_banners():
    b = banner_svg()
    wr("wordpress-org/banner-source.svg", b)
    save_png(png_img(b, 1544, 500), "wordpress-org/banner-1544x500.png")
    save_png(png_img(b, 772, 250), "wordpress-org/banner-772x250.png")


# ------------------------------------------------------------------ docs/brand
def build_docs():
    for nm, disc, ring_col in (("hero-light", PEACH, None), ("hero-dark", "#2E2118", None)):
        p = os.path.join(REPO, "docs", "brand", nm + ".svg")
        s = open(p, encoding="utf8").read()
        a = s.index('<circle cx="200" cy="170" r="74"')
        end_tok = '<circle cx="200" cy="171" r="5" fill="#fff"/>'
        b = s.index(end_tok) + len(end_tok)
        new = f'<circle cx="200" cy="170" r="74" fill="{disc}"/>\n' + mark_body(200, 170, 114, "grad", "hm")
        s = s[:a] + new + s[b:]
        s = s.replace("</style></defs>", "</style>" + grad_defs("hm") + "</defs>", 1)
        open(p, "w", encoding="utf8", newline="\n").write(s)
    # social preview: repaint the old logo area with the fitted background plane, then draw the new lockup
    p = os.path.join(REPO, "docs", "brand", "social-preview.png")
    im = Image.open(p).convert("RGB"); a = np.array(im).astype(float)
    H, W = a.shape[:2]
    ys, xs = np.mgrid[0:H, 0:W]
    m = np.zeros((H, W), bool); m[:, 8:52] = True; m[8:62, 8:640] = True
    A = np.c_[xs[m], ys[m], np.ones(m.sum())]
    coef = [np.linalg.lstsq(A, a[:, :, c][m], rcond=None)[0] for c in range(3)]
    res = max(np.abs(A @ coef[c] - a[:, :, c][m]).max() for c in range(3))
    x0, x1, y0, y1 = 56, 600, 72, 228
    for c in range(3):
        a[y0:y1, x0:x1, c] = coef[c][0] * xs[y0:y1, x0:x1] + coef[c][1] * ys[y0:y1, x0:x1] + coef[c][2]
    base = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)).convert("RGBA")
    lb, xe = lockup_body(10, 128, 216, 158, BROWN, ORANGE, "grad", "sp")
    lw = int(round(xe + 10)); sv = svg(lw, 256, lb, grad_defs("sp"))
    hgt = 150; wid = int(round(lw * hgt / 256))
    lk = png_img(sv, wid, hgt)
    base.alpha_composite(lk, (74, 150 - hgt // 2))
    base.convert("RGB").save(p, "PNG", optimize=True)
    return res


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    ls, ds = build_marks()
    fs, fg, bg = build_android()
    menu = build_misc()
    build_banners()
    res = build_docs()
    print("android fg size %.2f; social plane-fit max residual %.1f" % (fs, res))
    import preview
    preview.make(OUT, ls, ds, fg, bg, menu, WORK_PREVIEW_COPY)
    print("done")
