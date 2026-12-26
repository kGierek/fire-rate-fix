//! Native PengVIn entry point. The game logic is shared with the ViceHook plugin.
use pengvin_mod::{Host, LogLevel, NativeMod};
use std::cell::Cell;
use std::path::Path;
use std::sync::Mutex;

#[path = "../src/fix.rs"]
mod fix;
#[path = "../src/mem.rs"]
mod memory;
#[path = "../src/pace.rs"]
pub mod pace;
#[path = "../src/settings.rs"]
pub mod settings;
#[path = "../src/title.rs"]
pub mod title;

// Scope the existing free functions to the calling instance and frame. A host
// handle must never survive a plugin unload, including when a frame unwinds.
thread_local! {
    static CURRENT: Cell<Option<Host>> = const { Cell::new(None) };
}

struct Frame(Option<Host>);

impl Drop for Frame {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

macro_rules! say {
    ($($arg:tt)*) => {
        if let Some(host) = $crate::CURRENT.get() {
            host.log(pengvin_mod::LogLevel::Info, &format!($($arg)*));
        }
    };
}
use say;

mod mem {
    use crate::CURRENT;
    pub use crate::memory::*;

    pub struct Live;

    impl Memory for Live {
        fn copy(&self, at: u64, to: &mut [u8]) -> usize {
            let Some(host) = CURRENT.get() else { return 0 };
            copy_pages(at, to, |addr, buf| host.memory().read(addr as usize, buf))
        }
    }

    pub fn put(at: u64, value: f32) -> bool {
        let Some(host) = CURRENT.get() else {
            return false;
        };
        if !pointer(at) || !value.is_finite() {
            return false;
        }
        // SAFETY: title::state validated the current weapon and its timer this frame.
        // Write only that timer, through the host's checked memory service.
        unsafe { host.memory().write(at as usize, &value.to_le_bytes()) }
    }
}

struct Plugin {
    host: Host,
    script: Mutex<fix::Script>,
}

impl NativeMod for Plugin {
    fn init(host: Host) -> Result<Self, String> {
        if host.title_timestamp() != title::BUILD || host.title_base() == 0 {
            return Err("Fire Rate Fix requires game build 1.0.2.1".into());
        }
        if host.mod_dir().is_empty() {
            return Err("Missing mod directory".into());
        }
        let path = Path::new(host.mod_dir()).join("FireRateFix.ini");
        let ini = settings::Ini::open(Some(path));
        let script = Mutex::new(fix::Script::new(host.title_base() as u64, ini));
        host.log(LogLevel::Info, "Fire Rate Fix loaded");
        Ok(Self { host, script })
    }

    fn tick(&self, _frame: u32, _dt: f64, player_ready: bool) {
        if player_ready {
            let _scope = Frame(CURRENT.replace(Some(self.host)));
            if let Ok(mut script) = self.script.lock() {
                script.frame();
            }
        }
    }
}

pengvin_mod::declare_mod!(Plugin);

#[cfg(test)]
mod tests {
    use super::mem::{self, Memory, PAGE};

    #[test]
    fn no_access_outside_a_frame() {
        assert_eq!(mem::Live.copy(0x10000, &mut [0; 4]), 0);
        assert!(!mem::put(0x10000, 1.0));
    }

    #[test]
    fn read_stops_at_first_inaccessible_page() {
        let end = 32 * PAGE;
        let mut bytes = [0; 8];
        let n = mem::copy_pages(end - 3, &mut bytes, |addr, buf| {
            if addr + buf.len() as u64 > end {
                return false;
            }
            buf.fill(1);
            true
        });
        assert_eq!(n, 3);
        assert_eq!(bytes, [1, 1, 1, 0, 0, 0, 0, 0]);
    }
}
