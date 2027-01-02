SHELL := /bin/sh
.DEFAULT_GOAL := all

ifndef INFINITY_BUILD_KIT_ACTIVE
$(error Direct Make invocation is disabled; use ./build-kit with a named profile or ./build-kit run make TARGET)
endif

SYSTEM_SOUND_SOURCES := assets/sounds/boot.mp3 assets/sounds/login.mp3
SYSTEM_SOUND_ASSETS := assets/sounds/boot.pcm assets/sounds/login.pcm

.PHONY: audio-test audio-hardware-test system-sound-test system-sound-install-parity-test
audio-test:
	cargo run --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin audio-test

audio-hardware-test:
	sh tools/audio-probe/run.sh

system-sound-test: $(SYSTEM_SOUND_ASSETS)
	@mkdir -p build/tools
	$(RUSTC) --test kernel/runtime/system_sound_policy.rs -o build/tools/system-sound-policy-test
	build/tools/system-sound-policy-test
	python3 tools/system-sound-assets-test.py

system-sound-install-parity-test: build/x86_64/kernel.elf build/x86_64/installed-kernel.elf build/aarch64/kernel.elf build/aarch64/installed-kernel.elf
	python3 tools/system-sound-install-parity.py

.PHONY: voice-synthesis-test voice-synthesis-hardware-test
voice-synthesis-test:
	python3 tools/voice-flite/build.py --target host
	$(CLANG) -O2 tools/voice-flite/host-test.c build/voice-flite/host/libflite.a -Wl,-dead_strip -o build/voice-flite/host/test
	build/voice-flite/host/test build/voice-flite/host/native-voice.wav
	$(RUSTC) --test kernel/drivers/speech_pcm.rs -o build/voice-flite/speech-pcm-test
	build/voice-flite/speech-pcm-test

voice-synthesis-hardware-test: voice-synthesis-test
	sh tools/voice-flite/probe/run.sh tcg

.PHONY: voice-recognition-test voice-indicator-test voice-output-test

.PHONY: payload-cache-test
payload-cache-test:
	@mkdir -p $(BUILD)/tools
	$(CLANG) -std=c11 -Wall -Wextra -Werror tools/payload-cache-test.c -o $(BUILD)/tools/payload-cache-test
	$(BUILD)/tools/payload-cache-test
voice-output-test:
	$(RUSTC) --edition=2021 --test tools/voice-output-test.rs -o build/voice-output-test
	build/voice-output-test

voice-recognition-test: build/voice-kokoro/aarch64/private-native.o
	python3 tools/voice-whisper/probe/run.py

voice-indicator-test:
	$(RUSTC) --test tools/voice-indicator-test.rs -o build/voice-indicator-test
	build/voice-indicator-test

BUILD := build
LLVM := /opt/homebrew/opt/llvm/bin
LLD := /opt/homebrew/opt/lld/bin
CLANG := $(LLVM)/clang
LD_LLD := $(LLD)/ld.lld
LLD_LINK := $(LLD)/lld-link
OBJCOPY := $(LLVM)/llvm-objcopy
RUSTC := rustc
CARGO := cargo
include $(dir $(lastword $(MAKEFILE_LIST)))tools/browser-build.mk
include $(dir $(firstword $(MAKEFILE_LIST)))tools/image-build.mk
QEMU_X64 := qemu-system-x86_64

QEMU_AARCH64 := qemu-system-aarch64
OVMF_CODE := $(firstword $(wildcard /opt/homebrew/share/qemu/edk2-x86_64-code.fd /opt/homebrew/share/qemu/edk2-x86_64-code.fd))
AAVMF_CODE := $(firstword $(wildcard /opt/homebrew/share/qemu/edk2-aarch64-code.fd))
AUTHENTICATION_MOTION_ASSETS := assets/desktop/infinity-auth-success-stage-v1.bmp \
	assets/desktop/infinity-auth-success-orb-v1.bmp \
	assets/desktop/infinity-auth-success-ripple-v1.bmp \
	assets/desktop/infinity-auth-success-splash-v1.bmp
KERNEL_SOURCES := $(shell find kernel -type d -name target -prune -o -type f -print) Cargo.toml Cargo.lock $(wildcard assets/fonts/*.atlas assets/fonts/*.metrics assets/fonts/*.kern assets/desktop/spatial-world-*.bmp assets/desktop/worldshift-hero-v1.bmp assets/cursors/*.rgba assets/cursors/hotspots.rs) $(AUTHENTICATION_MOTION_ASSETS) $(SYSTEM_SOUND_ASSETS) sdk/c/examples/hello.c
FONT_ASSETS := $(wildcard assets/fonts/*.ttf) $(wildcard assets/fonts/OFL-*.txt) assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin
KERNEL_SOURCES += assets/ui-design-kit/default/agent-node.bmp assets/ui-design-kit/default/agent-node-idle.bmp
KERNEL_SOURCES += assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin
KERNEL_SOURCES += $(shell find third_party/sunset-0.6.0/src -type f -name '*.rs') third_party/sunset-0.6.0/Cargo.toml
KERNEL_SOURCES += $(wildcard sdk/c/include/*.h sdk/c/include/infinity/*.h sdk/c/compiler-headers/*.h)
KERNEL_SOURCES += sdk/c/examples/camera_capture.c
KERNEL_SOURCES += LLM/console.rs LLM/src/ariaes.rs LLM/artifacts/ariaes.bin
KERNEL_SOURCES += assets/ai-memory/weights.bin assets/ai-memory/tokens.bin assets/ai-memory/offsets.bin assets/apps/infinity-memory-v1.bmp
SDK_SOURCES := $(shell find sdk/distribution sdk/c/include sdk/c/examples sdk/python/examples runtime/install sdk/user-template -type f) sdk/python/infinity.py sdk/python/infinity_log.py sdk/python/infinity_network.py docs/intelligence-kit.md $(wildcard assets/ui-design-kit/*.json assets/ui-design-kit/*.infinityui assets/ui-design-kit/default/*) tools/package-sdk.py assets/ai-memory/LICENSE
SDK_SOURCES += $(shell find runtime/install -type d) $(wildcard sdk/python/infinity_uikit*.py) $(shell find assets/ui-design-kit/default/workspace-tabs -type f)
.PHONY: sdk-catalog-refresh
build/sdk/catalog.rs: sdk-catalog-refresh
build/sdk/catalog.rs: $(SDK_SOURCES)
	python3 tools/package-sdk.py
KERNEL_SOURCES += build/sdk/catalog.rs $(SDK_SOURCES)
ICON_ASSETS := $(shell find assets/icons -type f)
ICON_RUNTIME_ASSETS := assets/icons/runtime/crystal-blue-glass-base.bmp assets/icons/runtime/crystal-blue-glass-actions.bmp \
	assets/icons/runtime/luminous-obsidian-base.bmp assets/icons/runtime/luminous-obsidian-actions.bmp \
	assets/icons/runtime/frosted-quartz-base.bmp assets/icons/runtime/frosted-quartz-actions.bmp \
	assets/icons/runtime/aurora-harmony-base.bmp assets/icons/runtime/aurora-harmony-actions.bmp \
	assets/icons/runtime/aurora-harmony-launcher-256.bmp
WALLPAPER_ASSETS := assets/desktop/infinity-default-dark-wallpaper-v2.png \
	assets/desktop/infinity-shell-wallpaper-v3.png \
	assets/desktop/infinity-onboarding-wallpaper-v1.png
UI_ASSETS := $(shell find assets/skins -type f) $(WALLPAPER_ASSETS)
INSTALLER_UI_ASSETS := assets/boot/infinity-installer-mesh-diagram-v1.png \
	assets/boot/login-screens.infinityui assets/boot/login-screens.iuit \
	assets/boot/desktop-screens.infinityui assets/boot/desktop-screens.iuit \
	assets/boot/boot-screens.infinityui assets/boot/boot-screens.iuit \
	assets/boot/installer-screens.infinityui assets/boot/installer-screens.iuit \
	assets/boot/configuration-screens.infinityui assets/boot/configuration-screens.iuit \
	assets/boot/settings-screens.infinityui assets/boot/settings-screens.iuit
INSTALLER_IMAGE_ASSET_DIR := assets/boot/installer-assets
INSTALLER_IMAGE_ASSETS := $(shell find $(INSTALLER_IMAGE_ASSET_DIR) -type f)
INSTALLER_TEMPLATE_SOURCE := assets/boot/installer-screens.infinityui
INSTALLER_TEMPLATE_RUNTIME := assets/boot/installer-screens.iuit
CONFIGURATION_TEMPLATE_SOURCE := assets/boot/configuration-screens.infinityui
CONFIGURATION_TEMPLATE_RUNTIME := assets/boot/configuration-screens.iuit
SETTINGS_TEMPLATE_SOURCE := assets/boot/settings-screens.infinityui
SETTINGS_TEMPLATE_RUNTIME := assets/boot/settings-screens.iuit
KERNEL_SOURCES += assets/boot/boot-screens.infinityui assets/boot/boot-screens.iuit
KERNEL_SOURCES += assets/boot/login-screens.infinityui assets/boot/login-screens.iuit
KERNEL_SOURCES += assets/boot/desktop-screens.infinityui assets/boot/desktop-screens.iuit
INSTALLER_DESIGNER_SOURCES := $(shell find tools/installer-designer/Sources -type f -name '*.swift') \
	tools/installer-designer/Package.swift tools/installer-designer/compile-template.sh
CRASH_ASSETS := $(shell find assets/crash -type f)
APPLICATION_ASSETS := $(shell find assets/apps -type f)
DESIGN_KIT_ASSETS := $(shell find assets/ui-design-kit/default -type f)
DESIGN_KIT_ASSETS += assets/ui-design-kit/default/eclipse-access-glyphs-v1.rgba assets/ui-design-kit/default/eclipse-access-wallpaper-v1.bmp
DESIGN_KIT_ASSETS += assets/ui-design-kit/default/eclipse-precision-v1.rgba
DESIGN_KIT_ASSETS += assets/ui-design-kit/default/face-mask-v1.bmp
DESIGN_KIT_ASSETS += assets/ui-design-kit/default/face-digital-turn-v1.rgba
DESIGN_KIT_ASSETS += assets/ui-design-kit/default/face-canonical-v1.mesh

assets/ui-design-kit/default/face-canonical-v1.mesh: assets/ui-design-kit/default/face-canonical-v1.obj tools/build-face-mesh.py
	python3 tools/build-face-mesh.py

assets/ui-design-kit/default/face-digital-turn-v1.rgba: assets/ui-design-kit/default/face-digital-turn-v1.png tools/build-face-turn-artwork.py
	python3 tools/build-face-turn-artwork.py

assets/ui-design-kit/default/face-mask-v1.bmp: assets/ui-design-kit/default/face-mask-v1.png tools/build-face-mask-artwork.py
	python3 tools/build-face-mask-artwork.py
UIKIT_RUNTIME_ASSETS := assets/ui-design-kit/default/uikit-tokens.bin \
	assets/ui-design-kit/default/uikit-styles.bin \
	assets/ui-design-kit/default/eclipse-precision-v1.rgba \
	assets/ui-design-kit/default/eclipse-access-glyphs-v1.rgba \
	assets/ui-design-kit/default/eclipse-access-wallpaper-v1.bmp \
	assets/ui-design-kit/default/browser-glyphs-v1.rgba \
	assets/ui-design-kit/default/window-controls-v1.rgba \
	assets/ui-design-kit/default/ai-galaxy-glass.bmp \
	assets/ui-design-kit/default/window-control-styles-v1.rgba \
	assets/ui-design-kit/default/ai-window-tab-v1.rgba \
	assets/ui-design-kit/default/wait-orbit-v2.rgba \
	assets/ui-design-kit/default/browser-welcome-hero-v1.bmp
UIKIT_SOURCES := assets/ui-design-kit/uikit.infinityui assets/ui-design-kit/uikit-catalog.json \
	assets/ui-design-kit/uikit-baselines.json $(wildcard assets/ui-design-kit/default/*.png) \
	assets/ui-design-kit/default/window-control-styles/catalog.json \
	$(wildcard assets/ui-design-kit/default/window-control-styles/*-source.png) \
	$(shell find assets/ui-design-kit/overrides -type f 2>/dev/null) \
	tools/compile-uikit.py tools/build-sapphire-artwork.py tools/build-precision-artwork.py tools/build-access-artwork.py \
	tools/build-browser-glyphs.py tools/build-window-controls.py tools/build-window-control-styles.py tools/build-assistant-artwork.py tools/build-ai-galaxy-artwork.py \
	tools/build-wait-artwork.py tools/build-browser-welcome-artwork.py
DESIGN_KIT_ASSETS += $(UIKIT_RUNTIME_ASSETS)
DESIGN_KIT_ASSETS += assets/ui-design-kit/uikit.infinityui assets/ui-design-kit/uikit-catalog.json
KERNEL_SOURCES += $(DESIGN_KIT_ASSETS)
KERNEL_SOURCES += $(wildcard sdk/infinity-enterprise-core/*.rs) sdk/infinity-enterprise-core/Cargo.toml

$(BUILD)/x86_64/installed-esp.img $(BUILD)/aarch64/installed-esp.img: $(DESIGN_KIT_ASSETS) Makefile
NODE_ASSETS := $(shell find assets/mesh -type f)
# The BIOS payload begins at 0x8000 and must retain 16 KiB below the 0x9c000 bootstrap stack.
X86_PAYLOAD_MAX_SECTORS := 1152
ICON_THEME_SOURCES := $(shell find assets/icons -maxdepth 2 -type f -name 'master-*.png') tools/build-icon-themes.sh tools/slice-icon-atlas.py
SPLASH_ASSET := assets/boot/infinity-eclipse-header-v1.bmp assets/boot/infinity-console-background-v1.bmp \
	assets/boot/infinity-emblem-v2.bmp \
	assets/desktop/infinity-default-dark-wallpaper-v2.bmp assets/desktop/infinity-shell-wallpaper-v3.bmp \
	assets/desktop/infinity-onboarding-wallpaper-v1.bmp assets/desktop/infinity-topbar-icon-v2.bmp \
	assets/fonts/InfinityUI-Regular-24.atlas \
	assets/fonts/InfinityUI-Semibold-24.atlas assets/fonts/InfinityUI-Regular-24.metrics \
	assets/fonts/InfinityUI-Semibold-24.metrics assets/fonts/InfinityUI-Regular-24.kern \
	assets/fonts/InfinityUI-Semibold-24.kern assets/fonts/InfinityInstaller-Regular-24.atlas \
	assets/fonts/InfinityInstaller-Semibold-24.atlas assets/fonts/InfinityInstaller-Regular-24.metrics \
	assets/fonts/InfinityInstaller-Semibold-24.metrics assets/fonts/InfinityInstaller-Regular-24.kern \
	assets/fonts/InfinityInstaller-Semibold-24.kern \
	assets/fonts/InfinityInstaller-Semibold-32.atlas assets/fonts/InfinityInstaller-Semibold-32.metrics \
	assets/fonts/InfinityInstaller-Semibold-32.kern \
	assets/fonts/InfinityInstaller-Regular-19.atlas assets/fonts/InfinityInstaller-Semibold-19.atlas \
	assets/fonts/InfinityInstaller-Regular-19.metrics assets/fonts/InfinityInstaller-Semibold-19.metrics \
	assets/fonts/InfinityInstaller-Regular-19.kern assets/fonts/InfinityInstaller-Semibold-19.kern \
	assets/boot/infinity-installer-background-v2.bmp assets/boot/infinity-cursor-v1.bmp \
	assets/boot/infinity-installer-masthead-v1.bmp \
	assets/boot/infinity-installer-masthead-v2.bmp \
	assets/boot/infinity-installer-mesh-hero-v1.bmp assets/boot/infinity-installer-mesh-overview-v1.bmp \
	assets/boot/infinity-installer-mesh-diagram-v1.bmp \
	assets/boot/infinity-installer-activation-v2.bmp \
	assets/boot/infinity-installer-progress-hero-v1.bmp \
	assets/boot/infinity-storage-hierarchy-v3.bmp \
	assets/boot/infinity-disk-discovery-vision-v1.bmp \
	assets/boot/infinity-storage-device-v1.bmp assets/boot/infinity-time-zone-map-v1.bmp \
	assets/boot/installer-screens.iuit assets/boot/configuration-screens.iuit assets/boot/settings-screens.iuit \
	$(CRASH_ASSETS) $(NODE_ASSETS)

.PHONY: all x86_64 x86 aarch64 run-x86_64 run-x86 run-aarch64 test test-x86 test-x86_64 test-aarch64 test-console test-mouse-menu test-installer-safety installer-capacity-test installer-layout-test installer-template-runtime installer-template-test force-installer-template-compile component-manifest-test object-test namespace-test crash-recovery-test crash-screen-test object-vm-test milestone-3b-test runtime-test runtime-vm-test iop-test event-test capability-test service-crash-test milestone-4-test ai-test milestone-6-test milestone-6-5-test milestone-7-test milestone-7x-test milestone-7c-test milestone-8-test milestone-9-test milestone-11-test resource-policy-test network-test icon-theme-test settings-color-test settings-timeout-test desktop-system-test ui-install-parity-test input-regression-test app-launcher-interaction-test worldshift-art-test task-manager-test file-navigator-workspace-test application-association-test installed-object-test vm-disk reset-test-disk install-test install-boot-test installed-console-test system-generation-test boot-installed clean check-tools

assets/sounds/boot.pcm: assets/sounds/boot.mp3 tools/build-system-sound.sh
	tools/build-system-sound.sh $< $@

assets/sounds/login.pcm: assets/sounds/login.mp3 tools/build-system-sound.sh
	tools/build-system-sound.sh $< $@

app-launcher-interaction-test:
	@mkdir -p build/tools
	@rustc --test kernel/ui/launcher_navigation.rs -o build/tools/launcher-navigation-test
	@build/tools/launcher-navigation-test
	@mkdir -p build/tools
	@rustc --edition 2021 -A warnings tools/app-launcher-interaction-test.rs -o build/tools/app-launcher-interaction-test
	@build/tools/app-launcher-interaction-test
	@rustc --edition 2021 -A warnings tools/desktop-input-calendar-test.rs -o build/tools/desktop-input-calendar-test
	@build/tools/desktop-input-calendar-test

worldshift-art-test:
	@python3 tools/worldshift-art-test.py

milestone-9-test:
	@tools/milestone9-test.sh

milestone-11-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin milestone-11-compute-test

.PHONY: intelligence-kit-test
intelligence-kit-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin intelligence-kit-test

.PHONY: milestone-9-service-test
milestone-9-service-test:
	@RUST_MIN_STACK=16777216 CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin runtime-test node_reconciliation_tests
	@RUST_MIN_STACK=16777216 CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin runtime-test node_operator::tests

.PHONY: milestone-9-durable-mutation-test milestone-9-correlation-test
milestone-9-durable-mutation-test:
	@CARGO_TARGET_DIR=build/milestone9-harness cargo test --quiet --manifest-path tools/milestone9-harness/Cargo.toml durable_
	@RUST_MIN_STACK=16777216 CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin runtime-test node::persistence::tests

milestone-9-correlation-test:
	@CARGO_TARGET_DIR=build/milestone9-harness cargo test --quiet --manifest-path tools/milestone9-harness/Cargo.toml

.PHONY: network-wire-test
.PHONY: native-tls-test native-c-storage-test native-memory-test
native-c-storage-test:
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -A warnings tools/native-c-storage-test.rs -o build/behavior-tests/native-c-storage-test
	@build/behavior-tests/native-c-storage-test

native-memory-test:
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -A warnings tools/native-memory-test.rs -o build/behavior-tests/native-memory-test
	@build/behavior-tests/native-memory-test

.PHONY: native-https-test
native-https-test: $(BUILD)/x86_64/BOOTX64.EFI
	@python3 tools/native-https-probe/run.py

.PHONY: native-https-arm-test
native-https-arm-test: $(BUILD)/aarch64/BOOTAA64.EFI
	@python3 tools/native-https-probe/run.py --arch aarch64

.PHONY: native-https-rsa-test
native-https-rsa-test: $(BUILD)/x86_64/BOOTX64.EFI $(BUILD)/aarch64/BOOTAA64.EFI
	@python3 tools/native-https-probe/run.py --rsa
	@python3 tools/native-https-probe/run.py --arch aarch64 --rsa

native-tls-test:
	@sh tools/native-tls-probe/test.sh
.PHONY: http-transport-test
.PHONY: https-service-test
https-service-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin https-service-test

http-transport-test:
	@CARGO_TARGET_DIR=$(BUILD)/http-test cargo test --manifest-path kernel/runtime/http/Cargo.toml

network-wire-test:
	@mkdir -p build/tools
	@rustc --edition 2021 tools/network-wire-test.rs -o build/tools/network-wire-test
	@build/tools/network-wire-test
	@rustc --edition 2021 -Awarnings tools/network-datagram-test.rs -o build/tools/network-datagram-test
	@build/tools/network-datagram-test

.PHONY: native-nic-test
native-nic-test: $(BUILD)/x86_64/BOOTX64.EFI
	RUSTC_BOOTSTRAP=1 cargo build --release -Z build-std=core --target x86_64-unknown-none --manifest-path tools/nic-probe/Cargo.toml
	$(LD_LLD) -nostdlib -static -T linker/x86_64.ld -o $(BUILD)/nic-probe.elf tools/nic-probe/target/x86_64-unknown-none/release/libinfinity_native_nic_probe.a
	python3 tools/nic-probe/run.py

.PHONY: milestone-9-wire-trust-test
.PHONY: milestone-9-remote-iop-test
milestone-9-remote-iop-test:
	INFINITY_9B_TEST=1 $(MAKE) milestone-9-wire-trust-test

milestone-9-wire-trust-test: $(BUILD)/x86_64/BOOTX64.EFI
	RUSTC_BOOTSTRAP=1 cargo build --release -Z build-std=core --target x86_64-unknown-none --manifest-path tools/wire-trust-probe/Cargo.toml
	$(LD_LLD) -nostdlib -static -T linker/x86_64.ld -o $(BUILD)/wire-trust-probe.elf tools/wire-trust-probe/target/x86_64-unknown-none/release/libinfinity_wire_trust_probe.a
	python3 tools/wire-trust-probe/run.py

crash-screen-test:
	@tools/crash-screen-test.sh

milestone-7x-test:
	@tools/skin-compiler-test.sh
	@tools/infinity-ui-test.sh

milestone-7c-test:
	@tools/milestone-7c-test.sh

.PHONY: performance-test
performance-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --release \
		--manifest-path tools/behavior-harness/Cargo.toml --bin performance-test

.PHONY: active-painter-test
$(BUILD)/uikit-runtime.stamp: $(UIKIT_SOURCES) $(ICON_THEME_SOURCES) tools/build-launcher-icon-atlases.py tools/build-cursor-assets.swift
	python3 tools/compile-uikit.py --stamp $(BUILD)/uikit-runtime.stamp

$(UIKIT_RUNTIME_ASSETS): $(BUILD)/uikit-runtime.stamp
	@test -s $@

.PHONY: uikit-runtime uikit-document-test
uikit-runtime: $(UIKIT_RUNTIME_ASSETS) assets/ui-design-kit/default/stop-audio-v1.bmp

assets/ui-design-kit/default/stop-audio-v1.bmp: assets/ui-design-kit/default/stop-audio-v1.png tools/build-voice-artwork.py
	@python3 tools/build-voice-artwork.py

$(BUILD)/aarch64/installed-kernel.stamp $(BUILD)/aarch64/kernel.stamp $(BUILD)/aarch64/kernel-browser-qemu.stamp $(BUILD)/x86_64/installed-kernel.o $(BUILD)/x86_64/kernel.o: assets/ui-design-kit/default/stop-audio-v1.bmp

uikit-document-test: $(UIKIT_RUNTIME_ASSETS) build/behavior-tests/ui-payload-validator
	@mkdir -p build/behavior-tests
	python3 tools/uikit-document-test.py
	python3 tools/ai-galaxy-artwork-test.py
	python3 tools/ui-payload-parity-test.py
	rustc --edition=2021 -Awarnings tools/uikit-tokens-test.rs -o build/behavior-tests/uikit-tokens-test
	build/behavior-tests/uikit-tokens-test
	rustc --edition=2021 -Awarnings tools/uikit-style-test.rs -o build/behavior-tests/uikit-style-test
	build/behavior-tests/uikit-style-test

build/behavior-tests/ui-payload-validator: tools/ui-payload-validator.rs kernel/ui/bitmap.rs kernel/ui/installer_template.rs kernel/ui/kit_tokens.rs kernel/ui/panel_recipe.rs kernel/ui/window_controls.rs kernel/ui/geometry.rs assets/ui-design-kit/default/eclipse-precision-v1.rgba assets/ui-design-kit/default/uikit-tokens.bin assets/ui-design-kit/default/uikit-styles.bin assets/ui-design-kit/default/window-controls-v1.rgba assets/ui-design-kit/default/window-control-styles-v1.rgba
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -Awarnings -O tools/ui-payload-validator.rs -o $@

build/behavior-tests/libinfinity_browser_core.rlib: $(wildcard sdk/infinity-browser-core/*.rs) assets/ui-design-kit/default/browser-welcome-hero-v1.bmp
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 --crate-name infinity_browser_core --crate-type rlib -C opt-level=z sdk/infinity-browser-core/lib.rs -o $@

.PHONY: studio-native-renderer
studio-native-renderer: build/behavior-tests/libinfinity_browser_core.rlib assets/ui-design-kit/default/stop-audio-v1.bmp assets/ui-design-kit/default/window-control-styles-v1.rgba assets/ui-design-kit/default/ai-galaxy-glass.bmp
	@rustc --edition=2021 -O -Awarnings --cfg studio_native_preview --extern infinity_browser_core=build/behavior-tests/libinfinity_browser_core.rlib tools/active-painter-test.rs -o build/behavior-tests/infinity-studio-native-renderer

.PHONY: face-scan-test
face-scan-test: build/behavior-tests/libinfinity_browser_core.rlib
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 --test -Awarnings tools/face-scan-motion-test.rs -o build/behavior-tests/face-scan-motion-test
	@build/behavior-tests/face-scan-motion-test
	@rustc --edition=2021 -C opt-level=z -Awarnings --extern infinity_browser_core=build/behavior-tests/libinfinity_browser_core.rlib tools/active-painter-test.rs -o build/behavior-tests/face-scan-painter-test
	@build/behavior-tests/face-scan-painter-test --face-enrollment-only

.PHONY: settings-action-test
settings-action-test: $(SETTINGS_TEMPLATE_RUNTIME)
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -Awarnings --cfg studio_native_preview tools/settings-action-test.rs -o build/behavior-tests/settings-action-test
	@build/behavior-tests/settings-action-test

.PHONY: desktop-browser-polish-test
desktop-browser-polish-test: build/behavior-tests/libinfinity_browser_core.rlib
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -C opt-level=2 -Awarnings --extern infinity_browser_core=build/behavior-tests/libinfinity_browser_core.rlib tools/desktop-browser-polish-test.rs -o build/behavior-tests/desktop-browser-polish-test
	@build/behavior-tests/desktop-browser-polish-test

.PHONY: precision-panel-test
precision-panel-test: assets/ui-design-kit/default/eclipse-precision-v1.rgba
	@mkdir -p builds/validation/eclipse-precision
	rustc --edition=2021 -O tools/precision-panel-test.rs -o builds/validation/eclipse-precision/precision-panel-test
	builds/validation/eclipse-precision/precision-panel-test

active-painter-test: build/behavior-tests/libinfinity_browser_core.rlib desktop-browser-polish-test precision-panel-test assets/ui-design-kit/default/stop-audio-v1.bmp
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -C opt-level=z -Awarnings tools/memory-throughput-test.rs -o build/behavior-tests/memory-throughput-test
	@build/behavior-tests/memory-throughput-test
	@rustc --edition=2021 -C opt-level=z -Awarnings --extern infinity_browser_core=build/behavior-tests/libinfinity_browser_core.rlib tools/active-painter-test.rs -o build/behavior-tests/active-painter-test
	@build/behavior-tests/active-painter-test

icon-theme-test:
	@tools/icon-theme-test.sh

settings-color-test:
	@mkdir -p build/tools
	@rustc --edition 2021 -A warnings tools/settings-color-test.rs -o build/tools/settings-color-test
	@build/tools/settings-color-test
	@echo "Independent Primary and Secondary theme controls: PASS"

settings-timeout-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet \
		--manifest-path tools/behavior-harness/Cargo.toml --bin settings-timeout-test

installer-layout-test:
	@mkdir -p build/tools
	@rustc --edition 2021 -A warnings tools/installer-layout-test.rs -o build/tools/installer-layout-test
	@build/tools/installer-layout-test

force-installer-template-compile:

$(INSTALLER_TEMPLATE_RUNTIME): force-installer-template-compile $(INSTALLER_TEMPLATE_SOURCE) $(INSTALLER_DESIGNER_SOURCES) $(INSTALLER_IMAGE_ASSETS)
	@tools/installer-designer/compile-template.sh

$(CONFIGURATION_TEMPLATE_RUNTIME): force-installer-template-compile $(CONFIGURATION_TEMPLATE_SOURCE) $(INSTALLER_DESIGNER_SOURCES) $(INSTALLER_IMAGE_ASSETS)
	@tools/installer-designer/compile-template.sh $(CONFIGURATION_TEMPLATE_SOURCE) $(CONFIGURATION_TEMPLATE_RUNTIME)

$(SETTINGS_TEMPLATE_RUNTIME): force-installer-template-compile $(SETTINGS_TEMPLATE_SOURCE) $(INSTALLER_DESIGNER_SOURCES) $(INSTALLER_IMAGE_ASSETS)
	@tools/installer-designer/compile-template.sh $(SETTINGS_TEMPLATE_SOURCE) $(SETTINGS_TEMPLATE_RUNTIME)

assets/boot/boot-screens.iuit: force-installer-template-compile assets/boot/boot-screens.infinityui $(INSTALLER_DESIGNER_SOURCES) $(INSTALLER_IMAGE_ASSETS)
	@tools/installer-designer/compile-template.sh assets/boot/boot-screens.infinityui assets/boot/boot-screens.iuit

assets/boot/login-screens.iuit: force-installer-template-compile assets/boot/login-screens.infinityui $(INSTALLER_DESIGNER_SOURCES) $(INSTALLER_IMAGE_ASSETS)
	@tools/installer-designer/compile-template.sh assets/boot/login-screens.infinityui assets/boot/login-screens.iuit

assets/boot/desktop-screens.iuit: force-installer-template-compile assets/boot/desktop-screens.infinityui $(INSTALLER_DESIGNER_SOURCES) $(INSTALLER_IMAGE_ASSETS)
	@tools/installer-designer/compile-template.sh assets/boot/desktop-screens.infinityui assets/boot/desktop-screens.iuit

installer-template-runtime: assets/boot/desktop-screens.iuit $(INSTALLER_TEMPLATE_RUNTIME) $(CONFIGURATION_TEMPLATE_RUNTIME) $(SETTINGS_TEMPLATE_RUNTIME) assets/boot/boot-screens.iuit assets/boot/login-screens.iuit

installer-template-test: $(INSTALLER_TEMPLATE_RUNTIME) $(CONFIGURATION_TEMPLATE_RUNTIME) $(SETTINGS_TEMPLATE_RUNTIME) assets/boot/boot-screens.iuit settings-action-test
	@tools/installer-designer/verify-template-build.sh
	@mkdir -p build/tools
	@rustc --edition 2021 -A warnings -O tools/installer-template-test.rs -o build/tools/installer-template-test
	@build/tools/installer-template-test

all: x86_64

.PHONY: video-driver-test
video-driver-test:
	@mkdir -p build/behavior-tests
	cc -std=c11 -Wall -Wextra -Werror tools/video-mode-test.c -o build/behavior-tests/video-mode-test
	build/behavior-tests/video-mode-test
	rustc --edition=2021 tools/svga-driver-test.rs -o build/behavior-tests/svga-driver-test
	build/behavior-tests/svga-driver-test
	rustc --edition=2021 tools/svga-qtest.rs -o build/behavior-tests/svga-qtest
	build/behavior-tests/svga-qtest

check-tools:
	@tools="$(CLANG) $(LD_LLD) $(LLD_LINK) $(OBJCOPY) $(RUSTC) $(CARGO) python3 ffmpeg mformat mcopy xorriso $(QEMU_X64) $(QEMU_AARCH64)"; \
	for tool in $$tools; do command -v $$tool >/dev/null 2>&1 || { echo "ERROR: required tool not found: $$tool"; exit 1; }; done
	@test -f "$(OVMF_CODE)" || { echo "ERROR: OVMF firmware not found (install qemu)"; exit 1; }
	@test -f "$(AAVMF_CODE)" || { echo "ERROR: AArch64 UEFI firmware not found (install qemu)"; exit 1; }

$(ICON_RUNTIME_ASSETS): $(BUILD)/uikit-runtime.stamp
	@test -s $@

NATIVE_C_TOOLCHAIN_SOURCES := tools/build-native-c-toolchain.sh $(shell find sdk/compiler -type f)
NATIVE_FACE_SOURCES := $(wildcard sdk/infinity-face-core/*.rs sdk/infinity-face-core/*.c sdk/infinity-face-worker/*.rs sdk/infinity-face-worker/*.c) sdk/infinity-face-core/Cargo.toml sdk/infinity-face-worker/Cargo.toml tools/build-face-worker.sh tools/face-assets-fetch.py tools/face-model-pack.py tools/face-package-manifest.py
$(BUILD)/face/aarch64/face-worker.elf: $(NATIVE_FACE_SOURCES)
	CLANG="$(CLANG)" LLD="$(LD_LLD)" sh tools/build-face-worker.sh aarch64
$(BUILD)/face/x86_64/face-worker.elf: $(NATIVE_FACE_SOURCES)
	CLANG="$(CLANG)" LLD="$(LD_LLD)" sh tools/build-face-worker.sh x86_64
$(BUILD)/aarch64/installed-kernel.stamp $(BUILD)/aarch64/kernel.stamp: $(BUILD)/face/aarch64/face-worker.elf
$(BUILD)/x86_64/installed-kernel.o $(BUILD)/x86_64/kernel.o: $(BUILD)/face/x86_64/face-worker.elf

NATIVE_SPEAKER_SOURCES := $(wildcard sdk/infinity-speaker-core/*.rs sdk/infinity-speaker-worker/*.rs) sdk/infinity-speaker-core/Cargo.toml sdk/infinity-speaker-worker/Cargo.toml tools/build-speaker-worker.sh tools/speaker-model-pack.py tools/speaker-assets-fetch.py
$(BUILD)/speaker/aarch64/speaker-worker.elf: $(NATIVE_SPEAKER_SOURCES) $(NATIVE_FACE_SOURCES)
	CLANG="$(CLANG)" LLD="$(LD_LLD)" sh tools/build-speaker-worker.sh aarch64
$(BUILD)/speaker/x86_64/speaker-worker.elf: $(NATIVE_SPEAKER_SOURCES) $(NATIVE_FACE_SOURCES)
	CLANG="$(CLANG)" LLD="$(LD_LLD)" sh tools/build-speaker-worker.sh x86_64
$(BUILD)/aarch64/installed-kernel.stamp $(BUILD)/aarch64/kernel.stamp: $(BUILD)/speaker/aarch64/speaker-worker.elf
$(BUILD)/x86_64/installed-kernel.o $(BUILD)/x86_64/kernel.o: $(BUILD)/speaker/x86_64/speaker-worker.elf
$(BUILD)/aarch64/loader.obj $(BUILD)/x86_64/loader.obj: boot/common/uefi_camera.h boot/common/pointer_edges.h
NATIVE_PYTHON_SOURCES := $(wildcard assets/icons/*/24/actions/*.png assets/icons/*/24/base/*.png) runtime/install/System/infinity_app_design.py runtime/install/System/infinity_app_scene.py tools/native-python/uikit-dashboard.py $(wildcard assets/ui-design-kit/default/fabric-workspace/*.svg) tools/build-style-collection.py assets/ui-design-kit/default/modern-buttons-v1.rgba assets/ui-design-kit/default/modern-frames-v1.rgba tools/native-python/uikit-artwork.py tools/native-python/uikit-artwork.rs kernel/ui/panel_recipe.rs kernel/ui/kit_tokens.rs assets/ui-design-kit/default/uikit-tokens.bin assets/ui-design-kit/default/uikit-styles.bin assets/ui-design-kit/default/explicit-glass-styles-v2.rgba assets/ui-design-kit/default/eclipse-precision-v1.rgba tools/native-python/media_build.py tools/native-python/build.py tools/native-python/bundled_packages.py tools/native-python/dependencies.py tools/native-python/tcl_sources.py tools/native-python/tcl_build.py tools/native-python/tk_build.py tools/native-python/ffi_build.py tools/native-python/module_inventory.py tools/native-python/extension.c tools/native-python/library.c tools/native-python/ffi-library.c $(shell find sdk/python sdk/compiler -type f)

builds/toolchains/aarch64/python.elf: $(NATIVE_PYTHON_SOURCES)
	python3 tools/native-python/build.py aarch64

builds/toolchains/x86_64/python.elf: $(NATIVE_PYTHON_SOURCES)
	python3 tools/native-python/build.py x86_64

builds/toolchains/aarch64/infinity_native_test.so builds/toolchains/aarch64/python-license.txt: builds/toolchains/aarch64/python.elf
	@test -s $@ || python3 tools/native-python/build.py aarch64

builds/toolchains/x86_64/infinity_native_test.so builds/toolchains/x86_64/python-license.txt: builds/toolchains/x86_64/python.elf
	@test -s $@ || python3 tools/native-python/build.py x86_64

$(BUILD)/aarch64/installed-kernel.stamp $(BUILD)/aarch64/kernel.stamp: builds/toolchains/aarch64/python.elf builds/toolchains/aarch64/infinity_native_test.so builds/toolchains/aarch64/python-license.txt
$(BUILD)/x86_64/kernel.o $(BUILD)/x86_64/installed-kernel.o: builds/toolchains/x86_64/python.elf builds/toolchains/x86_64/infinity_native_test.so builds/toolchains/x86_64/python-license.txt
NATIVE_C_APP_SDK_SOURCES := tools/build-native-app-sdk.sh $(shell find sdk/c -type f)
builds/toolchains/aarch64/clang.elf: $(NATIVE_C_TOOLCHAIN_SOURCES)
	sh tools/build-native-c-toolchain.sh aarch64

builds/toolchains/aarch64/lld.elf: builds/toolchains/aarch64/clang.elf
	@test -f $@

builds/toolchains/aarch64/application-crt.o: $(NATIVE_C_APP_SDK_SOURCES) builds/toolchains/aarch64/clang.elf builds/toolchains/aarch64/lld.elf
	sh tools/build-native-app-sdk.sh aarch64

builds/toolchains/x86_64/clang.elf: $(NATIVE_C_TOOLCHAIN_SOURCES)
	sh tools/build-native-c-toolchain.sh x86_64

builds/toolchains/x86_64/lld.elf: builds/toolchains/x86_64/clang.elf
	@test -f $@

builds/toolchains/x86_64/application-crt.o: $(NATIVE_C_APP_SDK_SOURCES) builds/toolchains/x86_64/clang.elf builds/toolchains/x86_64/lld.elf
	sh tools/build-native-app-sdk.sh x86_64

$(BUILD)/aarch64/installed-kernel.stamp $(BUILD)/aarch64/kernel.stamp: builds/toolchains/aarch64/clang.elf builds/toolchains/aarch64/lld.elf builds/toolchains/aarch64/application-crt.o
$(BUILD)/x86_64/kernel.o: builds/toolchains/x86_64/clang.elf builds/toolchains/x86_64/lld.elf builds/toolchains/x86_64/application-crt.o
$(BUILD)/x86_64/installed-kernel.o: $(KERNEL_SOURCES) $(SPLASH_ASSET) $(ICON_RUNTIME_ASSETS) builds/toolchains/x86_64/clang.elf builds/toolchains/x86_64/lld.elf builds/toolchains/x86_64/application-crt.o
	@mkdir -p $(@D)
	RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$(BUILD)/cargo-installed $(CARGO) build --release \
		-Z build-std=core --target x86_64-unknown-none $(BROWSER_FEATURE)
	cp $(BUILD)/cargo-installed/x86_64-unknown-none/release/libinfinity_kernel.a $(BUILD)/x86_64/libinstalled-kernel.a
	touch $@


FLITE_PORT_SOURCES := $(wildcard tools/voice-flite/include/*.h) tools/voice-flite/port.c tools/voice-flite/jump.S tools/voice-flite/build.py tools/voice-flite/COPYING

$(BUILD)/voice-kokoro/aarch64/private-native.o: tools/voice_target.py $(wildcard tools/voice-kokoro/*.py tools/voice-kokoro/*.c tools/voice-kokoro/*.cpp tools/voice-kokoro/*.h tools/voice-kokoro/*.ld tools/voice-kokoro/*.txt) $(wildcard tools/voice-whisper/*.py tools/voice-whisper/*.cpp) $(wildcard tools/voice-native-runtime/*.py) $(wildcard sdk/compiler/*.c sdk/compiler/*.h sdk/compiler/*.patch)
	python3 tools/voice-kokoro/build.py --build-only

$(BUILD)/voice-kokoro/x86_64/private-native.o: tools/voice_target.py $(wildcard tools/voice-kokoro/*.py tools/voice-kokoro/*.c tools/voice-kokoro/*.cpp tools/voice-kokoro/*.h tools/voice-kokoro/*.ld tools/voice-kokoro/*.txt) $(wildcard tools/voice-whisper/*.py tools/voice-whisper/*.cpp) $(wildcard tools/voice-native-runtime/*.py) $(wildcard sdk/compiler/*.c sdk/compiler/*.h sdk/compiler/*.patch)
	python3 tools/voice-kokoro/build.py --target x86_64 --build-only

NATIVE_IMAGE_SOURCES := $(wildcard tools/native-image/*.py tools/native-image/*.c tools/native-image/*.cpp tools/native-image/*.h tools/native-image/*.hpp tools/native-image/*.ld) sdk/compiler/target.h $(wildcard sdk/compiler/include/*.h)
$(BUILD)/native-image/aarch64/private-native.o: $(NATIVE_IMAGE_SOURCES) $(BUILD)/voice-kokoro/aarch64/private-native.o
	python3 tools/native-image/build.py --target aarch64

$(BUILD)/native-image/x86_64/private-native.o: $(NATIVE_IMAGE_SOURCES) $(BUILD)/voice-kokoro/x86_64/private-native.o
	python3 tools/native-image/build.py --target x86_64

$(BUILD)/aarch64/kernel.elf $(BUILD)/aarch64/installed-kernel.elf $(BUILD)/aarch64/kernel-qemu.elf: $(BUILD)/native-image/aarch64/private-native.o
$(BUILD)/x86_64/kernel.elf $(BUILD)/x86_64/installed-kernel.elf: $(BUILD)/native-image/x86_64/private-native.o

$(BUILD)/x86_64/qwen-math.o: kernel/runtime/ai/qwen/cpu_math.c
	@mkdir -p $(@D)
	$(CLANG) --target=x86_64-none-elf -mno-red-zone -mno-avx -ffreestanding -fno-builtin -fno-stack-protector -ffp-contract=off -O3 -c $< -o $@

$(BUILD)/x86_64/bonsai-math.o: kernel/runtime/ai/qwen/bonsai_math.c
	@mkdir -p $(@D)
	$(CLANG) --target=x86_64-none-elf -mno-red-zone -mno-avx -ffreestanding -fno-builtin -fno-stack-protector -ffp-contract=off -O3 -c $< -o $@

$(BUILD)/voice-flite/%/libflite.a: $(FLITE_PORT_SOURCES)
	python3 tools/voice-flite/build.py --target $*

$(BUILD)/x86_64/installed-kernel.elf: $(BUILD)/x86_64/installed-kernel.o linker/x86_64.ld $(BUILD)/x86_64/qwen-math.o $(BUILD)/x86_64/bonsai-math.o $(BUILD)/voice-kokoro/x86_64/private-native.o
	$(LD_LLD) -nostdlib -static $(BROWSER_LINK) -T linker/x86_64.ld -o $@ $(BUILD)/x86_64/libinstalled-kernel.a $(BUILD)/x86_64/qwen-math.o $(BUILD)/x86_64/bonsai-math.o $(BUILD)/voice-kokoro/x86_64/private-native.o $(BUILD)/native-image/x86_64/private-native.o $(BROWSER_X86)

$(BUILD)/x86_64/kernel.o: $(KERNEL_SOURCES) $(SPLASH_ASSET) $(BUILD)/x86_64/installed-esp.img $(BUILD)/x86_64/installed-kernel.elf
	@mkdir -p $(@D)
	RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$(BUILD)/cargo $(CARGO) build --release \
		-Z build-std=core --target x86_64-unknown-none --features installer $(BROWSER_FEATURE) $(BROWSER_INSTALL_FEATURE)
	cp $(BUILD)/cargo/x86_64-unknown-none/release/libinfinity_kernel.a $(BUILD)/x86_64/libkernel.a
	touch $@

$(BUILD)/x86_64/kernel.elf: $(BUILD)/x86_64/kernel.o linker/x86_64.ld $(BUILD)/x86_64/qwen-math.o $(BUILD)/x86_64/bonsai-math.o $(BUILD)/voice-kokoro/x86_64/private-native.o
	$(LD_LLD) -nostdlib -static $(BROWSER_LINK) -T linker/x86_64.ld -o $@ $(BUILD)/x86_64/libkernel.a $(BUILD)/x86_64/qwen-math.o $(BUILD)/x86_64/bonsai-math.o $(BUILD)/voice-kokoro/x86_64/private-native.o $(BUILD)/native-image/x86_64/private-native.o $(BROWSER_X86)

$(BUILD)/x86_64/loader.obj: boot/common/uefi_loader.c boot/common/uefi_bluetooth.h boot/common/bcm4388_platform.h boot/common/pointer_transport.h boot/common/pointer_edges.h boot/common/boot_info.h boot/common/native_controller.h boot/common/native_controller_firmware.h boot/common/native_pool.h boot/common/video_modes.h boot/common/tpm_random.h boot/x86_64/workers.h boot/common/payload_loader.h boot/common/payload_cache.h
	@mkdir -p $(@D)
	$(CLANG) --target=x86_64-pc-windows-msvc -ffreestanding -fshort-wchar -fno-stack-protector \
		-mno-red-zone -O2 -Wall -Wextra -Werror -c $< -o $@

$(BUILD)/x86_64/handoff.obj: boot/x86_64/handoff.asm
	@mkdir -p $(@D)
	nasm -f win64 $< -o $@

$(BUILD)/x86_64/workers.obj: boot/x86_64/workers.asm
	@mkdir -p $(@D)
	nasm -f win64 $< -o $@

$(BUILD)/x86_64/BOOTX64.EFI: $(BUILD)/x86_64/loader.obj $(BUILD)/x86_64/handoff.obj $(BUILD)/x86_64/workers.obj Makefile
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:x64 /base:0x2000000 /out:$@ $(filter %.obj,$^)

$(BUILD)/x86_64/installed-esp.img: $(BUILD)/x86_64/BOOTX64.EFI $(FONT_ASSETS) $(UI_ASSETS) $(ICON_ASSETS) $(INSTALLER_UI_ASSETS) $(INSTALLER_IMAGE_ASSETS) $(CRASH_ASSETS) $(APPLICATION_ASSETS) $(NODE_ASSETS)
	python3 tools/iso-staging.py reset-ui $(BUILD)/installed-fat
	rm -rf $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Icons $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Wallpapers $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Crash
	@mkdir -p $(BUILD)/installed-fat/EFI/BOOT $(BUILD)/installed-fat/EFI/InfinityOS/Fonts $(BUILD)/installed-fat/EFI/InfinityOS/FontLicenses $(BUILD)/installed-fat/EFI/InfinityOS/Applications $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Wallpapers $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Installer $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Icons $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Crash $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Mesh
	cp $(BUILD)/x86_64/BOOTX64.EFI $(BUILD)/installed-fat/EFI/BOOT/BOOTX64.EFI
	cp $(BUILD)/x86_64/BOOTX64.EFI $(BUILD)/installed-fat/EFI/InfinityOS/infinity.efi
	cp assets/fonts/*.ttf assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin $(BUILD)/installed-fat/EFI/InfinityOS/Fonts/
	cp assets/fonts/OFL-*.txt $(BUILD)/installed-fat/EFI/InfinityOS/FontLicenses/
	cp -R assets/skins/. $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/
	cp $(WALLPAPER_ASSETS) $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Wallpapers/
	cp -R assets/icons/. $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Icons/
	cp $(INSTALLER_UI_ASSETS) $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Installer/
	cp -R $(INSTALLER_IMAGE_ASSET_DIR) $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Installer/
	cp $(CRASH_ASSETS) $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Crash/
	cp $(NODE_ASSETS) $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/Mesh/
	cp $(APPLICATION_ASSETS) $(BUILD)/installed-fat/EFI/InfinityOS/Applications/
	@mkdir -p $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/DesignKit/Default
	cp -R assets/ui-design-kit/default/. $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/DesignKit/Default/
	cp assets/ui-design-kit/uikit.infinityui assets/ui-design-kit/uikit-catalog.json $(BUILD)/installed-fat/EFI/InfinityOS/InfinityUI/DesignKit/Default/
	python3 tools/iso-staging.py allocate $(BUILD)/installed-fat $@
	mformat -F -i $@ -v INFINITYEFI ::
	mcopy -i $@ -s $(BUILD)/installed-fat/EFI ::

$(BUILD)/infinity-x86_64.img: $(BUILD)/x86_64/BOOTX64.EFI $(BUILD)/x86_64/kernel.elf $(FONT_ASSETS) $(UI_ASSETS) $(INSTALLER_UI_ASSETS) $(INSTALLER_IMAGE_ASSETS) $(CRASH_ASSETS) $(APPLICATION_ASSETS) $(NODE_ASSETS)
	rm -rf $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Icons $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Wallpapers $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Crash
	@mkdir -p $(BUILD)/fat/EFI/BOOT $(BUILD)/fat/EFI/INFINITY/FONTS $(BUILD)/fat/EFI/INFINITY/FONT-LICENSES $(BUILD)/fat/EFI/INFINITY/APPLICATIONS $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Wallpapers $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Installer $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Crash $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Mesh
	cp $(BUILD)/x86_64/BOOTX64.EFI $(BUILD)/fat/EFI/BOOT/BOOTX64.EFI
	cp $(BUILD)/x86_64/kernel.elf $(BUILD)/fat/EFI/INFINITY/KERNEL.ELF
	rm -rf $(BUILD)/fat/EFI/INFINITY/PAYLOAD
	$(BROWSER_STAGE_X86)
	cp assets/fonts/*.ttf assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin $(BUILD)/fat/EFI/INFINITY/FONTS/
	cp assets/fonts/OFL-*.txt $(BUILD)/fat/EFI/INFINITY/FONT-LICENSES/
	cp -R assets/skins/. $(BUILD)/fat/EFI/INFINITY/INFINITYUI/
	cp $(WALLPAPER_ASSETS) $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Wallpapers/
	cp $(INSTALLER_UI_ASSETS) $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Installer/
	cp -R $(INSTALLER_IMAGE_ASSET_DIR) $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Installer/
	cp $(CRASH_ASSETS) $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Crash/
	cp $(NODE_ASSETS) $(BUILD)/fat/EFI/INFINITY/INFINITYUI/Mesh/
	cp $(APPLICATION_ASSETS) $(BUILD)/fat/EFI/INFINITY/APPLICATIONS/
	python3 tools/iso-staging.py allocate $(BUILD)/fat $@
	mformat -F -i $@ ::
	mcopy -i $@ -s $(BUILD)/fat/EFI ::

.PHONY: x86-native-speech-parity
x86-native-speech-parity: $(BUILD)/x86_64/installed-kernel.elf $(BUILD)/x86_64/kernel.elf $(if $(filter 1,$(NATIVE_BROWSER)),$(BUILD)/infinity-x86_64.img)
	python3 tools/voice-kokoro/install-parity.py $(if $(filter 1,$(NATIVE_BROWSER)),--installer-media $(BUILD)/infinity-x86_64.img,--embedded-install) $(BUILD)/x86_64/installed-kernel.elf $(BUILD)/x86_64/kernel.elf

$(BUILD)/test-media/InfinityOS-x86_64.bootmedia: $(BUILD)/infinity-x86_64.img x86-native-speech-parity
	@mkdir -p $(BUILD)/test-media
	@mkdir -p $(BUILD)/iso/EFI
	dd if=$< of=$(BUILD)/iso/efi.img bs=1048576
	@if [ "$${INFINITY_SKIP_BYTE_COMPARE:-0}" != 1 ]; then cmp -s $< $(BUILD)/iso/efi.img; fi
	rm -rf $(BUILD)/iso/EFI/INFINITY/PAYLOAD
	cp -R $(BUILD)/fat/EFI/BOOT $(BUILD)/fat/EFI/INFINITY $(BUILD)/iso/EFI/
	@test "$(INFINITY_ISO_BUILD_AUTHORITY)" = build.sh || { echo "ERROR: boot media creation is restricted to ./build.sh" >&2; exit 2; }
	xorriso -as mkisofs -iso-level 3 -R -V INFINITYOS -e efi.img -no-emul-boot -o $@.partial $(BUILD)/iso
	mv $@.partial $@

x86_64: check-tools $(BUILD)/test-media/InfinityOS-x86_64.bootmedia
	@echo "Built x86_64 internal boot media; use ./build.sh --target x86_64 to publish an ISO"

run-x86_64: x86_64
	$(QEMU_X64) -machine q35 -smp 4 -m 16384M -drive if=pflash,format=raw,readonly=on,file=$(OVMF_CODE) \
		-cdrom builds/InfinityOS-x86_64.iso -serial stdio -display none -no-reboot

test-x86_64: x86_64
	@tools/smoke-test.sh x86_64

test-aarch64: aarch64
	@tools/smoke-test.sh aarch64

test-console: x86 x86_64 aarch64
	@tools/console-test.sh x86
	@tools/console-test.sh x86_64
	@tools/console-test.sh aarch64

test-installer-safety:
	@tools/installer-safety-test.sh

installer-capacity-test:
	@tools/installer-capacity-test.sh

component-manifest-test:
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -C opt-level=2 -A warnings tools/component-manifest-test.rs -o build/behavior-tests/component-manifest-test
	@build/behavior-tests/component-manifest-test

object-test namespace-test crash-recovery-test: build/sdk/catalog.rs
	@tools/object-store-test.sh

object-vm-test:
	@tools/object-vm-test.sh

.PHONY: installer-entropy-test
.PHONY: editor-window-test
.PHONY: editor-assistant-test native-uikit-test authentication-logo-test authentication-motion-test eclipse-access-test
native-uikit-test:
	@mkdir -p build/behavior-tests
	@sh tools/application-interaction-test.sh
	@rustc --edition=2021 -A warnings tools/native-uikit-test.rs -o build/behavior-tests/native-uikit-test
	@build/behavior-tests/native-uikit-test
	@sh tools/native-c-probe/build-uikit-example.sh

editor-assistant-test:
	@mkdir -p build/behavior-tests
	rustc --edition=2021 tools/editor-assistant-test.rs -o build/behavior-tests/editor-assistant-test
	build/behavior-tests/editor-assistant-test
	$(RUSTC) --edition=2021 --test kernel/ui/editor_source_lookup.rs -o build/behavior-tests/editor-source-lookup
	build/behavior-tests/editor-source-lookup
	CARGO_TARGET_DIR=build/behavior-tests/cargo cargo run --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin console-source-test
	$(RUSTC) --edition=2021 --test kernel/runtime/native_python_workflow.rs -o build/behavior-tests/native-python-workflow
	build/behavior-tests/native-python-workflow
	$(RUSTC) --edition=2021 --test kernel/runtime/generated_app_recovery.rs -o build/behavior-tests/generated-app-recovery
	build/behavior-tests/generated-app-recovery
	$(RUSTC) --edition=2021 --test kernel/runtime/native_python_exception.rs -o build/behavior-tests/python-exception
	build/behavior-tests/python-exception
	python3 tools/native-python/runtime-recovery-check-test.py
	python3 tools/native-python/runtime-recovery-acceptance-test.py
	python3 tools/native-python/module-tests.py
	python3 tools/native-python/socket-test.py
	python3 tools/native-python/network-test.py
	python3 tools/native-python/process-test.py
	python3 tools/native-source-workflow-test.py

authentication-logo-test: x86_64
	@mkdir -p $(BUILD)/tmp; work=$$(mktemp -d $(BUILD)/tmp/infinity-auth-logo.XXXXXX); rmdir "$$work"; \
		python3 tools/authentication-logo-installed-test.py "$$work"

authentication-motion-test:
	@mkdir -p build/behavior-tests
	$(RUSTC) --edition=2021 --test kernel/ui/authentication_motion.rs \
		-o build/behavior-tests/authentication-motion-test
	build/behavior-tests/authentication-motion-test

eclipse-access-test:
	@mkdir -p build/behavior-tests
	$(RUSTC) --edition=2021 --test tools/native-font-test.rs -o build/behavior-tests/native-font-test
	build/behavior-tests/native-font-test
	$(RUSTC) --edition=2021 --test tools/eclipse-font-test.rs -o build/behavior-tests/eclipse-font-test
	build/behavior-tests/eclipse-font-test --test-threads=1
	$(RUSTC) --edition=2021 tools/configuration-layout-test.rs -o build/behavior-tests/configuration-layout-test
	build/behavior-tests/configuration-layout-test
	$(RUSTC) --edition=2021 --test tools/eclipse-access-test.rs -o build/behavior-tests/eclipse-access-test
	build/behavior-tests/eclipse-access-test --test-threads=1

editor-window-test:
	@mkdir -p build/behavior-tests
	rustc --edition=2021 tools/editor-window-test.rs -o build/behavior-tests/editor-window-test
	build/behavior-tests/editor-window-test
	rustc --edition=2021 tools/editor-upgrade-test.rs -o build/behavior-tests/editor-upgrade-test
	build/behavior-tests/editor-upgrade-test
	$(RUSTC) --edition=2021 tools/editor-terminal-test.rs -o build/behavior-tests/editor-terminal-test
	build/behavior-tests/editor-terminal-test
	$(RUSTC) --edition=2021 tools/generated-apps-test.rs -o build/behavior-tests/generated-apps-test
	build/behavior-tests/generated-apps-test

installer-entropy-test:
	@mkdir -p build/behavior-tests
	cc -std=c11 -Wall -Wextra -Werror tools/tpm-random-test.c -o build/behavior-tests/tpm-random-test
	build/behavior-tests/tpm-random-test
	python3 tools/re-provision-tpm-test.py

.PHONY: fabric-test
# Fault fixtures retain multiple cold-mounted stores on each host test thread.
# This host-only allowance is separate from native kernel stack acceptance.
fabric-test:
	@RUST_MIN_STACK=16777216 CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --release \
		--manifest-path tools/behavior-harness/Cargo.toml --bin fabric-test

milestone-3b-test: object-test install-test object-vm-test

runtime-test iop-test event-test capability-test service-crash-test:
	@tools/runtime-test.sh

network-test:
	@tools/network-test.sh

milestone-8-test: network-test runtime-test
	@tools/milestone-8-object-navigation-test.sh
	@tools/milestone-8-install-parity-test.sh

.PHONY: boot-media-test
.PHONY: install-boot-handoff-test
install-boot-handoff-test:
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 --test kernel/core/install_boot.rs -o build/behavior-tests/install-boot-test
	@build/behavior-tests/install-boot-test
.PHONY: boot-reveal-test
boot-reveal-test:
	@mkdir -p build/behavior-tests
	@rustc --test kernel/core/bootstrap/reveal.rs -o build/behavior-tests/boot-reveal-test
	@build/behavior-tests/boot-reveal-test

boot-media-test:
	@mkdir -p build/behavior-tests
	@clang -O2 -fshort-wchar -Wno-ignored-attributes tools/boot-media-test.c -o build/behavior-tests/boot-media-test
	@build/behavior-tests/boot-media-test

.PHONY: voice-pcm-test
voice-pcm-test:
	CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin voice-pcm-test
	CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --manifest-path tools/behavior-harness/Cargo.toml --bin voice-pcm-test

.PHONY: voice-vad-test
voice-vad-test:
	mkdir -p build/tools
	rustc --edition=2021 -O tools/voice-vad-test.rs -o build/tools/voice-vad-test
	build/tools/voice-vad-test
	rustc --edition=2021 --test kernel/runtime/ai/voice_vad.rs -o build/tools/voice-vad-private-test
	build/tools/voice-vad-private-test

.PHONY: system-clock-test
system-clock-test:
	@mkdir -p build/tests
	rustc --edition=2021 --test tools/system-clock-test.rs -o build/tests/system-clock-test
	build/tests/system-clock-test
	rustc --edition=2021 -O tools/object-store-test.rs -o build/tests/object-store-test
	build/tests/object-store-test --clock-only

.PHONY: hermes-memory-test
hermes-memory-test:
	@mkdir -p build/tests
	rustc --edition=2021 --test tools/hermes-memory-test.rs -o build/tests/hermes-memory-test
	build/tests/hermes-memory-test
	rustc --edition=2021 --test tools/hermes-memory-request-test.rs -o build/tests/hermes-memory-request-test
	build/tests/hermes-memory-request-test
	rustc --edition=2021 -O tools/object-store-test.rs -o build/tests/object-store-test
	build/tests/object-store-test --hermes-memory-only

.PHONY: bonsai-tests
bonsai-tests:
	@CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-native-test qwen::bonsai -- --test-threads=1
	@CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-native-test bonsai_queue -- --test-threads=1
	@CARGO_TARGET_DIR=build/behavior-harness cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin bonsai-format-test pq2_lane_order_and_bf16 -- --exact

test: bonsai-tests
ai-test: bonsai-tests

ai-test: hermes-memory-test system-clock-test aikit-memory-test
	@tools/ai-test.sh
	@cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin hermes-native-test causal_attention
	@cargo test --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin hermes-native-test native_attention_softmax_preserves_bits
	@python3 tools/native-editor-installed-test.py --benchmark-metrics-test
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 --test -A warnings tools/installed-object-test.rs -o build/behavior-tests/installed-profile-test
	@build/behavior-tests/installed-profile-test profile_model_projection_validates_envelope
	@rustc --edition=2021 --test kernel/runtime/ai/qwen/pump.rs -o build/behavior-tests/qwen-pump-test
	@build/behavior-tests/qwen-pump-test
	@rustc --edition=2021 --test kernel/runtime/ai/qwen/metrics.rs -o build/behavior-tests/qwen-metrics-test
	@build/behavior-tests/qwen-metrics-test
	@clang -O3 -ffp-contract=off -c kernel/runtime/ai/qwen/cpu_math.c -o build/behavior-tests/qwen-worker-math.o
	@rustc --edition=2021 --test kernel/runtime/ai/qwen/workers.rs -C link-arg=build/behavior-tests/qwen-worker-math.o -o build/behavior-tests/qwen-workers-test
	@build/behavior-tests/qwen-workers-test
	@clang -O3 -ffp-contract=off -DQWEN_SCALAR -Dinfinity_qwen_dot=infinity_qwen_scalar_dot -Dinfinity_qwen_dot_rows=infinity_qwen_scalar_dot_rows -Dinfinity_qwen_dot_rows_cached=infinity_qwen_scalar_dot_rows_cached -c kernel/runtime/ai/qwen/cpu_math.c -o build/behavior-tests/qwen-scalar-math.o
	@clang -O3 -ffp-contract=off tools/qwen-activation-cache-test.c kernel/runtime/ai/qwen/cpu_math.c -o build/behavior-tests/qwen-activation-cache-test
	@build/behavior-tests/qwen-activation-cache-test
	@clang -O3 -ffp-contract=off -DQWEN_EXACT_Q6 -DQWEN_VERIFY_SCALAR tools/qwen-rows-bench.c kernel/runtime/ai/qwen/cpu_math.c build/behavior-tests/qwen-scalar-math.o -o build/behavior-tests/qwen-rows-test
	@build/behavior-tests/qwen-rows-test
	@clang -O3 -ffp-contract=off tools/qwen-q8-totals-test.c kernel/runtime/ai/qwen/cpu_math.c -o build/behavior-tests/qwen-q8-totals-test
	@build/behavior-tests/qwen-q8-totals-test || test $$? -eq 77
	@clang -O3 -ffp-contract=off -DQWEN_EXACT_Q6 tools/qwen-q6-scales-test.c kernel/runtime/ai/qwen/cpu_math.c build/behavior-tests/qwen-scalar-math.o -o build/behavior-tests/qwen-q6-scales-test
	@build/behavior-tests/qwen-q6-scales-test
	@clang -O3 -ffp-contract=off tools/qwen-q6-q8-test.c kernel/runtime/ai/qwen/cpu_math.c build/behavior-tests/qwen-scalar-math.o -o build/behavior-tests/qwen-q6-q8-test
	@build/behavior-tests/qwen-q6-q8-test
	@clang -O2 tools/psci-topology-test.c -o build/behavior-tests/psci-topology-test
	@build/behavior-tests/psci-topology-test

milestone-6-test: ai-test object-test runtime-test

milestone-6-5-test:
	@tools/milestone-6-5-test.sh

milestone-7-test:
	@tools/milestone-7-test.sh

desktop-system-test: milestone-7-test
	@tools/desktop-system-test.sh

ui-install-parity-test: x86 x86_64 aarch64
	@tools/ui-install-parity-test.sh

input-regression-test: build/behavior-tests/libinfinity_browser_core.rlib
	@sh tools/clipboard-cursor-test.sh
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 --test tools/window-controls-test.rs -o build/behavior-tests/window-controls-test
	@build/behavior-tests/window-controls-test --test-threads=1
	@rustc --edition=2021 -A warnings --cfg studio_native_preview tools/window-skin-authority-test.rs -o build/behavior-tests/window-skin-authority-test
	@build/behavior-tests/window-skin-authority-test
	@rustc --edition=2021 -A warnings --test tools/personalization-test.rs -o build/behavior-tests/personalization-test
	@build/behavior-tests/personalization-test --test-threads=1
	@rustc --edition=2021 --test tools/desktop-widgets-test.rs -o build/behavior-tests/desktop-widgets-test
	@build/behavior-tests/desktop-widgets-test
	@rustc --edition=2021 --test tools/minimized-shelf-test.rs -o build/behavior-tests/minimized-shelf-test
	@build/behavior-tests/minimized-shelf-test --test-threads=1
	@rustc --edition=2021 --test kernel/core/bootstrap/spatial_timing.rs -o build/behavior-tests/spatial-timing-test
	@build/behavior-tests/spatial-timing-test
	@rustc --edition=2021 --test kernel/core/bootstrap/spatial_surface.rs -o build/behavior-tests/spatial-surface-test
	@build/behavior-tests/spatial-surface-test
	@rustc --edition=2021 -A warnings --extern infinity_browser_core=build/behavior-tests/libinfinity_browser_core.rlib --test tools/active-painter-test.rs -o build/behavior-tests/active-painter-unit-test
	@build/behavior-tests/active-painter-unit-test --test-threads=1
	@rustc --edition=2021 --test tools/soft-stroke-test.rs -o build/behavior-tests/soft-stroke-test
	@build/behavior-tests/soft-stroke-test
	@rustc --edition=2021 --test tools/spatial-path-test.rs -o build/behavior-tests/spatial-path-test
	@build/behavior-tests/spatial-path-test
	@rustc --edition=2021 -A warnings --test tools/spatial-retained-test.rs -o build/behavior-tests/spatial-retained-test
	@build/behavior-tests/spatial-retained-test
	@rustc --edition=2021 -A warnings --test tools/spatial-state-test.rs -o build/behavior-tests/spatial-state-test
	@build/behavior-tests/spatial-state-test
	@rustc --edition=2021 -A warnings --test tools/spatial-backdrop-test.rs -o build/behavior-tests/spatial-backdrop-test
	@build/behavior-tests/spatial-backdrop-test
	@rustc --edition=2021 --test kernel/ui/motion.rs -o build/behavior-tests/motion-test
	@build/behavior-tests/motion-test
	@rustc --edition=2021 --test kernel/drivers/input/desktop_shortcuts.rs -o build/behavior-tests/desktop-shortcuts-test
	@build/behavior-tests/desktop-shortcuts-test
	@rustc --edition=2021 --test tools/window-workflows-test.rs -o build/behavior-tests/window-workflows-test
	@build/behavior-tests/window-workflows-test
	@tools/input-regression-test.sh

.PHONY: task-automation-test
task-automation-test: build/sdk/catalog.rs
	@sh tools/task-automation-test.sh

task-manager-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet \
		--manifest-path tools/behavior-harness/Cargo.toml --bin task-manager-test

resource-policy-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet \
		--manifest-path tools/behavior-harness/Cargo.toml --bin resource-policy-test

file-navigator-workspace-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet \
		--manifest-path tools/behavior-harness/Cargo.toml --bin file-navigator-workspace-test

application-association-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet \
		--manifest-path tools/behavior-harness/Cargo.toml --bin application-association-test

installed-object-test:
	@rustc --edition=2021 -C opt-level=2 tools/installed-object-test.rs -o build/installed-object-test
	@build/installed-object-test build/infinity-test-disk.raw

runtime-vm-test:
	@tools/runtime-vm-test.sh

milestone-4-test: runtime-test install-test runtime-vm-test object-vm-test

test-mouse-menu: x86_64 aarch64
	@tools/mouse-menu-test.sh x86_64
	@tools/mouse-menu-test.sh aarch64

test: voice-identity-test task-automation-test desktop-session-test command-terminal-test ssh-test accounts-test face-login-test test-x86 test-x86_64 test-aarch64 test-console test-mouse-menu test-installer-safety

.PHONY: ssh-test
ssh-test:
	@sh tools/ssh-test.sh

.PHONY: accounts-test
accounts-test:
	@sh tools/accounts-test.sh

.PHONY: face-login-test
face-login-test:
	@mkdir -p build/behavior-tests
	@rustc --edition=2021 -A warnings --test tools/face-login-host-test.rs -o build/behavior-tests/face-login-host-test
	@build/behavior-tests/face-login-host-test
	@rustc --edition=2021 -A warnings --test tools/face-login-test.rs -o build/behavior-tests/face-login-test
	@build/behavior-tests/face-login-test
	@rustc --edition=2021 -A warnings --test tools/face-setup-test.rs -o build/behavior-tests/face-setup-test
	@build/behavior-tests/face-setup-test
	@cargo test --manifest-path sdk/infinity-face-core/Cargo.toml

vm-disk:
	@test -s $(BUILD)/infinity-test-disk.raw || dd if=/dev/zero of=$(BUILD)/infinity-test-disk.raw bs=1M count=0 seek=16384 status=none
	@echo "Disposable InfinityOS test disk: $(BUILD)/infinity-test-disk.raw"

reset-test-disk:
	@mkdir -p $(BUILD)
	dd if=/dev/zero of=$(BUILD)/infinity-test-disk.raw bs=1M count=0 seek=16384 status=none
	@echo "Reset only known test artifact: $(BUILD)/infinity-test-disk.raw"

install-test: x86_64
	@tools/install-test.sh

install-boot-test: install-test
	@tools/installed-console-test.sh
	@tools/system-generation-test.sh

installed-console-test:
	@tools/installed-console-test.sh

system-generation-test:
	@tools/system-generation-test.sh

boot-installed:
	@tools/install-test.sh --boot-only

$(BUILD)/x86/kernel.stamp: $(KERNEL_SOURCES) targets/i686-infinity.json
	@mkdir -p $(@D)
	RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$(BUILD)/cargo $(CARGO) build --release \
		-Z build-std=core -Z json-target-spec --target targets/i686-infinity.json
	cp $(BUILD)/cargo/i686-infinity/release/libinfinity_kernel.a $(BUILD)/x86/libkernel.a
	touch $@

$(BUILD)/x86/kernel.elf: $(BUILD)/x86/kernel.stamp linker/x86.ld
	$(LD_LLD) -m elf_i386 -nostdlib -static -s -T linker/x86.ld -o $@ $(BUILD)/x86/libkernel.a

$(BUILD)/x86/bootstrap.bin: boot/x86/bootstrap.asm $(BUILD)/x86/kernel.elf
	@mkdir -p $(@D)
	nasm -f bin $< -o $@

$(BUILD)/x86/boot-sector.bin: boot/x86/boot_sector.asm $(BUILD)/x86/bootstrap.bin
	@mkdir -p $(@D)
	@bytes=$$(wc -c < $(BUILD)/x86/bootstrap.bin); sectors=$$((($$bytes + 511) / 512)); \
	if test $$sectors -gt $(X86_PAYLOAD_MAX_SECTORS); then echo "ERROR: x86 bootstrap exceeds bounded region below the kernel stack"; exit 1; fi; \
	nasm -f bin -DPAYLOAD_SECTORS=$$sectors $< -o $@

$(BUILD)/infinity-x86.img: $(BUILD)/x86/boot-sector.bin $(BUILD)/x86/bootstrap.bin
	dd if=/dev/zero of=$@ bs=1440k count=1 status=none
	dd if=$(BUILD)/x86/boot-sector.bin of=$@ conv=notrunc status=none
	dd if=$(BUILD)/x86/bootstrap.bin of=$@ bs=512 seek=1 conv=notrunc status=none

$(BUILD)/test-media/InfinityOS-x86.bootmedia: $(BUILD)/infinity-x86.img $(UI_ASSETS) $(INSTALLER_UI_ASSETS) $(INSTALLER_IMAGE_ASSETS) $(CRASH_ASSETS) $(APPLICATION_ASSETS)
	@mkdir -p $(BUILD)/test-media
	rm -rf $(BUILD)/iso-x86/System/InfinityUI/Icons $(BUILD)/iso-x86/System/InfinityUI/Wallpapers $(BUILD)/iso-x86/System/InfinityUI/Crash
	@mkdir -p $(BUILD)/iso-x86/System/Fonts $(BUILD)/iso-x86/System/FontLicenses $(BUILD)/iso-x86/System/Applications $(BUILD)/iso-x86/System/InfinityUI/Wallpapers $(BUILD)/iso-x86/System/InfinityUI/Installer $(BUILD)/iso-x86/System/InfinityUI/Crash
	dd if=$< of=$(BUILD)/iso-x86/x86-boot.img bs=1048576
	@if [ "$${INFINITY_SKIP_BYTE_COMPARE:-0}" != 1 ]; then cmp -s $< $(BUILD)/iso-x86/x86-boot.img; fi
	cp assets/fonts/*.ttf assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin $(BUILD)/iso-x86/System/Fonts/
	cp assets/fonts/OFL-*.txt $(BUILD)/iso-x86/System/FontLicenses/
	cp -R assets/skins/. $(BUILD)/iso-x86/System/InfinityUI/
	cp $(WALLPAPER_ASSETS) $(BUILD)/iso-x86/System/InfinityUI/Wallpapers/
	cp $(INSTALLER_UI_ASSETS) $(BUILD)/iso-x86/System/InfinityUI/Installer/
	cp -R $(INSTALLER_IMAGE_ASSET_DIR) $(BUILD)/iso-x86/System/InfinityUI/Installer/
	cp $(CRASH_ASSETS) $(BUILD)/iso-x86/System/InfinityUI/Crash/
	cp $(APPLICATION_ASSETS) $(BUILD)/iso-x86/System/Applications/
	@test "$(INFINITY_ISO_BUILD_AUTHORITY)" = build.sh || { echo "ERROR: boot media creation is restricted to ./build.sh" >&2; exit 2; }
	xorriso -as mkisofs -R -V INFINITYOS_X86 -b x86-boot.img -c boot.cat -o $@.partial $(BUILD)/iso-x86
	mv $@.partial $@

x86: check-tools $(BUILD)/test-media/InfinityOS-x86.bootmedia
	@echo "Built BIOS x86 internal boot media: build/test-media/InfinityOS-x86.bootmedia"

test-x86: x86
	@tools/smoke-test.sh x86

$(BUILD)/aarch64/installed-kernel.stamp: $(KERNEL_SOURCES) $(SPLASH_ASSET) $(ICON_RUNTIME_ASSETS)
	@mkdir -p $(@D)
	RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$(BUILD)/cargo-installed-aarch64 $(CARGO) build --release \
		-Z build-std=core --target aarch64-unknown-none-softfloat $(BROWSER_FEATURE)
	cp $(BUILD)/cargo-installed-aarch64/aarch64-unknown-none-softfloat/release/libinfinity_kernel.a $(BUILD)/aarch64/libinstalled-kernel.a
	touch $@

$(BUILD)/aarch64/qwen-math.o: kernel/runtime/ai/qwen/cpu_math.c
	@mkdir -p $(@D)
	$(CLANG) --target=aarch64-none-elf -ffreestanding -fno-builtin -fno-stack-protector -ffp-contract=off -O3 -c $< -o $@

$(BUILD)/aarch64/bonsai-math.o: kernel/runtime/ai/qwen/bonsai_math.c
	@mkdir -p $(@D)
	$(CLANG) --target=aarch64-none-elf -mstrict-align -ffreestanding -fno-builtin -fno-stack-protector -ffp-contract=off -O3 -c $< -o $@

$(BUILD)/aarch64/installed-kernel.elf: $(BUILD)/aarch64/installed-kernel.stamp linker/aarch64.ld $(BUILD)/aarch64/qwen-math.o $(BUILD)/aarch64/bonsai-math.o $(BUILD)/voice-kokoro/aarch64/private-native.o
	$(LD_LLD) -nostdlib -static $(BROWSER_LINK) -T linker/aarch64.ld -o $@ $(BUILD)/aarch64/libinstalled-kernel.a $(BUILD)/aarch64/qwen-math.o $(BUILD)/aarch64/bonsai-math.o $(BUILD)/voice-kokoro/aarch64/private-native.o $(BUILD)/native-image/aarch64/private-native.o $(BROWSER_ARM)

$(BUILD)/aarch64/installed-esp.img: $(BUILD)/aarch64/BOOTAA64.EFI $(FONT_ASSETS) $(UI_ASSETS) $(ICON_ASSETS) $(INSTALLER_UI_ASSETS) $(INSTALLER_IMAGE_ASSETS) $(CRASH_ASSETS) $(APPLICATION_ASSETS) $(NODE_ASSETS)
	python3 tools/iso-staging.py reset-ui $(BUILD)/installed-fat-aarch64
	rm -rf $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Icons $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Wallpapers $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Crash
	@mkdir -p $(BUILD)/installed-fat-aarch64/EFI/BOOT $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/Fonts $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/FontLicenses $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/Applications $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Wallpapers $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Installer $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Icons $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Crash $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Mesh
	cp $(BUILD)/aarch64/BOOTAA64.EFI $(BUILD)/installed-fat-aarch64/EFI/BOOT/BOOTAA64.EFI
	cp $(BUILD)/aarch64/BOOTAA64.EFI $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/infinity.efi
	cp assets/fonts/*.ttf assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/Fonts/
	cp assets/fonts/OFL-*.txt $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/FontLicenses/
	cp -R assets/skins/. $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/
	cp $(WALLPAPER_ASSETS) $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Wallpapers/
	cp -R assets/icons/. $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Icons/
	cp $(INSTALLER_UI_ASSETS) $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Installer/
	cp -R $(INSTALLER_IMAGE_ASSET_DIR) $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Installer/
	cp $(CRASH_ASSETS) $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Crash/
	cp $(NODE_ASSETS) $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/Mesh/
	cp $(APPLICATION_ASSETS) $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/Applications/
	@mkdir -p $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/DesignKit/Default
	cp -R assets/ui-design-kit/default/. $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/DesignKit/Default/
	cp assets/ui-design-kit/uikit.infinityui assets/ui-design-kit/uikit-catalog.json $(BUILD)/installed-fat-aarch64/EFI/InfinityOS/InfinityUI/DesignKit/Default/
	python3 tools/iso-staging.py allocate $(BUILD)/installed-fat-aarch64 $@
	mformat -F -i $@ -v INFINITYEFI ::
	mcopy -i $@ -s $(BUILD)/installed-fat-aarch64/EFI ::

$(BUILD)/aarch64/kernel.stamp: $(KERNEL_SOURCES) $(SPLASH_ASSET) $(BUILD)/aarch64/installed-esp.img $(BUILD)/aarch64/installed-kernel.elf
	@mkdir -p $(@D)
	RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$(BUILD)/cargo $(CARGO) build --release \
		-Z build-std=core --target aarch64-unknown-none-softfloat --features installer $(BROWSER_FEATURE) $(BROWSER_INSTALL_FEATURE)
	cp $(BUILD)/cargo/aarch64-unknown-none-softfloat/release/libinfinity_kernel.a $(BUILD)/aarch64/libkernel.a
	touch $@

$(BUILD)/aarch64/kernel.elf: $(BUILD)/aarch64/kernel.stamp linker/aarch64.ld $(BUILD)/aarch64/qwen-math.o $(BUILD)/aarch64/bonsai-math.o $(BUILD)/voice-kokoro/aarch64/private-native.o
	$(LD_LLD) -nostdlib -static $(BROWSER_LINK) -T linker/aarch64.ld -o $@ $(BUILD)/aarch64/libkernel.a $(BUILD)/aarch64/qwen-math.o $(BUILD)/aarch64/bonsai-math.o $(BUILD)/voice-kokoro/aarch64/private-native.o $(BUILD)/native-image/aarch64/private-native.o $(BROWSER_ARM)

$(BUILD)/aarch64/kernel-qemu.elf: $(QEMU_KERNEL_STAMP) linker/aarch64-qemu.ld $(BUILD)/aarch64/qwen-math.o $(BUILD)/aarch64/bonsai-math.o $(BUILD)/voice-kokoro/aarch64/private-native.o
	$(LD_LLD) -nostdlib -static $(BROWSER_LINK) -T linker/aarch64-qemu.ld -o $@ $(QEMU_KERNEL_LIBRARY) $(BUILD)/aarch64/qwen-math.o $(BUILD)/aarch64/bonsai-math.o $(BUILD)/voice-kokoro/aarch64/private-native.o $(BUILD)/native-image/aarch64/private-native.o $(BROWSER_ARM)

$(BUILD)/aarch64/kernel-browser-qemu.stamp: $(KERNEL_SOURCES) $(SPLASH_ASSET) $(ICON_RUNTIME_ASSETS)

$(BUILD)/aarch64/loader.obj: boot/common/uefi_loader.c boot/common/uefi_bluetooth.h boot/common/bcm4388_platform.h boot/common/pointer_transport.h boot/common/pointer_edges.h boot/common/boot_info.h boot/common/native_controller.h boot/common/native_controller_firmware.h boot/common/native_pool.h boot/common/video_modes.h boot/common/tpm_random.h boot/common/payload_loader.h boot/common/worker_bridge.h boot/common/psci_workers.h
	@mkdir -p $(@D)
	$(CLANG) --target=aarch64-pc-windows-msvc -DINFINITY_AARCH64 -ffreestanding -fshort-wchar \
		-fno-stack-protector -fno-builtin -O2 -Wall -Wextra -Werror -c $< -o $@

$(BUILD)/aarch64/handoff.obj: boot/aarch64/handoff.S
	@mkdir -p $(@D)
	$(CLANG) --target=aarch64-pc-windows-msvc -c $< -o $@

$(BUILD)/aarch64/BOOTAA64.EFI: $(BUILD)/aarch64/loader.obj $(BUILD)/aarch64/handoff.obj Makefile
	$(LLD_LINK) /subsystem:efi_application /entry:efi_main /nodefaultlib /machine:arm64 /base:0x8000000 /out:$@ $(filter %.obj,$^)

$(BUILD)/infinity-aarch64.img: $(BUILD)/aarch64/BOOTAA64.EFI $(BUILD)/aarch64/kernel.elf $(FONT_ASSETS) $(UI_ASSETS) $(INSTALLER_UI_ASSETS) $(INSTALLER_IMAGE_ASSETS) $(CRASH_ASSETS) $(NODE_ASSETS)
	rm -rf $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Icons $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Wallpapers $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Crash
	@mkdir -p $(BUILD)/fat-aarch64/EFI/BOOT $(BUILD)/fat-aarch64/EFI/INFINITY/FONTS $(BUILD)/fat-aarch64/EFI/INFINITY/FONT-LICENSES $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Wallpapers $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Installer $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Crash $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Mesh
	cp $(BUILD)/aarch64/BOOTAA64.EFI $(BUILD)/fat-aarch64/EFI/BOOT/BOOTAA64.EFI
	cp $(BUILD)/aarch64/kernel.elf $(BUILD)/fat-aarch64/EFI/INFINITY/KERNEL.ELF
	rm -rf $(BUILD)/fat-aarch64/EFI/INFINITY/PAYLOAD
	$(BROWSER_STAGE_ARM)
	cp assets/fonts/*.ttf assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin $(BUILD)/fat-aarch64/EFI/INFINITY/FONTS/
	cp assets/fonts/OFL-*.txt $(BUILD)/fat-aarch64/EFI/INFINITY/FONT-LICENSES/
	cp -R assets/skins/. $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/
	cp $(WALLPAPER_ASSETS) $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Wallpapers/
	cp $(INSTALLER_UI_ASSETS) $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Installer/
	cp -R $(INSTALLER_IMAGE_ASSET_DIR) $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Installer/
	cp $(CRASH_ASSETS) $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Crash/
	cp $(NODE_ASSETS) $(BUILD)/fat-aarch64/EFI/INFINITY/INFINITYUI/Mesh/
	python3 tools/iso-staging.py allocate $(BUILD)/fat-aarch64 $@
	mformat -F -i $@ ::
	mcopy -i $@ -s $(BUILD)/fat-aarch64/EFI ::

$(BUILD)/test-media/InfinityOS-aarch64.bootmedia: $(BUILD)/infinity-aarch64.img
	@mkdir -p $(BUILD)/test-media
	@mkdir -p $(BUILD)/iso-aarch64/EFI
	dd if=$< of=$(BUILD)/iso-aarch64/efi.img bs=1048576
	@if [ "$${INFINITY_SKIP_BYTE_COMPARE:-0}" != 1 ]; then cmp -s $< $(BUILD)/iso-aarch64/efi.img; fi
	rm -rf $(BUILD)/iso-aarch64/EFI/INFINITY/PAYLOAD
	cp -R $(BUILD)/fat-aarch64/EFI/BOOT $(BUILD)/fat-aarch64/EFI/INFINITY $(BUILD)/iso-aarch64/EFI/
	@test "$(INFINITY_ISO_BUILD_AUTHORITY)" = build.sh || { echo "ERROR: boot media creation is restricted to ./build.sh" >&2; exit 2; }
	xorriso -as mkisofs -iso-level 3 -R -V INFINITYOS_ARM64 -e efi.img -no-emul-boot -o $@.partial $(BUILD)/iso-aarch64
	mv $@.partial $@

$(BUILD)/infinity-aarch64-qemu.img: $(BUILD)/aarch64/BOOTAA64.EFI $(BUILD)/aarch64/kernel-qemu.elf $(FONT_ASSETS) $(UI_ASSETS) $(INSTALLER_UI_ASSETS) $(INSTALLER_IMAGE_ASSETS) $(CRASH_ASSETS) $(NODE_ASSETS)
	rm -rf $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Icons $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Wallpapers $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Crash
	@mkdir -p $(BUILD)/fat-aarch64-qemu/EFI/BOOT $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/FONTS $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/FONT-LICENSES $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Wallpapers $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Installer $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Crash $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Mesh
	cp $(BUILD)/aarch64/BOOTAA64.EFI $(BUILD)/fat-aarch64-qemu/EFI/BOOT/BOOTAA64.EFI
	cp $(BUILD)/aarch64/kernel-qemu.elf $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/KERNEL.ELF
	rm -rf $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/PAYLOAD
	$(BROWSER_STAGE_QEMU)
	cp assets/fonts/*.ttf assets/fonts/InfinityUI-library.bin assets/fonts/InfinityEditor-library.bin $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/FONTS/
	cp assets/fonts/OFL-*.txt $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/FONT-LICENSES/
	cp -R assets/skins/. $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/
	cp $(WALLPAPER_ASSETS) $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Wallpapers/
	cp $(INSTALLER_UI_ASSETS) $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Installer/
	cp -R $(INSTALLER_IMAGE_ASSET_DIR) $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Installer/
	cp $(CRASH_ASSETS) $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Crash/
	cp $(NODE_ASSETS) $(BUILD)/fat-aarch64-qemu/EFI/INFINITY/INFINITYUI/Mesh/
	python3 tools/iso-staging.py allocate $(BUILD)/fat-aarch64-qemu $@
	mformat -F -i $@ ::
	mcopy -i $@ -s $(BUILD)/fat-aarch64-qemu/EFI ::

$(BUILD)/test-media/InfinityOS-aarch64-qemu.bootmedia: $(BUILD)/infinity-aarch64-qemu.img
	@mkdir -p $(BUILD)/test-media
	@mkdir -p $(BUILD)/iso-aarch64-qemu/EFI
	dd if=$< of=$(BUILD)/iso-aarch64-qemu/efi.img bs=1048576
	@if [ "$${INFINITY_SKIP_BYTE_COMPARE:-0}" != 1 ]; then cmp -s $< $(BUILD)/iso-aarch64-qemu/efi.img; fi
	rm -rf $(BUILD)/iso-aarch64-qemu/EFI/INFINITY/PAYLOAD
	cp -R $(BUILD)/fat-aarch64-qemu/EFI/BOOT $(BUILD)/fat-aarch64-qemu/EFI/INFINITY $(BUILD)/iso-aarch64-qemu/EFI/
	@test "$(INFINITY_ISO_BUILD_AUTHORITY)" = build.sh || { echo "ERROR: boot media creation is restricted to ./build.sh" >&2; exit 2; }
	xorriso -as mkisofs -iso-level 3 -R -V INFINITYOS_ARM64 -e efi.img -no-emul-boot -o $@.partial $(BUILD)/iso-aarch64-qemu
	mv $@.partial $@

.PHONY: aarch64-bootstrap
aarch64-bootstrap: check-tools $(BUILD)/test-media/InfinityOS-aarch64.bootmedia $(BUILD)/test-media/InfinityOS-aarch64-qemu.bootmedia
	@echo "Built ARM64 internal boot media under build/test-media"

aarch64: aarch64-bootstrap
	@echo "Built AArch64 internal boot media; use ./build.sh --target aarch64 to publish an ISO"

run-x86: x86
	qemu-system-i386 -machine pc -m 128M -cdrom $(BUILD)/test-media/InfinityOS-x86.bootmedia \
		-boot d -serial stdio -display none -no-reboot
run-aarch64: aarch64
	$(QEMU_AARCH64) -machine virt -cpu cortex-a72 -m 4096M -bios $(AAVMF_CODE) \
		-device ramfb -device virtio-scsi-pci -drive if=none,id=cd,format=raw,media=cdrom,file=$(BUILD)/test-media/InfinityOS-aarch64-qemu.bootmedia \
		-device scsi-cd,drive=cd,bootindex=0 -serial stdio -display none -no-reboot

clean:
	python3 tools/build-workspace.py clean

assets/fonts/InfinityUI-library.bin: tools/build-font-library.py kernel/runtime/font.rs $(wildcard assets/fonts/*.ttf assets/fonts/InfinityUI-*.atlas assets/fonts/InfinityUI-*.metrics assets/fonts/InfinityUI-*.kern)
	python3 tools/build-font-library.py

assets/fonts/InfinityEditor-library.bin: tools/build-editor-fonts.py $(wildcard assets/fonts/*.ttf)
	python3 tools/build-editor-fonts.py

.PHONY: command-terminal-test
command-terminal-test:
	@sh tools/command-terminal-test.sh

.PHONY: desktop-session-test
desktop-session-test:
	@rustc --edition=2021 tools/desktop-session-interaction-test.rs -o build/desktop-session-interaction-test
	@build/desktop-session-interaction-test

.PHONY: aikit-memory-test
aikit-memory-test:
	@CARGO_TARGET_DIR=build/behavior-harness cargo run --quiet --release --manifest-path tools/behavior-harness/Cargo.toml --bin aikit-memory-test

.PHONY: voice-identity-test
voice-identity-test:
	@CARGO_TARGET_DIR=build/speaker/cargo cargo test --release --manifest-path sdk/infinity-speaker-core/Cargo.toml
	@CARGO_TARGET_DIR=build/behavior-tests/cargo cargo test --manifest-path tools/behavior-harness/Cargo.toml --bin voice-identity-test --bin voice-identity-host-test
