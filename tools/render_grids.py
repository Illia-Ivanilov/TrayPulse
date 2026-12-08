# Reference only: not part of the build and not run in CI. Its paths and its dependency
# on the v5 art file belong to the author's environment. Kept to document the rendering
# rules that src/grids.rs ports.
import re, math, sys
from PIL import Image, ImageDraw

U = "/mnt/user-data/uploads/"
V5 = U + "c65cc7b0-TrayPulse_grids_16_and_20_v5.txt"
PRO = U + "702872f6-TrayPulse_grids_PRO.txt"
OUT = "/tmp/work/out/"

def key(name):
    for k, p in [("cpu", "CPU"), ("ram", "RAM"), ("gpu", "GPU"), ("mouse", "Мышь обычная"),
                 ("mousec", "Мышь заряжается"), ("timer", "Таймер")]:
        if name.startswith(p):
            return k

def parse_v5():
    g = {}
    cur = None
    for line in open(V5, encoding="utf-8").read().splitlines():
        m = re.match(r"^=== (.+?) – (\d+)x\d+", line)
        if m:
            cur = (key(m.group(1)), int(m.group(2)))
            g[cur] = []
            continue
        if cur and line.strip() and not line.startswith("="):
            g[cur].append(line)
    return g

def parse_pro():
    A, B = {}, {}
    cur = None
    for line in open(PRO, encoding="utf-8").read().splitlines():
        m = re.match(r"^=== (.+?) (\d+)x\d+ – сетка А", line)
        if m:
            cur = (key(m.group(1)), int(m.group(2)), "A"); A[cur[:2]] = []; continue
        m = re.match(r"^--- (.+?) (\d+)x\d+ – сетка Б", line)
        if m:
            cur = (key(m.group(1)), int(m.group(2)), "B"); B[cur[:2]] = []; continue
        if cur and re.match(r"^[.#+:=\-oz0-9hdgn]+$", line):
            (A if cur[2] == "A" else B)[cur[:2]].append(line)
        elif not line.strip():
            pass
    return A, B

def hx(s):
    s = s.lstrip("#"); return tuple(int(s[i:i+2], 16) for i in (0, 2, 4))

def mix(a, b, t):
    return tuple(round(a[i]*(1-t)+b[i]*t) for i in range(3))

PANEL = {"dark": hx("202020"), "light": hx("F0F0F0")}
GRAY = {"dark": hx("A8A8A8"), "light": hx("666666")}
FILLN = {"dark": {"green": "3CC15A", "yellow": "F2C230", "red": "F0524A", "blue": "4DA3FF"},
         "light": {"green": "2DA44E", "yellow": "D4A200", "red": "D93B35", "blue": "1F6FD1"}}
# PRO tables: outline 1..5, fill n/h/d/g
PROT = {
 "dark": {
  "none": (["C6C6C6","B7B7B7","A8A8A8","8B8B8B","6D6D6D"], None),
  "green": (["A7CEB0","8FC09A","77B385","62946E","4D7456"], ["3CC15A","7AD58F","319E4A","57CA71"]),
  "yellow": (["DCCEA3","D2C18B","C9B472","A6955E","83754A"], ["F2C230","F6D672","C69F27","F4CB4D"]),
  "red": (["DBADAB","D29795","C8817E","A56A68","825452"], ["F0524A","F58984","C5433D","F26A63"])},
 "light": {
  "none": (["9C9C9C","818181","666666","545454","424242"], None),
  "green": (["8BAE94","6B9878","4C825B","3F6B4B","31553B"], ["2DA44E","70C187","258640","4AB167"]),
  "yellow": (["BCAD7E","AA975B","988138","7D6A2E","635424"], ["D4A200","E2C052","AE8500","DAAF24"]),
  "red": (["BD8F8D","AC716F","9A5350","7F4442","643634"], ["D93B35","E57A76","B2302B","DE5651"])}}
for th in PROT:
    n = hx(FILLN[th]["blue"])
    gray = [hx(c) for c in PROT[th]["none"][0]]
    PROT[th]["blue"] = ([("%02X%02X%02X" % mix(c, n, .3)) for c in gray],
                        ["%02X%02X%02X" % c for c in (n, mix(n, (255,255,255), .35), mix(n, (0,0,0), .2), mix(n, (255,255,255), .15))])

ALPHA = {"#": 1.0, "+": .66, ":": .33, "=": .55, "-": .5}
ZC = {"dark": hx("F2F2F2"), "light": hx("1F1F1F")}

def status(shape, level):
    if level is None:
        return "none"
    if shape == "timer":
        return "blue"
    if shape in ("mouse", "mousec"):
        return "red" if level <= .25 else "yellow" if level <= .5 else "green"
    return "green" if level <= .5 else "yellow" if level <= .75 else "red"

def quant(f):
    if f < 1/6: return 0
    if f < .5: return 1/3
    if f < 5/6: return 2/3
    return 1.0

def timer_cov(size, x, y, level):
    c = size / 2
    n = 0
    for sy in range(4):
        for sx in range(4):
            px = x + (sx + .5) / 4 - c
            py = y + (sy + .5) / 4 - c
            ang = math.atan2(px, -py)  # clockwise from 12
            if ang < 0: ang += 2*math.pi
            if ang / (2*math.pi) < level: n += 1
    return n / 16

def fill_map(A, shape, level):
    """returns dict (x,y)->coverage 0..1 for 'o' cells, and set of top-filled row"""
    size = len(A)
    cov = {}
    top = None
    if level is None:
        return cov, top
    if shape == "timer":
        for y, r in enumerate(A):
            for x, ch in enumerate(r):
                if ch == "o":
                    q = quant(timer_cov(size, x, y, level))
                    if q: cov[(x, y)] = q
        return cov, None
    rows = [y for y, r in enumerate(A) if "o" in r or "z" in r]
    orows = [y for y, r in enumerate(A) if "o" in r]
    n = len(orows)
    xv = level * n
    full = int(xv); frac = quant(xv - full)
    if frac == 1.0: full += 1; frac = 0
    bottom = orows[::-1]
    for i, y in enumerate(bottom):
        q = 1.0 if i < full else (frac if i == full else 0)
        if q:
            top = y
            for x, ch in enumerate(A[y]):
                if ch == "o": cov[(x, y)] = q
    return cov, top

def render(A, B, shape, level, theme, pro):
    size = len(A)
    bg = PANEL[theme]
    img = Image.new("RGB", (size, size), bg)
    st = status(shape, level)
    cov, top = fill_map(A, shape, level)
    if pro:
        lines, fills = PROT[theme][st]
        lines = [hx(c) for c in lines]
        fills = {k: hx(c) for k, c in zip("ndhg"[:0] or "nhdg", fills)} if fills else None
    else:
        gray = GRAY[theme]
        lc = gray if st == "none" else mix(gray, hx(FILLN[theme][st]), .25)
        fc = hx(FILLN[theme][st]) if st != "none" else None
    for y, r in enumerate(A):
        for x, ch in enumerate(r):
            if ch in ALPHA:
                if pro:
                    d = B[y][x]
                    col = lines[int(d) - 1] if d.isdigit() else lines[2]
                else:
                    col = lc
                img.putpixel((x, y), mix(bg, col, ALPHA[ch]))
            elif ch == "o" and (x, y) in cov and (pro and fills or (not pro and fc)):
                if pro:
                    l = B[y][x]
                    if y == top and shape != "timer": l = "h"
                    col = fills.get(l, fills["n"])
                else:
                    col = fc
                img.putpixel((x, y), mix(bg, col, cov[(x, y)]))
            elif ch == "z":
                img.putpixel((x, y), ZC[theme])
    return img

def sheet(size, shapes, v5, proA, proB, scale, fname, variants=("v5", "PRO")):
    levels = [None, .25, .5, .75, 1.0]
    cell = size * scale
    gap = 6
    colw = cell + gap
    rows = []
    for s in shapes:
        for v in variants:
            rows.append((s, v))
    W = 2 * 5 * colw + 60 + 90
    H = len(rows) * colw + 30
    im = Image.new("RGB", (W, H), (128, 128, 128))
    d = ImageDraw.Draw(im)
    for ri, (s, v) in enumerate(rows):
        y0 = 24 + ri * colw
        d.text((4, y0 + cell // 2 - 5), f"{s} {v}", fill=(255, 255, 255))
        for ti, th in enumerate(("dark", "light")):
            for li, lv in enumerate(levels):
                if v == "v5":
                    if (s, size) not in v5: continue
                    icon = render(v5[(s, size)], None, s, lv, th, False)
                else:
                    if (s, size) not in proA: continue
                    icon = render(proA[(s, size)], proB[(s, size)], s, lv, th, True)
                x0 = 90 + ti * (5 * colw + 60) + li * colw
                im.paste(icon.resize((cell, cell), Image.NEAREST), (x0, y0))
    im.save(OUT + fname)

if __name__ == "__main__":
    v5 = parse_v5()
    proA, proB = parse_pro()
    for k in proA:
        assert len(proA[k]) == k[1] == len(proB[k]), (k, len(proA[k]), len(proB[k]))
        assert all(len(r) == k[1] for r in proA[k] + proB[k]), k
    for k in v5:
        assert len(v5[k]) == k[1] and all(len(r) == k[1] for r in v5[k]), (k, len(v5[k]))
    shapes = ["cpu", "ram", "gpu", "mouse", "mousec", "timer"]
    sheet(16, shapes, v5, proA, proB, 8, "compare-16-x8.png")
    sheet(20, shapes, v5, proA, proB, 8, "compare-20-x8.png")
    sheet(24, shapes, v5, proA, proB, 6, "pro-24-x6.png", ("PRO",))
    sheet(32, shapes, v5, proA, proB, 5, "pro-32-x5.png", ("PRO",))
    # real size strips (x1) for loupe check, upscaled copy x2 for viewing
    for size in (16, 20):
        sheet(size, shapes, v5, proA, proB, 1, f"real-{size}-x1.png")
    print("ok")
