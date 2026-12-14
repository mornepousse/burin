"""Writes an AppImage's update information into its runtime's .upd_info section.

Usage: update_info.py <runtime> <text>

AppImage tools (AppImageUpdate, the AppImage managers) read it to find a newer version, such as
"gh-releases-zsync|owner|repo|latest|Burin-*-x86_64.AppImage.zsync". The runtime keeps an empty
section for it; this fills it in place.
"""

import struct
import sys


def section(data: bytes, wanted: str) -> tuple[int, int]:
    """The offset and size of the 64-bit ELF section named `wanted`."""
    if data[:4] != b"\x7fELF" or data[4] != 2:
        raise SystemExit("not a 64-bit ELF file")
    shoff = struct.unpack_from("<Q", data, 0x28)[0]
    shentsize, shnum, shstrndx = struct.unpack_from("<HHH", data, 0x3A)
    def header(i: int) -> tuple[int, int, int]:
        at = shoff + i * shentsize
        name = struct.unpack_from("<I", data, at)[0]
        offset, size = struct.unpack_from("<QQ", data, at + 0x18)
        return name, offset, size
    _, names_at, _ = header(shstrndx)
    for i in range(shnum):
        name, offset, size = header(i)
        end = data.index(b"\0", names_at + name)
        if data[names_at + name:end].decode() == wanted:
            return offset, size
    raise SystemExit(f"no {wanted} section")


def main() -> None:
    path, text = sys.argv[1], sys.argv[2].encode()
    data = bytearray(open(path, "rb").read())
    offset, size = section(bytes(data), ".upd_info")
    if len(text) >= size:
        raise SystemExit(f"the update information is longer than its section ({size} bytes)")
    data[offset:offset + size] = text + b"\0" * (size - len(text))
    open(path, "wb").write(bytes(data))


main()
