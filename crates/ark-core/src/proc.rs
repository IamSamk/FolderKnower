//! Child processes without a console window.
//!
//! On Windows a program started from a window app opens a console for a moment unless it
//! is created with `CREATE_NO_WINDOW`. Every process the app starts goes through `quiet`
//! (Git, `rundll32`, `docker`, `taskkill`, the model server), so nothing flashes.

use std::process::Command;

/// Windows `CREATE_NO_WINDOW`.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Make `cmd` start without a console window. Does nothing off Windows.
pub fn quiet(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// A new command that starts without a console window.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    quiet(&mut c);
    c
}

#[cfg(test)]
mod tests {
    #[test]
    fn quiet_command_still_runs() {
        let out = super::command("git").arg("--version").output().unwrap();
        assert!(out.status.success());
    }
}
