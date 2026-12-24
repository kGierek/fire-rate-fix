//! Fire Rate Fix: a mod for GTA VI (Xbox Series build 1.0.2.1). The player's weapons fire as
//! fast at every frame rate. A ViceHook plugin; it hooks nothing, and writes one number: the
//! time from which the weapon in his hand waits for its next shot (see `pace`). The game
//! sets that anew at every shot, so there is nothing to give back when the mod goes.
#![allow(non_snake_case)]
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod fix;
#[cfg(windows)]
mod log;
pub mod mem;
pub mod pace;
pub mod settings;
#[cfg(windows)]
mod start;
pub mod title;
mod update;
#[cfg(windows)]
mod vh;
