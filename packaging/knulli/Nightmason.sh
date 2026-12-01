#!/bin/bash
# Nightmason on Knulli (and other Batocera builds). Copy this file, the nightmason/
# directory and images/ into roms/ports, then update the gamelist.

DIR="$(dirname "$(readlink -f "$0")")"
export NM_HANDHELD=1
# On the share partition, so replacing the port doesn't take the world with it.
export NM_SAVE="${NM_SAVE:-/userdata/saves/ports/nightmason}"
mkdir -p "$NM_SAVE" || exit 1

# pw-cat fallback, if aplay isn't there. PipeWire wants a runtime dir.
if [ -z "${XDG_RUNTIME_DIR:-}" ] && [ -d /run/user/0 ]; then
  export XDG_RUNTIME_DIR=/run/user/0
fi

# Portrait panels are turned landscape on their own. Force it if the picture is sideways:
# export NM_ROTATE=0
# A punches and B builds. Swap them if the bottom button should punch:
# export NM_SWAP_AB=1

chmod +x "$DIR/nightmason/nightmason" 2>/dev/null || true
exec "$DIR/nightmason/nightmason"
