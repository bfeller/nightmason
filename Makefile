# Nightmason build.
#   make            host build (runs headless with NM_FB=<file>; see README)
#   make cross      static aarch64 binary for the Cardputer Zero
#   make knulli     SDL2 port for Batocera/Knulli (x86_64 and aarch64) in dist/knulli/
#   make deploy     install into the APPLaunch launcher on the device (DEVICE=cardputer)
#   make music      regenerate src/music.rs from tools/music_designs.json (the music designer)
#   make sprites    repack assets/sprites.bin + src/sprites.rs from assets/src (sheets not in git; see README)
DEVICE ?= cardputer
TARGET := aarch64-unknown-linux-musl
BIN    := target/$(TARGET)/release/nightmason
APP    := /usr/share/APPLaunch

.PHONY: all cross deploy knulli sprites music clean
all:
	cargo build --release
cross:
	cargo build --release --target $(TARGET)
	@ls -l $(BIN)
knulli:
	docker build -t nightmason-aarch64-sdl -f packaging/aarch64.Dockerfile packaging
	cargo build --release --features sdl --target x86_64-unknown-linux-gnu
	CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$(CURDIR)/packaging/aarch64-link" \
	  cargo build --release --features sdl --target aarch64-unknown-linux-gnu
	rm -rf dist/knulli
	mkdir -p dist/knulli/nightmason dist/knulli/images
	cp target/x86_64-unknown-linux-gnu/release/nightmason dist/knulli/nightmason/nightmason.x86_64
	cp target/aarch64-unknown-linux-gnu/release/nightmason dist/knulli/nightmason/nightmason.aarch64
	cp packaging/knulli/Nightmason.sh dist/knulli/Nightmason.sh
	cp assets/icon_100.png dist/knulli/images/Nightmason.png
	chmod +x dist/knulli/Nightmason.sh dist/knulli/nightmason/nightmason.x86_64 dist/knulli/nightmason/nightmason.aarch64 packaging/knulli/Nightmason.sh
	@echo "copy the contents of dist/knulli into the handheld's roms/ports/"
sprites:
	python3 tools/draw_catapult.py
	python3 tools/draw_bed.py
	python3 tools/draw_ballista.py
	python3 tools/draw_floor.py
	python3 tools/draw_torch.py
	python3 tools/draw_tools.py
	python3 tools/draw_ore.py
	python3 tools/draw_metal.py
	python3 tools/draw_metal_towers.py
	python3 tools/draw_brute.py
	python3 tools/pack_sprites.py
music:
	python3 tools/pack_music.py
deploy: cross
	scp -q $(BIN) packaging/nightmason.desktop assets/icon_100.png $(DEVICE):/tmp/
	ssh $(DEVICE) 'sudo install -m 755 /tmp/nightmason $(APP)/bin/nightmason && \
	  sudo install -m 644 /tmp/nightmason.desktop $(APP)/applications/nightmason.desktop && \
	  sudo install -m 644 /tmp/icon_100.png $(APP)/share/images/nightmason.png && \
	  systemctl --user restart APPLaunch'
clean:
	cargo clean
