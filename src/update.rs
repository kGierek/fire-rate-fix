//! Looks once, when the game starts, whether GitHub has a newer release, and tells so in
//! the game. Nothing is downloaded or sent but the question itself. `Updates = 0` in the ini
//! turns it off.

/// `1.2.3`, `v1.2` ...; `None` for what is no version.
fn version(text: &str) -> Option<[u32; 3]> {
    let text = text.trim().trim_start_matches(['v', 'V']);
    let mut parts = text.split('.');
    let mut v = [0; 3];
    for (i, v) in v.iter_mut().enumerate() {
        match parts.next() {
            Some(p) => *v = p.parse().ok()?,
            None if i > 0 => break,
            None => return None,
        }
    }
    parts.next().is_none().then_some(v)
}

/// The release's tag in GitHub's answer.
fn tag(answer: &str) -> Option<&str> {
    let rest = answer.split_once("\"tag_name\"")?.1.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    rest.split_once('"').map(|t| t.0).filter(|t| t.len() < 32)
}

/// The tag in the answer, if that is newer than `mine`.
fn newer(answer: &str, mine: &str) -> Result<Option<String>, &'static str> {
    let tag = tag(answer).ok_or("no release in the answer")?;
    let (new, old) = (version(tag).ok_or("the release has no version for a name")?, version(mine).ok_or("no version of its own")?);
    Ok((new > old).then(|| tag.trim_start_matches(['v', 'V']).to_owned()))
}

#[cfg(windows)]
pub use web::{Notice, start};

#[cfg(windows)]
mod web {
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering::*};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{CloseHandle, FreeLibrary, GetLastError, HMODULE};
    use windows_sys::Win32::Networking::WinHttp::*;
    use windows_sys::Win32::System::LibraryLoader::{FreeLibraryAndExitThread, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GetModuleHandleExW};
    use windows_sys::Win32::System::Threading::CreateThread;

    use crate::say;
    use crate::vh::Api;

    /// The build to see the message with says that it is an old version, and asks for the
    /// releases of Enhanced Triggers: there are some.
    #[cfg(feature = "update-test")]
    const MINE: &str = "0.0.1";
    #[cfg(not(feature = "update-test"))]
    const MINE: &str = env!("CARGO_PKG_VERSION");
    const PATH: &str = if cfg!(feature = "update-test") { "/repos/kGierek/enhanced-triggers/releases/latest" } else { "/repos/kGierek/fire-rate-fix/releases/latest" };
    /// `local`: for test/run.sh, a server of its own.
    const HOST: (&str, u16, bool) = if cfg!(feature = "local") { ("127.0.0.1", 8765, false) } else { ("api.github.com", 443, true) };

    static RUNS: AtomicBool = AtomicBool::new(false);
    static FOUND: Mutex<Option<String>> = Mutex::new(None);

    /// The message starts so long after there is a player, and is there so long; the last of
    /// that it fades.
    const AFTER: Duration = Duration::from_secs(8);
    const SHOWN: Duration = Duration::from_millis(6500);
    const FADES: f32 = 0.4;
    /// His mods have a row each, so that their messages are not over each other: Fire Rate
    /// Fix 0 (the lowest), Enhanced Triggers 1, Dynamic Weather & Seasons 2.
    const ROW: u8 = 0;

    /// The message in the game, also where the mod does not run: after an update of the
    /// game a newer version is what he needs.
    #[derive(Default)]
    pub enum Notice {
        #[default]
        Loads,
        Waits(Instant),
        Shown(Instant, String),
        Done,
    }

    impl Notice {
        pub fn frame(&mut self, api: &Api) {
            match self {
                Self::Loads if RAN.load(Acquire) => {
                    if FOUND.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
                        *self = Self::Done;
                    } else if api.player() {
                        *self = Self::Waits(Instant::now());
                    }
                }
                Self::Waits(since) if since.elapsed() >= AFTER && api.in_view() => {
                    let new = FOUND.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
                    say!("update: told in the game");
                    *self = Self::Shown(Instant::now(), format!("Fire Rate Fix {new} is out. You have {MINE}."));
                }
                Self::Shown(since, text) => match SHOWN.checked_sub(since.elapsed()) {
                    Some(left) => api.toast(text, ROW, left.as_secs_f32() / FADES),
                    None => *self = Self::Done,
                },
                _ => {}
            }
        }
    }

    /// GitHub has answered, or will not.
    static RAN: AtomicBool = AtomicBool::new(false);

    /// Asks in a thread of its own, which keeps this module loaded until it is done.
    pub fn start() {
        if RUNS.swap(true, AcqRel) {
            return;
        }
        let mut module: HMODULE = std::ptr::null_mut();
        // SAFETY: an address in this module; the thread gives the reference back.
        unsafe {
            if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, start as *const () as *const u16, &mut module) == 0 {
                return RUNS.store(false, Release);
            }
            let thread = CreateThread(std::ptr::null(), 0, Some(run), module, 0, std::ptr::null_mut());
            if thread.is_null() {
                FreeLibrary(module);
                return RUNS.store(false, Release);
            }
            CloseHandle(thread);
        }
    }

    unsafe extern "system" fn run(module: *mut c_void) -> u32 {
        let _ = std::panic::catch_unwind(|| match ask().and_then(|a| super::newer(&a, MINE).map_err(str::to_owned)) {
            Ok(Some(new)) => {
                say!("update: {new} is out, this is {MINE}");
                *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
            }
            Ok(None) => say!("update: {MINE} is the newest version"),
            Err(e) => say!("update: not known ({e})"),
        });
        RAN.store(true, Release);
        RUNS.store(false, Release);
        // SAFETY: the reference `start` took; nothing of this module runs here after it.
        unsafe { FreeLibraryAndExitThread(module, 0) }
    }

    /// Closed when it goes.
    struct Handle(*mut c_void);
    impl Handle {
        fn new(h: *mut c_void) -> Result<Self, String> {
            // SAFETY: a plain call.
            if h.is_null() { Err(format!("error {}", unsafe { GetLastError() })) } else { Ok(Self(h)) }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: a handle of WinHTTP that is open.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn ask() -> Result<String, String> {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let done = |ok: i32| if ok != 0 { Ok(()) } else { Err(format!("error {}", unsafe { GetLastError() })) };
        let (host, port, secure) = HOST;
        // SAFETY: strings that end in 0 and live through the calls, handles that are open,
        // and buffers with their lengths.
        unsafe {
            let agent = w(concat!("FireRateFix/", env!("CARGO_PKG_VERSION")));
            let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, std::ptr::null(), std::ptr::null(), 0))?;
            done(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000))?;
            // Not in those: how long the answer may take to begin, 90 s otherwise.
            let head = 5000u32;
            done(WinHttpSetOption(session.0, WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, (&raw const head).cast(), 4))?;
            let connection = Handle::new(WinHttpConnect(session.0, w(host).as_ptr(), port, 0))?;
            let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 };
            let request = Handle::new(WinHttpOpenRequest(connection.0, w("GET").as_ptr(), w(PATH).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), flags))?;
            done(WinHttpSendRequest(request.0, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0))?;
            done(WinHttpReceiveResponse(request.0, std::ptr::null_mut()))?;
            let (mut status, mut len) = (0u32, 4u32);
            done(WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, std::ptr::null(), (&raw mut status).cast(), &mut len, std::ptr::null_mut()))?;
            if status != 200 {
                return Err(format!("GitHub answers {status}"));
            }
            let (mut all, mut some) = (Vec::new(), [0u8; 4096]);
            while all.len() < 0x10_0000 {
                let mut n = 0;
                done(WinHttpReadData(request.0, some.as_mut_ptr().cast(), some.len() as u32, &mut n))?;
                if n == 0 {
                    break;
                }
                all.extend_from_slice(&some[..n as usize]);
            }
            Ok(String::from_utf8_lossy(&all).into_owned())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!((version("0.1.2"), version("v1.10"), version("2")), (Some([0, 1, 2]), Some([1, 10, 0]), Some([2, 0, 0])));
        assert_eq!((version(""), version("beta"), version("1.2.3.4"), version("0.1.2-rc1")), (None, None, None, None));
        let answer = |t: &str| format!("{{\"url\":\"x\",\"tag_name\": \"{t}\",\"name\":\"9.9.9\"}}");
        assert_eq!(newer(&answer("0.1.10"), "0.1.9"), Ok(Some("0.1.10".into())));
        assert_eq!(newer(&answer("v0.2.0"), "0.1.9"), Ok(Some("0.2.0".into())));
        assert_eq!((newer(&answer("1.0.0"), "0.1.5"), newer(&answer("1.0"), "1.0.0")), (Ok(Some("1.0.0".into())), Ok(None)));
        assert_eq!((newer(&answer("0.1.9"), "0.1.9"), newer(&answer("0.1.8"), "0.1.9")), (Ok(None), Ok(None)));
        assert!(newer(&answer("snow"), "0.1.9").is_err() && newer("{\"message\":\"Not Found\"}", "0.1.9").is_err());
    }
}
