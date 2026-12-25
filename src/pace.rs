//! Why weapons are slower at some frame rates, and what is done about it. A weapon has a
//! timer that counts up to the gap between two shots; it fires in the first frame in which
//! the timer is there. How late that is the game works out, and then throws it away: the
//! next wait begins at nothing. So every shot is late by a part of a frame, and all of that
//! adds up. Here the next wait begins with what the last shot was late by.
//!
//! A weapon that fires once per pull (a pistol) goes from the wait into a second state, in
//! which it is ready, and fires at a pull that begins there: not at one in the very frame in
//! which it gets ready, and an early one is not kept but lost. The game sees a pull only in
//! the next frame, so two pulls that were far enough apart can look closer by up to a frame,
//! and at 20 FPS that loses every third one. So such a weapon gets ready in time for every
//! pull that may have been far enough from the last shot's; what is early is counted, so that
//! over a few shots it is never faster than its time between two shots.

/// Two frames are not exactly as long as the clock's whole ms say.
const EVEN: f32 = 0.002;

#[derive(Clone, Debug, Default)]
pub struct Pace {
    /// How long the frame before took (s).
    before: f32,
    /// The timer's times as they were a frame ago.
    last: [f32; 3],
    /// The time of all frames until now, and when the next pull may count (s).
    time: f64,
    next: f64,
}

/// How a weapon fires, by its shots: out of the wait while the trigger is held, or each time
/// out of being ready, at a new pull.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kind {
    held: bool,
    pulls: u8,
}
impl Kind {
    /// So many shots in a row, each at a new pull, and never one with the trigger held.
    const SURE: u8 = 2;
    /// One that is known to fire as long as the trigger is held.
    pub const AUTOMATIC: Self = Self { held: true, pulls: 0 };
    /// One that is known to fire once per pull.
    pub const SINGLE: Self = Self { held: false, pulls: Self::SURE };
    pub fn single(self) -> bool {
        !self.held && self.pulls >= Self::SURE
    }
}

impl Pace {
    /// A frame that took `dt` (s; `real` by the computer's clock), with the timer's times: of the state it is in, after a
    /// shot, waiting for the next. In the frame of a shot: what the wait is to begin with.
    pub fn frame(&mut self, kind: &mut Kind, [now, after, wait]: [f32; 3], gap: f32, dt: f32, real: f32) -> Option<f32> {
        self.time += f64::from(if real < 0.1 { real } else { dt });
        let frame = dt.max(std::mem::replace(&mut self.before, dt)) + EVEN;
        let [state, last, waited] = std::mem::replace(&mut self.last, [now, after, wait]);
        // With no rounds left it stays in the state after a shot: that runs on, and is no shot.
        let empty = last > 0.0 && state == last && (after - last - dt).abs() < gap * 0.5;
        if empty || after <= 0.0 || after != now || wait != 0.0 {
            return None;
        }
        // Late by more than a frame: he had let the trigger go.
        if after > frame {
            return None;
        }
        // It was ready, and not since a shot in the frame before; or it was still waiting. The
        // first frame after it came to hand can look like a shot, and is neither.
        if last > 0.0 && state != last {
            kind.pulls = kind.pulls.saturating_add(1);
        } else if last <= 0.0 && waited > 0.0 {
            kind.held = true;
        }
        Some(if kind.single() { self.single(gap, dt) } else { after.min(gap) })
    }

    /// The pull came at some time in this frame, so perhaps right at its start: the next may
    /// come a gap after that, and the weapon has to be ready a frame before the game sees it.
    fn single(&mut self, gap: f32, dt: f32) -> f32 {
        let frame = f64::from(dt);
        self.next = self.next.max(self.time - frame) + f64::from(gap);
        let ready = self.next - frame - self.time;
        ((f64::from(gap) - ready) as f32 + EVEN).clamp(0.0, gap * 0.95)
    }
}

/// The shots of one pull of the trigger, for the log.
#[derive(Clone, Debug, Default)]
pub struct Burst {
    first: u32,
    last: u32,
    shots: u32,
    /// Frames since the first shot, and up to the last.
    frames: u32,
    until: u32,
    /// The frame before (ms of the clock).
    before: Option<u32>,
}

/// So many shots tell how fast it is.
const SHOTS: u32 = 8;

impl Burst {
    /// A frame, and whether there was a shot (`at`, ms of the game's clock). `gap` in s.
    /// Tells of the burst that is over: shots a second, frames a second, how many shots.
    pub fn frame(&mut self, clock: u32, shot: Option<u32>, gap: f32) -> Option<(f64, f64, u32)> {
        self.frames += 1;
        // Held, the next shot is there a frame or two after the gap at the latest.
        let ms = self.before.replace(clock).map_or(0, |b| clock.wrapping_sub(b)).min(250);
        let long = (gap * 1000.0) as u32 + ms * 2 + 10;
        let over = self.shots > 0 && shot.unwrap_or(clock).wrapping_sub(self.last) > long;
        let told = if over { self.end() } else { None };
        if let Some(at) = shot {
            if self.shots == 0 {
                (self.first, self.frames) = (at, 0);
            }
            (self.last, self.until, self.shots) = (at, self.frames, self.shots + 1);
        }
        told
    }

    pub fn end(&mut self) -> Option<(f64, f64, u32)> {
        let b = std::mem::replace(self, Self { before: self.before, ..Self::default() });
        let s = f64::from(b.last.wrapping_sub(b.first)) / 1000.0;
        (b.shots >= SHOTS && s > 0.0).then(|| (f64::from(b.shots - 1) / s, f64::from(b.until) / s, b.shots))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's timer, as it was recorded. `tap`: he pulls the trigger anew for each shot,
    /// so many ms after it could fire. Shots a second, and the shortest time between two.
    fn fire(fix: bool, gap: f64, fps: f64, tap: Option<f64>) -> (f64, f64) {
        let (mut pace, mut kind, mut burst) = (Pace::default(), Kind::default(), Burst::default());
        let (mut t, mut clock, mut dice, mut told, mut at) = ([0.0f32; 3], 5_000_000.0f64, 7u64, None, Vec::<f64>::new());
        for _ in 0..6000 {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let ms = 1000.0 / fps * (0.92 + 0.16 * (dice >> 40) as f64 / (1u64 << 24) as f64);
            let was = clock as u32;
            clock += ms;
            let (dt, gap) = (ms as f32 / 1000.0, gap as f32 / 1000.0);
            let wait = t[2] + dt;
            let shot = at.len() < 60 && wait >= gap + tap.unwrap_or(0.0) as f32 / 1000.0;
            t = if shot { [wait - gap, wait - gap, 0.0] } else { [wait, 0.0, wait] };
            if let Some(over) = pace.frame(&mut kind, t, gap, (clock as u32 - was) as f32 / 1000.0, dt).filter(|_| fix) {
                t[2] = over;
            }
            at.extend(shot.then_some(clock));
            told = told.or(burst.frame(clock as u32, shot.then_some(clock as u32), gap));
        }
        let short = at.windows(2).map(|w| w[1] - w[0]).fold(f64::MAX, f64::min);
        (told.map_or(0.0, |t| t.0), short)
    }

    #[test]
    fn as_fast_at_every_frame_rate() {
        for gap in [55.0, 63.2, 92.3, 100.0, 270.0] {
            for fps in [15.0, 20.0, 29.0, 30.0, 40.0, 43.0, 60.0, 90.0, 144.0] {
                let right = f64::min(1000.0 / gap, fps);
                let (off, on) = (fire(false, gap, fps, None).0, fire(true, gap, fps, None).0);
                assert!(off < right * 1.01, "{gap} {fps}: {off}");
                assert!((on / right - 1.0).abs() < 0.02, "{gap} {fps}: {on}, not {right}");
            }
        }
    }

    /// A pistol as it was recorded: pulls every `every` ms, a few ms off; how many of them
    /// fired, shots a second, and the shortest time between two (ms).
    fn pistol(fix: bool, gap: f64, fps: f64, every: f64) -> (f64, f64, f64) {
        let (mut pace, mut kind, mut t) = (Pace::default(), Kind::default(), [0.5f32, 0.5, 0.0]);
        let (mut clock, mut dice, mut ready, mut held, mut at) = (0.0f64, 7u64, true, false, Vec::<f64>::new());
        let mut some = |k: f64| {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            k * ((dice >> 40) as f64 / (1u64 << 24) as f64 - 0.5)
        };
        let pulls: Vec<f64> = (0..200).map(|i| 300.0 + every * f64::from(i) + some(12.0)).collect();
        while clock < pulls[199] + 1000.0 {
            let ms = 1000.0 / fps + some(4.0);
            let was = clock;
            clock += ms;
            let dt = ms as f32 / 1000.0;
            // Held for a little more than a frame at 20 FPS, let go in time for the next.
            let down = pulls.iter().any(|p| (0.0..every * 0.6).contains(&(clock - p)));
            let pull = !std::mem::replace(&mut held, down) && down;
            let shot = ready && pull;
            if shot {
                (t, ready) = ([dt, dt, 0.0], false);
                at.push(clock);
            } else if ready {
                (t[0], t[1]) = (t[0] + dt, t[1] + dt);
            } else {
                let wait = t[2] + dt;
                ready = wait >= gap as f32 / 1000.0;
                t = if ready { [t[0] + dt, wait - gap as f32 / 1000.0 + 1e-6, 0.0] } else { [t[0] + dt, 0.0, wait] };
            }
            if let Some(w) = pace.frame(&mut kind, t, gap as f32 / 1000.0, dt.max((clock as u32 - was as u32) as f32 / 1000.0), dt).filter(|_| fix) {
                assert!(shot, "{t:?}");
                t[2] = w;
            }
        }
        assert!(kind.single());
        let short = at.windows(2).map(|w| w[1] - w[0]).fold(f64::MAX, f64::min);
        (at.len() as f64 / 200.0, (at.len() - 1) as f64 * 1000.0 / (at[at.len() - 1] - at[0]), short)
    }

    #[test]
    fn what_kind_it_is() {
        // It comes to hand, and the first frame looks like a shot; then as recorded.
        let (mut p, k) = (Pace::default(), &mut Kind::default());
        p.frame(k, [0.0506, 0.0506, 0.0], 0.16, 0.05, 0.05);
        p.frame(k, [1.57, 1.57, 0.0506], 0.16, 0.05, 0.05);
        for _ in 0..2 {
            assert!(!k.single());
            for t in [[0.05, 0.05, 0.0], [0.05, 0.0, 0.1], [0.1, 0.0, 0.15], [0.15, 0.04, 0.0]] {
                p.frame(k, t, 0.16, 0.05, 0.05);
            }
        }
        p.frame(k, [0.05, 0.05, 0.0], 0.16, 0.05, 0.05);
        assert!(k.single());
        // Held, with a shot in each frame.
        let (mut p, k) = (Pace::default(), &mut Kind::default());
        for i in 0..20 {
            let t = 0.01 + 0.001 * (i % 3) as f32;
            p.frame(k, [t, t, 0.0], 0.05, 0.05, 0.05);
        }
        assert!(!k.single());
        assert!(!Kind { pulls: 9, ..Kind::AUTOMATIC }.single() && Kind::SINGLE.single());
    }

    #[test]
    fn every_pull_that_was_not_too_early_fires() {
        for fps in [20.0, 24.0, 30.0, 47.0, 60.0, 144.0] {
            let (off, on) = (pistol(false, 160.0, fps, 180.0), pistol(true, 160.0, fps, 180.0));
            assert!(on.0 > 0.97, "{fps}: {on:?}, without {off:?}");
            assert!(on.2 > 160.0 - 1000.0 / fps - 8.0, "{fps}: {on:?}");
        }
        assert!(pistol(false, 160.0, 20.0, 180.0).0 < 0.7);
    }

    #[test]
    fn a_pistol_is_never_faster_than_it_should_be() {
        for fps in [15.0, 20.0, 30.0, 47.0, 60.0, 144.0] {
            for every in [70.0, 100.0, 130.0, 150.0, 155.0, 160.0] {
                let on = pistol(true, 160.0, fps, every);
                assert!(on.1 < 1000.0 / 160.0 * 1.015, "{fps} {every}: {on:?}");
            }
        }
    }

    #[test]
    fn nobody_fires_faster_than_the_weapon_by_pulling_the_trigger() {
        for fps in [20.0, 30.0, 60.0] {
            let (rate, short) = fire(true, 100.0, fps, Some(80.0));
            assert!(rate < 10.0 && short > 100.0, "{fps}: {rate} {short}");
        }
    }

    #[test]
    fn what_is_no_shot_is_left_alone() {
        let (mut p, k) = (Pace::default(), &mut Kind::default());
        for t in [[0.0; 3], [0.03, 0.0, 0.03], [0.01, 0.02, 0.0], [0.02, 0.02, 0.01], [5.0, 5.0, 0.0]] {
            assert_eq!(p.frame(k, t, 0.1, 0.03, 0.03), None, "{t:?}");
        }
        // The last round: that is one. Then the magazine is empty.
        p = Pace::default();
        assert_eq!(p.frame(k, [0.02, 0.02, 0.0], 0.1, 0.03, 0.03), Some(0.02));
        for i in 1..9 {
            let t = 0.02 + 0.03 * i as f32;
            assert_eq!(p.frame(k, [t, t, 0.0], 0.1, 0.03, 0.036), None);
        }
    }

    #[test]
    fn a_burst() {
        let mut b = Burst::default();
        for i in 0..200u32 {
            let shot = (i % 4 == 0 && i < 40).then_some(1000 + i * 25);
            if let Some(t) = b.frame(1000 + i * 25, shot, 0.1) {
                assert_eq!((t, i > 36), ((10.0, 40.0, 10), true));
                return;
            }
        }
        panic!("not told");
    }

    #[test]
    fn taps_are_no_burst() {
        let mut b = Burst::default();
        for i in 0..400u32 {
            let clock = 1000 + i * 25;
            assert_eq!(b.frame(clock, (i % 10 == 0).then_some(clock), 0.1), None);
        }
        // Held at 20 FPS: two frames, now and then three.
        let (mut at, mut told) = (90_000, None);
        for i in 0..40u32 {
            at += 50;
            told = told.or(b.frame(at, (i < 30 && [0, 2, 5].contains(&(i % 7))).then_some(at), 0.1));
        }
        assert!(told.is_some_and(|t| t.2 >= 12), "{told:?}");
    }
}
