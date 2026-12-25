//! The mod's turn in every frame of the game.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use crate::mem::{Live, put};
use crate::pace::{Burst, Kind, Pace};
use crate::settings::Ini;
use crate::vh::Api;
use crate::{say, title};

/// The weapon in his hand.
struct Gun {
    held: u64,
    hash: u32,
    last: Option<u32>,
    gap: f32,
    pace: Pace,
    burst: Burst,
}

pub struct Script {
    /// The time between two shots of every weapon that had one (s), by its hash: such a one
    /// is looked after from then on, whatever the weapon says of it later.
    gaps: HashMap<u32, f32>,
    /// How each of them fires.
    kinds: HashMap<u32, Kind>,
    /// Those of which the log has said that.
    later: Vec<u32>,
    base: u64,
    ini: Ini,
    gun: Option<Gun>,
    /// The last frame: the clock and its number.
    last: Option<(u32, u32)>,
    /// When that was, and the time of all frames until now (ms).
    at: Instant,
    time: f64,
    /// Why there was no weapon to look after, each said once.
    why: Vec<(u32, &'static str)>,
    /// Said once: that it sees a weapon, that it corrected one, that it could not.
    saw: bool,
    wrote: bool,
    refused: bool,
    broken: bool,
}

impl Script {
    pub fn new(api: &Api, ini: Ini) -> Self {
        let base = api.game_base();
        Self { gaps: HashMap::new(), kinds: HashMap::new(), later: Vec::new(), base, ini, gun: None, last: None, at: Instant::now(), time: 5000.0, why: Vec::new(), saw: false, wrote: false, refused: false, broken: false }
    }

    pub fn frame(&mut self) {
        if !self.broken && catch_unwind(AssertUnwindSafe(|| self.tick())).is_err() {
            self.broken = true;
            say!("stopped by an error; the game goes on without the fix");
        }
    }

    fn tick(&mut self) {
        if let Some(new) = self.ini.look() {
            // What was fired up to here was with the old ones.
            self.tell();
            self.ini.now = new;
            say!("the ini has changed: Enabled = {}, Log = {}", u8::from(self.ini.now.enabled), u8::from(self.ini.now.log));
        }
        let Some((ms, frame)) = title::clock(&Live, self.base) else { return };
        let before = self.last.replace((ms, frame));
        let Some((then, _)) = before.filter(|b| b.1 != frame) else { return };
        // The weapon's timer goes on as ever in slow motion, when the clock does not.
        let real = std::mem::replace(&mut self.at, Instant::now()).elapsed().as_secs_f32();
        // Set back (a save is loaded): no time, and not 49 days.
        let clock = (ms.wrapping_sub(then) as i32).max(0) as f32 / 1000.0;
        let dt = real.min(0.1).max(clock);
        // For the log by the game's clock, as long as that runs as fast as time does.
        self.time += f64::from(if clock > real * 0.7 { clock } else { dt }) * 1000.0;
        // Looked for in every frame: nothing is written to a weapon not in his hand now.
        let (held, hash, s) = match title::in_hand(&Live, self.base).and_then(|(held, hash)| Ok((held, hash, title::state(&Live, held).map_err(|e| (hash, e))))) {
            Ok((held, hash, Ok(s))) => (held, hash, s),
            Ok((_, _, Err((hash, why)))) => return self.away(hash, why),
            Err(why) => return self.away(0, why),
        };
        if s.fits() {
            self.gaps.insert(hash, s.gap);
        }
        let Some(&gap) = self.gaps.get(&hash) else { return self.away(hash, "it has no time between two shots") };
        if !s.fits() && !self.later.contains(&hash) {
            self.later.push(hash);
            say!("{} says {:?} s between two shots now ({:?} a second); goes on with {:.1} ms", title::name_of(hash), s.gap, s.rate, gap * 1000.0);
        }
        if self.gun.as_ref().is_none_or(|g| (g.held, g.hash) != (held, hash)) {
            self.tell();
            if !std::mem::replace(&mut self.saw, true) {
                say!("sees the weapon in hand: {}, {:.1} ms between two shots", title::name_of(hash), gap * 1000.0);
            }
            self.gun = Some(Gun { held, hash, last: None, gap, pace: Pace::default(), burst: Burst::default() });
        }
        let Some(g) = &mut self.gun else { return };
        g.gap = gap;
        let kind = self.kinds.entry(hash).or_insert_with(|| title::kind(hash));
        let before = kind.single();
        let over = g.pace.frame(kind, s.times, gap, dt, real);
        if kind.single() && !before {
            say!("{} fires once per pull", title::name_of(hash));
        }
        if let Some(over) = over.filter(|_| self.ini.now.enabled) {
            if put(s.wait, over) {
                if !std::mem::replace(&mut self.wrote, true) {
                    say!("corrects the shots");
                }
            } else if !std::mem::replace(&mut self.refused, true) {
                say!("error: the timer of {} cannot be written to", title::name_of(hash));
            }
        }
        let shot = g.last.replace(s.last).filter(|&l| l != s.last && ms.wrapping_sub(s.last) < 1000).map(|_| self.time as u32);
        if let Some(told) = g.burst.frame(self.time as u32, shot, gap) {
            self.say(told);
        }
    }

    fn say(&self, (rate, fps, shots): (f64, f64, u32)) {
        if let Some(g) = self.gun.as_ref().filter(|_| self.ini.now.log) {
            say!("{}: {rate:.1} shots a second at {fps:.0} FPS, right would be {:.1} ({shots} shots, fix {})", title::name_of(g.hash), 1.0 / g.gap, if self.ini.now.enabled { "on" } else { "off" });
        }
    }

    /// What was fired up to now.
    fn tell(&mut self) {
        if let Some(told) = self.gun.as_mut().and_then(|g| g.burst.end()) {
            self.say(told);
        }
    }

    /// No weapon in his hand that fires.
    fn away(&mut self, hash: u32, why: &'static str) {
        self.tell();
        self.gun = None;
        if self.why.len() < 40 && !self.why.contains(&(hash, why)) {
            self.why.push((hash, why));
            say!("no weapon to look after: {}{why}", if hash == 0 { String::new() } else { format!("{}: ", title::name_of(hash)) });
        }
    }
}
