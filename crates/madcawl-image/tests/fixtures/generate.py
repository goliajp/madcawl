"""Writes the PNG and GIF fixtures from known pixels; the tests compute the same pixels from the formulas
below, so the expected values do not come from the decoder under test. Stdlib only.

    python3 generate.py   (run in this directory)
"""

import os
import struct
import zlib


def h(x, y, k):
    return (x * 4099 + y * 1931 + k * 7919 + x * y * 13 + 977) & 0xFFFF


def pal(i):
    return ((i * 29 + 3) & 255, (i * 71 + 5) & 255, (i * 113 + 7) & 255)


CHANNELS = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}
ADAM7 = [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def pack_row(samples, depth):
    if depth == 16:
        return b"".join(struct.pack(">H", s) for s in samples)
    if depth == 8:
        return bytes(samples)
    out, acc, n = bytearray(), 0, 0
    for s in samples:
        acc = (acc << depth) | s
        n += depth
        if n == 8:
            out.append(acc)
            acc, n = 0, 0
    if n:
        out.append(acc << (8 - n))
    return bytes(out)


def paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def filt(kind, row, prev, bpp):
    out = bytearray([kind])
    for i, v in enumerate(row):
        a = row[i - bpp] if i >= bpp else 0
        b = prev[i]
        c = prev[i - bpp] if i >= bpp else 0
        pred = [0, a, b, (a + b) // 2, paeth(a, b, c)][kind]
        out.append((v - pred) & 255)
    return bytes(out)


def raw_data(w, height, color, depth, interlaced):
    ch = CHANNELS[color]
    mask = (1 << depth) - 1
    bpp = max(1, depth * ch // 8)
    passes = ADAM7 if interlaced else [(0, 0, 1, 1)]
    out, n = bytearray(), 0
    for x0, y0, dx, dy in passes:
        xs = list(range(x0, w, dx))
        ys = list(range(y0, height, dy))
        if not xs or not ys:
            continue
        prev = None
        for y in ys:
            samples = [h(x, y, k) & mask for x in xs for k in range(ch)]
            row = pack_row(samples, depth)
            prev = prev or bytes(len(row))
            out += filt(n % 5, row, prev, bpp)
            prev = row
            n += 1
    return bytes(out)


def plte_len(depth):
    return 1 << depth if depth < 8 else 200


def png(w, height, color, depth, interlaced, trns, level=9, split=40, extra=b""):
    mask = (1 << depth) - 1
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, height, depth, color, 0, 0, interlaced))
    out += chunk(b"gAMA", struct.pack(">I", 45455)) + chunk(b"teXt", b"Comment\0fixture")
    if color == 3:
        n = plte_len(depth)
        out += chunk(b"PLTE", b"".join(bytes(pal(i)) for i in range(n)))
        if trns:
            out += chunk(b"tRNS", bytes((i * 67 + 11) & 255 for i in range(max(1, n // 2))))
    elif trns and color == 0:
        out += chunk(b"tRNS", struct.pack(">H", h(1, 0, 0) & mask))
    elif trns and color == 2:
        out += chunk(b"tRNS", struct.pack(">HHH", *(h(1, 0, k) & mask for k in range(3))))
    out += extra
    z = zlib.compress(raw_data(w, height, color, depth, interlaced), level)
    for i in range(0, len(z), split):
        out += chunk(b"IDAT", z[i : i + split])
    return out + chunk(b"IEND", b"")


def write(path, data):
    with open(path, "wb") as f:
        f.write(data)


def pngs():
    combos = [(0, d) for d in (1, 2, 4, 8, 16)] + [(2, 8), (2, 16), (4, 8), (4, 16), (6, 8), (6, 16)]
    combos += [(3, d) for d in (1, 2, 4, 8)]
    for color, depth in combos:
        for il in (0, 1):
            trns_opts = (0, 1) if color in (0, 2, 3) else (0,)
            for t in trns_opts:
                name = f"png/c{color}_d{depth}_i{il}_13x11{'_t' if t else ''}.png"
                write(name, png(13, 11, color, depth, il, t))
    for w, hh in ((1, 1), (2, 3), (5, 1), (1, 9), (9, 9)):
        write(f"png/c6_d8_i1_{w}x{hh}.png", png(w, hh, 6, 8, 1, 0))
        write(f"png/c0_d2_i1_{w}x{hh}.png", png(w, hh, 0, 2, 1, 0))
    write("png/c2_d8_i0_17x5_stored.png", png(17, 5, 2, 8, 0, 0, level=0, split=7))
    write("png/c6_d16_i0_40x33_onechunk.png", png(40, 33, 6, 16, 0, 0, split=1 << 20))
    # an APNG: the default image is IDAT; the fdAT frame after it carries other pixels
    other = zlib.compress(bytes(13 * 3 + 1) * 11)
    actl = chunk(b"acTL", struct.pack(">II", 2, 0))
    fctl = chunk(b"fcTL", struct.pack(">IIIIIHHBB", 0, 13, 11, 0, 0, 1, 10, 0, 0))
    apng = png(13, 11, 2, 8, 0, 0, extra=actl + fctl)
    tail = chunk(b"fcTL", struct.pack(">IIIIIHHBB", 1, 13, 11, 0, 0, 1, 10, 0, 0))
    tail += chunk(b"fdAT", struct.pack(">I", 2) + other)
    apng = apng[:-12] + tail + chunk(b"IEND", b"")
    write("png/c2_d8_i0_13x11_apng.png", apng)


def bad_pngs():
    def raw_png(w, height, body):
        ihdr = chunk(b"IHDR", struct.pack(">IIBBBBB", w, height, 8, 0, 0, 0, 0))
        return b"\x89PNG\r\n\x1a\n" + ihdr + body + chunk(b"IEND", b"")

    # a zlib bomb: a 1x1 image whose IDAT inflates to ten million bytes
    write("bad/bomb.png", raw_png(1, 1, chunk(b"IDAT", zlib.compress(bytes(10_000_000), 9))))
    # a complete zlib stream shorter than the image
    write("bad/short.png", raw_png(4, 4, chunk(b"IDAT", zlib.compress(bytes(10)))))
    # IEND before the image data is complete
    z = zlib.compress(bytes(5 * 4))
    write("bad/early_iend.png", raw_png(4, 4, chunk(b"IDAT", z[:6])))
    # an undefined filter type
    write("bad/filter5.png", raw_png(2, 1, chunk(b"IDAT", zlib.compress(bytes([5, 1, 2])))))


class Bits:
    def __init__(self):
        self.out, self.acc, self.n = bytearray(), 0, 0

    def put(self, code, size):
        self.acc |= code << self.n
        self.n += size
        while self.n >= 8:
            self.out.append(self.acc & 255)
            self.acc >>= 8
            self.n -= 8

    def done(self):
        if self.n:
            self.out.append(self.acc & 255)
        return bytes(self.out)


def lzw(indices, min_size, clear_when_full=True):
    clear, end = 1 << min_size, (1 << min_size) + 1
    bits = Bits()
    state = {}

    def reset():
        state["table"] = {bytes([i]): i for i in range(clear)}
        state["next"] = end + 1
        state["size"] = min_size + 1

    def out(code):
        bits.put(code, state["size"])
        if state["next"] >= (1 << state["size"]) and state["size"] < 12:
            state["size"] += 1

    reset()
    out(clear)
    w = b""
    for c in indices:
        wc = w + bytes([c])
        if wc in state["table"]:
            w = wc
            continue
        out(state["table"][w])
        if state["next"] >= 4095 and clear_when_full:
            out(clear)
            reset()
        elif state["next"] < 4096:
            state["table"][wc] = state["next"]
            state["next"] += 1
        w = bytes([c])
    out(state["table"][w])
    out(end)
    return bits.done()


def sub_blocks(data):
    out = bytearray()
    for i in range(0, len(data), 255):
        part = data[i : i + 255]
        out += bytes([len(part)]) + part
    return bytes(out) + b"\0"


def table(n):
    return b"".join(bytes(pal(i)) for i in range(n))


def gif_frame(left, top, w, height, n, min_size, interlaced=False, local=False, clear_when_full=True, k=0):
    rows = list(range(height))
    if interlaced:
        rows = list(range(0, height, 8)) + list(range(4, height, 8)) + list(range(2, height, 4)) + list(range(1, height, 2))
    idx = [h(x, y, k) % n for y in rows for x in range(w)]
    packed = (0x40 if interlaced else 0) | ((0x80 | (n.bit_length() - 2)) if local else 0)
    out = b"\x2c" + struct.pack("<HHHHB", left, top, w, height, packed)
    if local:
        out += table(n)
    return out + bytes([min_size]) + sub_blocks(lzw(idx, min_size, clear_when_full))


def gce(transparent):
    flags, index = (1, transparent) if transparent is not None else (0, 1)
    return b"\x21\xf9\x04" + bytes([flags]) + b"\x0a\x00" + bytes([index]) + b"\x00"


def gif(version, sw, sh, global_n, body):
    packed = (0x80 | (global_n.bit_length() - 2)) if global_n else 0
    out = version + struct.pack("<HHBBB", sw, sh, packed, 0, 0)
    if global_n:
        out += table(global_n)
    return out + body + b"\x3b"


def gifs():
    write("gif/offset.gif", gif(b"GIF89a", 20, 15, 16, gce(5) + gif_frame(3, 2, 10, 8, 16, 4)))
    write("gif/interlaced.gif", gif(b"GIF87a", 7, 13, 0, gif_frame(0, 0, 7, 13, 4, 2, interlaced=True, local=True)))
    write("gif/big_clear.gif", gif(b"GIF89a", 96, 96, 256, gif_frame(0, 0, 96, 96, 256, 8)))
    write("gif/big_noclear.gif", gif(b"GIF89a", 96, 96, 256, gif_frame(0, 0, 96, 96, 256, 8, clear_when_full=False)))
    write("gif/noscreen.gif", gif(b"GIF89a", 0, 0, 8, gif_frame(2, 2, 6, 5, 8, 3)))
    comment = b"\x21\xfe" + sub_blocks(b"a comment")
    netscape = b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00"
    body = comment + netscape + gce(None) + gif_frame(0, 0, 5, 4, 4, 2)
    body += gce(0) + gif_frame(1, 1, 3, 2, 4, 2, k=1)
    write("gif/extensions.gif", gif(b"GIF89a", 5, 4, 4, body))
    write("gif/overhang.gif", gif(b"GIF89a", 6, 6, 4, gif_frame(4, 3, 5, 5, 4, 2)))
    write("gif/interlaced_offset.gif", gif(b"GIF89a", 12, 20, 32, gce(3) + gif_frame(2, 1, 9, 17, 32, 5, interlaced=True)))


if __name__ == "__main__":
    for d in ("png", "gif", "bad"):
        os.makedirs(d, exist_ok=True)
    pngs()
    bad_pngs()
    gifs()
