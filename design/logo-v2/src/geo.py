"""Tiny geometry helpers on skia-pathops: stroke->fill, union, difference, to SVG path d."""
import pathops
from pathops import Path, PathOp, LineCap, LineJoin


def P(d_cmds):
    """build Path from list of tuples: ('M',x,y) ('L',x,y) ('C',x1,y1,x2,y2,x,y) ('Z',)"""
    p = Path()
    for c in d_cmds:
        k = c[0]
        if k == 'M': p.moveTo(c[1], c[2])
        elif k == 'L': p.lineTo(c[1], c[2])
        elif k == 'C': p.cubicTo(*c[1:7])
        elif k == 'Q': p.quadTo(*c[1:5])
        elif k == 'Z': p.close()
    return p


def line(pts, w):
    """stroked polyline with round caps/joins -> filled Path"""
    p = Path(); p.moveTo(*pts[0])
    for q in pts[1:]: p.lineTo(*q)
    p.stroke(w, LineCap.ROUND_CAP, LineJoin.ROUND_JOIN, 4)
    p.convertConicsToQuads(0.05)
    return p


def curve(cmds, w):
    p = P(cmds)
    p.stroke(w, LineCap.ROUND_CAP, LineJoin.ROUND_JOIN, 4)
    p.convertConicsToQuads(0.05)
    return p


def circle(cx, cy, r):
    k = 0.5522847498 * r
    return P([('M', cx + r, cy), ('C', cx + r, cy + k, cx + k, cy + r, cx, cy + r),
              ('C', cx - k, cy + r, cx - r, cy + k, cx - r, cy),
              ('C', cx - r, cy - k, cx - k, cy - r, cx, cy - r),
              ('C', cx + k, cy - r, cx + r, cy - k, cx + r, cy), ('Z',)])


def union(*ps):
    r = ps[0]
    for q in ps[1:]:
        r = pathops.op(r, q, PathOp.UNION, fix_winding=True)
    return r


def diff(a, b):
    return pathops.op(a, b, PathOp.DIFFERENCE, fix_winding=True)


def inter(a, b):
    return pathops.op(a, b, PathOp.INTERSECTION, fix_winding=True)


def d(path, nd=2):
    """SVG path data (cubics; quads kept as Q)."""
    out = []
    f = lambda v: ('%.*f' % (nd, v)).rstrip('0').rstrip('.')
    for verb, pts in path.segments:
        if verb == 'moveTo': out.append('M%s %s' % (f(pts[0][0]), f(pts[0][1])))
        elif verb == 'lineTo': out.append('L%s %s' % (f(pts[0][0]), f(pts[0][1])))
        elif verb == 'qCurveTo':
            # may contain implied on-curve points (TrueType style); expand
            ps = list(pts)
            if len(ps) == 2:
                out.append('Q%s %s %s %s' % (f(ps[0][0]), f(ps[0][1]), f(ps[1][0]), f(ps[1][1])))
            else:
                for i in range(len(ps) - 1):
                    c = ps[i]
                    if i < len(ps) - 2:
                        n = ps[i + 1]; e = ((c[0] + n[0]) / 2, (c[1] + n[1]) / 2)
                    else:
                        e = ps[-1]
                    out.append('Q%s %s %s %s' % (f(c[0]), f(c[1]), f(e[0]), f(e[1])))
        elif verb == 'curveTo':
            out.append('C%s %s %s %s %s %s' % tuple(f(v) for pt in pts for v in pt))
        elif verb in ('closePath', 'endPath'): out.append('Z')
    return ''.join(out)
