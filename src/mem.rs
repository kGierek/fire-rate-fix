//! Reading the game's memory, and the one way to write to it.

pub const PAGE: u64 = 0x1000;

/// Somewhere to read from: the running game, or a made-up one in the tests.
pub trait Memory: Sync {
    /// Copies what is at `at` into `to`; how many bytes from the start were there.
    fn copy(&self, at: u64, to: &mut [u8]) -> usize;

    fn exact<const N: usize>(&self, at: u64) -> Option<[u8; N]> {
        let mut to = [0; N];
        (self.copy(at, &mut to) == N).then_some(to)
    }
    fn u16(&self, at: u64) -> Option<u16> {
        self.exact(at).map(u16::from_le_bytes)
    }
    fn u32(&self, at: u64) -> Option<u32> {
        self.exact(at).map(u32::from_le_bytes)
    }
    fn u64(&self, at: u64) -> Option<u64> {
        self.exact(at).map(u64::from_le_bytes)
    }
    /// Up to `len` bytes: as many as there are.
    fn bytes(&self, at: u64, len: usize) -> Vec<u8> {
        let mut to = vec![0; len];
        let got = self.copy(at, &mut to);
        to.truncate(got);
        to
    }
}

/// What can be an address of something: aligned as the game aligns its objects.
pub fn pointer(value: u64) -> bool {
    (0x1_0000..0x7FFF_FFFE_0000).contains(&value) && value & 3 == 0
}

pub fn u32_in(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

pub fn u64_in(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// The running process's own memory. Windows checks the source and stops the copy where it
/// cannot be read, so a pointer that leads nowhere is an answer here and not a crash.
#[cfg(windows)]
pub struct Live;

#[cfg(windows)]
impl Memory for Live {
    fn copy(&self, at: u64, to: &mut [u8]) -> usize {
        let some = |at: u64, to: &mut [u8]| {
            let mut got = 0;
            // SAFETY: from this process's own memory into a buffer of that length.
            let ok = unsafe {
                windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory(
                    windows_sys::Win32::System::Threading::GetCurrentProcess(),
                    at as *const std::ffi::c_void,
                    to.as_mut_ptr().cast(),
                    to.len(),
                    &mut got,
                )
            };
            ok != 0 && got == to.len()
        };
        copy_pages(at, to, some)
    }
}

/// Return the readable prefix even if the request straddles an unmapped page.
pub(crate) fn copy_pages(at: u64, to: &mut [u8], some: impl Fn(u64, &mut [u8]) -> bool) -> usize {
    if !(0x1_0000..0x7FFF_FFFE_0000).contains(&at) || to.is_empty() {
        return 0;
    }
    if some(at, to) {
        return to.len();
    }
    // Not all of it is there: page by page, as far as it goes.
    let mut done = 0;
    while done < to.len() {
        let from = at + done as u64;
        let n = ((PAGE - from % PAGE) as usize).min(to.len() - done);
        if !some(from, &mut to[done..done + n]) {
            break;
        }
        done += n;
    }
    done
}

/// Four bytes in a value of the game; whether they went in. Windows refuses where nothing is.
#[cfg(windows)]
pub fn put(at: u64, value: f32) -> bool {
    let (bytes, mut n) = (value.to_le_bytes(), 0);
    // SAFETY: into this process's own memory, from a buffer of that length.
    let ok = unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory(
            windows_sys::Win32::System::Threading::GetCurrentProcess(),
            at as *const std::ffi::c_void,
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut n,
        )
    };
    ok != 0 && n == bytes.len()
}
