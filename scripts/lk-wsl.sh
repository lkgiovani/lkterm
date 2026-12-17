#!/bin/sh
# `lk` for a Linux shell of WSL. Copy this file to a directory of the PATH
# with the name `lk`:
#
#   install -m 755 scripts/lk-wsl.sh ~/.local/bin/lk
#
# It calls `lk.exe`, the program of Windows, and gives it what does not
# reach it alone:
#
# 1. Inside tmux, the variables of the lkterm tab. A shell in tmux keeps the
#    variables of the moment the tmux server started. The tmux client is the
#    program that runs in the tab, so the variables come from it.
# 2. The PATH of this shell. A program that `lk spawn` or `lk claude` starts
#    in a tab is then found the same way as here.
set -eu

# The PATH for the program of the new tab: the one of this shell, as it is.
LKTERM_PATH=$PATH
export LKTERM_PATH

if [ -n "${TMUX:-}" ]; then
  # The variables of this shell can be from a window that is closed: tmux
  # keeps them from the moment its server started. So the client is right.
  # The client of this session that the user touched last:
  client=$(tmux list-clients -t "${TMUX_PANE:-}" -F '#{client_activity} #{client_pid}' 2>/dev/null |
    sort -rn | head -n 1 | cut -d ' ' -f 2)
  variables=
  if [ -n "$client" ] && [ -r "/proc/$client/environ" ]; then
    variables=$(tr '\0' '\n' <"/proc/$client/environ")
  fi
  from_client() {
    name=$1
    printf '%s\n' "$variables" | sed -n "s/^$name=//p" | head -n 1
  }
  LKTERM_SOCKET=$(from_client LKTERM_SOCKET)
  LKTERM_ID=$(from_client LKTERM_ID)
  export LKTERM_SOCKET LKTERM_ID
  # lkterm puts the directory of lk.exe on the PATH of the tab.
  PATH=$PATH:$(from_client PATH)
fi

if ! command -v lk.exe >/dev/null 2>&1; then
  echo "lk: lk.exe is not on the PATH. Open this shell in a tab of lkterm." >&2
  exit 127
fi

# WSLENV names the variables that go from WSL to a program of Windows.
WSLENV=${WSLENV:+$WSLENV:}LKTERM_SOCKET:LKTERM_ID:LKTERM_PATH:CLAUDE_CONFIG_DIR
export WSLENV

exec lk.exe "$@"
