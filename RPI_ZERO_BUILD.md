# Android 2.0 Rust on Raspberry Pi Zero

This document describes how to build and run the Android 2.0 (Eclair) port to Rust on the original Raspberry Pi Zero (BCM2835, ARMv6).

## Hardware Requirements

- **Raspberry Pi Zero v1.2 or v1.3** (NOT Zero W, NOT Zero 2 W)
- **MicroSD card** (minimum 2GB, recommended 8GB+ Class 10)
- **USB power supply** (5V, 1A minimum)
- **USB-to-TTL serial adapter** (for console output via GPIO pins 6, 8, 10)
- **Linux build machine** (x86_64 or ARM64) for cross-compilation

## Software Requirements (Build Machine)

```bash
# Ubuntu/Debian
sudo apt-get update && sudo apt-get install -y \
    rustup \
    gcc-arm-linux-gnueabihf \
    g++-arm-linux-gnueabihf \
    binutils-arm-linux-gnueabihf \
    libc6-dev-armhf-cross \
    libstdc++6-armhf-cross \
    qemu-system-arm \
    qemu-user-static \
    parted \
    dosfstools \
    e2fsprogs \
    git \
    curl \
    bc \
    flex \
    bison \
    libssl-dev \
    libelf-dev

# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
rustup target add arm-unknown-linux-gnueabihf
```

## Quick Start

### 1. Clone and Build

```bash
git clone https://github.com/rdr-retro/android2-rust.git
cd android2-rust

# Build for ARMv6 (run on Linux machine)
./scripts/build_rpi_image_linux.sh
```

### 2. Flash to SD Card

```bash
# Find your SD card device (e.g., /dev/sdb, /dev/mmcblk0)
lsblk

# Flash the image (REPLACE /dev/sdX WITH YOUR ACTUAL DEVICE!)
sudo dd if=output/android-rust-rpi-zero.img of=/dev/sdX bs=4M status=progress conv=fsync
sync
```

### 3. Boot Raspberry Pi Zero

1. Insert SD card into Pi Zero
2. Connect USB-to-TTL adapter:
   - GND → Pin 6 (GND)
   - TX → Pin 8 (GPIO14, UART0_TXD)
   - RX → Pin 10 (GPIO15, UART0_RXD)
3. Open serial terminal: `screen /dev/ttyUSB0 115200` or `picocom -b 115200 /dev/ttyUSB0`
4. Power on Pi Zero

## Build Process Details

### Architecture: ARMv6 (arm-unknown-linux-gnueabihf)

The Raspberry Pi Zero uses the **ARM1176JZF-S** CPU (ARMv6 architecture with VFPv2 floating point).

**Correct Rust target:** `arm-unknown-linux-gnueabihf`
- ARMv6 instruction set
- Hard float ABI (VFPv2)
- GNU libc (glibc)

**NOT compatible:**
- `armv5te-unknown-linux-gnueabi` (ARMv5, no VFPv2)
- `armv7-*` targets (ARMv7, different instruction set)

### Build Artifacts

```
output/
└── android-rust-rpi-zero.img    # Bootable disk image (~1GB)

rpi-image/
├── artifacts/
│   └── android2-init            # Main init binary (ARMv6)
├── boot/
│   ├── bootcode.bin             # GPU bootloader
│   ├── start.elf                # GPU firmware
│   ├── fixup.dat                # GPU memory fixup
│   ├── kernel.img               # Linux kernel (zImage)
│   ├── bcm2708-rpi-zero.dtb     # Device tree
│   ├── config.txt               # Boot configuration
│   └── cmdline.txt              # Kernel command line
└── rootfs/                      # Root filesystem (EXT4)
    ├── init → /system/bin/android2-init
    ├── sbin/init → /system/bin/android2-init
    ├── system/
    │   ├── bin/
    │   │   ├── android2-init    # Our Rust init
    │   │   ├── servicemanager   # Placeholder
    │   │   ├── vold             # Placeholder
    │   │   ├── netd             # Placeholder
    │   │   ├── debuggerd        # Placeholder
    │   │   ├── system_server    # Placeholder
    │   │   ├── app_process      # Placeholder
    │   │   ├── adbd             # Placeholder
    │   │   ├── sh               # Shell
    │   │   └── toybox           # Toybox (placeholder)
    │   ├── lib/
    │   ├── framework/
    │   ├── app/
    │   └── etc/
    ├── data/
    ├── cache/
    ├── dev/
    ├── proc/
    ├── sys/
    └── etc/
        ├── init.rc              # Android init script
        ├── fstab
        ├── passwd
        └── group
```

## Custom Kernel Build

For a production build, you should compile a custom kernel with Android support:

```bash
# Using the provided kernel build script
./scripts/build_kernel.sh

# Or manually:
cd rpi-image/kernel
git clone --depth 1 --branch rpi-4.19.y https://github.com/raspberrypi/linux.git
cd linux
make ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- bcmrpi_defconfig

# Add Android config options:
# CONFIG_ANDROID=y
# CONFIG_ANDROID_BINDER_IPC=y
# CONFIG_ASHMEM=y
# CONFIG_ION=y
# CONFIG_ANDROID_LOGGER=y
# CONFIG_MMC_BCM2835=y

make -j$(nproc) ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- zImage dtbs modules
make ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- INSTALL_MOD_PATH=../rootfs modules_install

cp arch/arm/boot/zImage ../boot/kernel.img
cp arch/arm/boot/dts/bcm2708-rpi-zero.dtb ../boot/
```

### Required Kernel Config Options for Android

```bash
CONFIG_ANDROID=y
CONFIG_ANDROID_BINDER_IPC=y
CONFIG_ANDROID_BINDERFS=y
CONFIG_ANDROID_BINDER_DEVICES="binder,hwbinder,vndbinder"
CONFIG_ASHMEM=y
CONFIG_ION=y
CONFIG_ANDROID_LOGGER=y
CONFIG_ANDROID_RAM_CONSOLE=y
CONFIG_ANDROID_RAM_CONSOLE_ENABLE_VERBOSE=y
CONFIG_EXT4_FS=y
CONFIG_VFAT_FS=y
CONFIG_MMC_BCM2835=y
CONFIG_SERIAL_AMBA_PL011=y
CONFIG_SERIAL_AMBA_PL011_CONSOLE=y
```

## Verification

### Check Binary Architecture

```bash
file rpi-image/artifacts/android2-init
# Should show: ELF 32-bit LSB executable, ARM, EABI5 version 1 (SYSV), dynamically linked, ...
# With: version 6 (ARMv6), little-endian
```

### Check Dynamic Dependencies

```bash
arm-linux-gnueabihf-readelf -d rpi-image/artifacts/android2-init
```

### Verify Image Structure

```bash
./scripts/verify_build.sh
```

## Testing with QEMU

```bash
# Test the image with QEMU ARMv6 emulation
qemu-system-arm \
    -M versatilepb \
    -cpu arm1176 \
    -m 256 \
    -kernel rpi-image/firmware/kernel-qemu-armv6 \
    -dtb rpi-image/firmware/versatile-pb.dtb \
    -drive file=output/android-rust-rpi-zero.img,format=raw,if=sd \
    -append "console=ttyAMA0 root=/dev/mmcblk0p2 rootfstype=ext4 init=/init" \
    -nographic \
    -serial stdio \
    -no-reboot
```

Note: The versatilepb machine is used for QEMU testing as it supports ARMv6. The actual Pi Zero uses the BCM2835 SoC which has different peripherals.

## Serial Console Setup

The Pi Zero uses UART0 on GPIO pins:
- **Pin 6** (GND) → Ground
- **Pin 8** (GPIO14, UART0_TXD) → Serial RX
- **Pin 10** (GPIO15, UART0_RXD) → Serial TX

Configure your serial terminal at **115200 baud, 8N1**.

## Boot Process

1. **GPU boots** (bootcode.bin → start.elf)
2. **GPU loads kernel** (kernel.img) and DTB
3. **Kernel starts** with cmdline.txt parameters
4. **Kernel mounts rootfs** (mmcblk0p2) and executes `/init`
5. **Our android2-init runs** as PID 1
6. **android2-init parses init.rc** and starts Android services

## Current Status

### Implemented ✅
- ARMv6 cross-compilation setup
- android2-init binary for ARMv6
- Raspberry Pi Zero firmware download
- Boot configuration (config.txt, cmdline.txt)
- Android init.rc adapted for Pi Zero
- Rootfs structure with Android directories
- Disk image generation (FAT32 boot + EXT4 rootfs)
- Build and verification scripts

### Placeholders (Need Implementation) ⚠️
- **Linux kernel** - Currently downloads generic kernel, needs BCM2835 build with Android config
- **Android services** - servicemanager, vold, netd, debuggerd, system_server, app_process, adbd are shell placeholders
- **Toybox/busybox** - Shell utilities need real implementation
- **Binder kernel module** - Required for IPC
- **Graphics stack** - No GPU driver for VideoCore IV yet

### Next Steps for Full Android Boot

1. **Build custom BCM2835 kernel** with Android config options
2. **Implement Binder kernel module** for IPC
3. **Port Android services** to Rust (servicemanager, vold, etc.)
4. **Add Toybox** for shell utilities
5. **Implement SurfaceFlinger** for graphics (requires VideoCore IV driver)
6. **Add Dalvik VM** integration for running DEX bytecode
7. **Create system.img** with framework.jar and core.jar

## Troubleshooting

### "Exec format error" on Pi Zero
- Binary is not ARMv6. Verify with `file` command.
- Ensure you used `arm-unknown-linux-gnueabihf` target, NOT `armv7-*`.

### Kernel panic: "VFS: Unable to mount root fs"
- Check cmdline.txt has correct root device: `root=/dev/mmcblk0p2`
- Ensure rootfs partition is EXT4 and properly formatted.
- Check kernel has MMC/BCM2835 and EXT4 support built-in (not modules).

### No serial output
- Verify UART connections (TX↔RX crossover).
- Check config.txt has `enable_uart=1`.
- Verify cmdline.txt has `console=ttyAMA0,115200`.

### "android2-init not found"
- Verify binary was copied to rootfs/system/bin/
- Check init.rc has correct path: `/system/bin/android2-init`
- Ensure binary is executable (`chmod +x`)

## Image Flashing Commands

### Linux
```bash
sudo dd if=output/android-rust-rpi-zero.img of=/dev/sdX bs=4M status=progress conv=fsync
sync
```

### macOS
```bash
diskutil list
diskutil unmountDisk /dev/diskX
sudo dd if=output/android-rust-rpi-zero.img of=/dev/rdiskX bs=4m
sync
diskutil eject /dev/diskX
```

### Windows
Use **balenaEtcher** or **Rufus** to flash the .img file.

## Project Structure

```
android2-rust/
├── crates/
│   ├── dex/          # DEX parser
│   ├── vm/           # Dalvik VM interpreter
│   ├── binder/       # Binder IPC
│   ├── init/         # Android init parser + executor
│   │   └── cli/      # android2-init binary
│   └── framework/    # Android framework services
├── scripts/
│   ├── build_rpi_image_linux.sh   # Main build script (run on Linux)
│   ├── build_kernel.sh            # Kernel build script
│   ├── verify_build.sh            # Verification script
│   ├── Dockerfile.armv6           # Docker for ARMv6 cross-compile
│   └── Dockerfile.kernel          # Docker for kernel build
├── rpi-image/        # Build output (gitignored)
│   ├── boot/         # Boot partition (FAT32)
│   ├── rootfs/       # Root filesystem (EXT4)
│   ├── artifacts/    # Compiled ARMv6 binaries
│   └── firmware/     # Downloaded RPi firmware
├── output/           # Final disk image
├── .cargo/config.toml # Cross-compilation config
└── Cargo.toml        # Workspace config
```

## License

Apache-2.0 (matching AOSP)

## References

- [Raspberry Pi Firmware](https://github.com/raspberrypi/firmware)
- [Raspberry Pi Linux Kernel](https://github.com/raspberrypi/linux)
- [Android 2.0 AOSP](https://android.googlesource.com/platform/manifest/+android-2.0_r1)
- [Rust ARMv6 Target](https://doc.rust-lang.org/nightly/rustc/platform-support/arm-unknown-linux-gnueabihf.html)
- [BCM2835 Datasheet](https://www.raspberrypi.org/documentation/hardware/raspberrypi/bcm2835/README.md)