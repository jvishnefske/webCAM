.PHONY: build wasm lint test ts ci release serve serve-leptos clean help verify \
       hil-firmware hil-stm32 hil-pi-zero hil-jlink-flash hil-verify all \
       dag-frontend combined-frontend embed-assets ts-combined version hil-e2e \
       require-wasm-assets test-frontend-wasm fuzz

WASM_TARGET = wasm32-unknown-unknown

# Prefer rustup-managed toolchain (in ~/.cargo/bin) over the system rustc,
# which on Red Hat / Fedora ships without the wasm32-unknown-unknown target.
# Without this, `trunk build` fails with "can't find crate for `core`".
export PATH := $(HOME)/.cargo/bin:$(PATH)

# Crates excluded from host workspace builds:
# - Firmware binaries require embedded ARM targets and activate conflicting
#   critical-section features (embassy-rp → restore-state-u8 vs
#   cortex-m → restore-state-bool — mutually exclusive)
# - WASM frontends require wasm32-unknown-unknown target
# - Hardware-only crates (no_std USB/GPIO dispatchers, Pi Zero binary)
#   require physical hardware and cannot be tested on host
WORKSPACE_EXCLUDES = \
	--exclude board-support-pico \
	--exclude board-support-pico2 \
	--exclude board-support-stm32 \
	--exclude pico-bootloader \
	--exclude combined-frontend \
	--exclude hil-frontend \
	--exclude board-support-pi-zero \
	--exclude gs-usb-device \
	--exclude vprbrd-usb-gpio \
	--exclude usb-composite-dispatchers

all: hil-verify ci require-safe ## Run everything

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*##' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  %-14s %s\n", $$1, $$2}'

build: ## Build native (for testing)
	cargo build --release

lint: ## Run clippy on all host crates (matches CI)
	cargo clippy --workspace $(WORKSPACE_EXCLUDES) --all-targets -- -D warnings

test: ## Run all library crate tests with coverage (llvm-cov)
	cargo llvm-cov --fail-under-functions 92 --workspace $(WORKSPACE_EXCLUDES)

FUZZ_SECONDS ?= 60
FUZZ_TARGETS = rustcam_gcode rustcam_svg rustcam_stl flow_roundtrip dag_decode dag_http backplane_packets

fuzz: ## Run every cargo-fuzz target for FUZZ_SECONDS each (needs nightly + cargo-fuzz)
	cd fuzz && for t in $(FUZZ_TARGETS); do \
		dict=""; if [ -f "$$t.dict" ]; then dict="-dict=$$t.dict"; fi; \
		cargo fuzz run $$t -- -max_total_time=$(FUZZ_SECONDS) $$dict || exit 1; \
	done

wasm: wasm-cam wasm-dataflow ## Build all WASM targets

wasm-cam: ## Build CAM WASM + JS bindings
	wasm-pack build crates/rustcam --target web --out-dir ../../www-cam/pkg --release

wasm-dataflow: ## Build Dataflow WASM + JS bindings
	wasm-pack build crates/rustsim --target web --out-dir ../../www-dataflow/pkg --release

ts: ts-cam ts-dataflow ts-combined ## (deprecated) Build and test all TypeScript frontends

ts-cam: ## (deprecated) Build and test CAM TypeScript frontend
	cd www-cam && npm ci && npm run typecheck && npm run test && npm run build

ts-dataflow: ## (deprecated) Build and test Dataflow TypeScript frontend
	cd www-dataflow && npm ci && npm run typecheck && npm run test && npm run build

ts-combined: ## (deprecated) Build combined frontend (copies WASM pkgs + builds www/)
	cp -r www-cam/pkg/* www/pkg/
	cp -r www-dataflow/pkg/* www/pkg/
	cd www && npm ci && npm run typecheck && npm run test && npm run build

version: ## Stamp build metadata into www/version.json
	@echo '{"sha":"'$$(git rev-parse --short HEAD)'","date":"'$$(date -u +%FT%TZ)'","ref":"'$$(git rev-parse --abbrev-ref HEAD)'"}' > www/version.json

verify: ## Build, test, lint, format-check (swiss-cheese gate)
	cargo build --workspace $(WORKSPACE_EXCLUDES) --all-targets
	cargo test --workspace $(WORKSPACE_EXCLUDES)
	cargo clippy --workspace $(WORKSPACE_EXCLUDES) --all-targets -- -D warnings
	cargo fmt --check

ci: lint test wasm ## Run full CI pipeline locally

release: combined-frontend ## Package Leptos frontend for deployment
	cd hil/combined-frontend/dist && zip -r ../../../rustcam-combined.zip .
	@echo "Release artifact: rustcam-combined.zip"

serve-cam: wasm-cam ts-cam ## (deprecated) Build and serve CAM locally
	@echo "Serving CAM at http://localhost:8080"
	@cd www-cam && python3 -m http.server 8080

serve-dataflow: wasm-dataflow ts-dataflow ## (deprecated) Build and serve Dataflow locally
	@echo "Serving Dataflow at http://localhost:8081"
	@cd www-dataflow && python3 -m http.server 8081

serve-leptos: ## Serve Leptos frontend via Trunk (primary)
	cd hil/combined-frontend && trunk serve --port 3000

test-frontend-wasm: ## Run Leptos frontend wasm-bindgen tests (headless chrome)
	cd hil/combined-frontend && wasm-pack test --headless --chrome

serve-native: combined-frontend ## Build Leptos frontend + run native server with mock HAL
	cargo build -p native-server
	@echo "Starting native-server at http://localhost:3000"
	cargo run -p native-server -- --port 3000

serve-native-legacy: wasm-dataflow ## Build old TS frontend + run native server
	cargo build -p native-server
	@echo "Starting native-server (legacy TS) at http://localhost:3000"
	cargo run -p native-server -- --www-dir www-dataflow --port 3000

dev: ## Hot-reload dev server (use serve-leptos for Leptos frontend)
	./scripts/dev.sh

hil-e2e: ## Run E2E tests against live Pico2 (requires flashed device)
	./tests/pico2_e2e.sh

hil-e2e: ## Run E2E tests against live Pico2 (requires flashed device)
	./tests/pico2_e2e.sh

clean: ## Remove build artifacts
	cargo clean
	rm -rf www-cam/pkg www-cam/dist www-cam/node_modules
	rm -rf www-dataflow/pkg www-dataflow/dist www-dataflow/node_modules
	rm -rf www/pkg www/dist www/node_modules www/version.json
	rm -f rustcam.zip rustsim.zip rustcam-combined.zip

# --- HIL targets ---

PICO_ELF    = hil/board-support-pico/target/thumbv6m-none-eabi/release/board-support-pico
PICO_BIN    = $(PICO_ELF).bin
JLINK       = JLinkExe
JLINK_SPEED = 4000

hil-jlink-flash: hil-firmware ## Flash Pico firmware via JLink
	arm-none-eabi-objcopy -O binary $(PICO_ELF) $(PICO_BIN)
	@printf 'r\nloadbin %s, 0x10000000\nr\ng\nq\n' "$(PICO_BIN)" > /tmp/jlink-pico.jlink
	$(JLINK) -device RP2040_M0_0 -if SWD -speed $(JLINK_SPEED) -autoconnect 1 -CommandFile /tmp/jlink-pico.jlink

hil-firmware: ## Build Pico firmware
	cargo build -p board-support-pico --target thumbv6m-none-eabi --release

combined-frontend: ## Build combined Leptos frontend (WASM) via Trunk
	cd hil/combined-frontend && trunk build --release

hil-pico2: combined-frontend dag-frontend require-wasm-assets ## Build Pico 2 firmware with DAG runtime
	EMBASSY_USB_MAX_INTERFACE_COUNT=16 EMBASSY_USB_MAX_HANDLER_COUNT=8 \
	cargo build -p board-support-pico2 --target thumbv8m.main-none-eabihf --release

# Guard: the Pico 2 build.rs silently falls back to empty byte strings when
# hil/combined-frontend/dist/ is missing — the firmware then boots but serves
# a blank page. Fail early instead.
require-wasm-assets: ## Verify Leptos wasm/js/css assets exist in hil/combined-frontend/dist/
	@ls hil/combined-frontend/dist/*.wasm >/dev/null 2>&1 || { \
		echo "ERROR: hil/combined-frontend/dist/*.wasm missing — run 'make combined-frontend'"; \
		exit 1; \
	}
	@ls hil/combined-frontend/dist/combined-frontend-*.js >/dev/null 2>&1 || { \
		echo "ERROR: hil/combined-frontend/dist/combined-frontend-*.js missing — run 'make combined-frontend'"; \
		exit 1; \
	}
	@ls hil/combined-frontend/dist/*.html >/dev/null 2>&1 || { \
		echo "ERROR: hil/combined-frontend/dist/*.html missing — run 'make combined-frontend'"; \
		exit 1; \
	}
	@ls hil/combined-frontend/dist/style-*.css >/dev/null 2>&1 || { \
		echo "ERROR: hil/combined-frontend/dist/style-*.css missing — run 'make combined-frontend'"; \
		exit 1; \
	}

hil-pico2-flash: hil-pico2 ## Flash Pico 2 via probe-rs
	probe-rs download --chip RP235x target/thumbv8m.main-none-eabihf/release/board-support-pico2
	probe-rs reset --chip RP235x

hil-stm32: ## Build STM32 firmware
	hil/scripts/build-stm32.sh firmware-out

hil-pi-zero: ## Build Pi Zero support crate
	cargo build -p board-support-pi-zero

hil-verify: hil-firmware ## Build all HIL firmware (host crates covered by ci)

# --- Embedded assets ---

dag-frontend: ## Build DAG editor JS bundle
	cd www-dataflow && ./node_modules/.bin/esbuild dag/dag-editor.ts --bundle --format=esm --target=es2022 --minify --external:../pkg/rustsim.js --outfile=dag/dag-editor.js

embed-assets: dag-frontend ## Gzip frontend assets and generate Rust source
	bash tools/embed-assets.sh
	
require-safe: ## Verify no unsafe code in application crates (excludes HAL/embassy patches)
	! git grep -l 'unsafe ' -- 'crates/*/src/**/*.rs' 'mlir-codegen/src/**/*.rs' 'module-traits/src/**/*.rs' 'dag-core/src/**/*.rs' 'dag-runtime/src/**/*.rs' 'configurable-blocks/src/**/*.rs' 'pubsub/src/**/*.rs' 'parser/src/**/*.rs' ':!**/test*'
