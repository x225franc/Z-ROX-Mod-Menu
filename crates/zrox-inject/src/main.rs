//! Z-ROX: links the trainer into the game while it runs, under whatever VIctory build started it.
//!
//! The patcher links the trainer into a copy of the game file; this does the same link in the
//! running game's memory instead. Nothing on disk changes. (The work is in the library.)

#[cfg(not(windows))]
fn main() {
    eprintln!("Z-ROX runs on Windows only");
}

#[cfg(windows)]
fn main() {
    let code = match zrox_inject::win::run() {
        Ok(msg) => {
            println!("\n{msg}");
            0
        }
        Err(e) => {
            println!("\nZ-ROX: {e}");
            1
        }
    };
    println!("\n(this window closes in 10 seconds)");
    std::thread::sleep(std::time::Duration::from_secs(10));
    std::process::exit(code);
}
