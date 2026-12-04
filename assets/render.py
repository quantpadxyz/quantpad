#!/usr/bin/env python3
"""Render the repository's images. Every chart and matrix here is drawn from real data:

* the curve is the program's default bonding curve (price at each point of supply, log scale);
* the 7,856-square matrix is the launch signature of the test coin "Q-Day", byte by byte, as the program
  verified it (programs/quantpad/tests/fixtures/snapshot.json);
* the eight steps are FIPS 205's own: FORS, then the seven hypertree layers.

Fonts: Geist, Geist Mono and Geist Pixel (SIL OFL, assets/fonts). Needs Playwright:
  pip install playwright && playwright install chromium
  python3 assets/render.py
"""
import json, math, pathlib

HERE = pathlib.Path(__file__).parent
SNAP = HERE.parent / "programs/quantpad/tests/fixtures/snapshot.json"

# ---- design tokens ---------------------------------------------------------------------------------------
BG, PANEL, NAVY = "#05090B", "#0A1416", "#060B14"
TEXT, TEXT2, TEXT3 = "#ECF3F1", "#9FB2AE", "#5E716C"
MINT, CYAN, BLUE, INDIGO, VOLT = "#8EF0CF", "#5DC6E6", "#3F63F2", "#4338CA", "#2747E0"
GRAD = f"linear-gradient(90deg, {MINT} 0%, {CYAN} 42%, {BLUE} 100%)"


def mix(a: str, b: str, t: float) -> str:
    pa = [int(a[i:i + 2], 16) for i in (1, 3, 5)]
    pb = [int(b[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(x + (y - x) * t):02x}" for x, y in zip(pa, pb))


def ramp(t: float) -> str:
    """0 = indigo (low) → blue → cyan → mint (high)"""
    t = max(0.0, min(1.0, t))
    stops = [INDIGO, BLUE, CYAN, MINT]
    i = min(int(t * 3), 2)
    return mix(stops[i], stops[i + 1], t * 3 - i)


def signature() -> bytes:
    snap = json.loads(SNAP.read_text())
    for a in snap["accounts"].values():
        d = bytes.fromhex(a["data"])
        if d[:8] == b"qp:stage":
            return d[176:176 + 7856]
    raise SystemExit("no seal in snapshot")


def fonts_css() -> str:
    f = (HERE / "fonts").resolve().as_uri()
    return f"""
@font-face {{ font-family: Geist; src: url('{f}/Geist-Variable.woff2') format('woff2'); font-weight: 100 900; }}
@font-face {{ font-family: 'Geist Mono'; src: url('{f}/GeistMono-Variable.woff2') format('woff2'); font-weight: 100 900; }}
@font-face {{ font-family: 'Geist Pixel'; src: url('{f}/GeistPixel-Square.woff2') format('woff2'); }}
"""


BASE_CSS = f"""
* {{ box-sizing: border-box; margin: 0; padding: 0; }}
html, body {{ background: transparent; }}
.frame {{ position: relative; overflow: hidden; background: {BG}; color: {TEXT}; font-family: Geist; border-radius: 20px; }}
.grid {{ position: absolute; inset: 0; background-image: linear-gradient(90deg, rgba(160,220,210,.045) 1px, transparent 1px); background-size: 80px 100%; background-position: 39px 0; }}
.glow {{ position: absolute; inset: 0; background: radial-gradient(ellipse 55% 60% at 50% 0%, rgba(93,198,230,.10), transparent 70%), radial-gradient(ellipse 40% 50% at 15% 100%, rgba(63,99,242,.10), transparent 70%); }}
.tone {{ position: absolute; background-image: radial-gradient(circle, rgba(93,198,230,.55) 1.1px, transparent 1.5px); background-size: 7px 7px; }}
.mono {{ font-family: 'Geist Mono'; font-weight: 450; letter-spacing: .14em; text-transform: uppercase; font-size: 12px; color: {TEXT3}; }}
.pix {{ font-family: 'Geist Pixel'; letter-spacing: .02em; }}
.g {{ background: {GRAD}; -webkit-background-clip: text; background-clip: text; color: transparent; }}
.dot {{ color: {MINT}; }}
"""


def page(body: str, w: int, h: int, css: str = "", radius: int = 20) -> str:
    return f"""<!doctype html><html><head><meta charset="utf-8"><style>{fonts_css()}{BASE_CSS}
.frame {{ width: {w}px; height: {h}px; border-radius: {radius}px; }}
{css}</style></head><body><div class="frame">{body}</div></body></html>"""


# ---- pixels ----------------------------------------------------------------------------------------------
def pixels(cells, size: int, gap: int, x0: float = 0, y0: float = 0) -> str:
    """cells: (col, row, color[, opacity])"""
    out = []
    for c in cells:
        col, row, color = c[0], c[1], c[2]
        op = c[3] if len(c) > 3 else 1
        out.append(f'<rect x="{x0 + col * (size + gap):.1f}" y="{y0 + row * (size + gap):.1f}" width="{size}" height="{size}" fill="{color}" fill-opacity="{op}"/>')
    return "".join(out)


def bitmap(rows, colorize=None):
    h = len(rows)
    cells = []
    for r, line in enumerate(rows):
        for c, ch in enumerate(line):
            if ch != ".":
                cells.append((c, r, colorize(c, r, h) if colorize else TEXT))
    return cells


def vertical(c, r, h):
    return ramp(1 - r / max(1, h - 1))


# The mark: a curve built of pixels, rising in steps (the bonding curve, and the eight verification steps),
# with one square set apart at the top: the seal.
MARK = [
    "......M",
    ".......",
    ".....XX",
    "....XXX",
    "...XXXX",
    ".XXXXXX",
    "XXXXXXX",
]


def mark_svg(size: int = 120, bg: str | None = NAVY, pad: float = 0.2) -> str:
    n = 7
    inner = size * (1 - 2 * pad)
    cell = inner / (n + (n - 1) * 0.18)
    gap = cell * 0.18
    cells = []
    for r, line in enumerate(MARK):
        for c, ch in enumerate(line):
            if ch == "M":
                cells.append((c, r, MINT))
            elif ch == "X":
                cells.append((c, r, ramp(0.15 + 0.75 * (1 - r / (n - 1)) * 0.6 + 0.35 * c / (n - 1))))
    rects = "".join(f'<rect x="{size * pad + c * (cell + gap):.2f}" y="{size * pad + r * (cell + gap):.2f}" width="{cell:.2f}" height="{cell:.2f}" fill="{col}"/>' for c, r, col in cells)
    back = f'<rect width="{size}" height="{size}" rx="{size * 0.2:.1f}" fill="{bg}"/>' if bg else ""
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}">{back}{rects}</svg>'


def stairs_cluster(x, y, s, gap, pattern, colors):
    """decorative stair-step pixel clusters, as in a pixel-grid brand"""
    cells = []
    for r, line in enumerate(pattern):
        for c, ch in enumerate(line):
            if ch != ".":
                cells.append((c, r, colors[ch]))
    return pixels(cells, s, gap, x, y)


# ---- the curve ---------------------------------------------------------------------------------------------
VS0, VT0, RT0, SUPPLY = 30e9, 1.073e15, 793.1e12, 1e15


def price(x):  # lamports per base unit after x base units sold
    return VS0 * VT0 / (VT0 - x) ** 2


def curve_bars(w, h, n=96, pool_dim=True, highlight=True):
    p0, p1 = price(0), price(RT0)
    bw = w / n
    out = []
    grad_defs = []
    end_i = None
    for i in range(n):
        x = (i + 0.5) / n * SUPPLY
        in_curve = x <= RT0
        p = price(min(x, RT0))
        t = math.log(p / p0) / math.log(p1 / p0)
        bh = h * (0.07 + 0.93 * t)
        bx = i * bw + bw * 0.14
        if in_curve:
            gid = f"b{i}"
            grad_defs.append(f'<linearGradient id="{gid}" x1="0" y1="1" x2="0" y2="0"><stop offset="0" stop-color="{INDIGO}"/><stop offset="1" stop-color="{ramp(0.25 + 0.75 * t)}"/></linearGradient>')
            out.append(f'<rect x="{bx:.1f}" y="{h - bh:.1f}" width="{bw * 0.72:.1f}" height="{bh:.1f}" fill="url(#{gid})"/>')
            end_i = i
        else:
            out.append(f'<rect x="{bx:.1f}" y="{h - bh:.1f}" width="{bw * 0.72:.1f}" height="{bh:.1f}" fill="#1E3236" fill-opacity="{0.9 if pool_dim else 1}"/>')
    hl = ""
    if highlight and end_i is not None:
        bx = end_i * bw + bw * 0.14
        hl = f'<rect x="{bx:.1f}" y="0" width="{bw * 0.72:.1f}" height="{h}" fill="{MINT}"/>'
    grad_x = RT0 / SUPPLY * w
    return f"<defs>{''.join(grad_defs)}</defs>{''.join(out)}{hl}", grad_x, (end_i + 0.5) * bw if end_i is not None else 0


# ---- banner / social / x header ---------------------------------------------------------------------------
def hero(w, h, scale_head=1.0, x_header=False) -> str:
    chart_w, chart_h = w - 160, (h * 0.30)
    bars, gx, hx = curve_bars(chart_w, chart_h, n=88)
    head = 108 * scale_head
    cluster_a = stairs_cluster(w - 236, 112, 18, 4, ["....W..", "...BB..", "..B....", ".......", "BB....M", "B......"], {"W": TEXT, "B": VOLT, "M": MINT})
    cluster_b = stairs_cluster(60, h * 0.46, 14, 3, ["B.", "BB", ".W"], {"W": TEXT, "B": VOLT})
    top = 54
    return f"""
<div class="glow"></div><div class="grid"></div>
<div class="tone" style="right:-40px; top:-40px; width:520px; height:360px; -webkit-mask-image: radial-gradient(ellipse at 100% 0%, #000 0%, transparent 68%);"></div>
<div class="tone" style="left:-40px; bottom:-60px; width:420px; height:300px; opacity:.6; -webkit-mask-image: radial-gradient(ellipse at 0% 100%, #000 0%, transparent 70%);"></div>
<svg style="position:absolute; inset:0" width="{w}" height="{h}">{cluster_a}{cluster_b}</svg>
<div style="position:absolute; left:80px; top:{top}px; display:flex; align-items:center; gap:14px;">
  {mark_svg(34, NAVY, 0.16)}<span style="font: 600 22px Geist; letter-spacing:-.02em;">quantpad</span></div>
<div class="mono" style="position:absolute; left:{80 + 180}px; top:{top + 11}px;">post-quantum launchpad · solana · fips 205</div>
<div class="mono" style="position:absolute; right:80px; top:{top + 11}px; color:{TEXT2};">quantpad.xyz</div>
<div style="position:absolute; left:76px; top:{h * 0.2:.0f}px; font: 640 {head:.0f}px/0.98 Geist; letter-spacing:-.045em;">
  <div>Launch after</div><div style="padding-left:{head * 1.55:.0f}px">the <span class="g">curve</span><span class="dot">.</span></div></div>
<div style="position:absolute; left:80px; top:{h * 0.2 + head * 2.12:.0f}px; font: 400 {19 * scale_head:.0f}px/1.45 Geist; color:{TEXT2}; max-width:{560 * scale_head:.0f}px;">
  Every coin signed by a hash-based key, every signature checked by the chain. No elliptic curve to break.</div>
<svg style="position:absolute; left:80px; bottom:{h * 0.1:.0f}px" width="{chart_w}" height="{chart_h + 2:.0f}">{bars}
  <line x1="0" x2="{chart_w}" y1="{chart_h + 1:.1f}" y2="{chart_h + 1:.1f}" stroke="#22383C"/></svg>
<div style="position:absolute; left:80px; bottom:{h * 0.1 + chart_h + 10:.0f}px; height:0; border-left:1px dashed #3B5559;"></div>
<div class="mono" style="position:absolute; left:80px; bottom:{h * 0.1 - 24:.0f}px; font-size:11px;">launch</div>
<div class="mono" style="position:absolute; left:{80 + gx - 128:.0f}px; bottom:{h * 0.1 - 24:.0f}px; font-size:11px; width:120px; text-align:right;">graduate</div>
<div class="mono" style="position:absolute; left:{80 + gx + 10:.0f}px; bottom:{h * 0.1 - 24:.0f}px; font-size:11px; color:{TEXT2};">raydium · lp burned</div>
<div style="position:absolute; left:{80 + hx - 52:.0f}px; bottom:{h * 0.1 + chart_h + 10:.0f}px; width:104px; text-align:center;">
  <span style="font: 500 12px 'Geist Mono'; color:{TEXT}; background:#0D1C1F; border:1px solid #2C4448; border-radius:5px; padding:3px 8px;">85 SOL</span></div>
"""


# ---- figures --------------------------------------------------------------------------------------------
def fig_head(eyebrow: str, title: str, x=56, y=46, size=40) -> str:
    return f"""<div class="mono" style="position:absolute; left:{x}px; top:{y}px;">{eyebrow}</div>
<div style="position:absolute; left:{x - 2}px; top:{y + 24}px; font: 620 {size}px/1.05 Geist; letter-spacing:-.035em;">{title}</div>"""


def fig_lifecycle() -> str:
    w, h = 1280, 440
    icons = {
        "register": [".XXX.....", "X...X....", "X...XXXXX", "X...X.X.X", ".XXX....."],
        "launch": ["..XXX..", ".X...X.", "X..X..X", "X.XXX.X", "X..X..X", ".X...X.", "..XXX.."],
        "trade": [".X...X.", "XXX..X.", ".X...X.", ".X...X.", ".X..XXX", ".X...X."],
        "graduate": [".....XX", ".....XX", "...XXXX", "...XXXX", ".XXXXXX", "XXXXXXX"],
        "vault": ["..XXX..", ".X...X.", ".X...X.", "XXXXXXX", "XXX.XXX", "XXX.XXX", "XXXXXXX"],
    }
    steps = [
        ("register", "Register", ["master key signs", "the first PQX tree", "identity + vault"]),
        ("launch", "Launch", ["master key signs the coin", "…Qday · Token-2022", "authorities: none"]),
        ("trade", "Trade", ["constant product", "1% protocol · 0.5% creator", "sells never paused"]),
        ("graduate", "Graduate", ["≈ 85 SOL raised", "Raydium CPMM pool", "every LP token burned"]),
        ("vault", "Vault", ["dev buy + creator fees", "out only with PQX", "720-byte signatures"]),
    ]
    col_w = (w - 112) / 5
    parts = [fig_head("how a coin lives", "From one phrase to a pool<span class='dot'>.</span>")]
    svg = []
    for i, (key, name, lines) in enumerate(steps):
        x = 56 + i * col_w
        cells = bitmap(icons[key], vertical)
        svg.append(pixels(cells, 11, 3, x, 172 + (7 - len(icons[key])) * 14))
        if i < 4:
            svg.append(f'<line x1="{x + 120}" x2="{x + col_w - 24}" y1="214" y2="214" stroke="#2A4246" stroke-dasharray="2 6" stroke-width="2"/>')
            svg.append(f'<rect x="{x + col_w - 30}" y="210" width="8" height="8" fill="{VOLT}"/>')
        parts.append(f'<div class="pix" style="position:absolute; left:{x:.0f}px; top:280px; font-size:20px; color:{MINT};">0{i + 1}</div>')
        parts.append(f'<div style="position:absolute; left:{x:.0f}px; top:306px; font: 600 24px Geist; letter-spacing:-.02em;">{name}</div>')
        parts.append(f'<div style="position:absolute; left:{x:.0f}px; top:344px; font: 400 14px/1.6 \'Geist Mono\'; color:{TEXT2};">{"<br>".join(lines)}</div>')
    body = '<div class="glow"></div><div class="grid"></div>' + f'<svg style="position:absolute; inset:0" width="{w}" height="{h}">{"".join(svg)}</svg>' + "".join(parts)
    return page(body, w, h)


def fig_verify() -> str:
    w, h = 1280, 540
    parts = [fig_head("on-chain · fips 205", "7,856 bytes in. Eight steps up<span class='dot'>.</span>")]
    svg = []
    # the stage: eight writes
    x0, y0 = 56, 190
    parts.append(f'<div class="mono" style="position:absolute; left:{x0}px; top:{y0 - 28}px;">stage_write × 8</div>')
    for i in range(8):
        n = 1000 if i < 7 else 856
        bw = 44 * n / 1000
        svg.append(f'<rect x="{x0 + i * 50}" y="{y0}" width="{bw:.1f}" height="36" fill="{ramp(i / 7 * 0.5)}" fill-opacity=".85"/>')
    parts.append(f'<div style="position:absolute; left:{x0}px; top:{y0 + 48}px; font: 400 14px/1.55 \'Geist Mono\'; color:{TEXT2};">the signature goes into a stage<br>account, 1,000 bytes at a time</div>')
    # arrow
    svg.append(f'<line x1="{x0 + 410}" x2="{x0 + 470}" y1="{y0 + 18}" y2="{y0 + 18}" stroke="#2A4246" stroke-dasharray="2 6" stroke-width="2"/>')
    svg.append(f'<rect x="{x0 + 474}" y="{y0 + 14}" width="8" height="8" fill="{VOLT}"/>')
    # the stairs
    sx, base = 560, 440
    cell, gap = 16, 4
    labels = [("01", "fors", "≈185 hashes")] + [(f"0{i + 2}", f"layer {i}", "≤545 hashes") for i in range(7)]
    for i in range(8):
        hcells = 2 + i * 2
        cx = sx + i * 84
        for r in range(hcells):
            t = (r + 1) / 17
            col = ramp(0.05 + 0.95 * t)
            svg.append(f'<rect x="{cx}" y="{base - (r + 1) * (cell + gap)}" width="{cell * 3 + gap * 2}" height="{cell}" fill="{col}" fill-opacity="{0.55 + 0.45 * t:.2f}"/>')
        parts.append(f'<div class="pix" style="position:absolute; left:{cx}px; top:{base + 8}px; font-size:18px; color:{MINT};">{labels[i][0]}</div>')
        parts.append(f'<div class="mono" style="position:absolute; left:{cx}px; top:{base + 30}px; color:{TEXT}; font-size:11px; letter-spacing:.1em;">{labels[i][1]}</div>')
        parts.append(f'<div class="mono" style="position:absolute; left:{cx}px; top:{base + 48}px; font-size:9.5px; letter-spacing:.04em;">{labels[i][2]}</div>')
    top_y = base - 16 * (cell + gap)
    svg.append(f'<rect x="{sx + 7 * 84 + 22}" y="{top_y - 34}" width="{cell}" height="{cell}" fill="{MINT}"/>')
    parts.append(f'<div style="position:absolute; left:{sx + 7 * 84 - 130}px; top:{top_y - 40}px; font: 500 13px \'Geist Mono\'; color:{TEXT}; background:#0D1C1F; border:1px solid #2C4448; border-radius:5px; padding:4px 9px;">node = PK.root ✓</div>')
    for k, (v, t) in enumerate([("8 steps", "fors, then 7 hypertree layers"), ("3 transactions", "anyone can crank them"), ("1 seal", "a launch keeps its stage for good")]):
        parts.append(f'<div style="position:absolute; left:{x0}px; top:{300 + k * 52}px; font: 600 21px Geist; letter-spacing:-.02em;">{v}</div>')
        parts.append(f'<div class="mono" style="position:absolute; left:{x0 + 170}px; top:{306 + k * 52}px; font-size:11px;">{t}</div>')
    body = '<div class="glow"></div><div class="grid"></div>' + f'<svg style="position:absolute; inset:0" width="{w}" height="{h}">{"".join(svg)}</svg>' + "".join(parts)
    return page(body, w, h)


def fig_bytes(sig: bytes) -> str:
    w, h = 1280, 500
    cols, cell, gap = 112, 4, 1
    pitch = cell + gap
    gx, gy = w - 56 - cols * pitch + gap, 64
    svg = []
    for i, v in enumerate(sig):
        r, c = divmod(i, cols)
        if i < 16 + 2912:
            col = mix(INDIGO, BLUE, i / 2928)
        else:
            layer = (i - 2928) // 704
            col = ramp(0.35 + 0.65 * (layer + (i - 2928) % 704 / 704) / 7)
        op = 0.18 + 0.82 * (v / 255) ** 1.4
        svg.append(f'<rect x="{gx + c * pitch}" y="{gy + r * pitch}" width="{cell}" height="{cell}" fill="{col}" fill-opacity="{op:.2f}"/>')
    # region marks on the left edge of the matrix
    marks = [(0, "r + fors", "2,928 b")] + [(2928 + 704 * k, f"layer {k}", "704 b") for k in range(7)]
    for start, a, b in marks:
        y = gy + (start // cols) * pitch
        svg.append(f'<line x1="{gx - 14}" x2="{gx - 4}" y1="{y + 0.5}" y2="{y + 0.5}" stroke="#3B5559"/>')
    rows = math.ceil(len(sig) / cols)
    # ed25519
    ex, ey = 56, 372
    for i in range(64):
        r, c = divmod(i, 8)
        svg.append(f'<rect x="{ex + c * pitch}" y="{ey + r * pitch}" width="{cell}" height="{cell}" fill="{TEXT}" fill-opacity=".8"/>')
    parts = [
        fig_head("one square per byte", "64 bytes<span style='color:#5E716C'> vs </span><span class='g'>7,856</span><span class='dot'>.</span>", y=46, size=52),
        f'<div style="position:absolute; left:56px; top:150px; font: 400 15px/1.6 Geist; color:{TEXT2}; max-width:400px;">Left, what a Solana wallet signs with: Ed25519, broken by Shor\'s algorithm on a large quantum computer. Right, the launch signature of a real quantpad coin, byte by byte, as the program verified it. Its security rests on SHA-256 alone.</div>',
        f'<div class="mono" style="position:absolute; left:{ex + 56}px; top:{ey + 12}px;">← ed25519 · 64 b, same scale</div>',
        f'<div class="mono" style="position:absolute; left:{gx}px; top:{gy + rows * pitch + 12}px;">slh-dsa-sha2-128s · 7,856 b</div>',
    ]
    for start, a, b in marks:
        y = gy + (start // cols) * pitch
        parts.append(f'<div class="mono" style="position:absolute; left:{gx - 150}px; top:{y - 6}px; width:130px; text-align:right; font-size:10px; letter-spacing:.1em;">{a} <span style="color:#3E504C">{b}</span></div>')
    body = '<div class="glow"></div>' + f'<svg style="position:absolute; inset:0" width="{w}" height="{h}">{"".join(svg)}</svg>' + "".join(parts)
    return page(body, w, h)


def fig_curve() -> str:
    w, h = 1280, 560
    cw, ch = w - 112, 250
    bars, gx, hx = curve_bars(cw, ch, n=112)
    top = 150
    stats = [("30 SOL / 1.073B", "virtual reserves"), ("793.1M", "tokens sold on the curve"), ("85.005 SOL", "raised at graduation"), ("83.285 SOL + 202.7M", "into the pool · LP burned")]
    parts = [fig_head("bonding curve → raydium cpmm", "One curve in. One pool out<span class='dot'>.</span>")]
    parts.append(f'<svg style="position:absolute; left:56px; top:{top}px" width="{cw}" height="{ch + 2}">{bars}<line x1="0" x2="{cw}" y1="{ch + 1}" y2="{ch + 1}" stroke="#22383C"/></svg>')
    for x, label in [(0, "launch · 0"), (gx, "graduate · 793.1M"), (cw, "1B supply")]:
        parts.append(f'<div style="position:absolute; left:{56 + x:.0f}px; top:{top - 22}px; height:{ch + 24}px; border-left:1px dashed #3B5559;"></div>')
        align = "left" if x == 0 else ("right" if x == cw else "center")
        off = 6 if x == 0 else (-186 if x == cw else -90)
        parts.append(f'<div class="mono" style="position:absolute; left:{56 + x + off:.0f}px; top:{top + ch + 12}px; width:180px; text-align:{align}; font-size:11px;">{label}</div>')
    parts.append(f'<div style="position:absolute; left:{56 + hx - 60:.0f}px; top:{top - 30}px; width:120px; text-align:center;"><span style="font: 500 12px \'Geist Mono\'; color:{TEXT}; background:#0D1C1F; border:1px solid #2C4448; border-radius:5px; padding:3px 8px;">85.005 SOL</span></div>')
    parts.append(f'<div class="mono" style="position:absolute; left:{56 + gx + 16:.0f}px; top:{top + 14}px; font-size:11px; color:{TEXT2};">pool opens at the<br>curve\'s last price</div>')
    parts.append(f'<div class="mono" style="position:absolute; left:62px; top:{top + 6}px; font-size:10px;">price · log scale</div>')
    for i, (v, k) in enumerate(stats):
        x = 56 + i * (cw / 4)
        parts.append(f'<div style="position:absolute; left:{x:.0f}px; top:{top + ch + 52}px; font: 600 22px Geist; letter-spacing:-.02em;">{v}</div>')
        parts.append(f'<div class="mono" style="position:absolute; left:{x:.0f}px; top:{top + ch + 84}px; font-size:11px;">{k}</div>')
    body = '<div class="glow"></div><div class="grid"></div>' + "".join(parts)
    return page(body, w, h)


def fig_architecture() -> str:
    w, h = 1280, 660
    parts = [fig_head("architecture", "Hash-based keys at every door<span class='dot'>.</span>")]
    svg = []

    def box(x, y, bw, bh, title, lines, accent=BLUE, seeds=None, strong=False):
        border = "#2C4448" if strong else "#1C2D31"
        parts.append(f'<div style="position:absolute; left:{x}px; top:{y}px; width:{bw}px; height:{bh}px; background:{PANEL}; border:1px solid {border}; border-radius:10px;"></div>')
        parts.append(f'<div style="position:absolute; left:{x + 16}px; top:{y + 15}px; width:8px; height:8px; background:{accent};"></div>')
        parts.append(f'<div style="position:absolute; left:{x + 32}px; top:{y + 10}px; font: 600 15px Geist; letter-spacing:-.01em;">{title}</div>')
        if seeds:
            parts.append(f'<div class="mono" style="position:absolute; left:{x + 16}px; top:{y + 34}px; font-size:10px; letter-spacing:.06em; text-transform:none; color:{TEXT3};">{seeds}</div>')
        off = 52 if seeds else 36
        parts.append(f'<div style="position:absolute; left:{x + 16}px; top:{y + off}px; font: 400 12px/1.55 \'Geist Mono\'; color:{TEXT2};">{"<br>".join(lines)}</div>')

    def link(x1, y1, x2, y2, label=None, lx=None, ly=None):
        svg.append(f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="#2A4246" stroke-dasharray="2 6" stroke-width="2"/>')
        svg.append(f'<rect x="{x2 - 4}" y="{y2 - 4}" width="8" height="8" fill="{VOLT}"/>')
        if label:
            parts.append(f'<div class="mono" style="position:absolute; left:{lx}px; top:{ly}px; font-size:10px; letter-spacing:.1em; color:{TEXT3};">{label}</div>')

    # the creator's side
    ax, aw = 56, 270
    box(ax, 160, aw, 66, "24-word phrase", ["BIP-39 → HKDF · never a wallet"], MINT)
    box(ax, 258, aw, 96, "Master key", ["SLH-DSA-SHA2-128s · FIPS 205", "7,856 B · stateless", "register · rotate · launch"], CYAN)
    box(ax, 386, aw, 96, "PQX tree", ["WOTS+ under XMSS · 1,024 leaves", "720 B · one-time", "vault payouts · admin"], BLUE)
    box(ax, 514, aw, 82, "Any wallet", ["pays for transactions", "holds no authority"], TEXT3)
    svg.append(f'<line x1="{ax + 60}" y1="226" x2="{ax + 60}" y2="258" stroke="#2A4246" stroke-dasharray="2 5" stroke-width="2"/>')
    svg.append(f'<line x1="{ax + 120}" y1="226" x2="{ax + 120}" y2="386" stroke="#2A4246" stroke-dasharray="2 5" stroke-width="2"/>')

    # the program
    px, py, pw, ph = 392, 160, 500, 436
    parts.append(f'<div style="position:absolute; left:{px}px; top:{py}px; width:{pw}px; height:{ph}px; border:1px dashed #2C4448; border-radius:14px;"></div>')
    parts.append(f'<div class="mono" style="position:absolute; left:{px + 18}px; top:{py + 14}px; color:{MINT};">quantpad program · 15 instructions</div>')
    cw, chh, gx, gy = 222, 80, 20, 16
    cells = [
        ("Identity", 'PDA ["id", slh_pk]', ["keys · leaf counter"], CYAN),
        ("Vault", 'PDA ["vault", identity]', ["dev buy · creator fees"], BLUE),
        ("Stage → Seal", 'PDA ["stage", owner, key]', ["7,856 B verified in 8 steps"], MINT),
        ("Curve", 'PDA ["curve", mint]', ["reserves · SOL · statement"], CYAN),
        ("Config", 'PDA ["config"]', ["params · admin identity"], BLUE),
        ("Fees · Migrator", 'PDA ["fees"] · ["migrator"]', ["fees · pool creator"], TEXT3),
    ]
    for i, (t, seeds, lines, acc) in enumerate(cells):
        r, c = divmod(i, 2)
        box(px + 18 + c * (cw + gx), py + 48 + r * (chh + gy + 32), cw, chh + 32, t, lines, acc, seeds)

    # the outside world
    cx, cww = 954, 270
    box(cx, 160, cww, 110, "Token-2022 mint", ["…Qday address", "pq_scheme · pq_root · pq_seal", "authorities: none"], MINT)
    box(cx, 302, cww, 110, "Raydium CPMM", ["pool at the curve's last price", "fresh address · LP burned", "anyone can migrate"], CYAN)
    box(cx, 444, cww, 82, "SPL Token · ATA", ["vault and curve token accounts"], BLUE)

    link(ax + aw, 306, px, 306, "signs", ax + aw + 10, 288)
    link(ax + aw, 434, px, 434, "signs", ax + aw + 10, 416)
    link(ax + aw, 555, px, 555, "pays", ax + aw + 10, 537)
    link(px + pw, 214, cx, 214, "creates", px + pw + 8, 196)
    link(px + pw, 356, cx, 356, "migrates", px + pw + 8, 338)
    link(px + pw, 484, cx, 484, "moves", px + pw + 8, 466)
    body = '<div class="glow"></div><div class="grid"></div>' + f'<svg style="position:absolute; inset:0" width="{w}" height="{h}">{"".join(svg)}</svg>' + "".join(parts)
    return page(body, w, h)


def main():
    sig = signature()
    (HERE / "logo.svg").write_text(mark_svg(256))
    jobs = {
        "banner.png": (page(hero(1280, 640), 1280, 640), 2),
        "social.png": (page(hero(1280, 640), 1280, 640, radius=0), 1),
        "x-header.png": (page(hero(1500, 500, 0.82), 1500, 500, radius=0), 1),
        "avatar.png": (page(f'<div class="tone" style="inset:0; opacity:.35; -webkit-mask-image: radial-gradient(circle at 50% 50%, transparent 30%, #000 80%);"></div><div style="position:absolute; inset:0; display:grid; place-items:center;">{mark_svg(400, None, 0.2)}</div>', 500, 500, f".frame {{ background:{NAVY}; }}", radius=0), 1),
        "lifecycle.png": (fig_lifecycle(), 2),
        "verify.png": (fig_verify(), 2),
        "bytes.png": (fig_bytes(sig), 2),
        "curve.png": (fig_curve(), 2),
        "architecture.png": (fig_architecture(), 2),
    }
    from playwright.sync_api import sync_playwright
    tmp = HERE / ".render.html"
    with sync_playwright() as p:
        b = p.chromium.launch()
        for name, (html, scale) in jobs.items():
            tmp.write_text(html)
            pg = b.new_page(viewport={"width": 1600, "height": 900}, device_scale_factor=scale)
            pg.goto(tmp.resolve().as_uri())
            pg.evaluate("document.fonts.ready")
            pg.wait_for_timeout(250)
            pg.locator(".frame").screenshot(path=str(HERE / name), omit_background=True)
            pg.close()
        b.close()
    tmp.unlink()
    print("assets:", ", ".join(["logo.svg", *jobs]))


if __name__ == "__main__":
    main()
