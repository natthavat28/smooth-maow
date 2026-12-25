//! Keyboard input language: reading the active layout and switching between installed ones.
use crate::util::hwnd;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoW, LOCALE_SISO639LANGNAME, LOCALE_SISO639LANGNAME2, LOCALE_SLOCALIZEDDISPLAYNAME};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, IsWindow, PostMessageW, GUITHREADINFO, WM_INPUTLANGCHANGEREQUEST,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputLang {
    pub hkl: isize,
    /// Short 3-letter uppercase label such as `ENG` or `THA`.
    pub code: String,
    /// Display name such as `English (United States)` or `Thai (Thailand)`.
    pub name: String,
}

fn locale_info(lcid: u32, lctype: u32) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetLocaleInfoW(lcid, lctype, Some(&mut buf)) };
    if n <= 1 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..(n as usize - 1)]).trim().to_string()
}

fn describe(hkl: HKL) -> InputLang {
    let raw = hkl.0 as isize;
    let lcid = (hkl.0 as usize & 0xFFFF) as u32;
    let mut code = locale_info(lcid, LOCALE_SISO639LANGNAME2);
    if code.is_empty() {
        code = locale_info(lcid, LOCALE_SISO639LANGNAME);
    }
    let code = if code.is_empty() { format!("{:04X}", lcid) } else { code.to_uppercase() };
    let mut name = locale_info(lcid, LOCALE_SLOCALIZEDDISPLAYNAME);
    if name.is_empty() {
        name = code.clone();
    }
    InputLang { hkl: raw, code, name }
}

/// All keyboard input layouts installed for this user session.
pub fn list() -> Vec<InputLang> {
    unsafe {
        let count = GetKeyboardLayoutList(None);
        if count <= 0 {
            return vec![];
        }
        let mut buf = vec![HKL::default(); count as usize];
        let got = GetKeyboardLayoutList(Some(&mut buf));
        if got <= 0 {
            return vec![];
        }
        let mut out: Vec<InputLang> = Vec::with_capacity(got as usize);
        for h in buf.into_iter().take(got as usize) {
            let item = describe(h);
            if !out.iter().any(|x| x.hkl == item.hkl) {
                out.push(item);
            }
        }
        out
    }
}

/// Resolve the real input window (including UWP `CoreWindow` hosted inside `ApplicationFrameWindow`).
fn focus_window(target: isize) -> Option<HWND> {
    unsafe {
        let mut h = if target != 0 && IsWindow(Some(hwnd(target))).as_bool() { hwnd(target) } else { GetForegroundWindow() };
        if h.0.is_null() {
            return None;
        }
        if let Ok(core) = FindWindowExW(Some(h), None, w!("Windows.UI.Core.CoreWindow"), None) {
            if !core.0.is_null() {
                h = core;
            }
        }
        Some(h)
    }
}

/// Active keyboard layout of `target` (or the foreground window if `target` is 0).
pub fn current(target: isize) -> Option<InputLang> {
    unsafe {
        let mut tid = 0u32;
        if let Some(h) = focus_window(target) {
            tid = GetWindowThreadProcessId(h, None);
        }
        if tid == 0 {
            let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            if GetGUIThreadInfo(0, &mut info).is_ok() {
                let h = if !info.hwndFocus.0.is_null() { info.hwndFocus } else { info.hwndActive };
                if !h.0.is_null() {
                    tid = GetWindowThreadProcessId(h, None);
                }
            }
        }
        let hkl = GetKeyboardLayout(tid);
        if hkl.0.is_null() {
            return None;
        }
        Some(describe(hkl))
    }
}

/// Ask `target` (or the foreground window) to switch to keyboard layout `hkl`.
pub fn switch(target: isize, hkl: isize) {
    unsafe {
        let top = if target != 0 && IsWindow(Some(hwnd(target))).as_bool() { hwnd(target) } else { GetForegroundWindow() };
        if top.0.is_null() {
            return;
        }
        if let Ok(core) = FindWindowExW(Some(top), None, w!("Windows.UI.Core.CoreWindow"), None) {
            if !core.0.is_null() {
                let _ = PostMessageW(Some(core), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl));
            }
        }
        let _ = PostMessageW(Some(top), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl));
    }
}
