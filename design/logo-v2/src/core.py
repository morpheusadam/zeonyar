"""WPyar mark v2 core geometry: open helping hand + flame (spark) in the palm."""
import math, os, sys, io
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from geo import *
import resvg_py
from pathops import Path, LineCap, LineJoin
from fontTools.pens.transformPen import TransformPen

ORANGE = "#EF7828"
INK = "#1D2327"
CREAM = "#FFF7F0"
PEACH = "#FDE7D3"


def outline(p, w):
    q = Path(p); q.stroke(w, LineCap.BUTT_CAP, LineJoin.ROUND_JOIN, 4); q.convertConicsToQuads(0.05); return q
def grow(p, r): return union(p, outline(p, 2 * r))
def shrink(p, r): return diff(p, outline(p, 2 * r))
def close(p, r): return shrink(grow(p, r), r)

CX, CY = 128, 172
def ray(deg, r0, r1, w):
    a = math.radians(deg); s, c = math.sin(a), -math.cos(a)
    return line([(CX + s * r0, CY + c * r0), (CX + s * r1, CY + c * r1)], w)

palm = P([('M',CX,CY-54),('C',CX+34,CY-54,CX+56,CY-26,CX+56,CY+6),('C',CX+56,CY+38,CX+30,CY+58,CX,CY+58),('C',CX-30,CY+58,CX-54,CY+38,CX-54,CY+6),('C',CX-54,CY-26,CX-34,CY-54,CX,CY-54),('Z',)])
fing = [ray(-41, 20, 108, 25), ray(-14, 20, 128, 26), ray(12, 20, 124, 26), ray(40, 20, 100, 24)]
thumb = line([(96, 190), (60, 176), (36, 150)], 26)
HAND = close(union(palm, *fing, thumb), 7)
FLAME = P([('M', 138, 104), ('C', 136, 130, 102, 146, 102, 176), ('C', 102, 196, 114, 207, 128, 207),
           ('C', 143, 207, 154, 196, 154, 178), ('C', 154, 164, 148, 156, 144, 148), ('C', 142, 160, 136, 164, 133, 160),
           ('C', 128, 152, 140, 126, 138, 104), ('Z',)])
CUT = diff(HAND, FLAME)          # one-colour mark (flame is a real hole)

def bbox(p):
    return p.bounds  # (xmin, ymin, xmax, ymax)

HB = bbox(HAND)
HW, HH = HB[2] - HB[0], HB[3] - HB[1]
HCX, HCY = (HB[0] + HB[2]) / 2, (HB[1] + HB[3]) / 2

def xf(p, s, tx, ty):
    q = Path(); p.draw(TransformPen(q.getPen(), (s, 0, 0, s, tx, ty))); return q

def place(p, cx, cy, size):
    """scale mark so its larger bbox side == size, bbox centre at (cx, cy)"""
    s = size / max(HW, HH)
    return xf(p, s, cx - HCX * s, cy - HCY * s)

def grad_defs(i="m"):
    return (f'<linearGradient id="{i}h" x1=".18" y1="0" x2=".82" y2="1">'
            f'<stop offset="0" stop-color="#F98B2E"/><stop offset=".5" stop-color="#EF7828"/><stop offset="1" stop-color="#CF3A1F"/></linearGradient>'
            f'<linearGradient id="{i}f" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="#FFE08A"/><stop offset="1" stop-color="#FFB13D"/></linearGradient>')

def mark_body(cx, cy, size, kind="grad", i="m", color=INK):
    """SVG fragment (paths only) for the mark; kind grad|mono|white. gradients need grad_defs(i) in <defs>."""
    if kind == "grad":
        return (f'<path fill="url(#{i}h)" d="{d(place(HAND, cx, cy, size))}"/>'
                f'<path fill="url(#{i}f)" d="{d(place(FLAME, cx, cy, size))}"/>')
    col = "#fff" if kind == "white" else color
    return f'<path fill="{col}" d="{d(place(CUT, cx, cy, size))}"/>'

def svg(w, h, body, defs="", vb=None, extra=""):
    vb = vb or f"0 0 {w} {h}"
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" width="{w}" height="{h}"{extra}>'
            f'{("<defs>" + defs + "</defs>") if defs else ""}{body}</svg>')

def render(s, w, h=None):
    return bytes(resvg_py.svg_to_bytes(svg_string=s, width=w, height=h or w, background=None))

def png_img(s, w, h=None):
    from PIL import Image
    return Image.open(io.BytesIO(render(s, w, h))).convert("RGBA")
