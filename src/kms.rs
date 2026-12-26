//! Single-output KMS driver for the x86-64 Live guest, with an XRGB8888 scanout.
use std::{
    fs::{File, OpenOptions},
    os::fd::AsRawFd,
    ptr,
};
#[repr(C)]
struct Resources {
    nfb: i32,
    fb: *mut u32,
    ncrtc: i32,
    crtcs: *mut u32,
    nconn: i32,
    connectors: *mut u32,
}
#[repr(C)]
struct Connector {
    id: u32,
    enc: u32,
    kind: u32,
    idx: u32,
    connected: i32,
    mmw: u32,
    mmh: u32,
    sub: u32,
    count: i32,
    modes: *mut Mode,
}
#[repr(C)]
#[derive(Copy, Clone)]
struct Mode {
    clock: u32,
    h: [u16; 5],
    v: [u16; 5],
    refresh: u32,
    flags: u32,
    kind: u32,
    name: [u8; 32],
}
#[link(name = "libdrm.so.2", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn drmModeGetResources(fd: i32) -> *mut Resources;
    fn drmModeGetConnector(fd: i32, id: u32) -> *mut Connector;
    fn drmModeFreeResources(p: *mut Resources);
    fn drmModeFreeConnector(p: *mut Connector);
    fn drmModeCreateDumbBuffer(
        fd: i32,
        w: u32,
        h: u32,
        bpp: u32,
        flags: u32,
        handle: *mut u32,
        pitch: *mut u32,
        size: *mut u64,
    ) -> i32;
    fn drmModeMapDumbBuffer(fd: i32, handle: u32, offset: *mut u64) -> i32;
    fn drmModeAddFB(fd: i32, w: u32, h: u32, depth: u8, bpp: u8, pitch: u32, handle: u32, fb: *mut u32) -> i32;
    fn drmModeSetCrtc(fd: i32, crtc: u32, fb: u32, x: u32, y: u32, conn: *mut u32, n: i32, mode: *mut Mode)
        -> i32;
    fn drmModeDirtyFB(fd: i32, fb: u32, clips: *mut u8, n: u32) -> i32;
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: u64) -> *mut u8;
    fn munmap(addr: *mut u8, len: usize) -> i32;
}
pub struct Display {
    card: File,
    fb: u32,
    ptr: *mut u8,
    pitch: usize,
    size: usize,
    pub width: usize,
    pub height: usize,
}
impl Display {
    pub fn open() -> Self {
        for i in 0..8 {
            if let Ok(card) = OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!("/dev/dri/card{i}"))
            {
                if let Some(d) = unsafe { Self::setup(card) } {
                    println!("Ween KMS {i}: {}x{}", d.width, d.height);
                    return d;
                }
                eprintln!("KMS {i}: {}", std::io::Error::last_os_error());
            }
        }
        panic!("No compatible KMS display. Use QEMU Standard VGA.");
    }
    // libdrm owns the resources and connector arrays until the matching free call.
    unsafe fn setup(card: File) -> Option<Self> {
        let fd = card.as_raw_fd();
        let r = drmModeGetResources(fd);
        if r.is_null() {
            return None;
        }
        let mut selection = None;
        if (*r).ncrtc > 0 {
            for i in 0..(*r).nconn as usize {
                let c = drmModeGetConnector(fd, *(*r).connectors.add(i));
                if c.is_null() {
                    continue;
                }
                if (*c).connected != 2 && (*c).count > 0 {
                    let modes = std::slice::from_raw_parts((*c).modes, (*c).count as usize);
                    if let Some(&m) = modes
                        .iter()
                        .filter(|m| m.h[0] >= 640 && m.v[0] >= 480)
                        .min_by_key(|m| m.h[0].abs_diff(1280) as u32 + m.v[0].abs_diff(720) as u32)
                    {
                        selection = Some((*(*r).crtcs, (*c).id, m));
                    }
                }
                drmModeFreeConnector(c);
                if selection.is_some() {
                    break;
                }
            }
        }
        drmModeFreeResources(r);
        let (crtc, mut connector, mut mode) = selection?;
        let (w, h) = (mode.h[0] as u32, mode.v[0] as u32);
        let (mut handle, mut pitch, mut size, mut fb, mut offset) = (0, 0, 0, 0, 0);
        if drmModeCreateDumbBuffer(fd, w, h, 32, 0, &mut handle, &mut pitch, &mut size) != 0
            || pitch < w * 4
            || size < u64::from(h) * u64::from(pitch)
            || drmModeAddFB(fd, w, h, 24, 32, pitch, handle, &mut fb) != 0
            || drmModeMapDumbBuffer(fd, handle, &mut offset) != 0
            || drmModeSetCrtc(fd, crtc, fb, 0, 0, &mut connector, 1, &mut mode) != 0
        {
            return None;
        }
        let ptr = mmap(ptr::null_mut(), size as usize, 3, 1, fd, offset);
        if ptr as isize == -1 || ptr.is_null() {
            return None;
        }
        Some(Self {
            card,
            fb,
            ptr,
            pitch: pitch as usize,
            size: size as usize,
            width: w as usize,
            height: h as usize,
        })
    }
    pub fn present(&mut self, bytes: &[u8]) {
        let n = self.width * 4;
        assert_eq!(bytes.len(), self.height * n);
        unsafe {
            for (i, row) in bytes.chunks_exact(n).enumerate() {
                ptr::copy_nonoverlapping(row.as_ptr(), self.ptr.add(self.pitch * i), n);
            }
            drmModeDirtyFB(self.card.as_raw_fd(), self.fb, ptr::null_mut(), 0);
        }
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        unsafe {
            munmap(self.ptr, self.size);
        }
    }
}
