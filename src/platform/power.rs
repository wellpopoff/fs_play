//! Keep the display awake while a video is playing.

use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, EXECUTION_STATE,
    SetThreadExecutionState,
};

pub fn set_awake(awake: bool) {
    let flags = if awake {
        ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
    } else {
        ES_CONTINUOUS
    };
    unsafe {
        // SAFETY: simple per-thread flag change.
        let _ = SetThreadExecutionState(EXECUTION_STATE(flags.0));
    }
}
