"""Hostseitiger Decoder für das unveränderte LumaOS-Desktopbild.

Unterstützt ausschließlich nicht verschachteltes RGB8 in der vorgesehenen
Auflösung. Beide Ausgabeformate beginnen mit dem Pixel links oben und
enthalten weder Dateikopf noch zusätzliche Bytes am Zeilenende.
"""
from functools import lru_cache
from pathlib import Path
import struct
import zlib


WIDTH, HEIGHT = 2720, 1530
_CHANNELS = 3
_MAX_FILE = 32 * 1024 * 1024
_SIGNATURE = b'\x89PNG\r\n\x1a\n'


def _scanlines(data: bytes, width=WIDTH, height=HEIGHT) -> bytes:
    """Prüft die Chunks und begrenzt die Dekompression auf die Bildgröße."""
    if not data.startswith(_SIGNATURE):
        raise ValueError('Ungültige PNG-Signatur')
    raw_size = height * (1 + width * _CHANNELS)
    source = memoryview(data)
    pos = len(_SIGNATURE)
    parts = []
    idat_finished = False
    while True:
        if len(data) - pos < 12:
            raise ValueError('PNG-Chunk unvollständig oder IEND fehlt')
        size, kind = struct.unpack_from('>I4s', data, pos)
        end = pos + 8 + size
        if end + 4 > len(data):
            raise ValueError('PNG-Chunk reicht über das Dateiende hinaus')
        if not kind.isalpha() or kind[2] & 0x20:
            raise ValueError('Ungültiger PNG-Chunktyp')
        checksum, = struct.unpack_from('>I', data, end)
        if zlib.crc32(source[pos + 4:end]) != checksum:
            raise ValueError(f'Falsche PNG-Prüfsumme in {kind!r}')
        payload = source[pos + 8:end]
        if pos == len(_SIGNATURE):
            if kind != b'IHDR' or size != 13:
                raise ValueError('PNG muss mit einem gültigen IHDR beginnen')
            header = struct.unpack('>IIBBBBB', payload)
            if header != (width, height, 8, 2, 0, 0, 0):
                raise ValueError(f'Erwartet RGB8, {width} × {height}, ohne Interlacing')
        elif kind == b'IDAT':
            if idat_finished:
                raise ValueError('PNG-Bilddaten müssen zusammenhängend sein')
            parts.append(payload)
        elif kind == b'IEND':
            if size or end + 4 != len(data) or not parts:
                raise ValueError('Ungültiges PNG-Ende oder fehlende Bilddaten')
            break
        elif not (kind[0] & 0x20) or kind == b'tRNS':
            raise ValueError(f'Nicht unterstützter PNG-Chunk {kind!r}')
        elif parts:
            idat_finished = True
        pos = end + 4

    stream = zlib.decompressobj()
    try:
        raw = stream.decompress(b''.join(parts), raw_size + 1)
    except zlib.error as exc:
        raise ValueError('Ungültige komprimierte PNG-Bilddaten') from exc
    if (len(raw) != raw_size or not stream.eof or stream.unused_data
            or stream.unconsumed_tail):
        raise ValueError('Unvollständige oder überzählige PNG-Bilddaten')
    return raw


def _unfilter(mode: int, row: bytearray, above: bytearray) -> None:
    """Rekonstruiert eine Zeile. Nachbarwerte gehören stets zum selben Farbkanal."""
    if mode == 0:
        return
    if mode == 1:  # Sub
        for i in range(_CHANNELS, len(row)):
            row[i] = (row[i] + row[i - _CHANNELS]) & 255
    elif mode == 2:  # Up
        for i in range(len(row)):
            row[i] = (row[i] + above[i]) & 255
    elif mode == 3:  # Average
        for i in range(len(row)):
            left = row[i - _CHANNELS] if i >= _CHANNELS else 0
            row[i] = (row[i] + (left + above[i]) // 2) & 255
    elif mode == 4:  # Paeth. Bei Gleichstand gilt links vor oben vor diagonal.
        for i in range(len(row)):
            up = above[i]
            if i < _CHANNELS:
                predictor = up
            else:
                left = row[i - _CHANNELS]
                corner = above[i - _CHANNELS]
                p = left + up - corner
                a, b, c = abs(p - left), abs(p - up), abs(p - corner)
                if a <= b and a <= c:
                    predictor = left
                elif b <= c:
                    predictor = up
                else:
                    predictor = corner
            row[i] = (row[i] + predictor) & 255
    else:
        raise ValueError(f'Unbekannter PNG-Filter {mode}')


@lru_cache(maxsize=3)
def _decode(data: bytes, width=WIDTH, height=HEIGHT) -> bytes:
    # Beide Ausgaben nutzen dieselbe Dekodierung. Ein geändertes Bild am
    # gleichen Pfad wird anhand seines Inhalts erneut geprüft und dekodiert.
    raw = _scanlines(data, width, height)
    stride = width * _CHANNELS
    pixels = bytearray()
    above = bytearray(stride)
    for pos in range(0, len(raw), stride + 1):
        row = bytearray(raw[pos + 1:pos + 1 + stride])
        _unfilter(raw[pos], row, above)
        pixels.extend(row)
        above = row
    return bytes(pixels)


def ppm_rgb(png: Path, width=WIDTH, height=HEIGHT) -> bytes:
    """Liefert die RGB-Nutzdaten für den Vergleich mit einem P6-Screenshot."""
    with png.open('rb') as src:
        data = src.read(_MAX_FILE + 1)
    if len(data) > _MAX_FILE:
        raise ValueError('Desktop-PNG überschreitet das Limit von 32 MiB')
    if (width, height) not in ((WIDTH, HEIGHT), (1344, 756), (1248, 832), (1024, 1024)):
        raise ValueError('Unbekannte Texturgröße')
    return _decode(data, width, height)


def raster(png: Path) -> bytes:
    """Liefert unskaliertes XRGB8888 für ramfb, Little Endian als B G R 0."""
    rgb = ppm_rgb(png)
    result = bytearray(WIDTH * HEIGHT * 4)
    result[0::4] = rgb[2::3]
    result[1::4] = rgb[1::3]
    result[2::4] = rgb[0::3]
    return bytes(result)
