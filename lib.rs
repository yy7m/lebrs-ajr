use std::cell::Cell;

use mod_api::bindings::{
    Guest,
    cinnabar::extension::{
        gameplay, hud,
        touch::{self, Anchor, Button, Point},
    },
};

/// Starting chance to jump after each hit, 0 to 100.
const START_CHANCE: u64 = 100;
/// Quiet time (20 ticks = 1 second) after which a hit starts a new trade.
const TRADE_GAP_TICKS: u64 = 40;

thread_local! {
    static NEED_SPRINT: Cell<bool> = Cell::new(false);
    static SKIP_FIRST: Cell<bool> = Cell::new(false);
    static WAS_GROUND: Cell<bool> = Cell::new(false);
    static LAST_HIT: Cell<Option<u64>> = Cell::new(None); // tick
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
        size: Point { x: 56.0, y: 28.0 },
    }
}

fn buttons() {
    let on = if ON.get() { "ON" } else { "OFF" };
    let chance = format!("{}%", CHANCE.get());
    let sprint = if NEED_SPRINT.get() { "SPR ON" } else { "SPR OFF" };
    let first = if SKIP_FIRST.get() { "1ST ON" } else { "1ST OFF" };
    let _ = touch::set_buttons(&[
        button("jr-first", first, 188.0),
        button("jr-sprint", sprint, 128.0),
        button("jr-chance", &chance, 68.0),
        button("jr-toggle", on, 8.0),
    ]);
}

fn read_buttons() {
    let Ok(presses) = touch::read_presses() else {
        return;
    };
    for id in &presses {
        match id.as_str() {
            // 10, 20, ... 100, then back to 10.
            "jr-chance" => CHANCE.set(CHANCE.get() % 100 + 10),
            "jr-toggle" => ON.set(!ON.get()),
            "jr-sprint" => NEED_SPRINT.set(!NEED_SPRINT.get()),
            "jr-first" => SKIP_FIRST.set(!SKIP_FIRST.get()),
            _ => {}
        }
    }
    if !presses.is_empty() {
        buttons();
        show();
    }
}

fn sprinting() -> bool {
    matches!(gameplay::read_movement_input(), Ok(Some(i)) if i.sprint)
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
        // Ground state from the frame before, in case the knockback already lifted us.
        let grounded = WAS_GROUND.replace(m.on_ground) || m.on_ground;
        let hit = matches!(before, Some((s, k)) if s == now.0 && k != now.1);
        if !hit {
            return;
        }
        let first = LAST_HIT
            .replace(Some(m.tick))
            .is_none_or(|t| m.tick.saturating_sub(t) > TRADE_GAP_TICKS);
        if !ON.get() || !m.eligible || !grounded {
            return;
        }
        if (SKIP_FIRST.get() && first) || (NEED_SPRINT.get() && !sprinting()) {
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
