#!/usr/bin/env python3
"""Zamienia plik ELF firmware na UF2 dla RP2040 (do przeciągnięcia na dysk RPI-RP2).

Użycie: python3 elf2uf2.py WEJŚCIE.elf WYJŚCIE.uf2
"""
import struct
import sys

FAMILY_RP2040 = 0xE48BFF56
FLASH = (0x10000000, 0x11000000)


def segments(elf):
    phoff, = struct.unpack_from('<I', elf, 0x1C)
    phentsize, phnum = struct.unpack_from('<HH', elf, 0x2A)
    for i in range(phnum):
        p_type, off, vaddr, paddr, filesz, memsz, flags, align = struct.unpack_from('<8I', elf, phoff + i * phentsize)
        if p_type == 1 and filesz and FLASH[0] <= paddr < FLASH[1]:
            yield paddr, elf[off:off + filesz]


def main():
    elf = open(sys.argv[1], 'rb').read()
    assert elf[:4] == b'\x7fELF', 'to nie jest plik ELF'
    image = {}
    for addr, data in segments(elf):
        for i, b in enumerate(data):
            image[addr + i] = b
    pages = sorted({a & ~0xFF for a in image})
    out = bytearray()
    for n, page in enumerate(pages):
        payload = bytes(image.get(page + i, 0) for i in range(256))
        block = struct.pack('<8I', 0x0A324655, 0x9E5D5157, 0x2000, page, 256, n, len(pages), FAMILY_RP2040)
        block += payload + bytes(476 - 256) + struct.pack('<I', 0x0AB16F30)
        out += block
    open(sys.argv[2], 'wb').write(out)
    print(f'{sys.argv[2]}: {len(pages)} bloków, {len(pages) * 256 // 1024} KB')


if __name__ == '__main__':
    main()
