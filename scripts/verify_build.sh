#!/bin/bash
set -euo pipefail

# Verification script for ARMv6 binaries and image

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
BUILD_DIR="${PROJECT_ROOT}/rpi-image"
ARTIFACTS_DIR="${BUILD_DIR}/artifacts"
OUTPUT_DIR="${PROJECT_ROOT}/output"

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

check_binary_arch() {
    local binary="$1"
    local expected_arch="${2:-ARMv6}"
    
    if [[ ! -f "$binary" ]]; then
        log_error "Binary not found: $binary"
        return 1
    fi
    
    local file_output
    file_output=$(file "$binary")
    log_info "File: $binary"
    log_info "Type: $file_output"
    
    # Check for ARM architecture
    if echo "$file_output" | grep -q "ARM"; then
        log_success "ARM architecture detected"
    else
        log_error "Not an ARM binary!"
        return 1
    fi
    
    # Check for ARMv6 (version 6)
    if echo "$file_output" | grep -q "version 6"; then
        log_success "ARMv6 confirmed"
    elif echo "$file_output" | grep -q "version 5"; then
        log_warn "ARMv5 detected (may work on ARMv6 but not optimal)"
    elif echo "$file_output" | grep -q "version 7"; then
        log_error "ARMv7 detected - WILL NOT RUN on Raspberry Pi Zero!"
        return 1
    else
        log_warn "ARM version not explicitly stated in file output"
    fi
    
    # Check endianness
    if echo "$file_output" | grep -q "little-endian"; then
        log_success "Little-endian (correct for ARMv6)"
    elif echo "$file_output" | grep -q "big-endian"; then
        log_error "Big-endian (incorrect for Raspberry Pi)"
        return 1
    fi
    
    # Check for hard float (VFPv2)
    if echo "$file_output" | grep -q "hard-float\|VFP"; then
        log_success "Hard float (VFP) detected"
    else
        log_warn "Hard float not explicitly mentioned"
    fi
    
    return 0
}

check_dynamic_deps() {
    local binary="$1"
    
    log_info "Checking dynamic dependencies for: $binary"
    
    # Use readelf from cross-compiler toolchain
    if command -v arm-linux-gnueabihf-readelf &> /dev/null; then
        arm-linux-gnueabihf-readelf -d "$binary" 2>/dev/null | grep -E "NEEDED|RPATH|RUNPATH" || log_info "No dynamic dependencies found (statically linked?)"
    else
        log_warn "arm-linux-gnueabihf-readelf not available, skipping dynamic dependency check"
    fi
}

check_elf_header() {
    local binary="$1"
    
    log_info "ELF Header details for: $binary"
    
    if command -v arm-linux-gnueabihf-readelf &> /dev/null; then
        arm-linux-gnueabihf-readelf -h "$binary" 2>/dev/null | head -20
    elif command -v readelf &> /dev/null; then
        readelf -h "$binary" 2>/dev/null | head -20
    else
        log_warn "readelf not available"
    fi
}

verify_image_structure() {
    local image="${OUTPUT_DIR}/android-rust-rpi-zero.img"
    
    if [[ ! -f "$image" ]]; then
        log_error "Image not found: $image"
        return 1
    fi
    
    log_info "Verifying image structure: $image"
    
    # Check partition table
    fdisk -l "$image"
    
    # Mount and verify
    local loop_dev
    loop_dev=$(sudo losetup -f --show "$image")
    sudo partprobe "$loop_dev"
    sleep 1
    
    local boot_mnt="/tmp/verify_boot_$$"
    local rootfs_mnt="/tmp/verify_rootfs_$$"
    mkdir -p "$boot_mnt" "$rootfs_mnt"
    
    sudo mount "${loop_dev}p1" "$boot_mnt"
    sudo mount "${loop_dev}p2" "$rootfs_mnt"
    
    log_info "=== Boot Partition ==="
    ls -la "$boot_mnt/"
    
    # Check required boot files
    local boot_files=("kernel.img" "bcm2708-rpi-zero.dtb" "config.txt" "cmdline.txt" "bootcode.bin" "start.elf" "fixup.dat")
    for f in "${boot_files[@]}"; do
        if [[ -f "$boot_mnt/$f" ]]; then
            log_success "Boot file present: $f"
        else
            log_warn "Boot file missing: $f"
        fi
    done
    
    log_info "=== Rootfs Partition ==="
    ls -la "$rootfs_mnt/"
    ls -la "$rootfs_mnt/system/bin/" 2>/dev/null || log_warn "system/bin not found"
    
    # Check for android-init
    if [[ -f "$rootfs_mnt/system/bin/android2-init" ]]; then
        log_success "android2-init found in rootfs"
        check_binary_arch "$rootfs_mnt/system/bin/android2-init"
    else
        log_error "android2-init NOT found in rootfs!"
    fi
    
    # Check init.rc
    if [[ -f "$rootfs_mnt/etc/init.rc" ]]; then
        log_success "init.rc found"
        head -20 "$rootfs_mnt/etc/init.rc"
    else
        log_warn "init.rc not found"
    fi
    
    # Unmount
    sudo umount "$boot_mnt"
    sudo umount "$rootfs_mnt"
    sudo losetup -d "$loop_dev"
    rmdir "$boot_mnt" "$rootfs_mnt"
    
    log_success "Image structure verification complete"
}

main() {
    log_info "=== Verifying ARMv6 Build ==="
    
    # Check artifacts
    if [[ -d "$ARTIFACTS_DIR" ]]; then
        log_info "Checking build artifacts..."
        for binary in "$ARTIFACTS_DIR"/*; do
            if [[ -f "$binary" && -x "$binary" ]]; then
                check_binary_arch "$binary"
                check_elf_header "$binary"
                check_dynamic_deps "$binary"
                echo ""
            fi
        done
    else
        log_warn "Artifacts directory not found: $ARTIFACTS_DIR"
    fi
    
    # Check image
    if [[ -f "${OUTPUT_DIR}/android-rust-rpi-zero.img" ]]; then
        verify_image_structure
    else
        log_warn "Image not found, skipping image verification"
    fi
    
    log_success "=== Verification Complete ==="
}

main "$@"