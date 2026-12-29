#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureProtectionStatus {
    Visible,
    ExcludedFromCapture,
    MonitorBlackoutFallback,
    Unsupported,
}

impl CaptureProtectionStatus {
    pub fn is_hidden(self) -> bool {
        matches!(
            self,
            Self::ExcludedFromCapture | Self::MonitorBlackoutFallback
        )
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::CaptureProtectionStatus;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    const WDA_NONE: u32 = 0x0000_0000;
    const WDA_MONITOR: u32 = 0x0000_0001;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetWindowDisplayAffinity(hwnd: *mut c_void, dw_affinity: u32) -> i32;
        fn GetWindowDisplayAffinity(hwnd: *mut c_void, pdw_affinity: *mut u32) -> i32;
    }

    fn hwnd_from_frame(frame: &eframe::Frame) -> Option<*mut c_void> {
        let handle = frame.window_handle().ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Some(win32.hwnd.get() as *mut c_void),
            _ => None,
        }
    }

    pub fn set_exclude_from_capture(
        frame: &eframe::Frame,
        exclude: bool,
    ) -> CaptureProtectionStatus {
        let Some(hwnd) = hwnd_from_frame(frame) else {
            return CaptureProtectionStatus::Unsupported;
        };
        unsafe {
            if !exclude {
                let _ = SetWindowDisplayAffinity(hwnd, WDA_NONE);
                return get_capture_status(frame);
            }

            if SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0 {
                return get_capture_status(frame);
            }

            // Fallback for older Windows 10 builds (< 2004).
            if SetWindowDisplayAffinity(hwnd, WDA_MONITOR) != 0 {
                return get_capture_status(frame);
            }

            CaptureProtectionStatus::Unsupported
        }
    }

    pub fn get_capture_status(frame: &eframe::Frame) -> CaptureProtectionStatus {
        let Some(hwnd) = hwnd_from_frame(frame) else {
            return CaptureProtectionStatus::Unsupported;
        };
        unsafe {
            let mut affinity: u32 = 0;
            if GetWindowDisplayAffinity(hwnd, &mut affinity) == 0 {
                return CaptureProtectionStatus::Unsupported;
            }
            match affinity {
                WDA_EXCLUDEFROMCAPTURE => CaptureProtectionStatus::ExcludedFromCapture,
                WDA_MONITOR => CaptureProtectionStatus::MonitorBlackoutFallback,
                _ => CaptureProtectionStatus::Visible,
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::CaptureProtectionStatus;

    pub fn set_exclude_from_capture(
        _frame: &eframe::Frame,
        _exclude: bool,
    ) -> CaptureProtectionStatus {
        CaptureProtectionStatus::Unsupported
    }

    pub fn get_capture_status(_frame: &eframe::Frame) -> CaptureProtectionStatus {
        CaptureProtectionStatus::Unsupported
    }
}

pub use imp::{get_capture_status, set_exclude_from_capture};
