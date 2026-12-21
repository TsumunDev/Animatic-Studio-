#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

use std::{env, io, process::Command};

fn main() -> io::Result<()> {
    let own = env::current_exe()?.canonicalize()?;
    let root = own.parent().ok_or(io::ErrorKind::NotFound)?;
    let directory = root.join("releases").join(env!("GX_RELEASE")).join("bin");
    let app = directory.join("animatic-studio-native.exe");
    if app.canonicalize()? != app || !app.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let status = Command::new(app).args(env::args_os().skip(1)).status()?;
    std::process::exit(status.code().unwrap_or(1));
}
