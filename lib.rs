use std::cell::Cell;

use mod_api::bindings::{
    Guest,
    cinnabar::extension::{gameplay, hud},
};

/// Chance to jump after each hit, 0 to 100.
const CHANCE: u64 = 70;

thread_local! {
    static LAST: Cell<Option<(u64, u64)>> = Cell::new(None); // (session, knockback)
    static RNG: Cell<u64> = Cell::new(0x9E37_79B9_7F4A_7C15);
    static HITS: Cell<u32> = Cell::new(0);
    static JUMPS: Cell<u32> = Cell::new(0);
}

fn roll(seed: u64) -> bool {
    RNG.with(|r| {
        let mut x = r.get() ^ seed.wrapping_mul(0x2545_F491_4F6C_DD1D);
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        r.set(x);
        (x >> 32) % 100 < CHANCE
    })
}

fn show() {
    let text = format!("JR {}% | {}/{}", CHANCE, JUMPS.get(), HITS.get());
    let _ = hud::set_label(&text);
}

struct JumpReset;

impl Guest for JumpReset {
    fn init() {
        show();
    }

    fn frame() {
        let Ok(Some(m)) = gameplay::read_movement() else {
            return;
        };
        let now = (m.session, m.knockback_sequence);
        let before = LAST.replace(Some(now));
        let hit = matches!(before, Some((s, k)) if s == now.0 && k != now.1);
        if !hit || !m.eligible {
            return;
        }
        HITS.set(HITS.get() + 1);
        if roll(m.tick ^ m.knockback_sequence) && gameplay::pulse_jump().is_ok() {
            JUMPS.set(JUMPS.get() + 1);
        }
        show();
    }
}

mod_api::bindings::export!(JumpReset with_types_in mod_api::bindings);
