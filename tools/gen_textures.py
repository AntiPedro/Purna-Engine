# Adapted from yuxbie/engine (Sentez Engine), owner's permission
import sys, os
import numpy as np
from PIL import Image

S = 512
OUT = sys.argv[1] if len(sys.argv) > 1 else "out"


def z(n):
    return (n - n.mean()) / (n.std() + 1e-9)


def u(n, k=0.25):
    return np.clip(z(n) * k + 0.5, 0, 1)


def fnoise(beta, seed, ax=1.0, ay=1.0):
    r = np.random.default_rng(seed)
    F = np.fft.fft2(r.standard_normal((S, S)))
    fy = np.fft.fftfreq(S)[:, None] * ay
    fx = np.fft.fftfreq(S)[None, :] * ax
    f = np.sqrt(fx ** 2 + fy ** 2)
    f[0, 0] = 1
    F = F * f ** (-beta / 2)
    F[0, 0] = 0
    return z(np.fft.ifft2(F).real)


def grid():
    y, x = np.mgrid[0:S, 0:S].astype(np.float32) / S
    return x, y


def voronoi(g, seed):
    r = np.random.default_rng(seed)
    jx = r.random((g, g)).astype(np.float32)
    jy = r.random((g, g)).astype(np.float32)
    idv = r.random((g, g)).astype(np.float32)
    x, y = grid()
    gx, gy = x * g, y * g
    cx, cy = np.floor(gx).astype(int), np.floor(gy).astype(int)
    f1 = np.full((S, S), 9.0, np.float32)
    f2 = np.full((S, S), 9.0, np.float32)
    cid = np.zeros((S, S), np.float32)
    for di in (-2, -1, 0, 1, 2):
        for dj in (-2, -1, 0, 1, 2):
            iy, ix = cy + di, cx + dj
            my, mx = iy % g, ix % g
            d = np.hypot(gx - (ix + jx[my, mx]), gy - (iy + jy[my, mx]))
            nearer = d < f1
            f2 = np.where(nearer, f1, np.minimum(f2, d))
            cid = np.where(nearer, idv[my, mx], cid)
            f1 = np.where(nearer, d, f1)
    return f1, f2, cid


def brick(rows, cols, offset, gap, bevel, seed, jitter=0.0):
    r = np.random.default_rng(seed)
    tab = r.random((rows, cols)).astype(np.float32)
    x, y = grid()
    ry = y * rows
    row = np.floor(ry).astype(int)
    fy = ry - row
    rx = x * cols + (row % 2) * offset
    col = np.floor(rx).astype(int)
    fx = rx - col
    cw, ch = S / cols, S / rows
    d = np.minimum(np.minimum(fx, 1 - fx) * cw, np.minimum(fy, 1 - fy) * ch)
    m = np.clip((d - gap) / bevel, 0, 1)
    m = m * m * (3 - 2 * m)
    return m, tab[row % rows, col % cols]


def ss(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# each recipe returns (height 0..1, albedo raw, roughness 0..1)
def asphalt():
    n = fnoise(1.2, 1); sp = fnoise(0.0, 2)
    h = u(n, .15) * .5 + u(sp, .35) * .5
    return h, u(sp, .3), .88 + .1 * u(n)

def basalt():
    f1, f2, c = voronoi(7, 3)
    e = ss(0, .12, f2 - f1)
    n = fnoise(2.2, 4)
    return e * .7 + u(n, .15) * .3, e * .6 + c * .25 + u(n) * .15, .75 + .15 * u(n)

def brick_m():
    m, c = brick(8, 4, .5, 3, 5, 5)
    n = fnoise(1.6, 6)
    h = m * (.75 + .1 * c) + u(n, .12) * .15
    return h, m * (.55 + .35 * c) + u(n, .1) * .1 + (1 - m) * .1, .85 - .1 * m

def cardboard():
    x, y = grid(); n = fnoise(1.5, 7, ax=1, ay=4)
    h = .5 + .25 * np.sin(x * 2 * np.pi * 24) + u(n, .12) * .25
    return h, u(n, .22) * .7 + .15, .92 + 0 * h

def carpet():
    n = fnoise(0.2, 8); w = fnoise(1.2, 9)
    return u(n, .3), u(n, .25) * .6 + u(w, .2) * .4, .98 + 0 * n

def ceramic():
    m, c = brick(4, 4, 0, 6, 8, 10)
    n = fnoise(2.5, 11)
    return m * .95 + .05 * u(n), .78 + .12 * (1 - m) * -1 + .06 * c + u(n, .05) * .05 - .25 * (1 - m), .2 + .6 * (1 - m)

def clay():
    x, y = grid(); rows = 8
    ry = y * rows; fy = ry - np.floor(ry); row = np.floor(ry).astype(int)
    fx = (x * 8 + (row % 2) * .5) % 1
    curve = np.sin(fx * np.pi)
    h = curve * (.55 + .45 * fy)
    n = fnoise(1.8, 12)
    return h + u(n, .08) * .2, .45 + .35 * fy * curve + u(n, .12) * .2, .7 + 0 * h

def cobble():
    f1, f2, c = voronoi(9, 13)
    dome = ss(.0, .55, f2 - f1 + .15 * (.5 - f1))
    n = fnoise(2.0, 14)
    return dome * .85 + u(n, .1) * .15, dome * (.5 + .3 * c) + u(n) * .15 + .05, .85 + 0 * dome

def concrete():
    a = fnoise(1.8, 15); b = fnoise(0.8, 16)
    pits = ss(1.6, 2.6, z(fnoise(0.0, 17)))
    return u(a, .12) * .6 + u(b, .2) * .3 - pits * .2 + .2, u(a, .2) * .6 + u(b, .15) * .4 - pits * .3, .8 + .15 * u(a)

def corroded():
    a = fnoise(2.0, 18); b = fnoise(0.8, 19)
    x, y = grid(); sc = fnoise(0.5, 20, ax=1, ay=12)
    blot = ss(-.3, 1.0, a)
    return blot * .6 + u(b, .15) * .3 + u(sc, .1) * .1, blot * .7 + u(b) * .3, .5 + .4 * blot

def lava():
    f1, f2, c = voronoi(6, 21)
    crack = 1 - ss(0, .1, f2 - f1)
    n = fnoise(2.0, 22)
    return (1 - crack) * .8 + u(n, .15) * .2, crack * .9 + (1 - crack) * (.15 + u(n, .15) * .2), .9 - .5 * crack

def diamond():
    x, y = grid()
    a = (x + y) * 8 % 1; b = (x - y) * 8 % 1
    ex = (x * 16) % 1; ey = (y * 16) % 1
    u1 = np.abs(((x + y) * 8) % 1 - .5) * 2; v1 = np.abs(((x - y) * 8) % 1 - .5) * 2
    bump = ss(.55, .15, np.maximum(u1 * .55, v1 * 1.0)) * ((np.floor((x + y) * 8) + np.floor((x - y) * 8)) % 2)
    n = fnoise(1.5, 23)
    return .15 + bump * .8 + u(n, .05) * .05, .3 + bump * .5 + u(n, .15) * .2, .45 - .15 * bump

def fabric():
    x, y = grid(); k = 2 * np.pi * 40
    w = (np.sin(x * k) * .5 + .5) * (np.sin(y * k) * .5 + .5)
    over = ((np.floor(x * 40) + np.floor(y * 40)) % 2)
    wv = np.where(over > 0, np.sin(x * k) * .5 + .5, np.sin(y * k) * .5 + .5)
    n = fnoise(0.8, 24)
    return wv * .7 + u(n, .1) * .3, wv * .5 + u(n, .2) * .5, .95 + 0 * wv

def foil():
    n = np.abs(fnoise(2.0, 25)); m = np.abs(fnoise(1.2, 26))
    h = u(-(n + m), .2)
    return h, .5 + .2 * h + u(fnoise(0, 27), .1) * .1, .25 + .15 * (1 - h)

def glacier():
    n = fnoise(2.6, 28); f1, f2, c = voronoi(4, 29)
    crack = 1 - ss(0, .06, f2 - f1)
    return u(n, .2) * .8 + crack * -.06 + .1, .75 - .1 * crack + u(n, .2) * .25, .18 + .1 * crack

def granite():
    a = fnoise(0.2, 30); b = fnoise(1.4, 31)
    sp = ss(.0, 1.2, z(fnoise(-0.4, 32)))
    return u(a, .12) * .5 + u(b, .15) * .5, u(a, .35) * .5 + sp * .5, .55 + .2 * u(b)

def grass():
    x, y = grid(); a = fnoise(0.6, 33, ax=1, ay=.25); b = fnoise(2.4, 34)
    return u(a, .3), u(a, .22) * .5 + u(b, .2) * .5, .9 + 0 * a

def ground():
    f1, f2, c = voronoi(14, 35); a = fnoise(2.0, 36); b = fnoise(0.8, 37)
    peb = ss(.45, .0, f1) * (c > .55)
    return u(a, .15) * .6 + peb * .4, u(a, .2) * .5 + u(b, .2) * .3 + peb * .2, .9 + 0 * a

def ice():
    n = fnoise(3.0, 38); f1, f2, c = voronoi(3, 39)
    crack = 1 - ss(0, .04, f2 - f1)
    return u(n, .12) * .9 + .1 - crack * .08, .8 + u(n, .08) * .2 - crack * .08, .08 + .12 * u(n) + .15 * crack

def leafy():
    f1, f2, c = voronoi(16, 40); a = fnoise(1.6, 41)
    leaf = ss(.6, .1, f1)
    return leaf * .6 + u(a, .15) * .4, c * .5 + leaf * .25 + u(a, .15) * .25, .85 + 0 * a

def leather():
    f1, f2, c = voronoi(30, 42); a = fnoise(1.4, 43)
    pore = ss(0, .18, f2 - f1)
    return pore * .8 + u(a, .1) * .2, pore * .5 + c * .15 + u(a, .15) * .35, .55 + .25 * (1 - pore)

def limestone():
    x, y = grid(); a = fnoise(2.0, 44); b = fnoise(1.0, 45)
    band = np.sin((y + a * .02) * 2 * np.pi * 12) * .5 + .5
    pits = ss(1.4, 2.4, z(fnoise(0.0, 46)))
    return u(a, .12) * .5 + band * .2 + u(b, .1) * .3 - pits * .25, u(a, .15) * .5 + band * .25 + u(b, .12) * .25 - pits * .25, .85 + 0 * a

def marble():
    x, y = grid(); a = fnoise(2.4, 47); b = fnoise(1.0, 48)
    v = np.abs(np.sin((x * 2 + y * 3) * np.pi * 2 + a * 2.2))
    vein = 1 - ss(0, .35, v)
    return u(b, .05) * .1 + .5, .85 - .45 * vein * (.5 + .5 * u(b)) + u(b, .05) * .05, .2 + .2 * vein

def metal():
    n = fnoise(1.2, 49, ax=.06, ay=1.0); m = fnoise(0.5, 50, ax=.1, ay=1.0)
    return u(n, .1) * .6 + u(m, .1) * .4, .6 + u(n, .1) * .25 + u(m, .1) * .15, .32 + .15 * u(m)

def mud():
    a = fnoise(3.2, 51); b = fnoise(1.6, 52); f1, f2, c = voronoi(5, 53)
    crack = 1 - ss(0, .05, f2 - f1)
    return u(a, .18) * .8 + u(b, .1) * .2 - crack * .05, u(a, .25) * .6 + u(b, .2) * .4 - crack * .08, .55 + .3 * u(a)

def pavement():
    m, c = brick(3, 3, 0, 4, 6, 54); n = fnoise(1.8, 55); g = fnoise(0.2, 56)
    return m * (.8 + .1 * c) + u(n, .1) * .1, m * (.5 + .3 * c) + u(g, .2) * .2, .85 + 0 * m

def pebble():
    f1, f2, c = voronoi(12, 57); n = fnoise(1.5, 58)
    dome = np.sqrt(np.clip(1 - (f1 / .62) ** 2, 0, 1))
    return dome * .9 + u(n, .08) * .1, dome * (.45 + .4 * c) + .1, .6 + 0 * n

def plaster():
    a = fnoise(2.2, 59); b = fnoise(0.6, 60)
    return u(a, .12) * .5 + u(b, .1) * .5, .5 + u(a, .12) * .3 + u(b, .1) * .2, .9 + 0 * a

def rock():
    a = fnoise(2.6, 61); b = fnoise(1.0, 62); f1, f2, c = voronoi(5, 63)
    ridge = 1 - np.abs(a) * .5
    crack = ss(0, .08, f2 - f1)
    return u(ridge, .2) * .5 + crack * .3 + u(b, .12) * .2, c * .3 + u(a, .15) * .4 + crack * .3, .85 - .1 * crack

def shingles():
    x, y = grid(); rows = 10
    ry = y * rows; row = np.floor(ry).astype(int); fy = ry - row
    r = np.random.default_rng(64); tab = r.random((rows, 12)).astype(np.float32)
    sx = (x * 12 + (row % 2) * .5)
    col = np.floor(sx).astype(int); fx = sx - col
    ed = np.minimum(fx, 1 - fx) * 36
    cv = tab[row % rows, col % 12]
    h = (.3 + .7 * fy) * ss(0, 2, ed) * .9 + .1
    n = fnoise(1.6, 65)
    return h + u(n, .06) * .1, (.35 + .4 * cv) * (.6 + .4 * fy) + u(n, .15) * .15, .9 + 0 * h

def rubber():
    a = fnoise(0.4, 66); b = fnoise(1.6, 67)
    return u(a, .22) * .7 + u(b, .1) * .3, .5 + u(a, .12) * .25 + u(b, .1) * .1, .96 + 0 * a

def salt():
    f1, f2, c = voronoi(40, 68); a = fnoise(0.4, 69)
    fac = ss(0, .25, f2 - f1)
    return fac * .6 + u(a, .15) * .4, c * .45 + fac * .3 + u(a, .15) * .25, .5 + .3 * u(a)

def sand():
    x, y = grid(); a = fnoise(-0.2, 70); b = fnoise(2.6, 71)
    rip = np.sin((y + b * .012) * 2 * np.pi * 10) * .5 + .5
    return u(a, .15) * .4 + rip * .3 + u(b, .1) * .3, u(a, .25) * .5 + rip * .2 + u(b, .1) * .3, .95 + 0 * a

def sandstone():
    x, y = grid(); a = fnoise(1.6, 72); b = fnoise(0.2, 73)
    band = np.sin((y + a * .015) * 2 * np.pi * 8) * .5 + .5
    return u(b, .15) * .4 + band * .35 + u(a, .1) * .25, u(b, .22) * .4 + band * .35 + u(a, .1) * .25, .9 + 0 * a

def slate():
    f1, f2, c = voronoi(5, 74); a = fnoise(2.0, 75, ax=1, ay=2.5); b = fnoise(1.0, 76, ax=1, ay=2.5)
    crack = ss(0, .05, f2 - f1)
    return crack * .35 + u(a, .15) * .35 + c * .3, .25 + c * .3 + u(a, .15) * .3 + crack * .2, .6 + .2 * u(b)

def snow():
    a = fnoise(3.0, 77); sp = ss(1.8, 3.0, z(fnoise(-0.5, 78)))
    return u(a, .16) * .9 + .05, u(a, .2) * .5 + sp * .6 + .2, .75 + .15 * u(a)

def wood():
    x, y = grid(); a = fnoise(2.4, 79, ax=.18, ay=1); b = fnoise(1.0, 80, ax=.12, ay=1)
    rings = np.sin((y * 14 + a * .55 + b * .12) * 2 * np.pi) * .5 + .5
    return rings * .5 + u(b, .1) * .3 + .1, rings * .65 + u(b, .2) * .3, .6 + .15 * rings

def planks():
    r = np.random.default_rng(81)
    x, y = grid(); n = 5
    row = np.floor(y * n).astype(int); fy = y * n - row
    off = r.random(n)[row]
    a = fnoise(2.4, 82, ax=.15, ay=1); b = fnoise(1.0, 83, ax=.1, ay=1)
    rings = np.sin((fy * 3 + a * .55 + off * 7) * 2 * np.pi) * .5 + .5
    gap = ss(.0, .05, np.minimum(fy, 1 - fy))
    cv = r.random(n)[row]
    h = gap * (.7 + rings * .15 + u(b, .1) * .1) + .05
    alb = gap * (.35 + .25 * cv + rings * .2 + u(b, .12) * .2)
    return h, alb, .6 + .15 * rings

RECIPES = dict(Asphalt=asphalt, Basalt=basalt, Brick=brick_m, Cardboard=cardboard, Carpet=carpet,
    CeramicTiles=ceramic, ClayRoofTiles=clay, Cobblestone=cobble, Concrete=concrete,
    CorrodedMetal=corroded, CrackedLava=lava, DiamondPlate=diamond, Fabric=fabric, Foil=foil,
    Glacier=glacier, Granite=granite, Grass=grass, Ground=ground, Ice=ice, LeafyGrass=leafy,
    Leather=leather, Limestone=limestone, Marble=marble, Metal=metal, Mud=mud, Pavement=pavement,
    Pebble=pebble, Plaster=plaster, Rock=rock, RoofShingles=shingles, Rubber=rubber, Salt=salt,
    Sand=sand, Sandstone=sandstone, Slate=slate, Snow=snow, Wood=wood, WoodPlanks=planks)

# albedo std-dev (contrast) and normal strength per material
CONTRAST = dict(CrackedLava=.22, Marble=.1, Foil=.08, Metal=.07, Ice=.05, Plaster=.05, Rubber=.05, Granite=.14, Snow=.05, Grass=.12, Sand=.1,
    Carpet=.08, Brick=.12, WoodPlanks=.12, Wood=.17, Cobblestone=.12, Pavement=.1, Slate=.1, Basalt=.12, Rock=.12)
STRENGTH = dict(Plaster=1.2, Snow=1.0, Ice=.8, Marble=.5, Metal=.6, Foil=2.0, Brick=3.0, Cobblestone=3.5,
    Pebble=3.5, Pavement=3.0, CeramicTiles=3.0, ClayRoofTiles=3.5, RoofShingles=3.0, DiamondPlate=3.5,
    Fabric=2.5, Carpet=1.5, Wood=1.5, WoodPlanks=2.0, Rock=3.5, Basalt=3.5, Slate=3.0, Ground=2.5, LeafyGrass=2.5)
ALBEDO_MEAN = .78


def normal_map(h, strength):
    h = h * S * .02 * strength
    dx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) * .5
    dy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) * .5
    n = np.stack([-dx, dy, np.ones_like(h)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    return ((n * .5 + .5) * 255).astype(np.uint8)


def build(name):
    h, a, r = RECIPES[name]()
    h = np.clip(h, 0, 1)
    sd = CONTRAST.get(name, .08)
    a = np.clip((a - a.mean()) / (a.std() + 1e-9) * sd + ALBEDO_MEAN, .03, 1)
    r = np.clip(r, .03, 1)
    return a, normal_map(h, STRENGTH.get(name, 2.0)), r


def save(name, a, n, r):
    os.makedirs(OUT, exist_ok=True)
    g = (a * 255).astype(np.uint8)
    Image.fromarray(g, "L").save(f"{OUT}/{name}.color.png", optimize=True)
    Image.fromarray(n).save(f"{OUT}/{name}.normal.png", optimize=True)
    rr = (r * 255).astype(np.uint8)
    Image.fromarray(rr, "L").save(f"{OUT}/{name}.roughness.png", optimize=True)


if __name__ == "__main__":
    names = sys.argv[2:] or list(RECIPES)
    for nm in names:
        a, n, r = build(nm)
        save(nm, a, n, r)
        print(nm, round(float(a.mean()), 2), round(float(a.std()), 3))
