"""Converts single-line fonts to Burin's packed strokes (assets/fonts/single-line/*.strokes).

Usage: python3 -I convert.py <folder of the downloaded sources> <folder for the packed fonts>

Where each font comes from, and its licence, are in assets/fonts/single-line/LICENCES.txt. A packed font is
zlib-compressed text. One line says how the font is drawn ("smooth 1" when its points are joined by
curves), one gives the capital's height, then one line per letter:

    <letter's code, hexadecimal> <left edge> <right edge>|<stroke>|<stroke>...

Numbers are whole, with y going up from the baseline. A stroke is "x y" then steps from the point before
to the next: "dx dy", or "c" and three pairs, all from the point before, for a Bézier curve.
"""
import html
import math
import os
import re
import sys
import xml.etree.ElementTree
import zlib

CAPITAL = 2000
# Strokes shorter than this are left out, in the same unit.
SPECK = 10
# Dots smaller than this, too small to see once engraved, are drawn this big, in the same unit.
DOT = 100
DOTTED = set(".:;!?ij…äëïöüÿÄËÏÖÜŸ")
# Where a font with both keeps its long s (LONG_S in crates/burin-geometry/src/fonts/single_line/stroke_font.rs).
LONG_S = "\ue000"
BASIC = [chr(c) for c in range(0x21, 0x7F)]


# A font being read: letters as {character: (left, right, strokes)}, in its own units with y going up from the
# baseline; a stroke is a list whose first item is (x, y) and the others (x, y) or three points of a curve.
class Read:
    def __init__(self):
        self.letters = {}


NUMBER = re.compile(r"[MmLlHhVvCcSsQqTtZzAa]|[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?")


def svg_path(d):
    """The strokes of a path's `d`."""
    items = NUMBER.findall(d)
    strokes, i, at, start, command, last = [], 0, (0.0, 0.0), (0.0, 0.0), None, None
    while i < len(items):
        if items[i].isalpha():
            command = items[i]
            i += 1
            if command in "Zz":
                if strokes and strokes[-1]:
                    strokes[-1].append(start)
                at = start
                continue
        rel = command.islower()
        kind = command.upper()

        def pair(n):
            x, y = float(items[i + 2 * n]), float(items[i + 2 * n + 1])
            return (x + at[0], y + at[1]) if rel else (x, y)

        if kind == "M":
            at = start = pair(0)
            strokes.append([at])
            i += 2
            command = "l" if rel else "L"
            last = None
            continue
        if not strokes:
            strokes.append([at])
        if kind == "L":
            to = pair(0)
            strokes[-1].append(to)
            i += 2
            last = None
        elif kind in "HV":
            v = float(items[i])
            to = (v + (at[0] if rel else 0), at[1]) if kind == "H" else (at[0], v + (at[1] if rel else 0))
            strokes[-1].append(to)
            i += 1
            last = None
        elif kind == "C":
            a, b, to = pair(0), pair(1), pair(2)
            strokes[-1].append((a, b, to))
            i += 6
            last = b
        elif kind == "S":
            a = (2 * at[0] - last[0], 2 * at[1] - last[1]) if last else at
            b, to = pair(0), pair(1)
            strokes[-1].append((a, b, to))
            i += 4
            last = b
        elif kind == "Q":
            c, to = pair(0), pair(1)
            strokes[-1].append(quad(at, c, to))
            i += 4
            last = None
        elif kind == "A":
            rx, ry, tilt, large, sweep, x, y = [float(v) for v in items[i : i + 7]]
            to = (x + at[0], y + at[1]) if rel else (x, y)
            strokes[-1] += svg_arc(at, to, rx, ry, math.radians(tilt), large != 0, sweep != 0)
            i += 7
            last = None
        else:
            raise ValueError(f"path command {command}")
        at = to
    return [s for s in strokes if len(s) > 1]


def svg_arc(a, b, rx, ry, tilt, large, sweep):
    """A path's elliptical arc as curves, worked out on the circle it is a stretched picture of."""
    if a == b or not rx or not ry:
        return [b]
    cos, sin = math.cos(tilt), math.sin(tilt)
    flat = lambda p: ((p[0] * cos + p[1] * sin) / rx, (p[1] * cos - p[0] * sin) / ry)
    back = lambda p: (p[0] * rx * cos - p[1] * ry * sin, p[0] * rx * sin + p[1] * ry * cos)
    p, q = flat(a), flat(b)
    half = math.dist(p, q) / 2
    grow = max(1.0, half)
    off = math.sqrt(max(0.0, grow * grow - half * half)) / (2 * half) * (-1 if large == sweep else 1)
    c = ((p[0] + q[0]) / 2 - (q[1] - p[1]) * off, (p[1] + q[1]) / 2 + (q[0] - p[0]) * off)
    start = math.atan2(p[1] - c[1], p[0] - c[0])
    turn = (math.atan2(q[1] - c[1], q[0] - c[0]) - start) % (2 * math.pi)
    turn = turn if sweep else turn - 2 * math.pi
    out = circle_arc(c, grow, start, turn)
    out = [tuple(back(v) for v in curve) for curve in out]
    out[-1] = (out[-1][0], out[-1][1], b)
    return out


def circle_arc(c, r, start, turn):
    """An arc of a circle as curves of an eighth of a turn at the most."""
    steps = max(1, math.ceil(abs(turn) / (math.pi / 4) - 1e-9))
    k = 4 / 3 * math.tan(turn / steps / 4) * r
    out = []
    for i in range(steps):
        t0, t1 = start + turn * i / steps, start + turn * (i + 1) / steps
        p0, p1 = [(c[0] + r * math.cos(t), c[1] + r * math.sin(t)) for t in (t0, t1)]
        out.append(((p0[0] - k * math.sin(t0), p0[1] + k * math.cos(t0)), (p1[0] + k * math.sin(t1), p1[1] - k * math.cos(t1)), p1))
    return out


def quad(a, c, b):
    return (tuple(a[k] + 2 / 3 * (c[k] - a[k]) for k in (0, 1)), tuple(b[k] + 2 / 3 * (c[k] - b[k]) for k in (0, 1)), b)


def moved(strokes, f):
    return [[(f(p[0]), f(p[1]), f(p[2])) if isinstance(p[0], tuple) else f(p) for p in s] for s in strokes]


def read_svg_font(path):
    font = Read()
    text = open(path, encoding="utf-8").read()
    usual = float(re.search(r'<font\b[^>]*horiz-adv-x="([\d.]+)"', text, re.S).group(1))
    for tag in re.findall(r"<glyph\b(.*?)/>", text, re.S):
        fields = {k: html.unescape(v) for k, v in re.findall(r'([\w-]+)\s*=\s*"([^"]*)"', tag, re.S)}
        ch = fields.get("unicode", "")
        if len(ch) != 1 or ch < " " or ch in font.letters:
            continue
        font.letters[ch] = (0.0, float(fields.get("horiz-adv-x", usual)), svg_path(fields.get("d", "")))
    return font


def hershey_strokes(code):
    """Pairs of letters counted from R; ` R` lifts the pen. Gives left, right and the strokes, y up."""
    v = [(ord(code[i]) - 82, ord(code[i + 1]) - 82) for i in range(0, len(code) - 1, 2)]
    strokes = [[]]
    for i, (x, y) in enumerate(v[1:], 1):
        if code[2 * i : 2 * i + 2] == " R":
            strokes.append([])
        else:
            strokes[-1].append((x, -y))
    return v[0][0], v[0][1], [s for s in strokes if len(s) > 1]


def read_jhf(path, base=-9):
    font = Read()
    for i, line in enumerate(open(path, encoding="latin-1").read().splitlines()[:95]):
        if len(line) < 10:
            continue
        left, right, strokes = hershey_strokes(line[8:])
        font.letters[chr(32 + i)] = (left, right, moved(strokes, lambda p: (p[0], p[1] - base)))
    return font


def read_newstroke(path):
    font, code = Read(), 0x20
    for line in open(path, encoding="latin-1"):
        m = re.match(r'\s*"((?:[^"\\]|\\.)*)",(.*)', line)
        if not m:
            continue
        anchor = re.search(r"U\+([0-9A-F]+)", m.group(2))
        if anchor and int(anchor.group(1), 16) != code:
            raise ValueError(f"U+{code:X} is {line}")
        glyph = re.sub(r"\\(.)", r"\1", m.group(1))
        if glyph != "F^K[KFYFY[K[":
            left, right, strokes = hershey_strokes(glyph)
            font.letters[chr(code)] = (left, right, moved(strokes, lambda p: (p[0], p[1] + 9)))
        code += 1
        if code > 0x460:
            break
    return font


def read_lff(path):
    font, spacing, word, ch, lines = Read(), 3.0, 6.75, None, {}
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if m := re.match(r"# (Letter|Word)Spacing:\s*([\d.]+)", line):
            spacing, word = (float(m.group(2)), word) if m.group(1) == "Letter" else (spacing, float(m.group(2)))
        elif m := re.match(r"\[([0-9a-fA-F]+)\]", line):
            ch = chr(int(m.group(1), 16))
            lines[ch] = []
        elif line and not line.startswith("#") and ch:
            lines[ch].append(line)
    drawn = {}

    def draw(ch):
        if ch not in drawn:
            strokes = []
            for line in lines[ch]:
                if line.startswith("C"):
                    strokes += draw(chr(int(line[1:], 16)))
                else:
                    strokes.append(bulged(line))
            drawn[ch] = strokes
        return drawn[ch]

    base = min(y for s in draw("H") for x, y in [p for p in s])
    for ch in lines:
        strokes = moved(draw(ch), lambda p: (p[0], p[1] - base))
        right = max((x for s in strokes for x, _ in ends(s)), default=0.0)
        font.letters[ch] = (-spacing / 2, right + spacing / 2, strokes)
    font.letters[" "] = (0.0, word, [])
    return font


def bulged(line):
    """One line of points, each `x,y` or `x,y,A` and the bulge of the arc that ends there."""
    stroke = []
    for part in line.split(";"):
        f = part.split(",")
        p = (float(f[0]), float(f[1]))
        if len(f) > 2 and stroke:
            a, b = last_point(stroke), float(f[2].lstrip("A"))
            turn = 4 * math.atan(b)
            mx, my, d = (a[0] + p[0]) / 2, (a[1] + p[1]) / 2, (p[0] - a[0], p[1] - a[1])
            off = (1 / b - b) / 4
            c = (mx - d[1] * off, my + d[0] * off)
            curves = circle_arc(c, math.dist(a, c), math.atan2(a[1] - c[1], a[0] - c[0]), turn)
            stroke += curves[:-1] + [(curves[-1][0], curves[-1][1], p)]
        else:
            stroke.append(p)
    return stroke


def read_routed(folder):
    """The drawings of each letter, with the widths of the font's own file."""
    font, widths, code = Read(), {}, None
    for line in open(os.path.join(folder, "src/basefont/routed-gothic-stroke-source.sfd"), encoding="utf-8"):
        words = line.split()
        if line.startswith("Encoding: ") and len(words) == 4:
            code = int(words[2])
        elif line.startswith("Width: ") and code is not None:
            widths[code] = float(words[1])
    folder = os.path.join(folder, "src/vector")
    for file in sorted(os.listdir(folder)):
        m = re.match(r"U\+([0-9A-F]+)_(.*)\.svg$", file)
        if not m or "alternate" in file:
            continue
        code = int(m.group(1), 16)
        # The seven, and a one that doesn't look like an I, are among the font's spare letters.
        code = {0xE170: 0x37, 0xE111: 0x31}.get(code, code)
        strokes = routed_strokes(open(os.path.join(folder, file), encoding="utf-8").read())
        if code in widths and code < 0xE000 and strokes:
            font.letters[chr(code)] = (0.0, widths[code], moved(strokes, lambda p: (p[0], 688 - p[1])))
    font.letters[" "] = (0.0, widths[0x20], [])
    return font


def routed_strokes(text):
    def matrix(t):
        if not t:
            return (1, 0, 0, 1, 0, 0)
        kind, values = re.match(r"(\w+)\(([^)]*)\)", t).groups()
        v = [float(x) for x in re.split(r"[ ,]+", values.strip())]
        return tuple(v) if kind == "matrix" else (1, 0, 0, 1, v[0], v[1] if len(v) > 1 else 0)

    out = []

    def walk(node, maps):
        tag = node.tag.split("}")[-1]
        if tag in ("defs", "metadata", "namedview"):
            return
        maps = maps + [matrix(node.get("transform"))]

        def place(p):
            for a, b, c, d, e, f in reversed(maps):
                p = (a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f)
            return p

        if tag == "path" and "stroke:none" not in node.get("style", ""):
            out.extend(moved(svg_path(node.get("d")), place))
        for child in node:
            walk(child, maps)

    walk(xml.etree.ElementTree.fromstring(text), [])
    return out


def last_point(stroke):
    p = stroke[-1]
    return p[2] if isinstance(p[0], tuple) else p


def ends(stroke):
    return [p[2] if isinstance(p[0], tuple) else p for p in stroke]


def every_point(strokes):
    return [q for s in strokes for p in s for q in (p if isinstance(p[0], tuple) else (p,))]


def top(font, ch):
    return max(y for s in font.letters[ch][2] for _, y in ends(s))


def narrowed(font, share):
    out = Read()
    out.letters = {ch: (l * share, r * share, moved(s, lambda p: (p[0] * share, p[1]))) for ch, (l, r, s) in font.letters.items()}
    return out


def pack(font, path, smooth=False, capital=None):
    capital = capital or top(font, "H")
    k = CAPITAL / capital
    lines = [f"smooth {int(smooth)}", f"capital {CAPITAL}"]
    n = lambda v: round(v * k)
    for ch in sorted(font.letters):
        left, right, strokes = font.letters[ch]
        if ch != " " and not strokes:
            continue
        parts = [f"{ord(ch):x} {n(left)} {n(right)}"]
        for s in strokes:
            # A speck of line at the end of another only makes the tool go down twice.
            if path_length(polyline(s)) * k < SPECK:
                continue
            if ch in DOTTED:
                s = dot_to_see(s, DOT / k)
            at = (n(s[0][0]), n(s[0][1]))
            words = [str(at[0]), str(at[1])]
            for p in s[1:]:
                points = p if isinstance(p[0], tuple) else (p,)
                whole = [(n(x), n(y)) for x, y in points]
                if len(whole) == 3:
                    words.append("c")
                elif whole[0] == at:
                    continue
                for q in whole:
                    words += [str(q[0] - at[0]), str(q[1] - at[1])]
                at = whole[-1]
            if len(words) > 2:
                parts.append(" ".join(words))
        lines.append("|".join(parts))
    data = zlib.compress("\n".join(lines).encode("ascii"), 9)
    open(path, "wb").write(data)
    return len(data)


def dot_to_see(stroke, size):
    """The stroke, made as big as `size` from its middle if it is a smaller dot."""
    xs, ys = zip(*polyline(stroke))
    now = max(max(xs) - min(xs), max(ys) - min(ys))
    if now >= size * 0.8:
        return stroke
    x0, y0, f = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2, size / now
    return moved([stroke], lambda p: (x0 + (p[0] - x0) * f, y0 + (p[1] - y0) * f))[0]


def more_room_before(font, ch, room):
    left, right, strokes = font.letters[ch]
    font.letters[ch] = (left - room, right, strokes)


def stencil(font, gap):
    """The same letters with bridges: a stroke that ends on another stops short of it, and a closed one is cut
    at its top and bottom. `gap` is in the font's units."""
    out = Read()
    for ch, (left, right, strokes) in font.letters.items():
        lines = [polyline(s) for s in strokes]
        cut = []
        for i, line in enumerate(lines):
            if path_length(line) < 5 * gap:
                cut.append(line)
            elif math.dist(line[0], line[-1]) < gap / 10:
                cut += bridged_loop(line, 1.6 * gap)
            else:
                for end in (0, -1):
                    tip = line[end]
                    meets = near(tip, shortened(line, 4 * gap, end)) < gap / 4
                    for j, other in enumerate(lines):
                        if j != i and near(tip, other) < gap / 4:
                            # Where two ends meet, only one of them stops short.
                            meets |= j < i or min(math.dist(tip, other[0]), math.dist(tip, other[-1])) >= gap / 4
                    if meets:
                        line = shortened(line, gap, end)
                cut.append(line)
        out.letters[ch] = (left, right, [c for c in cut if len(c) > 1])
    return out


def polyline(stroke):
    pts = [stroke[0]]
    for p in stroke[1:]:
        if isinstance(p[0], tuple):
            a, (b, c, d) = pts[-1], p
            for i in range(1, 13):
                t = i / 12
                u = 1 - t
                pts.append(tuple(u**3 * a[k] + 3 * u * u * t * b[k] + 3 * u * t * t * c[k] + t**3 * d[k] for k in (0, 1)))
        else:
            pts.append(p)
    return pts


def path_length(line):
    return sum(math.dist(a, b) for a, b in zip(line, line[1:]))


def near(p, line):
    best = math.inf
    for a, b in zip(line, line[1:]):
        dx, dy = b[0] - a[0], b[1] - a[1]
        n = dx * dx + dy * dy
        t = max(0, min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / n)) if n else 0
        best = min(best, math.dist(p, (a[0] + t * dx, a[1] + t * dy)))
    return best


def shortened(line, by, end):
    """`line` without its first (end 0) or last (end -1) stretch of length `by`."""
    pts = list(line) if end == 0 else list(reversed(line))
    while len(pts) > 1:
        d = math.dist(pts[0], pts[1])
        if d > by:
            t = by / d
            pts[0] = (pts[0][0] + t * (pts[1][0] - pts[0][0]), pts[0][1] + t * (pts[1][1] - pts[0][1]))
            break
        by -= d
        pts.pop(0)
    return pts if end == 0 else list(reversed(pts))


def bridged_loop(line, gap):
    ring = line[:-1]
    hi, lo = (pick(range(len(ring)), key=lambda i: ring[i][1]) for pick in (max, min))
    first, last = sorted((hi, lo))
    halves = ring[first : last + 1], ring[last:] + ring[: first + 1]
    return [shortened(shortened(h, gap / 2, 0), gap / 2, -1) for h in halves]


EMS = """Allure Bird Capitol CasualHand DecorousScript Delight Elfin Felix Herculean Invite LittlePrincess MistyNight Neato Nixish
NixishItalic Osmotron Pancakes Pepita Qwandry Readability ReadabilityItalic Swiss Tech""".split()
HERSHEY = {
    "cursive": "cursive",
    "scriptc": "double-script",
    "timesr": "roman",
    "timesrb": "roman-bold",
    "timesi": "roman-italic",
    "timesib": "roman-bold-italic",
    "gothgbt": "gothic-english",
    "gothgrt": "gothic-german",
    "gothitt": "gothic-italian",
}


def all_fonts(src):
    """Each font's file name, the font, and whether its points are joined by curves."""
    fonts = {}
    for name in EMS:
        file = re.sub(r"(?<=[a-z])(?=[A-Z])", "-", name).lower()
        fonts[file] = (read_svg_font(f"{src}/svgfonts/fonts/EMS/EMS{name}.svg"), True)
    for name, file in HERSHEY.items():
        fonts[file] = (read_jhf(f"{src}/hershey/hershey-fonts/{name}.jhf"), False)
    relief, drafting = read_svg_font(f"{src}/relief/fonts/open_svg/ReliefSingleLineSVG-Regular.svg"), read_routed(f"{src}/routed")
    fonts["twin-sans"] = (read_svg_font(f"{src}/svgfonts/fonts/Hershey/TwinSans.svg"), False)
    fonts["relief"] = (relief, False)
    fonts["stencil"] = (stencil(relief, 85), False)
    fonts["newstroke"] = (read_newstroke(f"{src}/nsorig/newstroke_font.cpp"), False)
    fonts["gost-narrow"] = (read_lff(f"{src}/lff/lc_opengost-ar.lff"), False)
    fonts["gost"] = (read_lff(f"{src}/lff/lc_opengost-br.lff"), False)
    fonts["drafting"] = (drafting, False)
    fonts["drafting-narrow"] = (narrowed(drafting, 0.65), False)
    fonts["drafting-wide"] = (narrowed(drafting, 1.35), False)
    # Gothic German's s is the long one, which ends no word: the round one is the English gothic's.
    german = fonts["gothic-german"][0].letters
    german[LONG_S], german["s"] = german["s"], fonts["gothic-english"][0].letters["s"]
    # The tall d of these two hid the apostrophe of "d'un".
    for file in ("allure", "swiss"):
        font = fonts[file][0]
        more_room_before(font, "'", 0.17 * top(font, "H"))
    return fonts


if __name__ == "__main__":
    src, out = sys.argv[1:3]
    for name, (font, smooth) in all_fonts(src).items():
        missing = "".join(c for c in BASIC if c not in font.letters)
        print(name, pack(font, f"{out}/{name}.strokes", smooth), "bytes", f"missing {missing}" if missing else "")
