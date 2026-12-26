//! macOS implementation: ScreenCaptureKit for screens, windows and desktop audio, VideoToolbox
//! and AudioToolbox for H.264 and AAC, an Audio Queue for microphones, AVFoundation for webcams
//! and Carbon hot keys for global hotkeys.

pub mod audio;
pub mod camera;
pub mod capture;
pub mod encoder;
pub mod hotkeys;
mod sck;
pub mod sys;

use crate::i18n::tr;

/// Error for what the macOS version cannot do yet.
pub(crate) fn not_yet() -> String {
    tr!("todavía no disponible en macOS", "not available on macOS yet").to_owned()
}

/// A pixel buffer held across threads, for screenshots, webcams and the encoder.
#[derive(Clone)]
pub struct Picture(objc2_core_foundation::CFRetained<objc2_core_video::CVPixelBuffer>);
// Pixel buffers may be read from any thread, and these are only read once made, with one
// exception: `Composer::compose` sets the clean aperture on ScreenCaptureKit's own buffer and
// removes it again after the transfer. That happens on the producer thread alone, and the
// attachment is never read anywhere else (the encoder gets the composed copy).
unsafe impl Send for Picture {}
unsafe impl Sync for Picture {}

/// The rows of `frame` (data, size, stride), while locked for reading.
fn with_rows<T>(frame: &objc2_core_video::CVPixelBuffer, read: impl FnOnce(&[u8], (u32, u32), usize) -> T) -> Option<T> {
    use objc2_core_video::{
        CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight, CVPixelBufferGetWidth,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    };
    unsafe {
        if CVPixelBufferLockBaseAddress(frame, CVPixelBufferLockFlags::ReadOnly) != 0 {
            return None;
        }
        let base = CVPixelBufferGetBaseAddress(frame) as *const u8;
        let (width, height, stride) = (CVPixelBufferGetWidth(frame), CVPixelBufferGetHeight(frame), CVPixelBufferGetBytesPerRow(frame));
        let result = (!base.is_null() && stride >= width * 4 && height > 0).then(|| {
            let data = std::slice::from_raw_parts(base, stride * (height - 1) + width * 4);
            read(data, (width as u32, height as u32), stride)
        });
        CVPixelBufferUnlockBaseAddress(frame, CVPixelBufferLockFlags::ReadOnly);
        result
    }
}

/// The value of `key` in the attachments of a sample buffer's first sample.
fn attachment(
    sample: &objc2_core_media::CMSampleBuffer,
    key: &objc2_core_foundation::CFString,
) -> Option<objc2_core_foundation::CFRetained<objc2_core_foundation::CFType>> {
    use objc2_core_foundation::{CFArray, CFDictionary, CFString, CFType};
    let attachments = unsafe { sample.sample_attachments_array(false) }?;
    // An array of dictionaries, one a sample, keyed by strings.
    let attachments: &CFArray<CFDictionary> = unsafe { attachments.cast_unchecked() };
    let first = attachments.get(0)?;
    let first: &CFDictionary<CFString, CFType> = unsafe { first.cast_unchecked() };
    first.get(key)
}

/// Whether the app may use the camera or the microphone (`media`), asking the user the first
/// time and waiting for the answer; `denied` is the error when it may not. The wait ends early,
/// with that error, once `stopped` says the capture is no longer wanted: the thread that waits
/// is joined from the UI thread, which would otherwise freeze until the user answers.
fn media_access(media: &objc2_av_foundation::AVMediaType, denied: &str, stopped: impl Fn() -> bool) -> Result<(), String> {
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice};
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(media) } {
        AVAuthorizationStatus::Authorized => Ok(()),
        AVAuthorizationStatus::NotDetermined => {
            let (tx, rx) = std::sync::mpsc::channel();
            let tx = std::sync::Mutex::new(Some(tx));
            let block = block2::RcBlock::new(move |granted: objc2::runtime::Bool| {
                if let Some(tx) = tx.lock().unwrap().take() {
                    let _ = tx.send(granted.as_bool());
                }
            });
            unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(media, &block) };
            // The user may take any time to answer.
            loop {
                match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                    Ok(true) => return Ok(()),
                    Ok(false) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(denied.to_owned()),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) if stopped() => return Err(denied.to_owned()),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
        }
        _ => Err(denied.to_owned()),
    }
}
