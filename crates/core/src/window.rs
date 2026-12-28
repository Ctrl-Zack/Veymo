use std::{ffi::c_void, mem::size_of};
use windows_sys::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM},
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        },
        System::Threading::GetCurrentThreadId,
        UI::WindowsAndMessaging::EnumThreadWindows,
    },
};

pub type Rgb = [u8; 3];

pub struct Frame {
    pub background: Rgb,
    pub text: Rgb,
    pub border: Rgb,
}

pub fn use_square_frame(frame: &Frame) {
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(restyle), (&raw const *frame) as LPARAM) };
}

unsafe extern "system" fn restyle(window: HWND, frame: LPARAM) -> BOOL {
    let frame = unsafe { &*(frame as *const Frame) };
    let color = |[r, g, b]: Rgb| u32::from_le_bytes([r, g, b, 0]);
    let attributes = [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32),
        (DWMWA_CAPTION_COLOR, color(frame.background)),
        (DWMWA_TEXT_COLOR, color(frame.text)),
        (DWMWA_BORDER_COLOR, color(frame.border)),
    ];
    for (name, value) in attributes {
        let value = (&raw const value).cast::<c_void>();
        unsafe { DwmSetWindowAttribute(window, name as u32, value, size_of::<u32>() as u32) };
    }
    1
}
