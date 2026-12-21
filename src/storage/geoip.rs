//! B145. Read only the city database pages used by a small NAS when reflinks are available.
use maxminddb::Reader;
use std::{fs, path::Path};

pub(crate) type Cities = Reader<Data>;

pub(crate) enum Data {
    Owned(Vec<u8>),
    #[cfg(target_os = "linux")]
    Snapshot(memmap2::Mmap),
}

impl AsRef<[u8]> for Data {
    fn as_ref(&self) -> &[u8] {
        match self {
            Self::Owned(bytes) => bytes,
            #[cfg(target_os = "linux")]
            Self::Snapshot(map) => map,
        }
    }
}

pub(crate) fn open(path: &Path) -> anyhow::Result<Cities> {
    #[cfg(target_os = "linux")]
    if let Ok(map) = snapshot(path) {
        return Ok(Reader::from_source(Data::Snapshot(map))?);
    }
    // Read-only volumes and filesystems without reflinks keep the portable path.
    Ok(Reader::from_source(Data::Owned(fs::read(path)?))?)
}

#[cfg(target_os = "linux")]
fn snapshot(path: &Path) -> std::io::Result<memmap2::Mmap> {
    use std::os::{fd::AsRawFd, unix::fs::OpenOptionsExt};
    let parent = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let source = fs::File::open(path)?;
    let copy = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_TMPFILE | libc::O_EXCL)
        .open(parent)?;
    // SAFETY: FICLONE takes two live descriptors and no user-space pointers.
    if unsafe { libc::ioctl(copy.as_raw_fd(), libc::FICLONE, source.as_raw_fd()) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: the clone has no name, cannot be linked, and has no other handles.
    // Its only writable fd is dropped here. Edits to the original use separate blocks.
    unsafe { memmap2::Mmap::map(&copy) }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn b145_snapshot_survives_replacing_the_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("geo.mmdb");
    fs::write(&path, b"initial file").unwrap();
    let Ok(copy) = snapshot(&path) else {
        // Not every Linux test volume supports reflinks and O_TMPFILE.
        return;
    };
    fs::write(&path, b"new").unwrap();
    fs::remove_file(path).unwrap();
    assert_eq!(&copy[..], b"initial file");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
