//! FireRateFix.ini, next to the mod. Written if there is none; read again when it changes.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

const TEXT: &str = "\
; Fire Rate Fix. Changes in this file take effect at once, also while the game runs.

[FireRateFix]
; 1: your weapons fire as fast at every frame rate. 0: as the game does it.
Enabled = 1
; 1: FireRateFix.log says how fast each weapon fired.
Log = 1
; 1: looks on GitHub when the game starts, and tells you if there is a newer version. 0: never.
Updates = 1
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub log: bool,
    pub updates: bool,
}

/// What is not there, or not to be understood, is on.
fn parse(text: &str) -> Settings {
    let mut s = Settings { enabled: true, log: true, updates: true };
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        let Some((key, value)) = line.split(';').next().unwrap_or("").split_once('=') else { continue };
        let on = !["0", "false", "off", "no"].contains(&value.trim().to_lowercase().as_str());
        match key.trim().to_lowercase().as_str() {
            "enabled" => s.enabled = on,
            "log" => s.log = on,
            "updates" => s.updates = on,
            _ => {}
        }
    }
    s
}

/// Notepad may save it as UTF-16.
fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

pub struct Ini {
    path: Option<PathBuf>,
    changed: Option<SystemTime>,
    looked: Instant,
    pub now: Settings,
}

impl Ini {
    pub fn open(path: Option<PathBuf>) -> Self {
        if let Some(p) = path.as_ref().filter(|p| !p.exists()) {
            let _ = std::fs::write(p, TEXT.replace('\n', "\r\n"));
        }
        let mut ini = Self { path, changed: None, looked: Instant::now(), now: parse("") };
        ini.read();
        ini
    }

    /// What it says now, if that is something else: `now` is still as before, for the caller
    /// to change. Looks every two seconds.
    pub fn look(&mut self) -> Option<Settings> {
        if self.looked.elapsed() < Duration::from_secs(2) {
            return None;
        }
        self.looked = Instant::now();
        let before = self.now;
        self.read();
        let new = std::mem::replace(&mut self.now, before);
        (new != before).then_some(new)
    }

    fn read(&mut self) {
        let Some(path) = &self.path else { return };
        let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        // Not while an editor has it: then the next time.
        if changed != self.changed
            && let Ok(bytes) = std::fs::read(path)
        {
            (self.changed, self.now) = (changed, parse(&text(&bytes)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_says() {
        assert_eq!(parse(TEXT), Settings { enabled: true, log: true, updates: true });
        assert!(!parse(&TEXT.replace("Updates = 1", "Updates = 0")).updates);
        assert_eq!(parse(&TEXT.replace("Enabled = 1", "enabled=0 ; off")), Settings { enabled: false, log: true, updates: true });
        assert_eq!(parse("\u{FEFF}Log = false\r\nEnabled ="), Settings { enabled: true, log: false, updates: true });
        let wide: Vec<u8> = "\u{FEFF}Enabled = 0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert!(!parse(&text(&wide)).enabled);
    }
}
