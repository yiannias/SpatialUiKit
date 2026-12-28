//! Clipboard reads for the swatch menu. Egui delivers keyboard paste as an
//! input event. On Windows the menu can also read Unicode text directly.

#[cfg(not(windows))]
pub(super) fn read_text() -> Option<String> {
    None
}

#[cfg(windows)]
pub(super) fn read_text() -> Option<String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};

    const CF_UNICODETEXT: u32 = 13;

    struct Clipboard;
    impl Drop for Clipboard {
        fn drop(&mut self) {
            // SAFETY: this guard is created after OpenClipboard succeeds.
            unsafe { CloseClipboard() };
        }
    }

    // SAFETY: reading can use a null owner. The guard closes the clipboard on
    // every path, and the block stays locked until its text has been copied.
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let _clipboard = Clipboard;
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            return None;
        }
        let bytes = GlobalSize(handle);
        if !(2..=isize::MAX as usize).contains(&bytes) {
            return None;
        }
        let data = GlobalLock(handle).cast::<u16>();
        if data.is_null() {
            return None;
        }
        let units = std::slice::from_raw_parts(data, bytes / size_of::<u16>());
        let text = units
            .iter()
            .position(|&unit| unit == 0)
            .map(|end| String::from_utf16_lossy(&units[..end]));
        GlobalUnlock(handle);
        text
    }
}
