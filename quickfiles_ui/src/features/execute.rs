use std::path::Path;

/// Splits `command` on whitespace before replacing the placeholders, so paths
/// with spaces stay one argument.
pub fn run_command(command: &str, folder: &Path, file: Option<&Path>) -> std::io::Result<()> {
    let folder = folder.to_string_lossy();
    let file = file.map(|file| file.to_string_lossy());
    let mut args = Vec::new();
    for word in command.split_whitespace() {
        if word.contains("${file}") && file.is_none() {
            return Err(std::io::Error::other("no current item for ${file}"));
        }
        let word = word.replace("${folder}", &folder);
        args.push(match &file {
            Some(file) => word.replace("${file}", file),
            None => word,
        });
    }
    let Some((program, args)) = args.split_first() else {
        return Err(std::io::Error::other("empty command"));
    };
    let mut command = std::process::Command::new(program);
    command.args(args).current_dir(folder.as_ref());
    command.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Out of quickfiles' group, so Ctrl+C and the terminal hangup do not reach it
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    let mut child = command.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}
