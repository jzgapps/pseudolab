"""Genera icon.ico (PNG multirresolucion dentro de ICO) para PseudoLab.
Diseno: fondo azul oscuro redondeado + simbolo '>_' de terminal en blanco
y triangulo play verde."""
import struct
import zlib


def rounded_bg(size, radius, color):
    px = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            # distancia al borde para esquinas redondeadas
            dx = min(x, size - 1 - x)
            dy = min(y, size - 1 - y)
            inside = True
            if dx < radius and dy < radius:
                cx, cy = radius - dx - 1, radius - dy - 1
                if cx * cx + cy * cy > radius * radius:
                    inside = False
            if inside:
                o = (y * size + x) * 4
                px[o:o + 4] = bytes(color)
    return px


def draw_rect(px, size, x0, y0, x1, y1, color):
    for y in range(max(0, y0), min(size, y1)):
        for x in range(max(0, x0), min(size, x1)):
            o = (y * size + x) * 4
            px[o:o + 4] = bytes(color)


def draw_play(px, size, cx, cy, h, color):
    # triangulo play apuntando a la derecha
    w = int(h * 0.9)
    for dy in range(-h // 2, h // 2):
        half = int(w * (0.5 - abs(dy) / h))
        for dx in range(-half, half):
            x, y = cx + dx, cy + dy
            if 0 <= x < size and 0 <= y < size:
                o = (y * size + x) * 4
                px[o:o + 4] = bytes(color)


def draw_prompt(px, size, color, thick):
    # '>_': chevron + guion bajo, lado izquierdo
    s = size
    # chevron '>'
    for t in range(s // 5):
        for k in range(thick):
            x = s // 6 + t
            y1 = s // 2 - s // 5 + t + k
            y2 = s // 2 + s // 5 - t + k - thick + 1
            for y in (y1, y2):
                if 0 <= x < s and 0 <= y < s:
                    o = (y * s + x) * 4
                    px[o:o + 4] = bytes(color)
    # underscore
    draw_rect(px, s, s // 6, s - s // 4, s // 6 + s // 4, s - s // 4 + thick, color)


def png_bytes(size):
    bg = (14, 99, 156, 255)      # azul PseudoLab
    fg = (255, 255, 255, 255)    # blanco
    gr = (78, 201, 176, 255)     # verde
    px = rounded_bg(size, size // 6, bg)
    draw_prompt(px, size, fg, max(2, size // 32))
    # play pequeno abajo a la derecha
    draw_play(px, size, size - size // 4, size - size // 4, size // 5, gr)
    raw = b''.join(b'\x00' + bytes(px[y * size * 4:(y + 1) * size * 4])
                   for y in range(size))
    ihdr = struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0)
    c = zlib.crc32(b'IHDR' + ihdr)
    out = b'\x89PNG\r\n\x1a\n' + struct.pack('>I', 13) + b'IHDR' + ihdr + struct.pack('>I', c)
    comp = zlib.compress(bytes(raw), 9)
    c = zlib.crc32(b'IDAT' + comp)
    out += struct.pack('>I', len(comp)) + b'IDAT' + comp + struct.pack('>I', c)
    c = zlib.crc32(b'IEND')
    out += struct.pack('>I', 0) + b'IEND' + struct.pack('>I', c)
    return out


def main():
    sizes = [16, 32, 48, 64, 128, 256]
    imgs = [(s, png_bytes(s)) for s in sizes]
    header = struct.pack('<HHH', 0, 1, len(imgs))
    offset = 6 + 16 * len(imgs)
    entries = b''
    data = b''
    for s, blob in imgs:
        w = s if s < 256 else 0
        entries += struct.pack('<BBBBHHII', w, w, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
        data += blob
    open('icon.ico', 'wb').write(header + entries + data)
    print('icon.ico ok')


if __name__ == '__main__':
    main()
