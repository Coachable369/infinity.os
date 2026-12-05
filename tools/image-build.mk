# Image-only native engine. Existing speech objects are immutable toolchain
# prerequisites; the image builder uses separate source copies and symbols.
IMAGE_NATIVE_SOURCES := $(wildcard tools/native-image/*.py tools/native-image/*.c tools/native-image/*.cpp tools/native-image/*.S tools/native-image/*.h tools/native-image/*.hpp tools/native-image/*.ld tools/native-image/licenses/*) tools/image-build.mk
$(BUILD)/native-image/%/private-native.o: $(IMAGE_NATIVE_SOURCES) $(BUILD)/voice-kokoro/%/private-native.o
	python3 tools/native-image/build.py --target $*

$(BUILD)/aarch64/installed-kernel.elf $(BUILD)/aarch64/installed-kernel-qemu.elf $(BUILD)/aarch64/kernel.elf $(BUILD)/aarch64/kernel-qemu.elf: $(BUILD)/native-image/aarch64/private-native.o
$(BUILD)/x86_64/installed-kernel.elf $(BUILD)/x86_64/kernel.elf: $(BUILD)/native-image/x86_64/private-native.o
$(BUILD)/aarch64/loader.obj $(BUILD)/x86_64/loader.obj: boot/common/image_model.h
