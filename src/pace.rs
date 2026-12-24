//! Why weapons are slower at some frame rates, and what is done about it. A weapon has a
//! timer that counts up to the gap between two shots; it fires in the first frame in which
//! the timer is there. How late that is the game works out, and then throws it away: the
//! next wait begins at nothing. So every shot is late by a part of a frame, and all of that
//! adds up. Here the next wait begins with what the last shot was late by.

/// Two frames are not exactly as long as the clock's whole ms say.
const EVEN: f32 = 0.002;

#[derive(Clone, Debug, Default)]
pub struct Pace {
    /// How long the frame before took (s).
    before: f32,
    /// The time after a shot, as it was a frame ago.
    after: f32,
}

impl Pace {
    /// A frame that took `dt` (s), with the timer's times: of the state it is in, after a
    /// shot, waiting for the next. In the frame of a shot: what the wait is to begin with.
    pub fn frame(&mut self, [now, after, wait]: [f32; 3], gap: f32, dt: f32) -> Option<f32> {
        let frame = dt.max(std::mem::replace(&mut self.before, dt)) + EVEN;
        let last = std::mem::replace(&mut self.after, after);
        // With no rounds left it stays in the state after a shot: that runs on, and is no shot.
        let empty = last > 0.0 && (after - last - dt).abs() < EVEN;
        if empty || after <= 0.0 || after != now || wait != 0.0 {
            return None;
        }
        // Late by more than a frame: he had let the trigger go.
        (after <= frame).then(|| after.min(gap))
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
        let (mut pace, mut burst) = (Pace::default(), Burst::default());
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
            if let Some(over) = pace.frame(t, gap, (clock as u32 - was) as f32 / 1000.0).filter(|_| fix) {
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

    #[test]
    fn nobody_fires_faster_than_the_weapon_by_pulling_the_trigger() {
        for fps in [20.0, 30.0, 60.0] {
            let (rate, short) = fire(true, 100.0, fps, Some(80.0));
            assert!(rate < 10.0 && short > 100.0, "{fps}: {rate} {short}");
        }
    }

    #[test]
    fn what_is_no_shot_is_left_alone() {
        let mut p = Pace::default();
        for t in [[0.0; 3], [0.03, 0.0, 0.03], [0.01, 0.02, 0.0], [0.02, 0.02, 0.01], [5.0, 5.0, 0.0]] {
            assert_eq!(p.frame(t, 0.1, 0.03), None, "{t:?}");
        }
        // The last round: that is one. Then the magazine is empty.
        p = Pace::default();
        assert_eq!(p.frame([0.02, 0.02, 0.0], 0.1, 0.03), Some(0.02));
        for i in 1..9 {
            let t = 0.02 + 0.03 * i as f32;
            assert_eq!(p.frame([t, t, 0.0], 0.1, 0.03), None);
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
