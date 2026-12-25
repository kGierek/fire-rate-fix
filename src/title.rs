//! Where things are in GTA VI, Xbox Series build 1.0.2.1 (addresses from the start of its
//! image), and how to read them. Sources: Kerosene (MIT) and VIper (the weapon in
//! hand), VISE (MIT: the clock, the components); the timer was found by recording it in the
//! game.

use crate::mem::{Memory, pointer, u32_in, u64_in};
use crate::pace;

/// The title's PE timestamp in build 1.0.2.1.
pub const BUILD: u32 = 1_794_606_036;

/// The game's clock: `u32` ms (slower in slow motion), then the frame count.
const CLOCK: u64 = 0xABB_EF40;
/// The player's ped, and in any entity the number its components go by.
const PLAYER: u64 = 0xAB5_6E38;
const ENTITY_ID: u64 = 0x9C;
const KIND_MASK: u32 = 0x3E_0000;
const SLOT_MASK: u32 = 0x1_FFFF;
/// A kind of entity, and where the game has: how many components each has (`u32`), at +0xC a
/// table `u16[slot][component]`, at +0x1C the pools `{ base, stride }[component]`.
struct Kind {
    tag: u32,
    at: u64,
}
const PEDS: Kind = Kind { tag: 0x6_0000, at: 0xABB_EECC };
const OBJECTS: Kind = Kind { tag: 0x8_0000, at: 0xABB_E024 };
/// The ped's component about weapons; in it the record of what is in his right hand; in that
/// the object's place in the pool of objects (`{ base, u32 stride }`).
const WEAPONS: u64 = 0x19;
const RIGHT_HAND: u64 = 0x88;
const RECORD_OBJECT: u64 = 0x18;
const OBJECT_POOL: u64 = 0xABB_E2E8;
/// The object's component, and where in it the weapon is.
const WEAPON_OBJECT: u64 = 0x1D;
const WEAPON_IN_OBJECT: u64 = 0x1F08;

/// In the weapon: its definition; in that: the hash.
const DEF: u64 = 0x28;
const DEF_HASH: u64 = 0x20;
/// In the weapon: when it last fired (`u32`, ms of the clock); shots a second and the gap
/// between two (`f32`, seconds); its timer.
const LAST: u64 = 0x11A4;
const RATE: u64 = 0x11A8;
const TIMER: u64 = 0x780;
/// In the timer, `f32` seconds: the time of the state it is in, of the one after a shot (for
/// a frame: how late the shot was), and of the one that waits for the next shot.
const TIMES: u64 = 0x30;
const WAIT: u64 = TIMES + 8;

/// The clock in ms and the number of the frame.
pub fn clock(m: &impl Memory, base: u64) -> Option<(u32, u32)> {
    let b = m.exact::<8>(base + CLOCK)?;
    Some((u32_in(&b, 0)?, u32_in(&b, 4)?))
}

/// Where the component of the entity `id` is, as the game's own getters find it.
fn component(m: &impl Memory, base: u64, kind: &Kind, id: u32, number: u64) -> Option<u64> {
    // In one go: each read is a call into Windows, and those are all that the mod costs.
    let all = m.exact::<0x24>(base + kind.at)?;
    let count = u32_in(&all, 0).map(u64::from).filter(|n| (number + 1..=512).contains(n))?;
    let table = u64_in(&all, 0xC).filter(|&p| p > 0xFFFF && p & 1 == 0)?;
    let pools = u64_in(&all, 0x1C).filter(|&p| pointer(p))?;
    let index = m.u16(table + (u64::from(id & SLOT_MASK) * count + number) * 2).filter(|&i| i != 0xFFFF)?;
    let span = m.exact::<16>(pools + number * 16)?;
    let (start, stride) = (u64_in(&span, 0).filter(|&p| pointer(p))?, u64_in(&span, 8).filter(|s| (4..0x10_0000).contains(s))?);
    Some(start + u64::from(index) * stride)
}

/// The weapon in the player's right hand: where it is, and its hash. Only by reading, as
/// VIper goes there; none of the game's code is called. Or why there is none.
pub fn in_hand(m: &impl Memory, base: u64) -> Result<(u64, u32), &'static str> {
    let ped = m.u64(base + PLAYER).filter(|&p| pointer(p)).ok_or("no player")?;
    let ped = m.u32(ped + ENTITY_ID).filter(|id| id & KIND_MASK == PEDS.tag).ok_or("the player is no ped")?;
    let part = component(m, base, &PEDS, ped, WEAPONS).ok_or("the ped has no weapon component")?;
    let record = m.u64(part + RIGHT_HAND).filter(|&p| pointer(p)).ok_or("nothing in the right hand")?;
    let index = m.u32(record + RECORD_OBJECT).map(|i| i & SLOT_MASK).filter(|&i| i != SLOT_MASK).ok_or("no object in the right hand")?;
    let pool = m.u64(base + OBJECT_POOL).filter(|&p| pointer(p)).and_then(|p| m.exact::<12>(p)).ok_or("no pool of objects")?;
    let (start, stride) = (u64_in(&pool, 0).unwrap_or(0), u32_in(&pool, 8).unwrap_or(0));
    if !pointer(start) || !(0x100..0x10_0000).contains(&stride) {
        return Err("the pool of objects is not as expected");
    }
    let at = start + u64::from(index) * u64::from(stride);
    let object = m.u32(at + ENTITY_ID).filter(|id| id & KIND_MASK == OBJECTS.tag).ok_or("what is in the hand is no object")?;
    let part = component(m, base, &OBJECTS, object, WEAPON_OBJECT).ok_or("the object in the hand is no weapon")?;
    let held = m.u64(part + WEAPON_IN_OBJECT).filter(|&p| pointer(p)).ok_or("the object in the hand has no weapon")?;
    hash_of(m, held).map(|hash| (held, hash)).ok_or("the weapon in the hand has no definition")
}

fn hash_of(m: &impl Memory, held: u64) -> Option<u32> {
    let def = m.u64(Some(held).filter(|&p| pointer(p))? + DEF).filter(|&p| pointer(p))?;
    m.u32(def + DEF_HASH).filter(|&h| h != 0)
}

/// What a weapon says of its shots in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    /// Its last shot, ms of the clock.
    pub last: u32,
    /// Shots a second and the time between two (s), as the weapon has them. They fit each
    /// other in a weapon that has not fired yet; later there can be something else in there,
    /// and it still fires by its timer as before.
    pub rate: f32,
    pub gap: f32,
    /// The timer's times (`TIMES`), and where the last of them is.
    pub times: [f32; 3],
    pub wait: u64,
}

impl State {
    /// Whether that is the time between two shots: then this is a weapon that fires, and
    /// its timer is what it is taken for.
    pub fn fits(&self) -> bool {
        (0.02..2.0).contains(&self.gap) && (self.rate * self.gap - 1.0).abs() < 0.02
    }
}

/// Or what is not as expected: with something that does not fire, say.
pub fn state(m: &impl Memory, held: u64) -> Result<State, &'static str> {
    let own = m.exact::<12>(held + LAST).ok_or("the weapon cannot be read")?;
    const { assert!(RATE == LAST + 4) };
    let [last, rate, gap] = [0, 4, 8].map(|i| u32_in(&own, i).unwrap_or(0));
    let (rate, gap) = (f32::from_bits(rate), f32::from_bits(gap));
    let timer = m.u64(held + TIMER).filter(|&p| pointer(p)).ok_or("it has no timer")?;
    let t = m.exact::<12>(timer + TIMES).ok_or("its timer cannot be read")?;
    let times = [0, 4, 8].map(|i| f32::from_bits(u32_in(&t, i).unwrap_or(u32::MAX)));
    times.iter().all(|t| (0.0..3600.0).contains(t)).then_some(State { last, rate, gap, times, wait: timer + WAIT }).ok_or("its timer is not as expected")
}

/// The automatic ones that were measured. Only automatic ones.
const NAMES: [(u32, &str); 17] = [
    (0x58A6_DAA2, "Klose K17 MCD"),
    (0x241C_85A2, "Wortham W-10"),
    (0x42A2_194A, "Schlamm DW-9"),
    (0x5EA6_E528, "BZI Vatra"),
    (0x817F_229B, "Zhang Wu Type 9"),
    (0x78F7_8BAD, "AdB PD-90"),
    (0xEDDA_1BF8, "Vom Feuer VF5C"),
    (0x298D_4E30, "Duke 556"),
    (0xD20C_3144, "AdB FRA"),
    (0x5DD5_E66D, "Kozlov KZ-59"),
    (0x01B4_2DD9, "Kozlov Hind"),
    (0xF2FB_85F4, "Goodwin LMG 6"),
    (0xD188_2243, "AdB M350"),
    (0x9B87_7501, "Vom Feuer VF5"),
    (0xB371_B958, "Vom Feuer VF-G1"),
    (0x6231_5124, "Kozlov KVGA-12"),
    (0xA13B_CF8E, "story rifle"),
];

/// The pistol that was recorded.
const PISTOL: u32 = 0x362C_337E;

/// How a weapon fires, as far as it is known before its first shots.
pub fn kind(hash: u32) -> pace::Kind {
    if hash == PISTOL {
        pace::Kind::SINGLE
    } else if NAMES.iter().any(|n| n.0 == hash) {
        pace::Kind::AUTOMATIC
    } else {
        pace::Kind::default()
    }
}

pub fn name_of(hash: u32) -> String {
    NAMES.iter().find(|n| n.0 == hash).map_or_else(|| format!("{hash:#010x}"), |n| n.1.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Blocks(BTreeMap<u64, Vec<u8>>);
    impl Memory for Blocks {
        fn copy(&self, at: u64, to: &mut [u8]) -> usize {
            let Some((start, b)) = self.0.range(..=at).next_back() else { return 0 };
            let b = b.get((at - start) as usize..).unwrap_or(&[]);
            let n = b.len().min(to.len());
            to[..n].copy_from_slice(&b[..n]);
            n
        }
    }

    #[test]
    fn a_weapon_is_read() {
        let (held, timer) = (0x1_0000_0000u64, 0x1_1000_0000u64);
        let make = |rate: f32, gap: f32, wait: f32| {
            let mut m = Blocks::default();
            m.0.insert(held + TIMER, timer.to_le_bytes().to_vec());
            m.0.insert(held + LAST, [77u32.to_le_bytes(), rate.to_le_bytes(), gap.to_le_bytes()].concat());
            m.0.insert(timer + TIMES, [0.01f32, 0.01, wait].map(f32::to_le_bytes).concat());
            state(&m, held)
        };
        assert_eq!(make(10.0, 0.1, 0.0), Ok(State { last: 77, rate: 10.0, gap: 0.1, times: [0.01, 0.01, 0.0], wait: timer + 0x38 }));
        // A fist, a grenade, or another build.
        for (rate, gap, wait) in [(0.0, 0.0, 0.0), (f32::NAN, 0.1, 0.0), (5.0, 0.1, 0.0), (10.0, 0.1, f32::NAN), (10.0, 0.1, -1.0), (0.1, 10.0, 0.0)] {
            assert!(!make(rate, gap, wait).is_ok_and(|s| s.fits()));
        }
        assert!(state(&Blocks::default(), held).is_err() && in_hand(&Blocks::default(), 0x7FF8_0000_0000) == Err("no player"));
        assert_eq!((name_of(0x01B4_2DD9), name_of(0x1234)), ("Kozlov Hind".into(), "0x00001234".into()));
    }
}
