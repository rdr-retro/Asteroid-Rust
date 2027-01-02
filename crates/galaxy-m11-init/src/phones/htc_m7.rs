//! HTC One M7 (2013): Snapdragon 600 con el Android 5.0.2 de HTC en su partición.
use super::{accelerometer::Sysfs, camera_hal1::Driver, gpu_window, Accelerometer, Camera, Gpu, Phone};

pub(super) const PHONE: Phone = Phone {
    name: "HTC One M7",
    marks: &["board_m7_", "androidboot.hardware=m7"],
    camera: Camera::Hal1(Driver {
        system: "mmcblk0p35",
        camera: "/system/lib/hw/camera.msm8960.so",
        gralloc: "/system/lib/hw/gralloc.msm8960.so",
        daemon: Some("/system/bin/mm-qcamera-daemon"),
    }),
    // Bosch BMA250.
    accelerometer: Accelerometer::Sysfs(Sysfs {
        dir: "/sys/class/htc_g_sensor/g_sensor",
        per_g: 256.0,
        axes: [(0, 1.0), (1, -1.0), (2, -1.0)],
    }),
    // Adreno 320.
    gpu: Gpu::Window(gpu_window::Driver { system: "mmcblk0p35", chip: "msm8960" }),
};
