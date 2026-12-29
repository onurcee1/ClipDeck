/// Windows-native privacy guard, clipboard sequence fast-path, auto-paste (`SendInput`),
/// and offline WinRT OCR (`Windows.Media.Ocr.OcrEngine`).
/// Non-Windows platforms get clean no-op stubs so cross-platform CI stays lightweight.

#[derive(Debug, Clone, Default)]
pub struct ClipboardPrivacyInfo {
    pub excluded_by_format: bool,
    pub owner_exe: Option<String>,
}

pub fn is_windows_supported() -> bool {
    cfg!(target_os = "windows")
}

#[cfg(target_os = "windows")]
mod os_impl {
    use super::ClipboardPrivacyInfo;
    use std::ffi::OsString;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStringExt;
    use std::thread;
    use std::time::Duration;

    use windows::core::{w, PWSTR};
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
    use windows::Win32::Foundation::{CloseHandle, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, GetClipboardOwner, GetClipboardSequenceNumber,
        IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    };
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
        VIRTUAL_KEY, VK_CONTROL, VK_SHIFT, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow,
        ShowWindow, SW_RESTORE,
    };

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    pub fn clipboard_sequence() -> Option<u32> {
        Some(unsafe { GetClipboardSequenceNumber() })
    }

    fn window_pid(hwnd: HWND) -> u32 {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        pid
    }

    fn exe_name_for_pid(pid: u32) -> Option<String> {
        if pid == 0 {
            return None;
        }
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = vec![0u16; 1024];
            let mut size = buf.len() as u32;
            let res = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_FORMAT(0),
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            );
            let _ = CloseHandle(handle);
            res.ok()?;
            let path = OsString::from_wide(&buf[..size as usize])
                .to_string_lossy()
                .into_owned();
            path.rsplit(['\\', '/']).next().map(String::from)
        }
    }

    pub fn inspect_clipboard_privacy() -> ClipboardPrivacyInfo {
        let mut info = ClipboardPrivacyInfo::default();
        let my_pid = unsafe { GetCurrentProcessId() };
        let mut candidate_hwnd: Option<HWND> = None;

        unsafe {
            let fmt_exclude =
                RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
            if fmt_exclude != 0 && IsClipboardFormatAvailable(fmt_exclude).is_ok() {
                info.excluded_by_format = true;
            }

            let fmt_history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
            if OpenClipboard(None).is_ok() {
                let _guard = ClipboardGuard;

                if !info.excluded_by_format
                    && fmt_history != 0
                    && IsClipboardFormatAvailable(fmt_history).is_ok()
                {
                    if let Ok(handle) = GetClipboardData(fmt_history) {
                        let hmem = HGLOBAL(handle.0);
                        let sz = GlobalSize(hmem);
                        if sz >= 4 {
                            let ptr = GlobalLock(hmem);
                            if !ptr.is_null() {
                                let allow = std::ptr::read_unaligned(ptr as *const u32);
                                let _ = GlobalUnlock(hmem);
                                if allow == 0 {
                                    info.excluded_by_format = true;
                                }
                            }
                        }
                    }
                }

                if let Ok(owner) = GetClipboardOwner() {
                    if !owner.0.is_null() {
                        candidate_hwnd = Some(owner);
                    }
                }
            }
        }

        if let Some(hwnd) = candidate_hwnd {
            let pid = window_pid(hwnd);
            if pid != 0 && pid != my_pid {
                info.owner_exe = exe_name_for_pid(pid);
            }
        }

        if info.owner_exe.is_none() {
            let fg = unsafe { GetForegroundWindow() };
            if !fg.0.is_null() {
                let pid = window_pid(fg);
                if pid != 0 && pid != my_pid {
                    info.owner_exe = exe_name_for_pid(pid);
                }
            }
        }

        info
    }

    pub struct ForegroundTracker {
        last_external_hwnd: Option<isize>,
    }

    impl ForegroundTracker {
        pub fn new() -> Self {
            Self {
                last_external_hwnd: None,
            }
        }

        pub fn update(&mut self) {
            unsafe {
                let fg = GetForegroundWindow();
                if fg.0.is_null() {
                    return;
                }
                let pid = window_pid(fg);
                let my_pid = GetCurrentProcessId();
                if pid != 0 && pid != my_pid {
                    self.last_external_hwnd = Some(fg.0 as isize);
                }
            }
        }

        pub fn has_target(&self) -> bool {
            let Some(raw) = self.last_external_hwnd else {
                return false;
            };
            unsafe { IsWindow(Some(HWND(raw as *mut _))).as_bool() }
        }

        pub fn paste_to_last(&self, release_shift: bool) -> bool {
            let Some(raw) = self.last_external_hwnd else {
                return false;
            };
            let is_valid = unsafe { IsWindow(Some(HWND(raw as *mut _))).as_bool() };
            if !is_valid {
                return false;
            }

            thread::spawn(move || {
                thread::sleep(Duration::from_millis(95));
                let hwnd = HWND(raw as *mut _);
                unsafe {
                    if !IsWindow(Some(hwnd)).as_bool() {
                        return;
                    }
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(hwnd);
                }
                thread::sleep(Duration::from_millis(55));

                let mut seq: Vec<INPUT> = Vec::with_capacity(5);
                if release_shift {
                    seq.push(key_input(VK_SHIFT, true));
                }
                seq.push(key_input(VK_CONTROL, false));
                seq.push(key_input(VK_V, false));
                seq.push(key_input(VK_V, true));
                seq.push(key_input(VK_CONTROL, true));
                unsafe {
                    let _ = SendInput(&seq, size_of::<INPUT>() as i32);
                }
            });
            true
        }
    }

    fn key_input(vk: VIRTUAL_KEY, key_up: bool) -> INPUT {
        let dw_flags = if key_up {
            KEYEVENTF_KEYUP
        } else {
            KEYBD_EVENT_FLAGS(0)
        };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: dw_flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    pub fn run_ocr_on_png(bytes: &[u8]) -> Result<String, String> {
        // Ensure WinRT MTA is initialized on this worker thread (S_FALSE / RPC_E_CHANGED_MODE are harmless)
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }

        let stream = InMemoryRandomAccessStream::new().map_err(|e| e.to_string())?;
        let out_stream = stream.GetOutputStreamAt(0).map_err(|e| e.to_string())?;
        let writer = DataWriter::CreateDataWriter(&out_stream).map_err(|e| e.to_string())?;
        writer.WriteBytes(bytes).map_err(|e| e.to_string())?;
        writer
            .StoreAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        writer
            .FlushAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let _ = writer.DetachStream();
        stream.Seek(0).map_err(|e| e.to_string())?;

        let decoder = BitmapDecoder::CreateAsync(&stream)
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;
        let bitmap = decoder
            .GetSoftwareBitmapAsync()
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;

        let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| {
            "No Windows OCR language pack installed. Add a language in Windows Settings → Time & Language.".to_string()
        })?;
        let result = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| e.to_string())?
            .join()
            .map_err(|e| e.to_string())?;

        let lines = result.Lines().map_err(|e| e.to_string())?;
        let count = lines.Size().map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            let line = lines.GetAt(i).map_err(|e| e.to_string())?;
            let txt = line.Text().map_err(|e| e.to_string())?.to_string();
            if !txt.trim().is_empty() {
                out.push(txt);
            }
        }
        Ok(out.join("\n"))
    }
}

#[cfg(not(target_os = "windows"))]
mod os_impl {
    use super::ClipboardPrivacyInfo;

    pub fn clipboard_sequence() -> Option<u32> {
        None
    }

    pub fn inspect_clipboard_privacy() -> ClipboardPrivacyInfo {
        ClipboardPrivacyInfo::default()
    }

    pub struct ForegroundTracker;

    impl ForegroundTracker {
        pub fn new() -> Self {
            Self
        }

        pub fn update(&mut self) {}

        pub fn has_target(&self) -> bool {
            false
        }

        pub fn paste_to_last(&self, _release_shift: bool) -> bool {
            false
        }
    }

    pub fn run_ocr_on_png(_bytes: &[u8]) -> Result<String, String> {
        Err("Local OCR is currently supported on Windows 10/11 only.".to_string())
    }
}

pub use os_impl::{
    clipboard_sequence, inspect_clipboard_privacy, run_ocr_on_png, ForegroundTracker,
};
