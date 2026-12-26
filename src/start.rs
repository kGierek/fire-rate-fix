//! How the plugin comes into the game and leaves it, as Enhanced Triggers does (GPL-3.0),
//! without its hooks.

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::*};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN, GetModuleFileNameW, GetModuleHandleExW, GetModuleHandleW,
};
use windows_sys::Win32::System::SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH};

use crate::fix::Script;
use crate::settings::Ini;
use crate::{log, say, title, update, vh};

const NAME: &str = "FireRateFix";
/// The process that a copy of the mod has written the log in: a later copy adds to it.
const LOGGED: &str = "FIRE_RATE_FIX_LOG";

/// This module, and whether it found ViceHook and registered (once).
static MODULE: AtomicUsize = AtomicUsize::new(0);
static ATTACHED: AtomicBool = AtomicBool::new(false);
/// Counts the reloads: a script of an earlier turn does nothing any more.
static TURN: AtomicU32 = AtomicU32::new(0);

/// ViceHook's unload handler: VISE may load this same module again.
unsafe extern "C" fn on_unload() {
    TURN.fetch_add(1, AcqRel);
    ATTACHED.store(false, Release);
    log::close();
}

fn folder(module: HMODULE) -> Option<PathBuf> {
    let mut buf = [0u16; 2048];
    // SAFETY: a buffer and its length.
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    use std::os::windows::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])).parent()?.to_path_buf())
}

/// Where the log goes: ViceHook's own folder (it loads plugins from copies elsewhere); under
/// VISE this file's own (plugins\), or the one above where VISE keeps a copy for itself.
fn home(api: &vh::Api) -> Option<PathBuf> {
    // SAFETY: a plain lookup of a loaded module.
    let vise = !unsafe { GetModuleHandleW(windows_sys::core::w!("vise_core.dll")) }.is_null();
    let own = folder(MODULE.load(Acquire) as HMODULE).filter(|_| vise);
    let Some(own) = own else { return folder(api.module) };
    if own.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) { own.parent().map(PathBuf::from) } else { Some(own) }
}

fn start(api: &vh::Api) -> Option<Script> {
    std::panic::set_hook(Box::new(|e| say!("error: {e}")));
    let dir = home(api);
    let pid = std::process::id().to_string();
    let again = std::env::var(LOGGED).is_ok_and(|p| p == pid);
    if let Some(d) = &dir {
        log::open(&d.join(format!("{NAME}.log")), again);
    }
    // SAFETY: the process's own environment, as any program sets it.
    unsafe { std::env::set_var(LOGGED, &pid) };
    let v = api.hook_version();
    say!("{NAME} {} on ViceHook {}.{}.{}{}", env!("CARGO_PKG_VERSION"), v >> 16 & 255, v >> 8 & 255, v & 255, if again { ", loaded again" } else { "" });
    let ini = Ini::open(dir.map(|d| d.join(format!("{NAME}.ini"))));
    let (enabled, build) = (ini.now.enabled, api.game_version());
    if ini.now.updates && !again {
        update::start();
    }
    let script = (build == title::BUILD).then(|| Script::new(api.game_base(), ini));
    let state = match &script {
        Some(_) if enabled => "running",
        Some(_) => "running, but switched off in its ini",
        None => "not running: this version of the game is not supported",
    };
    say!("{state} (game build {build})");
    api.log(&format!("{NAME} {}: {state}", env!("CARGO_PKG_VERSION")));
    if script.is_none() {
        api.notify(&format!("Fire Rate Fix: {state}"));
    }
    script
}

unsafe extern "C" fn script() {
    let Some(api) = vh::api() else { return };
    let turn = TURN.load(Acquire);
    let (mut script, mut notice) = (start(api), update::Notice::default());
    loop {
        if TURN.load(Acquire) == turn {
            if let Some(s) = &mut script {
                s.frame();
            }
            notice.frame(api);
        }
        api.wait();
    }
}

fn attach(module: HMODULE) -> bool {
    let Some(api) = vh::api() else { return false };
    if ATTACHED.swap(true, AcqRel) {
        return true;
    }
    match api.unload_register {
        // SAFETY: ViceHook's export, with this module and a function of it.
        Some(register) => unsafe { register(module, on_unload) },
        None => {
            // Never told of a reload: this module stays, as its thread runs in it.
            let mut pinned = std::ptr::null_mut();
            // SAFETY: an address in this module.
            unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, attach as *const () as *const u16, &mut pinned) };
        }
    }
    // SAFETY: ViceHook's export, with this module and a function of it.
    unsafe { (api.script_register)(module, script) };
    true
}

/// Under VISE: called once the mod is loaded, outside the loader lock. Exporting it is also
/// how VISE knows this is a ViceHook mod, and gives it its ViceHook.
#[unsafe(no_mangle)]
pub extern "C" fn ViceHookOnLoad() {
    let module = MODULE.load(Acquire) as HMODULE;
    if !module.is_null() && !ATTACHED.load(Acquire) {
        attach(module);
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, reserved: *mut c_void) -> i32 {
    match reason {
        DLL_PROCESS_ATTACH => {
            MODULE.store(module as usize, Release);
            attach(module);
        }
        // Not when the process ends, nor after ViceHook told of it: it has dropped the
        // script then.
        DLL_PROCESS_DETACH if reserved.is_null() && ATTACHED.load(Acquire) => {
            if let Some(api) = vh::api() {
                // SAFETY: ViceHook's export, with this module.
                unsafe { (api.script_unregister)(module) };
            }
        }
        _ => {}
    }
    1
}
