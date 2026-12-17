#!/usr/bin/env bash
# Draws the icon files from the two drawings in assets/.
#
#   assets/icon.svg        the full icon, for 40 pixels and more
#   assets/icon-small.svg  the logo alone, for 32 pixels and less
#
# It writes:
#
#   assets/icon.png        512 pixels, for the README
#   assets/icon.ico        all the sizes that Windows asks for
#
# Run it after a change to one of the drawings, and commit the result.
# It needs resvg (`cargo install resvg`) and python3.
set -euo pipefail

cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"

if ! command -v resvg >/dev/null; then
  echo "resvg is missing. Install it with: cargo install resvg" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

small_sizes=(16 20 24 32)
full_sizes=(40 48 64 128 256)

for size in "${small_sizes[@]}"; do
  resvg --width "$size" --height "$size" assets/icon-small.svg "$work/$size.png"
done
for size in "${full_sizes[@]}"; do
  resvg --width "$size" --height "$size" assets/icon.svg "$work/$size.png"
done
resvg --width 512 --height 512 assets/icon.svg assets/icon.png

# An .ico file is a list of pictures. Windows reads PNG pictures in it.
python3 - "$work" assets/icon.ico "${small_sizes[@]}" "${full_sizes[@]}" <<'EOF'
import pathlib
import struct
import sys

work, out, sizes = pathlib.Path(sys.argv[1]), sys.argv[2], [int(size) for size in sys.argv[3:]]
pictures = [(work / f"{size}.png").read_bytes() for size in sizes]

header = struct.pack("<HHH", 0, 1, len(sizes))
entries = b""
offset = len(header) + 16 * len(sizes)
for size, picture in zip(sizes, pictures):
    # A size of 256 is written as 0. Then: no palette, 1 plane, 32 bits.
    entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(picture), offset)
    offset += len(picture)

pathlib.Path(out).write_bytes(header + entries + b"".join(pictures))
EOF

ls -l assets/icon.png assets/icon.ico
