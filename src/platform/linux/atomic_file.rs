use std::fs;
use std::fs::File;
use std::io;
use std::path::Path;

/// Atomically replace `destination` with a fully written file from the same directory.
pub(crate) fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    fs::rename(source, destination)?;
    sync_parent(destination)
}

/// Atomically publish a fully written file, failing if `destination` already exists.
pub(crate) fn publish_new(source: &Path, destination: &Path) -> io::Result<()> {
    fs::hard_link(source, destination)?;
    fs::remove_file(source)?;
    sync_parent(destination)
}

/// Make the directory entry durable, as the Windows write-through rename does.
fn sync_parent(path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    File::open(parent)?.sync_all()
}
