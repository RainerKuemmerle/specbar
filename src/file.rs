//! Reading files that something else wrote.

use std::io::{self, Read};
use std::path::Path;

use rustix::fs::{Mode, OFlags};

/// The whole of a regular file of at most `max` bytes.
pub fn read(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let regular = |file: std::fs::Metadata| match file.is_file() {
        true => Ok(()),
        false => Err(io::Error::other("not a regular file")),
    };
    // Not a FIFO or device, which could block or never end. Looked at again once it is open, as
    // the path may lead to another by then; opening a FIFO does not wait for its writer.
    regular(std::fs::metadata(path)?)?;
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOCTTY;
    let file = std::fs::File::from(rustix::fs::open(path, flags, Mode::empty())?);
    regular(file.metadata()?)?;
    let mut data = Vec::new();
    file.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(io::Error::other(format!("larger than {max} bytes")));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_regular_files_up_to_the_limit() {
        assert!(read(Path::new("/dev/zero"), 10).is_err());
        assert!(read(Path::new("/"), 10).is_err());
        assert!(read(Path::new("Cargo.toml"), 10).is_err());
        assert!(read(Path::new("Cargo.toml"), 1 << 20).is_ok());
    }
}
