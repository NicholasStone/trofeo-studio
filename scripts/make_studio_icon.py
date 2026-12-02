"""Generate the geometric app icon without external drawing dependencies."""
from pathlib import Path
import struct
import zlib


def png(size):
    pixels = bytearray()
    for y in range(size):
        pixels.append(0)
        for x in range(size):
            u, v = (x + .5) / size, (y + .5) / size
            dx, dy = max(abs(u - .5) - .30, 0), max(abs(v - .5) - .30, 0)
            alpha = 255 if dx * dx + dy * dy < .18 ** 2 else 0
            ink = (.26 < u < .66 and .28 < v < .36) or (.40 < u < .49 and .28 < v < .72) or ((u - .70) ** 2 + (v - .68) ** 2 < .045 ** 2)
            pixels.extend((149, 205, 255, alpha) if ink else (18, 28, 43, alpha))
    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>2I5B', size, size, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(pixels, 9)) + chunk(b'IEND', b'')


if __name__ == '__main__':
    root = Path(__file__).resolve().parents[1] / 'studio-app/src-tauri/icons'
    root.mkdir(parents=True, exist_ok=True)
    (root / 'icon.png').write_bytes(png(256))
    data = png(1024)
    item = b'ic10' + struct.pack('>I', len(data) + 8) + data
    (root / 'icon.icns').write_bytes(b'icns' + struct.pack('>I', len(item) + 8) + item)
