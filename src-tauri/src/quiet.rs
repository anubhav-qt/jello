// Starts the other programs Jello uses (Node, curl, tar, FFmpeg) without a
// console window. A built Jello on Windows has no console of its own, so
// Windows would open a black one for each program it starts, and keep the
// agent's open for as long as it runs.

use std::ffi::OsStr;
use std::process::Command;

// CREATE_NO_WINDOW, from the Windows API.
#[cfg(windows)]
const NO_WINDOW: u32 = 0x0800_0000;

// A command for `program` that shows no window of its own.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(NO_WINDOW);
    }
    command
}
