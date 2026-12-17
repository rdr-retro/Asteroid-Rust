#!/bin/bash
set -euo pipefail

# Build script for Raspberry Pi Zero Android Rust image
# This script orchestrates the entire build process

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
BUILD_DIR="${PROJECT_ROOT}/rpi-image"
BOOT_DIR="${BUILD_DIR}/boot"
ROOTFS_DIR="${BUILD_DIR}/rootfs"
SCRIPTS_DIR="${BUILD_DIR}/scripts"
OUTPUT_DIR="${PROJECT_ROOT}/output"

# Image configuration
IMAGE_NAME="android-rust-rpi-zero.img"
IMAGE_SIZE_MB=1024  # 1GB image
BOOT_SIZE_MB=128
ROOTFS_SIZE_MB=896

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_success() { echo -e "${GREEN}[SUCCESS]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }

# Check if running as root (needed for some operations)
check_root() {
    if [[ $EUID -eq 0 ]]; then
        log_warn "Running as root - some operations may not need sudo"
        SUDO=""
    else
        SUDO="sudo"
    fi
}

# Check dependencies
check_dependencies() {
    log_info "Checking dependencies..."
    local missing=()
    
    for cmd in docker qemu-system-arm parted mkfs.vfat mkfs.ext4 losetup dd; do
        if ! command -v "$cmd" &> /dev/null; then
            missing+=("$cmd")
        fi
    done
    
    if [[ ${#missing[@]} -gt 0 ]]; then
        log_error "Missing dependencies: ${missing[*]}"
        log_info "Install with: brew install docker qemu parted dosfstools e2fsprogs"
        exit 1
    fi
    
    log_success "All dependencies found"
}

# Build Rust binaries for ARMv6 using Docker
build_rust_armv6() {
    log_info "Building Rust binaries for ARMv6 (arm-unknown-linux-gnueabihf)..."
    
    cd "${PROJECT_ROOT}"
    
    # Build using Docker
    docker build -f "${SCRIPT_DIR}/Dockerfile.armv6" -t android2-rust-armv6 .
    
    # Create a container and copy binaries out
    local container_id
    container_id=$(docker create android2-rust-armv6)
    
    mkdir -p "${BUILD_DIR}/artifacts"
    
    docker cp "${container_id}:/workspace/target/arm-unknown-linux-gnueabihf/release/android2-init" "${BUILD_DIR}/artifacts/"
    docker cp "${container_id}:/workspace/target/arm-unknown-linux-gnueabihf/release/libandroid2_dex.rlib" "${BUILD_DIR}/artifacts/" 2>/dev/null || true
    docker cp "${container_id}:/workspace/target/arm-unknown-linux-gnueabihf/release/libandroid2_vm.rlib" "${BUILD_DIR}/artifacts/" 2>/dev/null || true
    docker cp "${container_id}:/workspace/target/arm-unknown-linux-gnueabihf/release/libandroid2_binder.rlib" "${BUILD_DIR}/artifacts/" 2>/dev/null || true
    docker cp "${container_id}:/workspace/target/arm-unknown-linux-gnueabihf/release/libandroid2_framework.rlib" "${BUILD_DIR}/artifacts/" 2>/dev/null || true
    
    docker rm "${container_id}"
    
    log_success "Rust binaries built and copied"
}

# Verify ARMv6 binaries
verify_binaries() {
    log_info "Verifying ARMv6 binary architecture..."
    
    for binary in "${BUILD_DIR}/artifacts"/android2-init; do
        if [[ -f "$binary" ]]; then
            local arch
            arch=$(file "$binary" | grep -oE "ARM.*version [0-9]+" || true)
            log_info "Binary: $binary"
            log_info "Architecture: $(file "$binary")"
            
            # Check for ARMv6
            if file "$binary" | grep -q "ARM.*version 6"; then
                log_success "Confirmed ARMv6 binary"
            else
                log_warn "Binary may not be ARMv6: $(file "$binary")"
            fi
            
            # Check dynamic dependencies
            log_info "Dynamic dependencies:"
            "${SUDO}" arm-linux-gnueabihf-readelf -d "$binary" 2>/dev/null | grep NEEDED || true
        else
            log_error "Binary not found: $binary"
            exit 1
        fi
    done
}

# Download Raspberry Pi firmware
download_firmware() {
    log_info "Downloading Raspberry Pi firmware..."
    
    local firmware_dir="${BUILD_DIR}/firmware"
    mkdir -p "${firmware_dir}"
    
    # Official Raspberry Pi firmware repository
    local firmware_url="https://github.com/raspberrypi/firmware/raw/master/boot"
    local files=(
        "bootcode.bin"
        "start.elf"
        "fixup.dat"
        "bcm2708-rpi-zero.dtb"
    )
    
    for file in "${files[@]}"; do
        if [[ ! -f "${firmware_dir}/${file}" ]]; then
            log_info "Downloading ${file}..."
            curl -L -o "${firmware_dir}/${file}" "${firmware_url}/${file}"
        else
            log_info "${file} already exists"
        fi
    done
    
    # Copy to boot directory
    cp "${firmware_dir}"/* "${BOOT_DIR}/"
    
    log_success "Firmware downloaded and copied"
}

# Download/Build Linux kernel for BCM2835
prepare_kernel() {
    log_info "Preparing Linux kernel for BCM2835 (ARMv6)..."
    
    local kernel_dir="${BUILD_DIR}/kernel"
    mkdir -p "${kernel_dir}"
    
    # Option 1: Use prebuilt kernel from Raspberry Pi
    local kernel_url="https://github.com/raspberrypi/linux/raw/rpi-4.19.y/arch/arm/boot/zImage"
    local kernel_target="${BOOT_DIR}/kernel.img"
    
    if [[ ! -f "${kernel_target}" ]]; then
        log_info "Downloading prebuilt kernel..."
        # Note: This is a placeholder. We'll need to build or get a proper kernel
        log_warn "Using placeholder - you need to build or obtain a proper BCM2835 kernel"
        
        # For now, create a minimal kernel placeholder
        # In production, you'd build from source or use a prebuilt one
        dd if=/dev/zero of="${kernel_target}" bs=1M count=4 2>/dev/null
    fi
    
    # Copy DTB if not already copied
    if [[ -f "${BUILD_DIR}/firmware/bcm2708-rpi-zero.dtb" ]]; then
        cp "${BUILD_DIR}/firmware/bcm2708-rpi-zero.dtb" "${BOOT_DIR}/"
    fi
    
    log_success "Kernel prepared (placeholder - replace with real kernel)"
}

# Create config.txt for Raspberry Pi Zero
create_config_txt() {
    log_info "Creating config.txt..."
    
    cat > "${BOOT_DIR}/config.txt" << 'EOF'
# Android Eclair on Raspberry Pi Zero - config.txt
# ARMv6 (BCM2835) configuration

# GPU memory split (minimum for headless)
gpu_mem=16

# Disable audio (we don't have it on Zero)
dtparam=audio=off

# Enable UART for serial console
enable_uart=1

# Device tree
device_tree=bcm2708-rpi-zero.dtb

# Kernel
kernel=kernel.img

# ARMv6 specific
arm_control=0x200

# Disable Bluetooth (not on Zero)
dtoverlay=disable-bt

# Boot delay
boot_delay=1

# Overclocking (optional, conservative)
# arm_freq=700
# core_freq=250
# sdram_freq=400
# over_voltage=0
EOF
    
    log_success "config.txt created"
}

# Create cmdline.txt for kernel parameters
create_cmdline_txt() {
    log_info "Creating cmdline.txt..."
    
    cat > "${BOOT_DIR}/cmdline.txt" << 'EOF'
console=ttyAMA0,115200 console=tty1 root=/dev/mmcblk0p2 rootfstype=ext4 elevator=deadline fsck.repair=yes rootwait quiet init=/init loglevel=3
EOF
    
    log_success "cmdline.txt created"
}

# Create Android init.rc
create_init_rc() {
    log_info "Creating Android init.rc..."
    
    mkdir -p "${ROOTFS_DIR}/etc"
    
    cat > "${ROOTFS_DIR}/etc/init.rc" << 'EOF'
# Android 2.0 init.rc for Raspberry Pi Zero
# Adapted from AOSP android-2.0_r1 system/core/rootdir/init.rc

on early-init
    export PATH /sbin:/system/bin:/system/xbin
    export ANDROID_ROOT /system
    export ANDROID_DATA /data
    export ANDROID_CACHE /cache
    export ANDROID_ASSETS /system/app
    export EXTERNAL_STORAGE /sdcard
    export ASEC_MOUNTPOINT /mnt/asec
    export LOOP_MOUNTPOINT /mnt/obb
    export BOOTCLASSPATH /system/framework/core.jar

on init
    sysclktz 0
    loglevel 3
    
    # Mount essential filesystems
    mkdir /proc
    mkdir /sys
    mkdir /dev
    mkdir /dev/block
    mkdir /dev/input
    mkdir /dev/graphics
    mkdir /dev/socket
    
    mount proc /proc proc defaults 0 0
    mount sysfs /sys sysfs defaults 0 0
    mount tmpfs /dev tmpfs mode=0755,nosuid 0 0
    mount tmpfs /mnt tmpfs mode=0755,nosuid,nodev 0 0
    
    # Create device nodes
    mknod /dev/null c 1 3
    mknod /dev/zero c 1 5
    mknod /dev/tty c 5 0
    mknod /dev/ttyAMA0 c 204 64
    mknod /dev/block/mmcblk0 b 179 0
    mknod /dev/block/mmcblk0p1 b 179 1
    mknod /dev/block/mmcblk0p2 b 179 2
    
    # Symlinks
    symlink /system/bin /bin
    symlink /system/etc /etc
    
    # Set properties
    setprop ro.build.version.sdk 5
    setprop ro.build.version.release 2.0
    setprop ro.build.id ECLAIR
    setprop ro.product.model "Android Rust on RPi Zero"
    setprop ro.product.brand "android2-rust"
    setprop ro.product.device "rpi_zero"
    setprop ro.product.board "bcm2835"
    setprop ro.product.cpu.abi armeabi-v6
    setprop ro.product.cpu.abi2 armeabi
    setprop ro.hardware bcm2835
    setprop ro.kernel.android.checkjni 0
    setprop dalvik.vm.heapsize 32m
    setprop dalvik.vm.heapgrowthlimit 8m

on boot
    # Mount data partition
    mkdir /data 0771 system system
    mount ext4 /dev/block/mmcblk0p2 /data noatime,nosuid,nodev,barrier=1
    
    # Mount cache partition
    mkdir /cache 0770 system cache
    mount tmpfs /cache tmpfs size=16m,mode=0770,nosuid,nodev 0 0
    
    # Create system directories
    mkdir /system 0755 root root
    mkdir /system/bin 0755 root root
    mkdir /system/lib 0755 root root
    mkdir /system/framework 0755 root root
    mkdir /system/app 0755 root root
    mkdir /system/xbin 0755 root root
    mkdir /system/etc 0755 root root
    
    # Mount system partition (if separate)
    # mount ext4 /dev/block/mmcblk0p3 /system ro,noatime 0 0
    
    # Start core services
    start servicemanager
    start vold
    start netd
    start debuggerd
    
    # Start system server
    start system_server

on late-init
    # Start additional services
    start adbd

# Core Android services
service servicemanager /system/bin/servicemanager
    class core
    user system
    group system
    critical
    onrestart restart system_server

service vold /system/bin/vold
    class core
    user root
    group mount
    critical
    ioprio be 2

service netd /system/bin/netd
    class core
    user root
    group net_admin
    critical

service debuggerd /system/bin/debuggerd
    class core
    user root
    group log

service system_server /system/bin/system_server
    class main
    user system
    group system
    critical
    onrestart restart zygote

service zygote /system/bin/app_process -Xzygote /system/bin --zygote --start-system-server
    class main
    user root
    group root
    critical
    onrestart restart system_server

service adbd /system/bin/adbd
    class main
    user root
    group root
    disabled
    oneshot

# Placeholder for our Rust android-init
service android2_init /system/bin/android2-init
    class core
    user root
    group root
    oneshot
EOF
    
    log_success "init.rc created"
}

# Create rootfs structure and copy binaries
prepare_rootfs() {
    log_info "Preparing rootfs structure..."
    
    # Create Android directory structure
    local dirs=(
        "/sbin"
        "/system/bin"
        "/system/lib"
        "/system/framework"
        "/system/app"
        "/system/xbin"
        "/system/etc"
        "/data"
        "/cache"
        "/dev"
        "/proc"
        "/sys"
        "/tmp"
        "/mnt"
        "/sdcard"
        "/etc"
    )
    
    for dir in "${dirs[@]}"; do
        mkdir -p "${ROOTFS_DIR}${dir}"
    done
    
    # Copy android-init binary
    if [[ -f "${BUILD_DIR}/artifacts/android2-init" ]]; then
        cp "${BUILD_DIR}/artifacts/android2-init" "${ROOTFS_DIR}/system/bin/"
        cp "${BUILD_DIR}/artifacts/android2-init" "${ROOTFS_DIR}/sbin/init"
        chmod +x "${ROOTFS_DIR}/system/bin/android2-init"
        chmod +x "${ROOTFS_DIR}/sbin/init"
        log_success "android-init copied to rootfs"
    else
        log_error "android-init binary not found"
        exit 1
    fi
    
    # Create placeholder for other Android binaries
    local placeholders=(
        "servicemanager"
        "vold"
        "netd"
        "debuggerd"
        "system_server"
        "app_process"
        "adbd"
    )
    
    for bin in "${placeholders[@]}"; do
        cat > "${ROOTFS_DIR}/system/bin/${bin}" << 'SCRIPTEOF'
#!/bin/sh
# Placeholder for Android service
# In a real build, this would be a proper binary
echo "[$0] Starting (placeholder)..."
sleep 1000000
SCRIPTEOF
        chmod +x "${ROOTFS_DIR}/system/bin/${bin}"
    done
    
    # Copy init.rc
    cp "${ROOTFS_DIR}/etc/init.rc" "${ROOTFS_DIR}/init.rc"
    
    # Create basic /etc files
    cat > "${ROOTFS_DIR}/etc/fstab" << 'EOF'
# Android fstab for Raspberry Pi Zero
/dev/block/mmcblk0p2 /data ext4 defaults,noatime 0 0
/dev/block/mmcblk0p1 /boot vfat defaults 0 0
EOF
    
    cat > "${ROOTFS_DIR}/etc/passwd" << 'EOF'
root:x:0:0:root:/root:/bin/sh
system:x:1000:1000:system:/system:/bin/sh
shell:x:2000:2000:shell:/system:/bin/sh
EOF
    
    cat > "${ROOTFS_DIR}/etc/group" << 'EOF'
root:x:0:
system:x:1000:
shell:x:2000:
mount:x:1001:
net_admin:x:3001:
cache:x:2001:
log:x:1002:
EOF
    
    # Create minimal shell
    cat > "${ROOTFS_DIR}/system/bin/sh" << 'SCRIPTEOF'
#!/bin/sh
# Minimal shell placeholder - replace with busybox or real shell
exec /system/bin/toybox sh "$@"
SCRIPTEOF
    chmod +x "${ROOTFS_DIR}/system/bin/sh"
    
    log_success "Rootfs structure prepared"
}

# Create disk image
create_image() {
    log_info "Creating disk image: ${OUTPUT_DIR}/${IMAGE_NAME} (${IMAGE_SIZE_MB}MB)..."
    
    mkdir -p "${OUTPUT_DIR}"
    local image_path="${OUTPUT_DIR}/${IMAGE_NAME}"
    
    # Remove existing image
    rm -f "${image_path}"
    
    # Create sparse image file
    dd if=/dev/zero of="${image_path}" bs=1M count=0 seek="${IMAGE_SIZE_MB}" 2>/dev/null
    
    # Create partition table
    parted -s "${image_path}" mklabel msdos
    parted -s "${image_path}" mkpart primary fat32 1MiB $((BOOT_SIZE_MB + 1))MiB
    parted -s "${image_path}" mkpart primary ext4 $((BOOT_SIZE_MB + 1))MiB 100%
    parted -s "${image_path}" set 1 boot on
    
    # Setup loop device
    local loop_dev
    loop_dev=$(${SUDO} losetup -f --show "${image_path}")
    
    # Wait for partition devices
    sleep 1
    ${SUDO} partprobe "${loop_dev}"
    sleep 1
    
    local boot_part="${loop_dev}p1"
    local rootfs_part="${loop_dev}p2"
    
    # Format partitions
    log_info "Formatting boot partition (FAT32)..."
    ${SUDO} mkfs.vfat -F 32 -n "BOOT" "${boot_part}"
    
    log_info "Formatting rootfs partition (EXT4)..."
    ${SUDO} mkfs.ext4 -L "ROOTFS" "${rootfs_part}"
    
    # Mount partitions
    local boot_mnt="${BUILD_DIR}/mnt_boot"
    local rootfs_mnt="${BUILD_DIR}/mnt_rootfs"
    mkdir -p "${boot_mnt}" "${rootfs_mnt}"
    
    ${SUDO} mount "${boot_part}" "${boot_mnt}"
    ${SUDO} mount "${rootfs_part}" "${rootfs_mnt}"
    
    # Copy boot files
    log_info "Copying boot files..."
    ${SUDO} cp -r "${BOOT_DIR}"/* "${boot_mnt}/"
    
    # Copy rootfs
    log_info "Copying rootfs..."
    ${SUDO} cp -r "${ROOTFS_DIR}"/* "${rootfs_mnt}/"
    
    # Sync and unmount
    sync
    ${SUDO} umount "${boot_mnt}"
    ${SUDO} umount "${rootfs_mnt}"
    ${SUDO} losetup -d "${loop_dev}"
    
    log_success "Disk image created: ${image_path}"
    
    # Show image info
    ls -lh "${image_path}"
    fdisk -l "${image_path}"
}

# Verify image
verify_image() {
    log_info "Verifying disk image..."
    
    local image_path="${OUTPUT_DIR}/${IMAGE_NAME}"
    
    # Check partition table
    fdisk -l "${image_path}"
    
    # Check boot partition
    local loop_dev
    loop_dev=$(${SUDO} losetup -f --show "${image_path}")
    ${SUDO} partprobe "${loop_dev}"
    sleep 1
    
    local boot_mnt="/tmp/verify_boot"
    local rootfs_mnt="/tmp/verify_rootfs"
    mkdir -p "${boot_mnt}" "${rootfs_mnt}"
    
    ${SUDO} mount "${loop_dev}p1" "${boot_mnt}"
    ${SUDO} mount "${loop_dev}p2" "${rootfs_mnt}"
    
    log_info "Boot partition contents:"
    ls -la "${boot_mnt}/"
    
    log_info "Rootfs partition contents:"
    ls -la "${rootfs_mnt}/"
    ls -la "${rootfs_mnt}/system/bin/"
    
    # Verify android-init binary
    if [[ -f "${rootfs_mnt}/system/bin/android2-init" ]]; then
        log_info "android-init found, checking architecture..."
        # We can't run file on ARM binary from x86, but we can check it exists
        log_success "android-init binary present in rootfs"
    fi
    
    ${SUDO} umount "${boot_mnt}"
    ${SUDO} umount "${rootfs_mnt}"
    ${SUDO} losetup -d "${loop_dev}"
    
    log_success "Image verification complete"
}

# Test with QEMU
test_qemu() {
    log_info "Testing with QEMU ARMv6..."
    
    local image_path="${OUTPUT_DIR}/${IMAGE_NAME}"
    
    # Check if QEMU ARMv6 is available
    if ! qemu-system-arm -cpu help 2>/dev/null | grep -q "arm1176"; then
        log_warn "QEMU arm1176 CPU not available, skipping test"
        return 0
    fi
    
    log_info "Starting QEMU (will run for 10 seconds)..."
    
    # Run QEMU with timeout
    timeout 10 qemu-system-arm \
        -M versatilepb \
        -cpu arm1176 \
        -m 256 \
        -kernel "${BUILD_DIR}/firmware/kernel-qemu-armv6" \
        -dtb "${BUILD_DIR}/firmware/versatile-pb.dtb" \
        -drive file="${image_path}",format=raw,if=sd \
        -append "console=ttyAMA0 root=/dev/mmcblk0p2 rootfstype=ext4 init=/init" \
        -nographic \
        -serial stdio \
        -no-reboot 2>&1 | head -50 || true
    
    log_info "QEMU test completed (or timed out)"
}

# Main build function
main() {
    log_info "=== Android 2.0 Rust on Raspberry Pi Zero Build ==="
    log_info "Project root: ${PROJECT_ROOT}"
    log_info "Build directory: ${BUILD_DIR}"
    log_info "Output directory: ${OUTPUT_DIR}"
    
    check_root
    check_dependencies
    
    # Create directories
    mkdir -p "${BOOT_DIR}" "${ROOTFS_DIR}" "${SCRIPTS_DIR}" "${OUTPUT_DIR}"
    
    # Build steps
    build_rust_armv6
    verify_binaries
    download_firmware
    prepare_kernel
    create_config_txt
    create_cmdline_txt
    create_init_rc
    prepare_rootfs
    create_image
    verify_image
    
    # Optional QEMU test
    if [[ "${1:-}" == "--test-qemu" ]]; then
        test_qemu
    fi
    
    log_success "=== Build Complete ==="
    log_info "Image: ${OUTPUT_DIR}/${IMAGE_NAME}"
    log_info "Size: $(du -h "${OUTPUT_DIR}/${IMAGE_NAME}" | cut -f1)"
    log_info ""
    log_info "To flash to SD card:"
    log_info "  ${SUDO} dd if=${OUTPUT_DIR}/${IMAGE_NAME} of=/dev/diskX bs=4M status=progress"
    log_info ""
    log_info "To test in QEMU:"
    log_info "  $0 --test-qemu"
}

# Run main
main "$@"