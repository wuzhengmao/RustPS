#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""生成 RustPS 应用图标位图（assets/icon.png 与 assets/icon.ico）。

仅使用 Python 标准库，可重复运行；矢量源为 assets/icon.svg。

运行方式（在仓库根目录执行）：
    python3 tools/gen_icon.py
"""

import math
import struct
import zlib
from pathlib import Path

ASSETS_DIR = Path(__file__).resolve().parent.parent / "assets"
ICON_PNG_PATH = ASSETS_DIR / "icon.png"
ICON_ICO_PATH = ASSETS_DIR / "icon.ico"

ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
SUPERSAMPLE = 4

# 背景渐变三段颜色（与 icon.svg 的 linearGradient 一致）。
GRADIENT_STOPS = [
    (0.0, (11, 42, 111)),    # #0B2A6F
    (0.55, (19, 104, 184)),  # #1368B8
    (1.0, (44, 192, 218)),   # #2CC0DA
]

# 相片轮廓（外框减去内框形成 16px 环）与内部山形、太阳。
FRAME_OUTER = (40.0, 76.0, 192.0, 204.0, 20.0)
FRAME_INNER = (56.0, 92.0, 176.0, 188.0, 4.0)
MOUNTAIN = [(60.0, 188.0), (100.0, 122.0), (126.0, 158.0), (146.0, 130.0), (172.0, 188.0)]
SUN = (158.0, 110.0, 11.0)
STAR_CENTER = (202.0, 56.0)
STAR_OUTER = 40.0
STAR_INNER = 14.0


def star_polygon(center, outer, inner):
    points = []
    for index in range(8):
        angle = math.radians(-90.0 + 45.0 * index)
        radius = outer if index % 2 == 0 else inner
        points.append((center[0] + radius * math.cos(angle), center[1] + radius * math.sin(angle)))
    return points


STAR = star_polygon(STAR_CENTER, STAR_OUTER, STAR_INNER)


def in_rounded_rect(x, y, rect):
    x0, y0, x1, y1, radius = rect
    if x < x0 or x > x1 or y < y0 or y > y1:
        return False
    cx = min(max(x, x0 + radius), x1 - radius)
    cy = min(max(y, y0 + radius), y1 - radius)
    dx = x - cx
    dy = y - cy
    return dx * dx + dy * dy <= radius * radius


def in_polygon(x, y, polygon):
    inside = False
    count = len(polygon)
    prev = count - 1
    for index in range(count):
        xi, yi = polygon[index]
        xj, yj = polygon[prev]
        if (yi > y) != (yj > y):
            if x < (xj - xi) * (y - yi) / (yj - yi) + xi:
                inside = not inside
        prev = index
    return inside


def gradient_color(x, y):
    t = min(max((x + y) / (2.0 * 256.0), 0.0), 1.0)
    for index in range(len(GRADIENT_STOPS) - 1):
        t0, c0 = GRADIENT_STOPS[index]
        t1, c1 = GRADIENT_STOPS[index + 1]
        if t <= t1:
            span = t1 - t0
            local = 0.0 if span <= 0.0 else (t - t0) / span
            return tuple(c0[channel] + (c1[channel] - c0[channel]) * local for channel in range(3))
    return tuple(float(channel) for channel in GRADIENT_STOPS[-1][1])


def sample_color(x, y):
    """返回 (r, g, b, a)，坐标位于 256×256 设计空间。"""
    if not in_rounded_rect(x, y, (0.0, 0.0, 256.0, 256.0, 48.0)):
        return (0, 0, 0, 0)
    if (
        (in_rounded_rect(x, y, FRAME_OUTER) and not in_rounded_rect(x, y, FRAME_INNER))
        or in_polygon(x, y, MOUNTAIN)
        or in_polygon(x, y, STAR)
    ):
        return (255, 255, 255, 255)
    dx = x - SUN[0]
    dy = y - SUN[1]
    if dx * dx + dy * dy <= SUN[2] * SUN[2]:
        return (255, 255, 255, 255)
    r, g, b = gradient_color(x, y)
    return (round(r), round(g), round(b), 255)


def render_rgba(size):
    samples = size * SUPERSAMPLE
    scale = 256.0 / samples
    rows = []
    for py in range(size):
        row = bytearray()
        for px in range(size):
            total_r = total_g = total_b = total_a = 0
            for sy in range(SUPERSAMPLE):
                y = (py * SUPERSAMPLE + sy + 0.5) * scale
                for sx in range(SUPERSAMPLE):
                    x = (px * SUPERSAMPLE + sx + 0.5) * scale
                    r, g, b, a = sample_color(x, y)
                    total_r += r * a
                    total_g += g * a
                    total_b += b * a
                    total_a += a
            count = SUPERSAMPLE * SUPERSAMPLE
            alpha = total_a / count
            if total_a > 0:
                red = total_r / total_a
                green = total_g / total_a
                blue = total_b / total_a
            else:
                red = green = blue = 0.0
            row.extend((round(red), round(green), round(blue), round(alpha)))
        rows.append(bytes(row))
    return rows


def encode_png(size, rows):
    def chunk(tag, data):
        checksum = zlib.crc32(tag + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", checksum)

    raw = bytearray()
    for row in rows:
        raw.append(0)
        raw.extend(row)
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def dib_payload(size, rows):
    header = struct.pack(
        "<IiiHHIIiiII",
        40,
        size,
        size * 2,
        1,
        32,
        0,
        0,
        0,
        0,
        0,
        0,
    )
    xor_rows = bytearray()
    for row in reversed(rows):
        for x in range(size):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            xor_rows.extend((b, g, r, a))
    mask_stride = ((size + 31) // 32) * 4
    and_rows = bytearray()
    for row in reversed(rows):
        line = bytearray(mask_stride)
        for x in range(size):
            if row[x * 4 + 3] == 0:
                line[x // 8] |= 0x80 >> (x % 8)
        and_rows.extend(line)
    return header + bytes(xor_rows) + bytes(and_rows)


def encode_ico(images):
    count = len(images)
    header = struct.pack("<HHH", 0, 1, count)
    entries = []
    payloads = []
    offset = 6 + 16 * count
    for size, png_bytes, rows in images:
        if size >= 256:
            payload = png_bytes
            width = height = 0
        else:
            payload = dib_payload(size, rows)
            width = height = size
        entries.append(
            struct.pack("<BBBBHHII", width, height, 0, 0, 1, 32, len(payload), offset)
        )
        payloads.append(payload)
        offset += len(payload)
    return header + b"".join(entries) + b"".join(payloads)


def main():
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)
    png_images = {}
    for size in ICO_SIZES:
        rows = render_rgba(size)
        png = encode_png(size, rows)
        png_images[size] = (png, rows)
        if size == 256:
            ICON_PNG_PATH.write_bytes(png)
    ico_images = [(size, png_images[size][0], png_images[size][1]) for size in ICO_SIZES]
    ICON_ICO_PATH.write_bytes(encode_ico(ico_images))
    print(f"已生成 {ICON_PNG_PATH} 与 {ICON_ICO_PATH}")


if __name__ == "__main__":
    main()
