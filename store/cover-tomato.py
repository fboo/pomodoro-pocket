"""Composite the app icon's tomato into the handheld screen on the Store cover.

The cover is a flat illustration and the screen is a quad, so the icon's tomato
is resampled through that quad's perspective. The icon's cream background is
keyed out in its own pixel space (so no pale rim survives the downscale), the
old ring is wiped back to the screen's cream while the four page dots are
spared, and a soft shadow is drawn under the fruit the way the app's own home
page draws one.
"""
import math
from collections import deque

from PIL import Image

COVER = '/Users/fboo/Documents/GizLets/store/cover.jpg'
ICON = '/Users/fboo/Documents/00非卟ONE/UI设计/番茄钟/切图/icon.png'
OUT = '/tmp/cover_new.png'

TL = (912, 176)
TR = (1245, 192)
BR = (1192, 499)
BL = (859, 480)
SCREEN_CREAM = (253, 247, 235)
ICON_CREAM = (254, 244, 218)
SHADOW = (196, 178, 158)

B = (TR[0] - TL[0], TR[1] - TL[1])
C = (BL[0] - TL[0], BL[1] - TL[1])
Dv = (TL[0] - TR[0] - BL[0] + BR[0], TL[1] - TR[1] - BL[1] + BR[1])

SHADOW_U, SHADOW_V = 0.5, 0.775
SHADOW_RU, SHADOW_RV = 0.17, 0.020


def quad_forward(u, v):
    return (TL[0] + B[0] * u + C[0] * v + Dv[0] * u * v,
            TL[1] + B[1] * u + C[1] * v + Dv[1] * u * v)


def quad_inverse(x, y):
    u, v = 0.5, 0.5
    for _ in range(12):
        px, py = quad_forward(u, v)
        f0, f1 = px - x, py - y
        ju = (B[0] + Dv[0] * v, B[1] + Dv[1] * v)
        jv = (C[0] + Dv[0] * u, C[1] + Dv[1] * u)
        det = ju[0] * jv[1] - ju[1] * jv[0]
        if abs(det) < 1e-9:
            break
        u -= (f0 * jv[1] - f1 * jv[0]) / det
        v -= (-f0 * ju[1] + f1 * ju[0]) / det
    return u, v


def quad_bbox():
    xs = [quad_forward(u, v)[0] for u in (0, 1) for v in (0, 1)]
    ys = [quad_forward(u, v)[1] for u in (0, 1) for v in (0, 1)]
    return int(min(xs)) - 1, int(min(ys)) - 1, int(max(xs)) + 1, int(max(ys)) + 1


def inside_mask(margin=0.02):
    x0, y0, x1, y1 = quad_bbox()
    mask = {}
    for y in range(y0, y1 + 1):
        for x in range(x0, x1 + 1):
            u, v = quad_inverse(x, y)
            if margin <= u <= 1 - margin and margin <= v <= 1 - margin:
                mask[(x, y)] = (u, v)
    return mask


def find_dots(pixels):
    """The four page dots: small round red blobs along the bottom of the screen."""
    mask = inside_mask(0.03)
    red = {p for p in mask
           if pixels[p][0] > 150 and pixels[p][1] < 130 and pixels[p][2] < 120}
    seen, dots = set(), []
    for seed in red:
        if seed in seen:
            continue
        stack, blob = [seed], []
        seen.add(seed)
        while stack:
            p = stack.pop()
            blob.append(p)
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                n = (p[0] + dx, p[1] + dy)
                if n in red and n not in seen:
                    seen.add(n)
                    stack.append(n)
        xs = [p[0] for p in blob]
        ys = [p[1] for p in blob]
        w, h = max(xs) - min(xs) + 1, max(ys) - min(ys) + 1
        if 20 <= len(blob) <= 200 and abs(w - h) <= 3 and 5 <= w <= 14:
            dots.append((min(xs), min(ys), max(xs), max(ys)))
    dots.sort()
    return dots


def build_icon_layer():
    """The icon as premultiplied colour plus coverage, its cream keyed out.

    The cream is found by flooding in from the border rather than by colour
    alone: the clock's white ticks are as pale as the cream, but the fruit
    encloses them, so they stay while the background goes.
    """
    icon = Image.open(ICON).convert('RGB')
    size = icon.size[0]
    ip = icon.load()

    def close_to_cream(c):
        return math.sqrt(sum((a - b) ** 2 for a, b in zip(c, ICON_CREAM))) < 45

    background = set()
    queue = deque()
    for i in range(size):
        for p in ((i, 0), (i, size - 1), (0, i), (size - 1, i)):
            if p not in background and close_to_cream(ip[p]):
                background.add(p)
                queue.append(p)
    while queue:
        x, y = queue.popleft()
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n = (x + dx, y + dy)
            if 0 <= n[0] < size and 0 <= n[1] < size and n not in background:
                if close_to_cream(ip[n]):
                    background.add(n)
                    queue.append(n)

    layer = [[(0.0, 0.0, 0.0, 0.0)] * size for _ in range(size)]
    for y in range(size):
        for x in range(size):
            # The icon's own shadow is left out: the cover's art carries none.
            if (x, y) in background or y > size * 0.88:
                continue
            c = ip[x, y]
            layer[y][x] = (float(c[0]), float(c[1]), float(c[2]), 1.0)
    return layer, size


def sample(layer, size, x, y):
    x = min(max(x, 0.0), size - 1.001)
    y = min(max(y, 0.0), size - 1.001)
    x0, y0 = int(x), int(y)
    fx, fy = x - x0, y - y0
    x1, y1 = min(x0 + 1, size - 1), min(y0 + 1, size - 1)
    out = [0.0] * 4
    for k in range(4):
        c00 = layer[y0][x0][k]
        c10 = layer[y0][x1][k]
        c01 = layer[y1][x0][k]
        c11 = layer[y1][x1][k]
        out[k] = (c00 * (1 - fx) * (1 - fy) + c10 * fx * (1 - fy)
                  + c01 * (1 - fx) * fy + c11 * fx * fy)
    return out


def main():
    cover = Image.open(COVER).convert('RGB')
    pixels = cover.load()
    dots = find_dots(pixels)
    print('dots', dots)

    out = cover.copy()
    op = out.load()

    spared = set()
    for x0, y0, x1, y1 in dots:
        for y in range(y0 - 3, y1 + 4):
            for x in range(x0 - 3, x1 + 4):
                spared.add((x, y))

    wiped = 0
    for p in inside_mask(0.02):
        if p in spared:
            continue
        if math.sqrt(sum((a - b) ** 2 for a, b in zip(pixels[p], SCREEN_CREAM))) > 10:
            op[p] = SCREEN_CREAM
            wiped += 1
    print('wiped', wiped)

    # No shadow on the screen: the flat art the cover is drawn in has none, and
    # at this size a painted one only reads as a stray band.
    x0, y0, x1, y1 = quad_bbox()

    layer, size = build_icon_layer()
    u0, u1 = 0.12, 0.88
    v0, v1 = 0.005, 0.80
    xs = [quad_forward(u, v)[0] for u in (u0, u1) for v in (v0, v1)]
    ys = [quad_forward(u, v)[1] for u in (u0, u1) for v in (v0, v1)]
    drawn = 0
    for y in range(int(min(ys)) - 2, int(max(ys)) + 3):
        for x in range(int(min(xs)) - 2, int(max(xs)) + 3):
            qu, qv = quad_inverse(x, y)
            su = (qu - u0) / (u1 - u0)
            sv = (qv - v0) / (v1 - v0)
            if not (-0.01 <= su <= 1.01 and -0.01 <= sv <= 1.01):
                continue
            pr, pg, pb, a = sample(layer, size, min(max(su, 0.0), 1.0) * (size - 1),
                                   min(max(sv, 0.0), 1.0) * (size - 1))
            if a <= 0.004:
                continue
            base = op[x, y]
            op[x, y] = (int(round(base[0] * (1 - a) + pr)),
                        int(round(base[1] * (1 - a) + pg)),
                        int(round(base[2] * (1 - a) + pb)))
            drawn += 1
    print('drawn', drawn)

    out.save(OUT)
    print('saved', OUT)


if __name__ == '__main__':
    main()
