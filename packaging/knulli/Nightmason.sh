#!/bin/bash
# Nightmason on Batocera and Knulli. This process stays in the foreground:
# bash is replaced by the game, and the menu returns when that process exits.

DIR="$(dirname "$(readlink -f "$0")")"
export NM_HANDHELD=1
# On the share partition, so replacing the port doesn't take the world with it.
export NM_SAVE="${NM_SAVE:-/userdata/saves/ports/nightmason}"
mkdir -p "$NM_SAVE" || exit 1

# Bottom face button punches, right face button builds. Swap them if that's backwards:
# export NM_SWAP_AB=1

case "$(uname -m)" in
  aarch64) BIN="$DIR/nightmason/nightmason.aarch64" ;;
  x86_64) BIN="$DIR/nightmason/nightmason.x86_64" ;;
  *)
    echo "nightmason: no build for $(uname -m)" >&2
    exit 1
    ;;
esac

if [ ! -f "$BIN" ]; then
  echo "nightmason: missing $BIN" >&2
  exit 1
fi
chmod +x "$BIN" 2>/dev/null || true
exec "$BIN"
echo "nightmason: could not exec $BIN" >&2
exit 1
