//! Minimal D3D11VA hardware decoding support.
//!
//! `ffmpeg-next` does not expose the hwaccel API, so the few calls we need are
//! done through the generated `ffmpeg-sys-next` bindings.

use ffmpeg_next::sys;
use ffmpeg_next::util::format::Pixel;
use ffmpeg_next::util::frame::video::Video as VideoFrame;

pub struct HwDevice {
    ptr: *mut sys::AVBufferRef,
}

impl HwDevice {
    /// Create a D3D11VA device, or `None` when the platform doesn't support it.
    pub fn create_d3d11va() -> Option<Self> {
        // SAFETY: standard FFmpeg device creation; the returned reference is
        // owned by this struct and released in `Drop`.
        unsafe {
            let mut ptr: *mut sys::AVBufferRef = std::ptr::null_mut();
            let ret = sys::av_hwdevice_ctx_create(
                &mut ptr,
                sys::AVHWDeviceType::AV_HWDEVICE_TYPE_D3D11VA,
                std::ptr::null(),
                std::ptr::null_mut(),
                0,
            );
            if ret < 0 || ptr.is_null() {
                log::info!("D3D11VA device is not available (code {ret})");
                return None;
            }
            log::info!("D3D11VA device created");
            Some(Self { ptr })
        }
    }

    /// Attach this device to a codec context before opening the decoder.
    ///
    /// # Safety
    /// `ctx` must be a valid `AVCodecContext` that is not opened yet.
    pub unsafe fn attach(&self, ctx: *mut sys::AVCodecContext) -> bool {
        if ctx.is_null() {
            return false;
        }
        // SAFETY: caller guarantees a valid codec context.
        unsafe {
            let reference = sys::av_buffer_ref(self.ptr);
            if reference.is_null() {
                return false;
            }
            (*ctx).hw_device_ctx = reference;
            true
        }
    }
}

impl Drop for HwDevice {
    fn drop(&mut self) {
        // SAFETY: `ptr` is a reference we own.
        unsafe {
            sys::av_buffer_unref(&mut self.ptr);
        }
    }
}

pub fn is_hardware_format(format: Pixel) -> bool {
    matches!(format, Pixel::D3D11 | Pixel::D3D11VA_VLD | Pixel::VAAPI)
}

/// Copy a GPU frame into system memory (NV12/P010).
pub fn to_software(frame: &VideoFrame) -> Option<VideoFrame> {
    let mut software = VideoFrame::empty();
    // SAFETY: both frames are valid FFmpeg frames.
    let ret = unsafe { sys::av_hwframe_transfer_data(software.as_mut_ptr(), frame.as_ptr(), 0) };
    if ret < 0 {
        log::warn!("av_hwframe_transfer_data failed: {ret}");
        return None;
    }
    Some(software)
}
