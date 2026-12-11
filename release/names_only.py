"""names_only.py <program.exe> <lighter.exe>: a Windows program with the names of its functions and nothing else
for debugging, so that a crash report can name them and the program stays small.

The linker writes no table of names for Windows; the debugging information, which holds them, is three
quarters of the program. The functions' addresses are read in the program's table of them (.pdata), each
is named from the debugging information, and the names are written as an ordinary table of symbols.
The linker's table of which address is whose (.debug_aranges) is wrong, and is left out first.

Needs llvm-symbolizer and x86_64-w64-mingw32-objcopy.
"""

import json
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

# For a function without a name: without it, its address would be taken for the function before.
NAMELESS = "unnamed_function"
# The size of an entry of .pdata: where a function begins, ends, and how it is unwound.
PDATA_ENTRY = 12
# A symbol of a Windows program: its size, where its kind is, and the kind that says "a function".
SYMBOL_SIZE, KIND_AT, FUNCTION = 18, 14, 0x20
OBJCOPY = "x86_64-w64-mingw32-objcopy"


def sections(program: bytes) -> tuple[int, dict[str, tuple[int, int, int]]]:
    """Where the program is loaded, and each section's address, size and place in the file."""
    header = struct.unpack_from("<I", program, 0x3C)[0]
    count, optional_size = struct.unpack_from("<H", program, header + 6)[0], struct.unpack_from("<H", program, header + 20)[0]
    base = struct.unpack_from("<Q", program, header + 24 + 24)[0]
    found = {}
    for i in range(count):
        at = header + 24 + optional_size + 40 * i
        name = program[at : at + 8].rstrip(b"\0").decode("ascii", "replace")
        size, address, _, place = struct.unpack_from("<IIII", program, at + 8)
        found[name] = (address, size, place)
    return base, found


def function_starts(program: bytes, found: dict[str, tuple[int, int, int]]) -> list[int]:
    """The addresses functions begin at, in order, from where the program is loaded."""
    _, size, place = found[".pdata"]
    starts = {struct.unpack_from("<I", program, place + i)[0] for i in range(0, size - PDATA_ENTRY + 1, PDATA_ENTRY)}
    text, text_size, _ = found[".text"]
    return sorted(s for s in starts if text <= s < text + text_size)


def names_of(path: str, base: int, starts: list[int]) -> list[str]:
    """Each function's name, as the compiler spells it."""
    asked = "\n".join(hex(base + s) for s in starts)
    command = ["llvm-symbolizer", f"--obj={path}", "--functions=linkage", "--no-inlines", "--no-demangle", "--output-style=JSON"]

    said = subprocess.run(command, input=asked, capture_output=True, text=True, check=True).stdout
    names = []
    for line in said.splitlines():
        symbols = json.loads(line).get("Symbol") or [{}]
        names.append(symbols[0].get("FunctionName") or NAMELESS)
    if len(names) != len(starts):
        sys.exit(f"{len(starts)} functions, but {len(names)} names")
    return names


def say_they_are_functions(path: Path) -> None:
    """Marks every symbol as a function: objcopy doesn't, and a crash report looks at nothing else."""
    program = bytearray(path.read_bytes())
    header = struct.unpack_from("<I", program, 0x3C)[0]
    table, count = struct.unpack_from("<II", program, header + 12)
    i = 0
    while i < count:
        at = table + i * SYMBOL_SIZE
        struct.pack_into("<H", program, at + KIND_AT, FUNCTION)
        # Some take more than one place in the table.
        i += 1 + program[at + SYMBOL_SIZE - 1]
    path.write_bytes(program)


def main() -> None:
    source, target = Path(sys.argv[1]), Path(sys.argv[2])
    program = source.read_bytes()
    base, found = sections(program)
    starts = function_starts(program, found)
    text = found[".text"][0]
    with tempfile.TemporaryDirectory() as folder:
        readable, listed = Path(folder, "readable.exe"), Path(folder, "symbols.txt")
        subprocess.run([OBJCOPY, "--remove-section", ".debug_aranges", source, readable], check=True)
        names = names_of(str(readable), base, starts)
        options = (f"--add-symbol={name}=.text:{start - text:#x},function,global" for start, name in zip(starts, names))
        listed.write_text("\n".join(options))
        subprocess.run([OBJCOPY, "--strip-debug", f"@{listed}", source, target], check=True)
    say_they_are_functions(target)
    named = sum(name != NAMELESS for name in names)
    print(f"{named} functions named of {len(names)}; {len(program):,} bytes, now {target.stat().st_size:,}")
    if named < len(names) * 9 // 10:
        sys.exit("Too few functions have a name: crash reports would say nothing.")


if __name__ == "__main__":
    main()
