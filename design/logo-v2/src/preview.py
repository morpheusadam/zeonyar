"""One-page preview sheet for the WPyar mark v2."""
import io, os, re, shutil
from core import *
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter

FD = "C:/Windows/Fonts/"
def F(sz, bold=False):
    for n in (("segoeuib.ttf" if bold else "segoeui.ttf"), "arial.ttf"):
        try: return ImageFont.truetype(FD + n, sz)
        except Exception: pass
    return ImageFont.load_default()

def rr(dr, box, r, fill, outline=None, width=1):
    dr.rounded_rectangle(box, r, fill=fill, outline=outline, width=width)

def paste(base, im, xy):
    base.alpha_composite(im, xy)

def make(OUT, ls, ds, fg_svg, bg_svg, menu_svg, extra_copy=None):
    W, H = 1800, 1560
    sh = Image.new("RGBA", (W, H), (246, 241, 236, 255)); dr = ImageDraw.Draw(sh)
    dr.text((48, 30), "WPyar mark v2: open hand + spark", font=F(34, True), fill=(42, 27, 16))
    dr.text((48, 76), "Original drawing (no tracing). Brand orange to red-orange, gold flame. Scale 256 viewBox, 4 fingers + thumb, flame = hole in one-colour versions.", font=F(16), fill=(107, 85, 70))
    mk = svg(256, 256, mark_body(128, 128, 240, "grad", "p1"), grad_defs("p1"))
    mm = svg(256, 256, mark_body(128, 128, 240, "mono"))
    mw = svg(256, 256, mark_body(128, 128, 240, "white"))

    def panel(x, y, w, h, bg, title=None, tc=(107, 85, 70)):
        rr(dr, (x, y, x + w, y + h), 18, bg, (230, 218, 206), 1)
        if title: dr.text((x + 18, y + 12), title, font=F(15, True), fill=tc)

    # 1. size ladder light + dark
    sizes = (224, 128, 64, 48, 32, 24, 16)
    for row, (bg, tc, title) in enumerate(((CREAM, (107, 85, 70), "Size ladder, light"), ("#17120F", (201, 184, 170), "Size ladder, dark"))):
        x0, y0 = 48, 120 + row * 330
        panel(x0, y0, 800, 310, bg, title, tc)
        x = x0 + 30
        for s in sizes:
            im = png_img(mk, s); yy = y0 + 56 + (224 - s) // 2
            paste(sh, im, (x, yy)); dr.text((x, y0 + 288), f"{s}", font=F(12), fill=tc); x += s + 26
    # 2. variants
    x0, y0 = 880, 120
    panel(x0, y0, 872, 310, "#FFFFFF", "Variants: gradient, one-colour ink, white on orange, white on dark, ink on peach")
    tiles = [(CREAM, mk), (CREAM, mm), (ORANGE, mw), (INK, mw), (PEACH, mm)]
    for i, (bg, sv) in enumerate(tiles):
        tx = x0 + 22 + i * 168
        rr(dr, (tx, y0 + 60, tx + 152, y0 + 212), 16, bg, (230, 218, 206), 1)
        paste(sh, png_img(sv, 120), (tx + 16, y0 + 76))
    dr.text((x0 + 22, y0 + 232), "Mono and white versions cut the flame out as a real hole (works on any colour, stamps, embroidery).", font=F(14), fill=(107, 85, 70))
    dr.text((x0 + 22, y0 + 256), "Palette: #EF7828 (brand orange), #F98B2E, #CF3A1F, flame #FFE08A to #FFB13D, cream #FFF7F0, ink #1D2327.", font=F(14), fill=(107, 85, 70))
    # 3. lockups
    lw = int(re.search(r'width="(\d+)"', ls).group(1)); lh = 120; lwp = int(lw * lh / 256)
    x0, y0 = 880, 450
    panel(x0, y0, 872, 180, "#FFFFFF", "Horizontal lockup, Bitter Bold (outlined)")
    paste(sh, png_img(ls, lwp, lh), (x0 + 40, y0 + 42))
    panel(x0, y0 + 190, 872, 180, "#17120F", "Dark", (201, 184, 170))
    paste(sh, png_img(ds, lwp, lh), (x0 + 40, y0 + 232))
    # 4. phone mock + adaptive shapes
    x0, y0 = 48, 780
    panel(x0, y0, 800, 760, "#E9E2DA", "App icon on a phone home screen")
    px, py, pw, ph = x0 + 40, y0 + 50, 330, 680
    rr(dr, (px, py, px + pw, py + ph), 52, (18, 18, 20), None)
    scr = Image.new("RGBA", (pw - 16, ph - 16), (0, 0, 0, 255))
    g = np.zeros((ph - 16, pw - 16, 3), np.uint8)
    t = np.linspace(0, 1, ph - 16)[:, None]
    g[:] = (np.array([36, 52, 84]) * (1 - t) + np.array([138, 96, 120]) * t)[:, None, :].astype(np.uint8)
    scr = Image.fromarray(g).convert("RGBA")
    m = Image.new("L", scr.size, 0); ImageDraw.Draw(m).rounded_rectangle((0, 0, scr.size[0] - 1, scr.size[1] - 1), 44, fill=255)
    sh.paste(scr, (px + 8, py + 8), m)
    d2 = ImageDraw.Draw(sh)
    d2.text((px + 36, py + 24), "9:41", font=F(15, True), fill=(255, 255, 255))
    d2.rounded_rectangle((px + pw // 2 - 46, py + 18, px + pw // 2 + 46, py + 38), 10, fill=(10, 10, 10))
    leg = svg(72, 72, f'<rect x="18" y="18" width="72" height="72" rx="16" fill="{CREAM}"/>' + mark_body(54, 54, 40, "grad", "ph"), grad_defs("ph"), vb="18 18 72 72")
    icon = png_img(leg, 60)
    cols = [(86, 120, 190), (228, 98, 98), (90, 170, 120), (240, 190, 70), (140, 110, 200), (70, 160, 190), (200, 120, 160), (110, 130, 140),
            (220, 140, 80), (100, 100, 110), (90, 150, 90), (180, 80, 90), (60, 90, 140), (200, 170, 90), (120, 90, 150)]
    labels = ["Mail", "Maps", "Photos", "Notes", "Music", "Clock", "Store", "Files", "Camera", "Settings", "Phone", "Chat", "Wallet", "Weather", "Books"]
    gx0, gy0 = px + 8 + 19, py + 84
    k = 0
    for r in range(5):
        for c in range(4):
            x = gx0 + c * 72; y = gy0 + r * 98
            if (r, c) == (1, 2):
                paste(sh, icon, (x, y)); d2.text((x + 30, y + 76), "WPyar", font=F(12, True), fill=(255, 255, 255), anchor="mm")
            else:
                col = cols[k % len(cols)]; k += 1
                d2.rounded_rectangle((x, y, x + 60, y + 60), 15, fill=col)
                d2.text((x + 30, y + 76), labels[(r * 4 + c) % len(labels)], font=F(12), fill=(255, 255, 255), anchor="mm")
    for c in range(4):
        d2.rounded_rectangle((gx0 + c * 72, py + ph - 110, gx0 + c * 72 + 60, py + ph - 50), 16, fill=(255, 255, 255, 90) if False else (70, 78, 100))
    # adaptive shapes
    comp = svg(108, 108, re.sub(r'^<svg[^>]*>|</svg>$', '', bg_svg) + re.sub(r'^<svg[^>]*>|</svg>$', '', fg_svg).replace("<defs>", "<defs>", 1), "", vb="0 0 108 108")
    # build composite explicitly (defs live in fg_svg)
    fgbody = re.sub(r'^<svg[^>]*>|</svg>$', '', fg_svg)
    bgbody = re.sub(r'^<svg[^>]*>|</svg>$', '', bg_svg)
    comp = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="18 18 72 72" width="72" height="72">{bgbody}{fgbody}</svg>'
    base = png_img(comp, 144)
    sx = x0 + 410
    dr.text((sx, y0 + 60), "Adaptive icon masks (66dp safe zone)", font=F(15, True), fill=(107, 85, 70))
    for i, (nm, rad) in enumerate((("Circle", 72), ("Squircle", 46), ("Rounded square", 28))):
        m = Image.new("L", (144, 144), 0); ImageDraw.Draw(m).rounded_rectangle((0, 0, 143, 143), rad, fill=255)
        tile = Image.new("RGBA", (144, 144), (0, 0, 0, 0)); tile.paste(base, (0, 0), m)
        yy = y0 + 100 + i * 190
        rr(dr, (sx, yy - 8, sx + 360, yy + 152), 14, (246, 241, 236), (214, 202, 190), 1)
        paste(sh, tile, (sx + 12, yy)); dr.text((sx + 176, yy + 60), nm, font=F(18, True), fill=(42, 27, 16))
        paste(sh, tile.resize((48, 48), Image.LANCZOS), (sx + 176, yy + 96))
        paste(sh, tile.resize((32, 32), Image.LANCZOS), (sx + 236, yy + 104))
    # 5. WordPress admin menu
    x0, y0 = 880, 840
    panel(x0, y0, 872, 330, "#F0F0F1", "Plugin admin menu icon (20x20, single path, WordPress re-colours it)")
    menu_cols = {"normal": "#a7aaad", "hover": "#72aee6", "active": "#ffffff"}
    rr(dr, (x0 + 24, y0 + 50, x0 + 264, y0 + 310), 8, "#1d2327")
    items = [("Dashboard", False), ("Posts", False), ("Media", False), ("WPyar", True), ("Comments", False), ("Settings", False)]
    for i, (nm, act) in enumerate(items):
        yy = y0 + 62 + i * 40
        if act: dr.rectangle((x0 + 24, yy - 6, x0 + 264, yy + 30), fill="#2271b1")
        icol = menu_cols["active"] if act else menu_cols["normal"]
        if nm == "WPyar":
            paste(sh, png_img(menu_svg.replace("black", icol), 20), (x0 + 38, yy + 2))
        else:
            dr.rounded_rectangle((x0 + 40, yy + 4, x0 + 56, yy + 20), 4, outline=icol, width=2)
        dr.text((x0 + 72, yy + 12), nm, font=F(14), fill="#ffffff" if act else "#f0f0f1", anchor="lm")
    bx = x0 + 310
    for j, (lab, col, bgc) in enumerate((("normal", menu_cols["normal"], "#1d2327"), ("hover", menu_cols["hover"], "#1d2327"), ("active", menu_cols["active"], "#2271b1"))):
        rr(dr, (bx + j * 180, y0 + 56, bx + j * 180 + 160, y0 + 160), 12, bgc)
        paste(sh, png_img(menu_svg.replace("black", col), 80), (bx + j * 180 + 40, y0 + 68))
        dr.text((bx + j * 180 + 80, y0 + 176), lab + " (80 px)", font=F(13), fill=(107, 85, 70), anchor="mm")
    for j, s in enumerate((20, 20)):
        pass
    dr.text((bx, y0 + 206), "Real size (20 px):", font=F(14), fill=(107, 85, 70))
    for j, col in enumerate(menu_cols.values()):
        rr(dr, (bx + 150 + j * 54, y0 + 196, bx + 150 + j * 54 + 40, y0 + 236), 6, "#1d2327" if j < 2 else "#2271b1")
        paste(sh, png_img(menu_svg.replace("black", col), 20), (bx + 160 + j * 54, y0 + 206))
    dr.text((bx, y0 + 262), "Also 24 px and 16 px mark checks are in the size ladder (left).", font=F(13), fill=(107, 85, 70))
    out = sh.convert("RGB")
    p = os.path.join(OUT, "preview.png"); out.save(p, "PNG", optimize=True)
    if extra_copy:
        shutil.copyfile(p, extra_copy)
    return p
