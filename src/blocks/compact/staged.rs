//! Publish private journal files only after all bytes have reached storage.
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

struct Temporary {
    path: PathBuf,
    linked: bool,
}

impl Drop for Temporary {
    fn drop(&mut self) {
        // Never sweep a whole work folder or a name we did not create.
        if !self.linked {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub(super) struct StagedFile {
    // Rust drops fields in declaration order. Close before unlinking on Windows.
    writer: BufWriter<File>,
    temporary: Temporary,
    #[cfg(test)]
    pub(super) bytes_left: Option<usize>,
}

impl StagedFile {
    pub(super) fn create(base: &Path, capacity: usize) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = base.with_extension(format!(
            "{}-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(io::Error::other)?
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let file = File::create_new(&path)?;
        Ok(Self {
            writer: BufWriter::with_capacity(capacity, file),
            temporary: Temporary {
                path,
                linked: false,
            },
            #[cfg(test)]
            bytes_left: None,
        })
    }

    pub(super) fn publish(mut self, destination: &Path) -> io::Result<()> {
        self.writer.flush()?;
        self.writer.get_ref().sync_data()?;
        drop(self.writer);
        fs::hard_link(&self.temporary.path, destination)?;
        self.temporary.linked = true;
        fs::remove_file(&self.temporary.path)
    }
}

impl Write for StagedFile {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        #[cfg(test)]
        if let Some(left) = &mut self.bytes_left {
            if *left == 0 && !data.is_empty() {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let n = self.writer.write(&data[..data.len().min(*left)])?;
            self.writer.flush()?;
            *left -= n;
            return Ok(n);
        }
        self.writer.write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}
