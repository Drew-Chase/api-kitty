use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};

use super::{Rewritable, rewrite};

struct FullDisk {
    contents: Cursor<Vec<u8>>,
    capacity: usize,
    writes_before_breaking: usize,
}

impl FullDisk {
    fn holding(text: &str, capacity: usize) -> Self {
        Self {
            contents: Cursor::new(text.as_bytes().to_vec()),
            capacity,
            writes_before_breaking: usize::MAX,
        }
    }
}

impl Read for FullDisk {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.contents.read(buffer)
    }
}

impl Write for FullDisk {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let room = self.capacity.saturating_sub(self.contents.position() as usize);
        if room == 0 || self.writes_before_breaking == 0 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        self.writes_before_breaking -= 1;
        self.contents.write(&bytes[..bytes.len().min(room)])
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for FullDisk {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.contents.seek(position)
    }
}

impl Rewritable for FullDisk {
    fn resize(&mut self, length: u64) -> io::Result<()> {
        self.contents.get_mut().resize(length as usize, 0);
        Ok(())
    }

    fn sync(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn shorter_and_longer_contents_replace_the_old_ones() {
    for text in ["new", "something much longer"] {
        let mut file = FullDisk::holding("original", 100);
        rewrite(&mut file, text.as_bytes()).unwrap();
        assert_eq!(file.contents.into_inner(), text.as_bytes());
    }
}

#[test]
fn a_failed_write_puts_the_old_contents_back() {
    let mut file = FullDisk::holding("original", 10);
    let error = rewrite(&mut file, b"too long to fit on this disk").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::StorageFull);
    assert_eq!(file.contents.into_inner(), b"original");
}

#[test]
fn a_failed_restore_says_to_save_a_copy() {
    let mut file = FullDisk::holding("original", 10);
    file.writes_before_breaking = 1;
    let error = rewrite(&mut file, b"too long to fit on this disk").unwrap_err();
    assert!(error.to_string().contains("Save a copy"));
}
