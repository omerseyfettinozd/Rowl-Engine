use std::fs::File;
use std::io;

/// Read access at any offset, shareable between threads.
pub trait RandomRead: Send + Sync {
    /// The total length in bytes.
    fn len(&self) -> u64;

    /// Fills `buf` completely from `offset`, or fails.
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()>;

    /// Whether there are no bytes at all.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl RandomRead for Box<dyn RandomRead> {
    fn len(&self) -> u64 {
        (**self).len()
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        (**self).read_at(offset, buf)
    }
}

/// Several may read one source.
impl<R: RandomRead + ?Sized> RandomRead for std::sync::Arc<R> {
    fn len(&self) -> u64 {
        (**self).len()
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        (**self).read_at(offset, buf)
    }
}

impl RandomRead for Vec<u8> {
    fn len(&self) -> u64 {
        self.as_slice().len() as u64
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let part = usize::try_from(offset)
            .ok()
            .and_then(|start| self.get(start..start.checked_add(buf.len())?))
            .ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))?;
        buf.copy_from_slice(part);
        Ok(())
    }
}

/// An open file read by offset; its length is the one it had when opened.
#[derive(Debug)]
pub struct FileSource {
    #[cfg(any(unix, windows))]
    file: File,
    // Without positional reads the shared cursor needs a lock.
    #[cfg(not(any(unix, windows)))]
    file: std::sync::Mutex<File>,
    start: u64,
    len: u64,
}

impl FileSource {
    pub(crate) fn new(file: File, len: u64) -> Self {
        Self::part(file, 0, len)
    }

    /// A whole file, wherever it is: one that the player chose.
    pub fn open(path: &std::path::Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Self::new(file, len))
    }

    /// A file inside of another one, such as a game inside of the program of a phone.
    pub fn part(file: File, start: u64, len: u64) -> Self {
        #[cfg(not(any(unix, windows)))]
        let file = std::sync::Mutex::new(file);
        Self { file, start, len }
    }

    /// The place in the whole file, if the bytes belong to this part.
    fn place(&self, offset: u64, bytes: usize) -> io::Result<u64> {
        let end = offset.checked_add(bytes as u64);
        let place = self.start.checked_add(offset);
        place
            .filter(|_| end.is_some_and(|end| end <= self.len))
            .ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }
}

impl RandomRead for FileSource {
    fn len(&self) -> u64 {
        self.len
    }

    #[cfg(unix)]
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(&self.file, buf, self.place(offset, buf.len())?)
    }

    #[cfg(windows)]
    fn read_at(&self, mut offset: u64, mut buf: &mut [u8]) -> io::Result<()> {
        use std::os::windows::fs::FileExt;
        offset = self.place(offset, buf.len())?;
        // Every call passes its own offset, so the moving cursor does not matter.
        while !buf.is_empty() {
            match self.file.seek_read(buf, offset) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(read) => {
                    buf = &mut buf[read..];
                    offset += read as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    #[cfg(not(any(unix, windows)))]
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        use std::io::{Read, Seek, SeekFrom};
        let offset = self.place(offset, buf.len())?;
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(buf)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_file_ends_where_it_ends() {
        let name = format!("rowl-part-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, b"0123456789").unwrap();
        let part = FileSource::part(File::open(&path).unwrap(), 3, 4);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(part.len(), 4);
        let read = |offset, bytes| {
            let mut buf = vec![0; bytes];
            part.read_at(offset, &mut buf).map(|()| buf).ok()
        };
        assert_eq!(read(0, 4), Some(b"3456".to_vec()));
        assert_eq!(read(2, 2), Some(b"56".to_vec()));
        assert_eq!(read(2, 3), None);
        assert_eq!(read(u64::MAX, 1), None);
        assert_eq!(read(4, 0), Some(Vec::new()));
    }
}
