//! The launch rules, kept free of the game so they can be tested.

/// A spear's use time: released with `time_left` ticks left, it was held for the rest.
pub const USE_DURATION: i32 = 72000;
/// Ticks a launch spins for, as a trident's Riptide does.
pub const SPIN_TICKS: u32 = 20;
/// Damage the spin deals to the first mob it touches, as Riptide's.
pub const SPIN_DAMAGE: f32 = 8.0;
/// Shortest gap between two launches from one player, in ticks.
pub const COOLDOWN_TICKS: i32 = 5;
/// The hop that lifts a player standing on the ground first, as Riptide does.
pub const GROUND_HOP: f64 = 1.199_999_9;
/// Wind-up for a spear that states none.
pub const DEFAULT_WIND_UP: i32 = 10;

/// Fastest that launches and lunges can stack up to in mid-air, in blocks per tick.
pub const MAX_AIR_SPEED: f64 = 3.5;
/// The dash each level of Lunge gives, as on the ground.
pub const LUNGE_PER_LEVEL: f64 = 0.458;
/// Food exhaustion per level of Lunge, as on the ground.
pub const LUNGE_EXHAUSTION: f32 = 4.0;
/// Outside creative, Lunge needs this much food.
pub const LUNGE_MIN_FOOD: i32 = 7;

pub fn lunge_strength(level: i32) -> f64 {
    f64::from(level.max(0)) * LUNGE_PER_LEVEL
}

pub fn lunge_sound(level: i32) -> &'static str {
    match level {
        ..=1 => "minecraft:item.spear.lunge_1",
        2 => "minecraft:item.spear.lunge_2",
        _ => "minecraft:item.spear.lunge_3",
    }
}

fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|a| a * a).sum::<f64>().sqrt()
}

/// What to add to a mid-air `velocity` for a `push`: the push itself, held back where the
/// sum would pass [`MAX_AIR_SPEED`]. A dive already faster than that keeps its speed.
pub fn air_push(velocity: [f64; 3], push: [f64; 3]) -> [f64; 3] {
    let sum: [f64; 3] = std::array::from_fn(|i| velocity[i] + push[i]);
    let (speed, limit) = (length(sum), length(velocity).max(MAX_AIR_SPEED));
    if speed <= limit {
        return push;
    }
    std::array::from_fn(|i| sum[i] * (limit / speed) - velocity[i])
}

/// What a jab needs to lunge in flight.
#[derive(Clone, Copy, Debug)]
pub struct Lunger {
    pub alive: bool,
    pub spectator: bool,
    pub riding: bool,
    pub in_water: bool,
    /// Gliding with a usable Elytra: where the game's own Lunge stops working.
    pub gliding: bool,
    /// The spear's level of Lunge.
    pub level: i32,
    pub spear_breaking: bool,
    pub creative: bool,
    pub food: i32,
}

pub fn may_lunge(l: &Lunger) -> bool {
    l.alive
        && !l.spectator
        && !l.riding
        && !l.in_water
        && l.gliding
        && l.level > 0
        && !l.spear_breaking
        && (l.creative || l.food >= LUNGE_MIN_FOOD)
}

pub fn held_ticks(time_left: i32) -> i32 {
    USE_DURATION.saturating_sub(time_left).max(0)
}

/// Launch speed in blocks per tick. Better spears launch harder.
pub fn strength(spear: &str) -> f64 {
    match spear {
        "minecraft:wooden_spear" | "minecraft:golden_spear" => 1.5,
        "minecraft:stone_spear" | "minecraft:copper_spear" => 2.0,
        "minecraft:iron_spear" => 2.25,
        "minecraft:diamond_spear" => 2.75,
        "minecraft:netherite_spear" => 3.0,
        _ => 2.25,
    }
}

/// The Riptide sound matching a launch speed.
pub fn sound(speed: f64) -> &'static str {
    if speed >= 2.75 {
        "minecraft:item.trident.riptide_3"
    } else if speed >= 2.25 {
        "minecraft:item.trident.riptide_2"
    } else {
        "minecraft:item.trident.riptide_1"
    }
}

/// Whether the next point of wear breaks the item (`ItemStack.nextDamageWillBreak`).
pub fn about_to_break(damage: u32, max: Option<u32>, unbreakable: bool) -> bool {
    match max {
        Some(max) if !unbreakable => damage.saturating_add(1) >= max,
        _ => false,
    }
}

/// What a release needs to launch.
#[derive(Clone, Copy, Debug)]
pub struct Launcher {
    pub alive: bool,
    pub spectator: bool,
    pub riding: bool,
    /// An Elytra, or another glider, that is not about to break.
    pub glider: bool,
    pub spear_breaking: bool,
    pub held: i32,
    pub wind_up: i32,
}

pub fn may_launch(l: &Launcher) -> bool {
    l.alive && !l.spectator && !l.riding && l.glider && !l.spear_breaking && l.held >= l.wind_up
}

/// Whether a launch at `now` comes too soon after one at `last`.
pub fn on_cooldown(last: Option<i32>, now: i32) -> bool {
    last.is_some_and(|last| (0..COOLDOWN_TICKS).contains(&now.wrapping_sub(last)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: Launcher = Launcher {
        alive: true,
        spectator: false,
        riding: false,
        glider: true,
        spear_breaking: false,
        held: 8,
        wind_up: 8,
    };

    #[test]
    fn a_launch_needs_everything() {
        assert!(may_launch(&READY));
        assert!(!may_launch(&Launcher { alive: false, ..READY }));
        assert!(!may_launch(&Launcher { spectator: true, ..READY }));
        assert!(!may_launch(&Launcher { riding: true, ..READY }));
        assert!(!may_launch(&Launcher { glider: false, ..READY }));
        assert!(!may_launch(&Launcher { spear_breaking: true, ..READY }));
        assert!(!may_launch(&Launcher { held: 7, ..READY }));
    }

    const FLYING: Lunger = Lunger {
        alive: true,
        spectator: false,
        riding: false,
        in_water: false,
        gliding: true,
        level: 1,
        spear_breaking: false,
        creative: false,
        food: 7,
    };

    #[test]
    fn a_mid_air_lunge_needs_flight_lunge_and_food() {
        assert!(may_lunge(&FLYING));
        // On the ground or falling, the game's own Lunge applies instead.
        assert!(!may_lunge(&Lunger { gliding: false, ..FLYING }));
        assert!(!may_lunge(&Lunger { level: 0, ..FLYING }));
        assert!(!may_lunge(&Lunger { food: 6, ..FLYING }));
        assert!(may_lunge(&Lunger { food: 0, creative: true, ..FLYING }));
        assert!(!may_lunge(&Lunger { in_water: true, ..FLYING }));
        assert!(!may_lunge(&Lunger { riding: true, ..FLYING }));
        assert!(!may_lunge(&Lunger { spectator: true, ..FLYING }));
        assert!(!may_lunge(&Lunger { alive: false, ..FLYING }));
        assert!(!may_lunge(&Lunger { spear_breaking: true, ..FLYING }));
    }

    #[test]
    fn repeated_boosts_stack_up_to_a_top_speed_and_no_further() {
        let push = [0.0, 0.0, lunge_strength(3)];
        let mut velocity = [0.0; 3];
        for _ in 0..20 {
            let add = air_push(velocity, push);
            velocity = std::array::from_fn(|i| velocity[i] + add[i]);
        }
        assert!((length(velocity) - MAX_AIR_SPEED).abs() < 1e-9, "{velocity:?}");
        // A slow start gets the whole push.
        assert_eq!(air_push([0.0, -0.5, 0.0], push), push);
        // A faster dive is turned by a boost but never slowed by the limit.
        let dive = [0.0, -5.0, 0.0];
        let add = air_push(dive, push);
        let after: [f64; 3] = std::array::from_fn(|i| dive[i] + add[i]);
        assert!((length(after) - 5.0).abs() < 1e-9 && after[2] > 0.0, "{after:?}");
        // The strongest single launch from standing is never held back.
        assert_eq!(air_push([0.0; 3], [strength("minecraft:netherite_spear"), 0.0, 0.0])[0], 3.0);
    }

    #[test]
    fn lunge_grows_with_its_level() {
        assert!((lunge_strength(1) - 0.458).abs() < 1e-12);
        assert!((lunge_strength(3) - 1.374).abs() < 1e-12);
        assert_eq!(lunge_sound(1), "minecraft:item.spear.lunge_1");
        assert_eq!(lunge_sound(5), "minecraft:item.spear.lunge_3");
    }

    #[test]
    fn held_time_counts_from_the_use_duration() {
        assert_eq!(held_ticks(USE_DURATION), 0);
        assert_eq!(held_ticks(USE_DURATION - 15), 15);
        assert_eq!(held_ticks(i32::MIN), i32::MAX);
        assert_eq!(held_ticks(USE_DURATION + 5), 0);
    }

    #[test]
    fn better_spears_launch_harder_with_louder_sounds() {
        let order = ["wooden", "stone", "iron", "diamond", "netherite"];
        let speeds: Vec<f64> =
            order.iter().map(|m| strength(&format!("minecraft:{m}_spear"))).collect();
        assert!(speeds.windows(2).all(|pair| pair[0] < pair[1]), "{speeds:?}");
        assert_eq!(sound(1.5), "minecraft:item.trident.riptide_1");
        assert_eq!(sound(2.25), "minecraft:item.trident.riptide_2");
        assert_eq!(sound(3.0), "minecraft:item.trident.riptide_3");
    }

    #[test]
    fn an_item_about_to_break_is_refused() {
        assert!(about_to_break(431, Some(432), false));
        assert!(!about_to_break(430, Some(432), false));
        assert!(!about_to_break(431, Some(432), true));
        assert!(!about_to_break(9999, None, false));
    }

    #[test]
    fn cooldown_covers_a_few_ticks_and_survives_a_new_world() {
        assert!(on_cooldown(Some(100), 100));
        assert!(on_cooldown(Some(100), 104));
        assert!(!on_cooldown(Some(100), 105));
        assert!(!on_cooldown(Some(100), 3));
        assert!(!on_cooldown(None, 0));
    }
}
