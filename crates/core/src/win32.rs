//! Small safe wrappers over the Win32 calls shared across the app.

use std::{
    ffi::{OsStr, OsString},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        process::CommandExt,
    },
    path::PathBuf,
    process::Command,
    ptr,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0},
    System::{
        SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW},
        Registry::{RegGetValueW, HKEY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ},
        Threading::{
            OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject, CREATE_NO_WINDOW,
            PROCESS_ACCESS_RIGHTS,
        },
    },
};

/// A NUL-terminated UTF-16 copy of `text`, for Win32 string parameters.
pub fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(Some(0)).collect()
}

/// `operation` followed by the calling thread's last Win32 error.
pub fn last_error(operation: &str) -> String {
    format!("{operation}: {}", std::io::Error::last_os_error())
}

/// Starts `command` without flashing a console window.
pub fn hide_console(command: &mut Command) -> &mut Command {
    command.creation_flags(CREATE_NO_WINDOW)
}

/// Windows' system folder, usually `C:\Windows\System32`.
pub fn system_folder() -> PathBuf {
    folder(GetSystemDirectoryW)
}

/// Windows' own folder, usually `C:\Windows`.
pub fn windows_folder() -> PathBuf {
    folder(GetWindowsDirectoryW)
}

fn folder(read: unsafe extern "system" fn(*mut u16, u32) -> u32) -> PathBuf {
    let mut buffer = [0u16; 260];
    // SAFETY: both functions write at most the given number of UTF-16 units.
    let length = unsafe { read(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    PathBuf::from(OsString::from_wide(&buffer[..length.min(buffer.len())]))
}

/// A kernel handle that is closed when dropped.
pub struct OwnedHandle(HANDLE);

impl OwnedHandle {
    /// Takes ownership of `raw`, or returns `None` for a null or invalid handle.
    pub fn new(raw: HANDLE) -> Option<Self> {
        (!raw.is_null() && raw != INVALID_HANDLE_VALUE).then_some(Self(raw))
    }

    /// Opens process `pid`. After `None`, [`last_error`] still tells why.
    pub fn process(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Option<Self> {
        // SAFETY: a plain open; the handle is closed on drop.
        Self::new(unsafe { OpenProcess(access, 0, pid) })
    }

    /// Waits until the handle is signaled, as a process is once it ended.
    /// Returns whether that happened within `timeout`.
    pub fn wait(&self, timeout: Duration) -> bool {
        // SAFETY: the handle is open.
        unsafe { WaitForSingleObject(self.0, timeout.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    pub fn raw(&self) -> HANDLE {
        self.0
    }

    /// The full path of the process this handle refers to.
    pub fn image_path(&self) -> Option<PathBuf> {
        let mut buffer = vec![0u16; 32768];
        let mut length = buffer.len() as u32;
        // SAFETY: the handle is open, and `length` is the buffer's capacity.
        if unsafe { QueryFullProcessImageNameW(self.0, 0, buffer.as_mut_ptr(), &mut length) } == 0 {
            return None;
        }
        Some(PathBuf::from(OsString::from_wide(
            &buffer[..length as usize],
        )))
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle is valid and owned exclusively by this value.
        unsafe { CloseHandle(self.0) };
    }
}

/// Reads single values from the Windows registry.
pub struct Registry;

impl Registry {
    /// A `REG_SZ` value; `flags` may add options such as `RRF_SUBKEY_WOW6432KEY`.
    pub fn string(root: HKEY, key: &str, value: &str, flags: u32) -> Option<String> {
        let mut buffer = [0u16; 2048];
        let mut size = std::mem::size_of_val(&buffer) as u32;
        // SAFETY: the strings are NUL-terminated and `size` is the buffer's byte length.
        let result = unsafe {
            RegGetValueW(
                root,
                wide(key).as_ptr(),
                wide(value).as_ptr(),
                RRF_RT_REG_SZ | flags,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if result != 0 {
            return None;
        }
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    /// A `REG_DWORD` value.
    pub fn dword(root: HKEY, key: &str, value: &str) -> Option<u32> {
        let mut data = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: the strings are NUL-terminated and `data` holds exactly one DWORD.
        let result = unsafe {
            RegGetValueW(
                root,
                wide(key).as_ptr(),
                wide(value).as_ptr(),
                RRF_RT_REG_DWORD,
                ptr::null_mut(),
                (&mut data as *mut u32).cast(),
                &mut size,
            )
        };
        (result == 0).then_some(data)
    }
}
