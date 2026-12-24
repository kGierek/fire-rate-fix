//! ViceHook's exports that the mod needs, looked up by name (from Enhanced
//! Triggers, GPL-3.0). VISE brings a ViceHook of its own with the same ones.

use std::ffi::{CString, c_char, c_void};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::w;

const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;

pub type Script = unsafe extern "C" fn();

pub struct Api {
    pub module: HMODULE,
    pub script_register: unsafe extern "C" fn(HMODULE, Script),
    pub script_unregister: unsafe extern "C" fn(HMODULE),
    script_wait: unsafe extern "C" fn(u32),
    draw_rect: unsafe extern "C" fn(f32, f32, f32, f32, u32),
    draw_text: unsafe extern "C" fn(*const c_char, f32, f32, f32, u32, i32),
    in_view: Option<unsafe extern "C" fn() -> i32>,
    notify: unsafe extern "C" fn(*const c_char),
    log_line: unsafe extern "C" fn(*const c_char),
    game_version: unsafe extern "C" fn() -> u32,
    hook_version: unsafe extern "C" fn() -> u32,
    game_base: unsafe extern "C" fn() -> *mut c_void,
    native: (unsafe extern "C" fn(u64), unsafe extern "C" fn() -> *const u64),
    /// Since ViceHook 0.10.0: a function to run before a reload unloads the plugin.
    pub unload_register: Option<unsafe extern "C" fn(HMODULE, unsafe extern "C" fn())>,
}

// SAFETY: plain function addresses and a module handle.
unsafe impl Send for Api {}
unsafe impl Sync for Api {}

/// Kept once found. Not found is not kept: VISE hands its ViceHook to a mod only once the
/// mod is loaded (`ViceHookOnLoad` in lib.rs), so a later look may find it.
static API: OnceLock<Api> = OnceLock::new();

/// The exports; `None` without ViceHook or with one too old.
pub fn api() -> Option<&'static Api> {
    if let Some(api) = API.get() {
        return Some(api);
    }
    let found = (|| {
        // SAFETY: plain lookups; every type below is the one in ViceHook's main.h.
        unsafe {
            let module = GetModuleHandleW(w!("ViceHook.dll"));
            if module.is_null() {
                return None;
            }
            macro_rules! get {
                ($name:literal) => {
                    std::mem::transmute(GetProcAddress(module, concat!($name, "\0").as_ptr())?)
                };
            }
            Some(Api {
                module,
                script_register: get!("scriptRegister"),
                script_unregister: get!("scriptUnregister"),
                script_wait: get!("scriptWait"),
                draw_rect: get!("drawRect"),
                draw_text: get!("drawText"),
                in_view: GetProcAddress(module, c"gameInView".as_ptr().cast()).map(|f| std::mem::transmute::<_, unsafe extern "C" fn() -> i32>(f)),
                notify: get!("showNotification"),
                log_line: get!("logLine"),
                game_version: get!("getGameVersion"),
                hook_version: get!("getHookVersion"),
                game_base: get!("getGameBase"),
                            native: (get!("nativeInit"), get!("nativeCall")),
                unload_register: GetProcAddress(module, c"unloadHandlerRegister".as_ptr().cast())
                    .map(|f| std::mem::transmute::<_, unsafe extern "C" fn(HMODULE, unsafe extern "C" fn())>(f)),
            })
        }
    })()?;
    Some(API.get_or_init(|| found))
}

fn c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// Everything below: from the script only.
impl Api {
    pub fn wait(&self) {
        unsafe { (self.script_wait)(0) }
    }
    /// A line at the bottom left as ViceHook's own notifications look, which are always there
    /// for 4.5 s. `row`: 0 the lowest; `alpha`: 0 to 1. For one frame.
    pub fn toast(&self, text: &str, row: u8, alpha: f32) {
        let y = 0.86 - 0.046 * f32::from(row);
        let faded = |rgba: u32| rgba & 0xFFFF_FF00 | ((rgba & 0xFF) as f32 * alpha.clamp(0.0, 1.0)) as u32;
        let text = c(text);
        unsafe {
            (self.draw_rect)(0.015, y, 0.30, 0.040, faded(0x0E11_18E8));
            (self.draw_rect)(0.015, y, 0.004, 0.040, faded(0xFF3E_9AFF));
            (self.draw_text)(text.as_ptr(), 0.026, y + 0.009, 0.019, faded(0xF2F2_F7FF), 0);
        }
    }
    /// The game can be seen: not while another window is over it. ViceHook may not know.
    pub fn in_view(&self) -> bool {
        self.in_view.is_none_or(|f| unsafe { f() } != 0)
    }
    pub fn notify(&self, text: &str) {
        unsafe { (self.notify)(c(text).as_ptr()) }
    }
    pub fn log(&self, text: &str) {
        unsafe { (self.log_line)(c(text).as_ptr()) }
    }
    /// Whether there is a player in the world: not while the game loads.
    pub fn player(&self) -> bool {
        unsafe {
            (self.native.0)(PLAYER_PED_ID);
            let ret = (self.native.1)();
            !ret.is_null() && [*ret, *ret.add(1)] != [0; 2]
        }
    }
    pub fn game_version(&self) -> u32 {
        unsafe { (self.game_version)() }
    }
    pub fn hook_version(&self) -> u32 {
        unsafe { (self.hook_version)() }
    }
    pub fn game_base(&self) -> u64 {
        unsafe { (self.game_base)() as u64 }
    }
}
