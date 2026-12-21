use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(super) fn program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.into()
    };
    std::env::split_paths(&path)
        .filter(|root| root.is_absolute() && crate::stage::local_resource_path(root))
        .map(|root| root.join(&name))
        .find(|path| path.is_file())
}

pub(super) fn capture(
    mut command: Command,
    limit: usize,
    timeout: Duration,
) -> Result<Vec<u8>, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Outil local indisponible.")?;
    let stream = child.stdout.take().expect("piped stdout");
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stream
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let bytes = reader
                    .join()
                    .map_err(|_| "Lecture interrompue.")?
                    .map_err(|_| "Lecture impossible.")?;
                return if status.success() && bytes.len() <= limit {
                    Ok(bytes)
                } else {
                    Err("Le fichier ne peut pas être lu par l’outil local.".into())
                };
            }
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(12)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("L’outil local n’a pas répondu à temps.".into());
            }
        }
    }
}
