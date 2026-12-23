//! Shared memory buffers. Pixels are written to the file, so that no memory has to be mapped.

use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rustix::fs::{MemfdFlags, ftruncate, memfd_create};
use rustix::io::{Errno, pwrite};
use wayland_client::QueueHandle;
use wayland_client::protocol::{wl_buffer, wl_shm};

use super::App;
use crate::paint::Image;

/// More than the compositor should ever hold at once.
const MAX_BUFFERS: usize = 3;

/// The buffers of one surface.
#[derive(Default)]
pub struct Buffers(Vec<Buffer>);

struct Buffer {
    proxy: wl_buffer::WlBuffer,
    file: OwnedFd,
    width: u32,
    height: u32,
    /// Set when the compositor releases the buffer.
    free: Arc<AtomicBool>,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.proxy.destroy();
    }
}

impl Buffers {
    /// A buffer holding `image`, or `None` while the compositor holds all of them.
    pub fn write(
        &mut self,
        image: &Image,
        shm: &wl_shm::WlShm,
        queue: &QueueHandle<App>,
    ) -> io::Result<Option<wl_buffer::WlBuffer>> {
        let size = (image.width, image.height);
        self.0
            .retain(|b| (b.width, b.height) == size || !b.free.load(Ordering::Relaxed));
        let found = self
            .0
            .iter()
            .position(|b| (b.width, b.height) == size && b.free.load(Ordering::Relaxed));
        let index = match found {
            Some(index) => index,
            None if self.0.len() < MAX_BUFFERS => {
                self.0.push(Buffer::new(image, shm, queue)?);
                self.0.len() - 1
            }
            None => return Ok(None),
        };
        let buffer = &self.0[index];
        let mut data = image.data.as_slice();
        let mut offset = 0;
        while !data.is_empty() {
            match pwrite(&buffer.file, data, offset) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(written) => {
                    data = &data[written..];
                    offset += written as u64;
                }
                Err(Errno::INTR) => {}
                Err(e) => return Err(e.into()),
            }
        }
        buffer.free.store(false, Ordering::Relaxed);
        Ok(Some(buffer.proxy.clone()))
    }
}

impl Buffer {
    fn new(image: &Image, shm: &wl_shm::WlShm, queue: &QueueHandle<App>) -> io::Result<Self> {
        let too_big = |_| io::Error::other("buffer too large");
        let width = i32::try_from(image.width).map_err(too_big)?;
        let height = i32::try_from(image.height).map_err(too_big)?;
        let length = i32::try_from(image.data.len()).map_err(too_big)?;
        let file = memfd_create("specbar", MemfdFlags::CLOEXEC)?;
        ftruncate(&file, image.data.len() as u64)?;
        let free = Arc::new(AtomicBool::new(true));
        let pool = shm.create_pool(file.as_fd(), length, queue, ());
        let proxy = pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Argb8888,
            queue,
            Arc::clone(&free),
        );
        pool.destroy();
        Ok(Self {
            proxy,
            file,
            width: image.width,
            height: image.height,
            free,
        })
    }
}
