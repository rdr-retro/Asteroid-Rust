#!/bin/bash
set -euo pipefail

# Kernel build script for BCM2835 (Raspberry Pi Zero)
# Builds a minimal Linux kernel with ARMv6 support

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
KERNEL_DIR="${PROJECT_ROOT}/rpi-image/kernel"
KERNEL_SRC="${KERNEL_DIR}/linux"
KERNEL_OUTPUT="${PROJECT_ROOT}/rpi-image/boot"
KERNEL_VERSION="rpi-4.19.y"  # Stable kernel branch for Pi Zero

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Check dependencies
check_deps() {
    log_info "Checking kernel build dependencies..."
    local missing=()
    
    for cmd in git make gcc-arm-linux-gnueabihf bc flex bison libssl-dev libelf-dev; do
        if ! command -v "$cmd" &> /dev/null; then
            missing+=("$cmd")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        log_error "Missing dependencies: ${missing[*]}"
        log_info "Install with: apt-get install git make gcc-arm-linux-gnueabihf bc flex bison libssl-dev libelf-dev"
        exit 1
    fi
    
    log_success "All kernel build dependencies found"
}

# Clone kernel source
clone_kernel() {
    log_info "Cloning Raspberry Pi kernel source (${KERNEL_VERSION})..."
    
    if [[ -d "${KERNEL_SRC}" ]]; then
        log_info "Kernel source already exists, updating..."
        cd "${KERNEL_SRC}"
        git fetch origin
        git checkout "${KERNEL_VERSION}"
        git pull origin "${KERNEL_VERSION}"
    else
        git clone --depth 1 --branch "${KERNEL_VERSION}" \
            https://github.com/raspberrypi/linux.git "${KERNEL_SRC}"
    fi
    
    log_success "Kernel source ready"
}

# Configure kernel for Pi Zero (BCM2835, ARMv6)
configure_kernel() {
    log_info "Configuring kernel for BCM2835 (ARMv6)..."
    
    cd "${KERNEL_SRC}"
    
    # Use the Pi Zero default config
    make ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- bcmrpi_defconfig
    
    # Additional configuration for Android
    cat >> .config << 'KCONFIG_EOF'

# Android-specific kernel config
CONFIG_ANDROID=y
CONFIG_ANDROID_BINDER_IPC=y
CONFIG_ANDROID_BINDERFS=y
CONFIG_ANDROID_BINDER_DEVICES="binder,hwbinder,vndbinder"
CONFIG_ASHMEM=y
CONFIG_ION=y
CONFIG_ANDROID_LOGGER=y
CONFIG_ANDROID_RAM_CONSOLE=y
CONFIG_ANDROID_RAM_CONSOLE_ENABLE_VERBOSE=y

# Filesystems
CONFIG_EXT4_FS=y
CONFIG_EXT4_FS_POSIX_ACL=y
CONFIG_EXT4_FS_SECURITY=y
CONFIG_FAT_FS=y
CONFIG_VFAT_FS=y
CONFIG_FAT_DEFAULT_CODEPAGE=437
CONFIG_FAT_DEFAULT_IOCHARSET="iso8859-1"

# USB
CONFIG_USB=y
CONFIG_USB_OTG=y
CONFIG_USB_GADGET=y
CONFIG_USB_GADGET_VBUS_DRAW=2
CONFIG_USB_GADGET_STORAGE_NUM_BUFFERS=2

# Network
CONFIG_INET=y
CONFIG_IPV6=y
CONFIG_NET=y

# Input
CONFIG_INPUT=y
CONFIG_INPUT_EVDEV=y

# MMC/SD
CONFIG_MMC=y
CONFIG_MMC_BLOCK=y
CONFIG_MMC_BCM2835=y

# Serial console
CONFIG_SERIAL_AMBA_PL011=y
CONFIG_SERIAL_AMBA_PL011_CONSOLE=y

# Debug
CONFIG_DEBUG_FS=y
CONFIG_DEBUG_KERNEL=y
CONFIG_DEBUG_INFO=y

# Modules
CONFIG_MODULES=y
CONFIG_MODULE_UNLOAD=y
KCONFIG_EOF
    
    # Apply config
    make ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- olddefconfig
    
    log_success "Kernel configured"
}

# Build kernel
build_kernel() {
    log_info "Building kernel (this may take a while)..."
    
    cd "${KERNEL_SRC}"
    
    # Build zImage and DTBs
    make -j$(nproc) ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- zImage dtbs
    
    # Build modules
    make -j$(nproc) ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- modules
    
    log_success "Kernel built"
}

# Install kernel and DTB
install_kernel() {
    log_info "Installing kernel and DTB..."
    
    mkdir -p "${KERNEL_OUTPUT}"
    
    # Copy zImage as kernel.img
    cp "${KERNEL_SRC}/arch/arm/boot/zImage" "${KERNEL_OUTPUT}/kernel.img"
    
    # Copy DTB for Pi Zero
    cp "${KERNEL_SRC}/arch/arm/boot/dts/bcm2708-rpi-zero.dtb" "${KERNEL_OUTPUT}/"
    cp "${KERNEL_SRC}/arch/arm/boot/dts/bcm2708-rpi-zero-w.dtb" "${KERNEL_OUTPUT}/" 2>/dev/null || true
    
    # Install modules to rootfs
    local rootfs="${PROJECT_ROOT}/rpi-image/rootfs"
    make ARCH=arm CROSS_COMPILE=arm-linux-gnueabihf- \
        INSTALL_MOD_PATH="${rootfs}" modules_install
    
    # Verify
    log_info "Kernel: $(file ${KERNEL_OUTPUT}/kernel.img)"
    log_info "DTB: $(ls -la ${KERNEL_OUTPUT}/*.dtb)"
    
    log_success "Kernel and DTB installed"
}

# Main
main() {
    log_info "=== Building Linux Kernel for Raspberry Pi Zero (BCM2835) ==="
    
    check_deps
    clone_kernel
    configure_kernel
    build_kernel
    install_kernel
    
    log_success "=== Kernel Build Complete ==="
    log_info "Kernel: ${KERNEL_OUTPUT}/kernel.img"
    log_info "DTB: ${KERNEL_OUTPUT}/bcm2708-rpi-zero.dtb"
    log_info "Modules: ${PROJECT_ROOT}/rpi-image/rootfs/lib/modules/"
}

main "$@"