//! The launcher's own spin: how long it lasts, what it touches, and the Elytra's flap.

use crate::Shared;
use mod_api::*;
use std::f32::consts::{FRAC_PI_4, PI};
use std::ops::ControlFlow;

/// Elytra wing angles `[x, y, z]`, eased toward a target each tick as the game does.
#[derive(Clone, Copy, Debug)]
pub struct Wings {
    now: [f32; 3],
    before: [f32; 3],
}

impl Default for Wings {
    fn default() -> Self {
        let rest = wing_target(false, [0.0; 3], false);
        Self { now: rest, before: rest }
    }
}

impl Wings {
    pub fn step(&mut self, target: [f32; 3]) {
        self.before = self.now;
        for i in 0..3 {
            self.now[i] += (target[i] - self.now[i]) * 0.3;
        }
    }

    pub fn at(&self, partial: f32) -> [f32; 3] {
        std::array::from_fn(|i| self.before[i] + (self.now[i] - self.before[i]) * partial)
    }
}

/// Where the wings head for, as `ElytraAnimationState` decides.
pub fn wing_target(gliding: bool, velocity: [f64; 3], crouching: bool) -> [f32; 3] {
    if gliding {
        let mut open = 1.0;
        let length = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
        if velocity[1] < 0.0 && length > 1e-7 {
            open = 1.0 - (-velocity[1] / length).powf(1.5);
        }
        let open = open as f32;
        let lerp = |a: f32, b: f32| a + (b - a) * open;
        [lerp(PI / 12.0, PI / 9.0), 0.0, lerp(-PI / 12.0, -PI / 2.0)]
    } else if crouching {
        [0.698_131_7, 0.087_266_46, -FRAC_PI_4]
    } else {
        [PI / 12.0, 0.0, -PI / 12.0]
    }
}

/// The local player's spin and the little state the visuals need from last tick.
#[derive(Default)]
pub struct Spin {
    owner: Option<u32>,
    ticks: u32,
    pub glide: u32,
    pub elytra: bool,
    pub crouching: bool,
    pub wings: Wings,
    bounds: Option<[[f64; 3]; 2]>,
    /// The body's speed a tick ago, or as the launch left it, to tell when a wall stops it.
    velocity: [f64; 3],
}

impl Spin {
    /// Starts the spin of a `player` just launched to `velocity`.
    pub fn start(&mut self, player: u32, velocity: [f64; 3]) {
        if self.owner != Some(player) {
            *self = Spin { owner: Some(player), ..Spin::default() };
        }
        self.ticks = crate::rules::SPIN_TICKS;
        self.velocity = velocity;
    }

    /// Whether `entity` is the local player and spinning.
    pub fn spinning(&self, entity: u32) -> bool {
        self.ticks > 0 && self.owner == Some(entity)
    }
}

enum Contact {
    Living,
    Other,
    Nothing,
}

fn union(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> ([f64; 3], [f64; 3]) {
    (
        std::array::from_fn(|i| a[0][i].min(b[0][i])),
        std::array::from_fn(|i| a[1][i].max(b[1][i])),
    )
}

/// What the spinning body met this tick (`checkAutoSpinAttack`).
fn contact(
    shared: &Shared,
    host: &dyn ClientHost,
    body: EntityRef,
    before: Option<[[f64; 3]; 2]>,
    now: Option<[[f64; 3]; 2]>,
) -> Contact {
    let (Some(now), Some(level)) = (now, body.level(host)) else {
        return Contact::Other;
    };
    let (min, max) = union(before.unwrap_or(now), now);
    let living = shared.living_types();
    let mut found = Contact::Nothing;
    let _ = level.visit_entities_in(host, min, max, &mut |other| {
        if other.id() == body.id() {
            return ControlFlow::Continue(());
        }
        let Some(kind) = other.kind(host).and_then(|kind| kind.id(host)) else {
            return ControlFlow::Continue(());
        };
        let kind = kind.as_str();
        // Spectators are never hit.
        if kind == "minecraft:player" && other.spectator(host) == Some(true) {
            return ControlFlow::Continue(());
        }
        if living.contains(kind) {
            found = Contact::Living;
            return ControlFlow::Break(());
        }
        found = Contact::Other;
        ControlFlow::Continue(())
    });
    found
}

/// Runs after the player has moved each tick.
pub fn tick(shared: &Shared, host: &mut dyn ClientHost) {
    let view: &dyn ClientHost = host;
    let Some(player) = view.local_player() else {
        *shared.spin() = Spin::default();
        return;
    };
    let body = player.entity();
    let pose = body.pose(view);
    let velocity = body.delta_movement(view).unwrap_or_default();
    let bounds = body.bounding_box(view);
    let gliding = pose == Some("fall_flying");
    let crouching = pose == Some("crouching");
    let elytra = view
        .living(body)
        .and_then(|living| {
            living.with_equipment(view, EquipmentSlot::Chest, |worn| {
                worn.item().id(view) == Some("minecraft:elytra")
            })
        })
        .unwrap_or(false);
    let stopped = body.is_alive(view) != Some(true) || body.vehicle(view).is_some();
    let rebound;
    {
        let mut spin = shared.spin();
        if spin.owner != Some(body.id()) {
            *spin = Spin { owner: Some(body.id()), ..Spin::default() };
        }
        let before = std::mem::replace(&mut spin.bounds, bounds);
        let was = std::mem::replace(&mut spin.velocity, velocity);
        spin.glide = if gliding { spin.glide.saturating_add(1) } else { 0 };
        spin.crouching = crouching;
        spin.elytra = elytra;
        spin.wings.step(wing_target(gliding, velocity, crouching));
        if spin.ticks == 0 {
            return;
        }
        if stopped {
            spin.ticks = 0;
            return;
        }
        spin.ticks -= 1;
        rebound = match contact(shared, view, body, before, bounds) {
            Contact::Living => {
                spin.ticks = 0;
                true
            }
            Contact::Nothing if crate::rules::hit_wall(was, velocity) => {
                spin.ticks = 0;
                false
            }
            _ => false,
        };
    }
    if rebound {
        // Bounce off the mob, as a Riptide spin does.
        let _ = body.push(host, velocity.map(|v| v * -1.2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spin_lasts_only_for_its_own_player() {
        let mut spin = Spin::default();
        assert!(!spin.spinning(7));
        spin.start(7, [0.0; 3]);
        assert!(spin.spinning(7));
        assert!(!spin.spinning(8));
        spin.start(9, [0.0; 3]);
        assert!(spin.spinning(9) && !spin.spinning(7));
    }

    #[test]
    fn wings_open_fully_level_and_fold_in_a_dive() {
        let level = wing_target(true, [1.0, 0.0, 0.0], false);
        assert!((level[2] + PI / 2.0).abs() < 1e-6);
        let dive = wing_target(true, [0.0, -1.0, 0.0], false);
        assert!((dive[2] + PI / 12.0).abs() < 1e-6);
        let mut wings = Wings::default();
        wings.step(level);
        assert!(wings.at(1.0)[2] < wings.at(0.0)[2]);
    }

    #[test]
    fn the_hit_box_covers_both_ticks() {
        let (min, max) = union([[0.0; 3], [1.0; 3]], [[2.0, -1.0, 0.0], [3.0, 0.5, 1.0]]);
        assert_eq!(min, [0.0, -1.0, 0.0]);
        assert_eq!(max, [3.0, 1.0, 1.0]);
    }
}
