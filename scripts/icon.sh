#!/usr/bin/env bash
# Draws the icon files and the pictures of the installer.
#
#   assets/icon.svg        the full icon, for 40 pixels and more
#   assets/icon-small.svg  the logo alone, for 32 pixels and less
#   installer/wizard.svg   the picture at the left of the installer
#
# It writes:
#
#   assets/icon.png        512 pixels, for the README
#   assets/icon.ico        all the sizes that Windows asks for
#   installer/wizard-*.png and installer/small-*.png
#                          one picture for each scale of the screen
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

# The sizes that Inno Setup uses at 100, 125, 150, 200 and 250 %.
for size in 202x386 269x515 336x643 430x824 534x1022; do
  resvg --width "${size%x*}" --height "${size#*x}" installer/wizard.svg "installer/wizard-${size%x*}.png"
done
for size in 58 77 97 124 159; do
  resvg --width "$size" --height "$size" assets/icon.svg "installer/small-$size.png"
done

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

ls -l assets/icon.png assets/icon.ico installer/*.png
