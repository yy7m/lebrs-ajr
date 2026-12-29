use std::cell::Cell;

use mod_api::bindings::{
    Guest,
    cinnabar::extension::{
        gameplay, hud,
        touch::{self, Anchor, Button, Point},
    },
};

/// Starting chance to jump after each hit, 0 to 100.
const START_CHANCE: u64 = 70;

thread_local! {
    static CHANCE: Cell<u64> = Cell::new(START_CHANCE);
    static ON: Cell<bool> = Cell::new(true);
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
        (x >> 32) % 100 < CHANCE.get()
    })
}

fn show() {
    let state = if ON.get() { "ON" } else { "OFF" };
    let text = format!("JR {} {}% | {}/{}", state, CHANCE.get(), JUMPS.get(), HITS.get());
    let _ = hud::set_label(&text);
}

fn button(id: &str, label: &str, right: f32) -> Button {
    Button {
        id: id.to_string(),
        label: label.to_string(),
        anchor: Anchor::TopRight,
        offset: Point { x: right, y: 60.0 },
        size: Point { x: 40.0, y: 28.0 },
    }
}

fn buttons() {
    let toggle = if ON.get() { "ON" } else { "OFF" };
    let _ = touch::set_buttons(&[
        button("jr-minus", "-10", 96.0),
        button("jr-toggle", toggle, 52.0),
        button("jr-plus", "+10", 8.0),
    ]);
}

fn read_buttons() {
    let Ok(presses) = touch::read_presses() else {
        return;
    };
    for id in &presses {
        match id.as_str() {
            "jr-minus" => CHANCE.set(CHANCE.get().saturating_sub(10)),
            "jr-plus" => CHANCE.set((CHANCE.get() + 10).min(100)),
            "jr-toggle" => ON.set(!ON.get()),
            _ => {}
        }
    }
    if !presses.is_empty() {
        buttons();
        show();
    }
}

struct JumpReset;

impl Guest for JumpReset {
    fn init() {
        buttons();
        show();
    }

    fn frame() {
        read_buttons();
        let Ok(Some(m)) = gameplay::read_movement() else {
            return;
        };
        let now = (m.session, m.knockback_sequence);
        let before = LAST.replace(Some(now));
        let hit = matches!(before, Some((s, k)) if s == now.0 && k != now.1);
        if !hit || !m.eligible || !ON.get() {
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
