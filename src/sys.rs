//! The few things that need Windows itself.

use std::{io, path::Path};

/// Plays the standard notification sound.
pub fn beep() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            System::Diagnostics::Debug::MessageBeep, UI::WindowsAndMessaging::MB_ICONASTERISK,
        };
        // SAFETY: takes a plain number and has no other requirements.
        unsafe { MessageBeep(MB_ICONASTERISK) };
    }
}

/// Opens a file in the program Windows uses for it. Returns false if that failed.
#[cfg(windows)]
pub fn open_file(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    let file: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let none = std::ptr::null();
    // SAFETY: the name is null-terminated and outlives the call, and the rest may be null.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            none,
            file.as_ptr(),
            none,
            none,
            SW_SHOWNORMAL,
        )
    };
    result as usize > 32 // Smaller numbers are errors.
}

#[cfg(not(windows))]
pub fn open_file(_path: &Path) -> bool {
    false
}

/// Opens the folder of a file, with the file selected.
pub fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // Explorer needs the quotes at just this place.
        let argument = format!("/select,\"{}\"", path.display());
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(argument)
            .spawn();
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// Gives a file another name in the same folder. Never replaces another file, unlike the
/// standard library's rename.
#[cfg(windows)]
pub fn rename_file(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;

    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    // SAFETY: both names are null-terminated and outlive the call.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn rename_file(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    std::fs::rename(from, to)
}

/// Puts `new` in the place of the existing file `target` in one step. Unlike a rename, this
/// keeps the target's permissions and attributes.
#[cfg(windows)]
pub fn replace_file(target: &Path, new: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::{REPLACEFILE_IGNORE_MERGE_ERRORS, ReplaceFileW};

    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (target, new) = (wide(target), wide(new));
    // SAFETY: both names are null-terminated and outlive the call; the rest may be null.
    let ok = unsafe {
        ReplaceFileW(
            target.as_ptr(),
            new.as_ptr(),
            std::ptr::null(),
            REPLACEFILE_IGNORE_MERGE_ERRORS,
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn replace_file(target: &Path, new: &Path) -> io::Result<()> {
    std::fs::rename(new, target)
}
