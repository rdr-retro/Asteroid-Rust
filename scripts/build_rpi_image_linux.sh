#!/bin/bash
set -euo pipefail

# Build script for creating the Android Rust image for Raspberry Pi Zero
# This script should be run on a Linux machine with ARM cross-compilation toolchain

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
BUILD_DIR="${PROJECT_ROOT}/rpi-image"
BOOT_DIR="${BUILD_DIR}/boot"
ROOTFS_DIR="${BUILD_DIR}/rootfs"
OUTPUT_DIR="${PROJECT_ROOT}/output"

# Image configuration
IMAGE_NAME="android-rust-rpi-zero.img"
IMAGE_SIZE_MB=1024
BOOT_SIZE_MB=128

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

# Setup SUDO
SUDO=""
if [[ $EUID -ne 0 ]]; then
    SUDO="sudo"
fi

# Step 1: Build Rust binaries for ARMv6
build_rust() {
    log_info "Building Rust workspace for ARMv6..."
    
    cd "${PROJECT_ROOT}"
    
    # Ensure target is installed
    rustup target add arm-unknown-linux-gnueabihf
    
    # Build with cross-compilation
    cargo build --workspace --target arm-unknown-linux-gnueabihf --release
    
    # Copy artifacts
    mkdir -p "${BUILD_DIR}/artifacts"
    cp "${PROJECT_ROOT}/target/arm-unknown-linux-gnueabihf/release/android2-init" "${BUILD_DIR}/artifacts/"
    
    log_success "Rust build complete"
}

# Step 2: Verify ARMv6 binaries
verify_binaries() {
    log_info "Verifying ARMv6 binary architecture..."
    
    for binary in "${BUILD_DIR}/artifacts"/android2-init; do
        if [[ ! -f "$binary" ]]; then
            log_error "Binary not found: $binary"
            return 1
        fi
        
        local file_output
        file_output=$(file "$binary")
        log_info "Binary: $binary"
        log_info "Type: $file_output"
        
        if echo "$file_output" | grep -q "ARM"; then
            log_success "ARM architecture confirmed"
        else
            log_error "Not an ARM binary!"
            return 1
        fi
        
        if echo "$file_output" | grep -q "version 6"; then
            log_success "ARMv6 confirmed"
        elif echo "$file_output" | grep -q "version 7"; then
            log_error "ARMv7 detected - WILL NOT RUN on Pi Zero!"
            return 1
        fi
        
        if echo "$file_output" | grep -q "little-endian"; then
            log_success "Little-endian confirmed"
        else
            log_warn "Endianness not confirmed as little-endian"
        fi
        
        # Check dynamic dependencies
        if command -v arm-linux-gnueabihf-readelf &> /dev/null; then
            log_info "Dynamic dependencies:"
            arm-linux-gnueabihf-readelf -d "$binary" 2>/dev/null | grep NEEDED || log_info "  (statically linked or no dependencies)"
        fi
    done
}

# Step 3: Download Raspberry Pi firmware
download_firmware() {
    log_info "Downloading Raspberry Pi firmware..."
    
    local firmware_dir="${BUILD_DIR}/firmware"
    mkdir -p "${firmware_dir}"
    
    local base_url="https://github.com/raspberrypi/firmware/raw/master/boot"
    local files=(
        "bootcode.bin"
        "start.elf"
        "fixup.dat"
        "bcm2708-rpi-zero.dtb"
    )
    
    for file in "${files[@]}"; do
        if [[ ! -f "${firmware_dir}/${file}" ]]; then
            log_info "Downloading ${file}..."
            curl -L -f -o "${firmware_dir}/${file}" "${base_url}/${file}" || {
                log_error "Failed to download ${file}"
                return 1
            }
        fi
    done
    
    # Copy to boot directory
    mkdir -p "${BOOT_DIR}"
    cp "${firmware_dir}"/* "${BOOT_DIR}/"
    
    log_success "Firmware downloaded"
}

# Step 4: Build or download kernel
prepare_kernel() {
    log_info "Preparing kernel..."
    
    # Try to use prebuilt kernel from firmware repo
    local kernel_url="https://github.com/raspberrypi/firmware/raw/master/boot/kernel.img"
    local kernel_target="${BOOT_DIR}/kernel.img"
    
    if [[ ! -f "${kernel_target}" ]]; then
        log_info "Downloading prebuilt kernel..."
        curl -L -f -o "${kernel_target}" "${kernel_url}" || {
            log_warn "Could not download prebuilt kernel, creating placeholder"
            log_warn "You MUST replace this with a proper BCM2835 kernel!"
            dd if=/dev/zero of="${kernel_target}" bs=1M count=4 2>/dev/null
        }
    fi
    
    # Ensure DTB is copied
    if [[ -f "${BUILD_DIR}/firmware/bcm2708-rpi-zero.dtb" ]]; then
        cp "${BUILD_DIR}/firmware/bcm2708-rpi-zero.dtb" "${BOOT_DIR}/"
    fi
    
    log_success "Kernel prepared"
}

# Step 5: Create boot config files
create_boot_config() {
    log_info "Creating boot configuration..."
    
    mkdir -p "${BOOT_DIR}"
    
    # config.txt
    cat > "${BOOT_DIR}/config.txt" << 'EOF'
# Android 2.0 Rust on Raspberry Pi Zero
# ARMv6 (BCM2835) configuration

# GPU memory (minimum for headless)
gpu_mem=16

# Disable audio
dtparam=audio=off

# Enable UART for serial console
enable_uart=1

# Device tree
device_tree=bcm2708-rpi-zero.dtb

# Kernel
kernel=kernel.img

# ARMv6 specific settings
arm_control=0x200

# Disable Bluetooth
dtoverlay=disable-bt

# Boot delay
boot_delay=1
EOF
    
    # cmdline.txt
    cat > "${BOOT_DIR}/cmdline.txt" << 'EOF'
console=ttyAMA0,115200 console=tty1 root=/dev/mmcblk0p2 rootfstype=ext4 elevator=deadline fsck.repair=yes rootwait quiet init=/init loglevel=3
EOF
    
    log_success "Boot config created"
}

# Step 6: Create Android init.rc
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

# Our Rust android-init (runs once at boot)
service android2_init /system/bin/android2-init
    class core
    user root
    group root
    oneshot
EOF
    
    log_success "init.rc created"
}

# Step 7: Prepare rootfs
prepare_rootfs() {
    log_info "Preparing rootfs structure..."
    
    # Android directory structure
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
        log_error "android-init binary not found at ${BUILD_DIR}/artifacts/android2-init"
        return 1
    fi
    
    # Create placeholder binaries for Android services
    local services=(
        "servicemanager"
        "vold"
        "netd"
        "debuggerd"
        "system_server"
        "app_process"
        "adbd"
    )
    
    for svc in "${services[@]}"; do
        cat > "${ROOTFS_DIR}/system/bin/${svc}" << 'SCRIPTEOF'
#!/bin/sh
# Placeholder for Android service
# Replace with actual binary in production build
echo "[$0] Placeholder service started"
sleep infinity
SCRIPTEOF
        chmod +x "${ROOTFS_DIR}/system/bin/${svc}"
    done
    
    # Create minimal shell
    cat > "${ROOTFS_DIR}/system/bin/sh" << 'SCRIPTEOF'
#!/bin/sh
# Minimal shell - replace with busybox or toybox in production
exec /system/bin/toybox sh "$@"
SCRIPTEOF
    chmod +x "${ROOTFS_DIR}/system/bin/sh"
    
    # Create toybox placeholder (would be real binary in production)
    cat > "${ROOTFS_DIR}/system/bin/toybox" << 'SCRIPTEOF'
#!/bin/sh
# Toybox placeholder - replace with actual binary
echo "toybox: $*"
SCRIPTEOF
    chmod +x "${ROOTFS_DIR}/system/bin/toybox"
    
    # Copy init.rc to root
    cp "${ROOTFS_DIR}/etc/init.rc" "${ROOTFS_DIR}/init.rc"
    
    # Create /etc/fstab
    cat > "${ROOTFS_DIR}/etc/fstab" << 'EOF'
# Android fstab for Raspberry Pi Zero
/dev/block/mmcblk0p2 /data ext4 defaults,noatime 0 0
/dev/block/mmcblk0p1 /boot vfat defaults 0 0
EOF
    
    # Create /etc/passwd and /etc/group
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
    
    log_success "Rootfs prepared"
}

# Step 8: Create disk image
create_image() {
    log_info "Creating disk image: ${OUTPUT_DIR}/${IMAGE_NAME}..."
    
    mkdir -p "${OUTPUT_DIR}"
    local image_path="${OUTPUT_DIR}/${IMAGE_NAME}"
    
    # Remove existing
    rm -f "${image_path}"
    
    # Create sparse image
    dd if=/dev/zero of="${image_path}" bs=1M count=0 seek="${IMAGE_SIZE_MB}" 2>/dev/null
    
    # Partition table
    ${SUDO} parted -s "${image_path}" mklabel msdos
    ${SUDO} parted -s "${image_path}" mkpart primary fat32 1MiB $((BOOT_SIZE_MB + 1))MiB
    ${SUDO} parted -s "${image_path}" mkpart primary ext4 $((BOOT_SIZE_MB + 1))MiB 100%
    ${SUDO} parted -s "${image_path}" set 1 boot on
    
    # Setup loop device
    local loop_dev
    loop_dev=$(${SUDO} losetup -f --show "${image_path}")
    
    # Wait for partitions
    sleep 1
    ${SUDO} partprobe "${loop_dev}"
    sleep 1
    
    local boot_part="${loop_dev}p1"
    local rootfs_part="${loop_dev}p2"
    
    # Format
    log_info "Formatting boot partition (FAT32)..."
    ${SUDO} mkfs.vfat -F 32 -n "BOOT" "${boot_part}"
    
    log_info "Formatting rootfs partition (EXT4)..."
    ${SUDO} mkfs.ext4 -L "ROOTFS" "${rootfs_part}"
    
    # Mount
    local boot_mnt="${BUILD_DIR}/mnt_boot"
    local rootfs_mnt="${BUILD_DIR}/mnt_rootfs"
    mkdir -p "${boot_mnt}" "${rootfs_mnt}"
    
    ${SUDO} mount "${boot_part}" "${boot_mnt}"
    ${SUDO} mount "${rootfs_part}" "${rootfs_mnt}"
    
    # Copy files
    log_info "Copying boot files..."
    ${SUDO} cp -r "${BOOT_DIR}"/* "${boot_mnt}/"
    
    log_info "Copying rootfs..."
    ${SUDO} cp -r "${ROOTFS_DIR}"/* "${rootfs_mnt}/"
    
    # Sync and cleanup
    sync
    ${SUDO} umount "${boot_mnt}"
    ${SUDO} umount "${rootfs_mnt}"
    ${SUDO} losetup -d "${loop_dev}"
    
    log_success "Disk image created: ${image_path}"
    ls -lh "${image_path}"
    fdisk -l "${image_path}"
}

# Step 9: Verify image
verify_image() {
    log_info "Verifying disk image..."
    
    local image_path="${OUTPUT_DIR}/${IMAGE_NAME}"
    
    # Check partitions
    fdisk -l "${image_path}"
    
    # Mount and verify
    local loop_dev
    loop_dev=$(${SUDO} losetup -f --show "${image_path}")
    ${SUDO} partprobe "${loop_dev}"
    sleep 1
    
    local boot_mnt="/tmp/verify_boot_$$"
    local rootfs_mnt="/tmp/verify_rootfs_$$"
    mkdir -p "${boot_mnt}" "${rootfs_mnt}"
    
    ${SUDO} mount "${loop_dev}p1" "${boot_mnt}"
    ${SUDO} mount "${loop_dev}p2" "${rootfs_mnt}"
    
    log_info "Boot partition:"
    ls -la "${boot_mnt}/"
    
    local boot_files=("kernel.img" "bcm2708-rpi-zero.dtb" "config.txt" "cmdline.txt" "bootcode.bin" "start.elf" "fixup.dat")
    for f in "${boot_files[@]}"; do
        if [[ -f "${boot_mnt}/${f}" ]]; then
            log_success "  ${f} present"
        else
            log_warn "  ${f} MISSING"
        fi
    done
    
    log_info "Rootfs:"
    ls -la "${rootfs_mnt}/"
    ls -la "${rootfs_mnt}/system/bin/"
    
    if [[ -f "${rootfs_mnt}/system/bin/android2-init" ]]; then
        log_success "android2-init present in rootfs"
    else
        log_error "android2-init MISSING from rootfs!"
    fi
    
    ${SUDO} umount "${boot_mnt}"
    ${SUDO} umount "${rootfs_mnt}"
    ${SUDO} losetup -d "${loop_dev}"
    rmdir "${boot_mnt}" "${rootfs_mnt}"
    
    log_success "Image verification complete"
}

# Main
main() {
    log_info "=== Building Android 2.0 Rust Image for Raspberry Pi Zero ==="
    log_info "Project: ${PROJECT_ROOT}"
    
    # Create directories
    mkdir -p "${BOOT_DIR}" "${ROOTFS_DIR}" "${OUTPUT_DIR}"
    
    # Build steps
    build_rust
    verify_binaries
    download_firmware
    prepare_kernel
    create_boot_config
    create_init_rc
    prepare_rootfs
    create_image
    verify_image
    
    log_success "=== Build Complete ==="
    log_info "Image: ${OUTPUT_DIR}/${IMAGE_NAME}"
    log_info "Size: $(du -h "${OUTPUT_DIR}/${IMAGE_NAME}" | cut -f1)"
    log_info ""
    log_info "To flash to SD card:"
    log_info "  ${SUDO} dd if=${OUTPUT_DIR}/${IMAGE_NAME} of=/dev/sdX bs=4M status=progress && sync"
    log_info ""
    log_info "To test in QEMU (ARMv6):"
    log_info "  qemu-system-arm -M versatilepb -cpu arm1176 -m 256 \\"
    log_info "    -kernel ${BUILD_DIR}/firmware/kernel-qemu-armv6 \\"
    log_info "    -dtb ${BUILD_DIR}/firmware/versatile-pb.dtb \\"
    log_info "    -drive file=${OUTPUT_DIR}/${IMAGE_NAME},format=raw,if=sd \\"
    log_info "    -append \"console=ttyAMA0 root=/dev/mmcblk0p2 rootfstype=ext4 init=/init\" \\"
    log_info "    -nographic -serial stdio"
}

main "$@"