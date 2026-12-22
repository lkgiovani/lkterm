#!/usr/bin/env bash
# Tests an installed lkterm on this machine: the files are in place, and the
# window opens on a screen in memory and answers `lk`. It needs xvfb-run.
#
# Usage: packaging/linux/test.sh <version>
set -euo pipefail

# Opens the window, asks it for its tabs, and closes it. The script calls
# itself with this word, inside the screen in memory.
if [[ "${1:-}" == --window ]]; then
  lkterm &
  window=$!
  trap 'kill "$window" 2>/dev/null || true' EXIT
  for _ in $(seq 60); do
    if lk --socket "lkterm-$window" list 2>/dev/null; then
      exit 0
    fi
    kill -0 "$window" 2>/dev/null || exit 1
    sleep 0.5
  done
  exit 1
fi

version="${1:?Give the version}"

check() {
  local text=$1
  shift
  if ! "$@"; then
    echo "FAILED: $text" >&2
    exit 1
  fi
  echo "ok: $text"
}

check 'lkterm is on the PATH' command -v lkterm
check 'the menu entry is in place' test -f /usr/share/applications/lkterm.desktop
check 'the icon is in place' test -f /usr/share/icons/hicolor/512x512/apps/lkterm.png
check "lk is version $version" test "$(lk --version)" = "lk $version"
# Without WAYLAND_DISPLAY the window goes to the screen in memory.
check 'the window opens and answers lk' \
  env -u WAYLAND_DISPLAY xvfb-run -a "$0" --window

echo "The package works."
