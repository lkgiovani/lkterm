#!/usr/bin/env bash
# Build lkterm and the `lk` command for Windows inside WSL, then run lkterm
# on the Windows side.
#
# Usage: scripts/win.sh [--release] [--no-run] [--detach] [-- <lkterm args>]
#   scripts/win.sh -- -e powershell.exe
#   --no-run   build only
#   --detach   open the window and return. Without it, the script stays until
#              the window closes and shows what lkterm prints.
#
# Needs llvm-mingw (linker) and the Rust target x86_64-pc-windows-gnullvm.
# See "Desenvolvimento" in the README.
set -euo pipefail

cd "$(dirname "$0")/.."

TARGET=x86_64-pc-windows-gnullvm
LLVM_MINGW="${LLVM_MINGW:-$HOME/.local/opt/llvm-mingw}"
LINKER="$LLVM_MINGW/bin/x86_64-w64-mingw32-clang"

if [[ ! -x "$LINKER" ]]; then
  echo "llvm-mingw not found at $LLVM_MINGW. Set LLVM_MINGW or install it (see README)." >&2
  exit 1
fi
export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="$LINKER"
# One dependency (ring, for HTTPS) has parts in C. Its build looks for the
# C compiler of the target on the PATH.
export PATH="$LLVM_MINGW/bin:$PATH"

profile=debug
cargo_args=()
run=1
detach=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --release) profile=release; cargo_args+=(--release) ;;
    --no-run) run=0 ;;
    --detach) detach=1 ;;
    --) shift; break ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done

cargo build --workspace --target "$TARGET" "${cargo_args[@]}"
out_dir="target/$TARGET/$profile"
exe="$out_dir/lkterm.exe"

if [[ $run -eq 0 ]]; then
  echo "$exe"
  echo "$out_dir/lk.exe"
  exit 0
fi

# Windows runs the .exe from a local disk, not from the WSL network share.
win_local=$(cd /mnt/c && cmd.exe /c 'echo %LOCALAPPDATA%' | tr -d '\r')
dest_dir="$(wslpath "$win_local")/lkterm-dev"
mkdir -p "$dest_dir"

# A window of an older build can be open, with work of the user in it. Never
# stop it. Windows does not let a running .exe be replaced, but it lets it be
# renamed. So move the old file away and put the new one in its place. The
# open window keeps running the old file.
install() {
  local from=$1 to=$2
  if ! cp "$from" "$to" 2>/dev/null; then
    mv "$to" "${to%.exe}.old-$(date +%s).exe"
    cp "$from" "$to"
  fi
}
# Old files that no window uses anymore. A file in use stays.
rm -f "$dest_dir"/*.old*.exe 2>/dev/null || true
install "$exe" "$dest_dir/lkterm-dev.exe"
# lkterm puts its own directory on the PATH of each tab, so `lk` works there.
install "$out_dir/lk.exe" "$dest_dir/lk.exe"

cd "$dest_dir"
if [[ $detach -eq 1 ]]; then
  setsid ./lkterm-dev.exe "$@" >/dev/null 2>&1 &
  exit 0
fi
exec ./lkterm-dev.exe "$@"
