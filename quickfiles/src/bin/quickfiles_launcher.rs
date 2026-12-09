//! quickfiles.com, the quickfiles a terminal runs on Windows.
//!
//! quickfiles.exe is a GUI program, so opening it from Explorer or the Start menu
//! shows no console; but cmd and PowerShell don't wait for a GUI program, and the
//! folder printed on quit would come after the prompt. Typing `quickfiles` runs
//! this console program instead, since PATHEXT puts .COM before .EXE: it runs
//! quickfiles.exe, next to it, with the same arguments, the same stdin, stdout
//! and stderr, and waits for it. Ctrl+C reaches both, as they share the console.
//! The packaging renames this binary from quickfiles_launcher.exe to quickfiles.com.

#[cfg(windows)]
fn main() {
    let exe = match std::env::current_exe() {
        Ok(path) => path.with_file_name("quickfiles.exe"),
        Err(e) => {
            eprintln!("quickfiles: could not find quickfiles.exe: {e}");
            std::process::exit(1);
        }
    };
    match std::process::Command::new(&exe).args(std::env::args_os().skip(1)).status() {
        // Exit codes are 32 bits on Windows, so not ExitCode, which takes a u8
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("quickfiles: could not start {}: {e}", exe.display());
            std::process::exit(1);
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("This launcher is only for Windows: run quickfiles.");
    std::process::exit(1);
}
