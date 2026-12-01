"""Draw fis's app icon: a streamlined blue and yellow fish on a dark rounded square.

Writes packaging/fis.icns and docs/images/icon.png. Needs only the Python standard
library plus the macOS `sips` and `iconutil` tools. Shapes are signed distance fields,
so edges are smooth without supersampling.
"""
import math, struct, subprocess, zlib
from pathlib import Path

SIZE = 1024
INK, DEEP = (10, 24, 33), (20, 50, 64)
SKY, BLUE, NAVY = (104, 196, 255), (38, 132, 235), (22, 86, 190)
GOLD, AMBER = (255, 214, 82), (246, 160, 36)
TILT = math.radians(-14)
COS, SIN = math.cos(TILT), math.sin(TILT)
CX, CY = 566.0, 516.0
SCALE = 0.78


def mix(a, b, t):
    t = min(1.0, max(0.0, t))
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def smooth(lo, hi, x):
    t = min(1.0, max(0.0, (x - lo) / (hi - lo)))
    return t * t * (3 - 2 * t)


def lens(x, y, radius, offset):
    """Distance to a pointed lens lying along the x axis: two circles overlapped."""
    return max(math.hypot(x, y + offset), math.hypot(x, y - offset)) - radius


def turned(x, y, angle):
    c, s = math.cos(angle), math.sin(angle)
    return x * c + y * s, -x * s + y * c


def tile(x, y):
    """Distance to the macOS icon shape: an 824 point rounded square."""
    half, r = 412.0, 186.0
    dx, dy = abs(x - 512) - (half - r), abs(y - 512) - (half - r)
    return math.hypot(max(dx, 0), max(dy, 0)) + min(max(dx, dy), 0) - r


def pixel(px, py):
    edge = tile(px + 0.5, py + 0.5)
    if edge > 1:
        return (0, 0, 0, 0)
    # Fish space: origin at the body centre, x toward the nose.
    dx, dy = px + 0.5 - CX, py + 0.5 - CY
    x, y = (dx * COS + dy * SIN) / SCALE, (-dx * SIN + dy * COS) / SCALE
    body = lens(x, y, 452.0, 318.0)
    # Two swept tail lobes meeting behind the body.
    ax, ay = x + 300.0, y
    ux, uy = turned(ax, ay, math.radians(146))
    lx, ly = turned(ax, ay, math.radians(-146))
    tail = min(lens(ux - 92, uy, 176.0, 128.0), lens(lx - 92, ly, 176.0, 128.0))
    # A small fin under the body.
    fx, fy = turned(x - 40, y - 96, math.radians(-152))
    fin = lens(fx - 46, fy, 118.0, 84.0)

    v = (py - 100) / 824
    colour = mix(INK, DEEP, v * v)
    # A quiet ring of light behind the fish.
    glow = math.exp(-((dx / 400) ** 2 + (dy / 300) ** 2) * 1.6)
    colour = mix(colour, (36, 96, 118), 0.45 * glow)

    def paint(distance, fill):
        nonlocal colour
        colour = mix(colour, fill, smooth(1.2, -1.2, distance * SCALE))

    warm = mix(GOLD, AMBER, smooth(-120, 150, y))
    paint(tail, mix(warm, AMBER, smooth(-300, -470, x)))
    paint(fin, warm)
    # Body: blue back, yellow belly along a curve that rises toward the tail.
    back = mix(SKY, BLUE, smooth(-135, 20, y))
    back = mix(back, NAVY, smooth(120, -330, x) * 0.55)
    line = 34 - 0.00042 * (x - 60) ** 2
    fill = mix(back, warm, smooth(line - 26, line + 30, y))
    # A soft highlight along the back.
    fill = mix(fill, (255, 255, 255), 0.26 * smooth(-58, -112, y) * smooth(-250, 60, x) * smooth(300, 120, x))
    paint(body, fill)
    eye = math.hypot(x - 196, y + 26)
    paint(eye - 17, (8, 18, 26))
    paint(math.hypot(x - 201, y + 32) - 5.5, (255, 255, 255))
    alpha = smooth(1.0, -1.0, edge)
    return tuple(int(round(c)) for c in colour) + (int(round(255 * alpha)),)


def render():
    rows = []
    for y in range(SIZE):
        row = bytearray([0])
        for x in range(SIZE):
            row += bytes(pixel(x, y))
        rows.append(bytes(row))
    return b"".join(rows)


def png(path, data):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(data, 9)) + chunk(b"IEND", b""))


def main():
    root = Path(__file__).resolve().parent.parent
    work = root / "target" / "fis.iconset"
    work.mkdir(parents=True, exist_ok=True)
    master = work / "icon_512x512@2x.png"
    png(master, render())
    for points in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            name = work / f"icon_{points}x{points}{'@2x' if scale == 2 else ''}.png"
            if name != master:
                subprocess.run(["sips", "-z", str(points * scale), str(points * scale), str(master), "--out", str(name)], check=True, capture_output=True)
    subprocess.run(["iconutil", "-c", "icns", str(work), "-o", str(root / "packaging" / "fis.icns")], check=True)
    (root / "docs" / "images" / "icon.png").write_bytes((work / "icon_256x256.png").read_bytes())


if __name__ == "__main__":
    main()
