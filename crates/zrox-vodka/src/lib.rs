//! Z-ROX as a native mod (`zrox.dll`): a build that loads `.dll` files from its `mods` folder
//! before the game starts loads this one. It does nothing on the loading thread; a worker thread
//! waits until the game image is in memory, then links the trainer in, like `Z-ROX.exe` does from
//! outside. Result and errors go to `zrox-mod.log` beside the process' working directory.

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{HINSTANCE, TRUE};
    type BOOL = i32;
    use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

    fn log(msg: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("zrox-mod.log") {
            let _ = writeln!(f, "{msg}");
        }
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn DllMain(_module: HINSTANCE, reason: u32, _reserved: *mut core::ffi::c_void) -> BOOL {
        if reason == DLL_PROCESS_ATTACH {
            // Nothing but starting a thread under the loader lock.
            let _ = std::thread::Builder::new().name("zrox".into()).spawn(|| {
                log("Z-ROX: waiting for the game image");
                match zrox_inject::win::run_in_process(&log) {
                    Ok(msg) => log(&format!("Z-ROX: {msg}")),
                    Err(e) => log(&format!("Z-ROX: {e}")),
                }
            });
        }
        TRUE
    }
}
