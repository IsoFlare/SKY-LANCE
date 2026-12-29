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
/// Food exhaustion for each lunge in flight: a quarter of a hunger point, small enough to keep going.
pub const LUNGE_EXHAUSTION: f32 = 1.0;
/// Outside creative, Lunge needs this much food.
pub const LUNGE_MIN_FOOD: i32 = 7;
/// Ticks between lunges while Attack or Use stays held in flight: two a second.
pub const LUNGE_REPEAT_TICKS: u32 = 10;
/// Shortest gap before another tap lunges again, in ticks.
pub const LUNGE_TAP_TICKS: u32 = 6;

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

/// The unit vector a body turned to `yaw` and `pitch` (degrees) looks along, as
/// `Entity.calculateViewVector` works it out.
pub fn look_vector(yaw: f32, pitch: f32) -> [f64; 3] {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()]
}

/// Whether a body moving at `before` ran into a wall: a tick later a sideways part of its speed
/// is exactly zero, which in play only a collision does (`Entity.move`).
pub fn hit_wall(before: [f64; 3], now: [f64; 3]) -> bool {
    [0, 2].into_iter().any(|axis| before[axis].abs() > 0.1 && now[axis] == 0.0)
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

/// What a lunge in flight needs.
#[derive(Clone, Copy, Debug)]
pub struct Lunger {
    pub alive: bool,
    pub spectator: bool,
    pub riding: bool,
    pub in_water: bool,
    /// Gliding on an Elytra or flying in creative: on the ground the game's own Lunge applies.
    pub flying: bool,
    /// The spear's level of Lunge.
    pub level: i32,
    pub spear_breaking: bool,
    pub creative: bool,
    pub food: i32,
}

/// Why no lunge happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Dead or spectating.
    Gone,
    Grounded,
    NoLunge,
    Riding,
    InWater,
    Breaking,
    Hungry,
}

pub fn refusal(l: &Lunger) -> Option<Refusal> {
    if !l.alive || l.spectator {
        Some(Refusal::Gone)
    } else if !l.flying {
        Some(Refusal::Grounded)
    } else if l.level <= 0 {
        Some(Refusal::NoLunge)
    } else if l.riding {
        Some(Refusal::Riding)
    } else if l.in_water {
        Some(Refusal::InWater)
    } else if l.spear_breaking {
        Some(Refusal::Breaking)
    } else if !l.creative && l.food < LUNGE_MIN_FOOD {
        Some(Refusal::Hungry)
    } else {
        None
    }
}

pub fn may_lunge(l: &Lunger) -> bool {
    refusal(l).is_none()
}

/// What to tell the player, for the refusals they can do something about.
pub fn explain(why: Refusal) -> Option<&'static str> {
    match why {
        Refusal::Gone | Refusal::Grounded => None,
        Refusal::NoLunge => Some("this spear has no Lunge enchantment"),
        Refusal::Riding => Some("can't lunge while riding"),
        Refusal::InWater => Some("can't lunge in water"),
        Refusal::Breaking => Some("your spear is about to break"),
        Refusal::Hungry => Some("too hungry to lunge (needs 7 food)"),
    }
}

/// Paces lunges off the Attack and Use buttons: one as soon as a button goes down, then one every
/// [`LUNGE_REPEAT_TICKS`] for as long as it stays down. A tap that comes too soon waits its turn.
#[derive(Debug, Default)]
pub struct Pacer {
    /// Ticks since the last lunge was due; None before the first.
    since: Option<u32>,
    /// A press still waiting for its lunge.
    queued: bool,
    was_down: bool,
    /// Lunges made since the buttons were last up.
    chain: u32,
    warned: bool,
}

impl Pacer {
    /// One client tick: `down` is whether a button is held now, `pressed` that the game reported a
    /// press since the last tick (a tap can come and go between two ticks). True when a lunge is due.
    pub fn tick(&mut self, down: bool, pressed: bool) -> bool {
        self.since = self.since.map(|s| s.saturating_add(1));
        let went_down = down && !self.was_down;
        self.was_down = down;
        self.queued |= pressed || went_down;
        if !down && !self.queued {
            (self.chain, self.warned) = (0, false);
            return false;
        }
        let since = self.since.unwrap_or(u32::MAX);
        let due = (self.queued && since >= LUNGE_TAP_TICKS) || (down && since >= LUNGE_REPEAT_TICKS);
        if due {
            self.since = Some(0);
            self.queued = false;
        }
        due
    }

    /// Counts a lunge that was made; gives how many this hold has made.
    pub fn lunged(&mut self) -> u32 {
        self.chain = self.chain.saturating_add(1);
        self.chain
    }

    /// True the first time in a hold, so a refusal is said once and not twice a second.
    pub fn warn_once(&mut self) -> bool {
        !std::mem::replace(&mut self.warned, true)
    }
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
        flying: true,
        level: 1,
        spear_breaking: false,
        creative: false,
        food: 7,
    };

    #[test]
    fn a_mid_air_lunge_needs_flight_lunge_and_food() {
        assert_eq!(refusal(&FLYING), None);
        // On the ground or falling, the game's own Lunge applies instead.
        assert_eq!(refusal(&Lunger { flying: false, ..FLYING }), Some(Refusal::Grounded));
        assert_eq!(refusal(&Lunger { level: 0, ..FLYING }), Some(Refusal::NoLunge));
        assert_eq!(refusal(&Lunger { food: 6, ..FLYING }), Some(Refusal::Hungry));
        assert_eq!(refusal(&Lunger { food: 0, creative: true, ..FLYING }), None);
        assert_eq!(refusal(&Lunger { in_water: true, ..FLYING }), Some(Refusal::InWater));
        assert_eq!(refusal(&Lunger { riding: true, ..FLYING }), Some(Refusal::Riding));
        assert_eq!(refusal(&Lunger { spectator: true, ..FLYING }), Some(Refusal::Gone));
        assert_eq!(refusal(&Lunger { alive: false, ..FLYING }), Some(Refusal::Gone));
        assert_eq!(refusal(&Lunger { spear_breaking: true, ..FLYING }), Some(Refusal::Breaking));
    }

    #[test]
    fn only_things_a_player_can_fix_are_said() {
        assert_eq!(explain(Refusal::Grounded), None);
        assert_eq!(explain(Refusal::Gone), None);
        for why in [Refusal::NoLunge, Refusal::Riding, Refusal::InWater, Refusal::Breaking, Refusal::Hungry] {
            assert!(explain(why).is_some(), "{why:?}");
        }
    }

    #[test]
    fn holding_a_button_lunges_at_once_then_twice_a_second() {
        let mut pacer = Pacer::default();
        let due: Vec<u32> = (0..61).filter(|_| pacer.tick(true, false)).collect();
        assert_eq!(due, [0, 10, 20, 30, 40, 50, 60]);
    }

    #[test]
    fn a_second_tap_waits_for_the_gap_and_is_not_lost() {
        let mut pacer = Pacer::default();
        assert!(pacer.tick(true, true));
        assert!(!pacer.tick(false, false));
        assert!(!pacer.tick(true, true));
        let due: Vec<u32> = (3..20).filter(|_| pacer.tick(false, false)).collect();
        assert_eq!(due, [LUNGE_TAP_TICKS]);
    }

    #[test]
    fn a_tap_shorter_than_a_tick_still_lunges() {
        let mut pacer = Pacer::default();
        assert!(pacer.tick(false, true));
        assert!(!pacer.tick(false, false));
    }

    #[test]
    fn a_press_seen_twice_is_one_lunge() {
        // The game's press report and the held button arrive in the same tick.
        let mut pacer = Pacer::default();
        assert!(pacer.tick(true, true));
        let due = (1..10).filter(|_| pacer.tick(true, false)).count();
        assert_eq!(due, 0);
    }

    #[test]
    fn letting_go_starts_the_count_and_the_warning_over() {
        let mut pacer = Pacer::default();
        assert!(pacer.tick(true, true));
        assert_eq!((pacer.lunged(), pacer.lunged()), (1, 2));
        assert!(pacer.warn_once() && !pacer.warn_once());
        pacer.tick(false, false);
        assert_eq!(pacer.lunged(), 1);
        assert!(pacer.warn_once());
    }

    #[test]
    fn holding_keeps_you_flying_fast_even_with_lunge_one() {
        for level in 1..=3 {
            let mut pacer = Pacer::default();
            let mut velocity = [0.0_f64; 3];
            let mut slowest = f64::MAX;
            for tick in 0..200 {
                if pacer.tick(true, false) {
                    let add = air_push(velocity, [0.0, 0.0, lunge_strength(level)]);
                    velocity = std::array::from_fn(|i| velocity[i] + add[i]);
                }
                // An Elytra keeps 99% of its speed each tick.
                velocity = velocity.map(|v| v * 0.99);
                if tick >= 100 {
                    slowest = slowest.min(length(velocity));
                }
                assert!(length(velocity) <= MAX_AIR_SPEED + 1e-9);
            }
            assert!(slowest > 2.0, "level {level}: {slowest}");
        }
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
    fn the_look_vector_points_where_the_game_says() {
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-6);
        // Yaw 0 faces south (+Z), 90 west (-X), -90 east (+X), 180 north (-Z).
        assert!(near(look_vector(0.0, 0.0), [0.0, 0.0, 1.0]));
        assert!(near(look_vector(90.0, 0.0), [-1.0, 0.0, 0.0]));
        assert!(near(look_vector(-90.0, 0.0), [1.0, 0.0, 0.0]));
        assert!(near(look_vector(180.0, 0.0), [0.0, 0.0, -1.0]));
        // Negative pitch looks up.
        assert!(near(look_vector(37.0, -90.0), [0.0, 1.0, 0.0]));
        assert!(near(look_vector(-200.0, 90.0), [0.0, -1.0, 0.0]));
        let slant = look_vector(725.0, -33.0);
        assert!((length(slant) - 1.0).abs() < 1e-9 && slant[1] > 0.0);
    }

    #[test]
    fn only_a_wall_stops_a_sideways_speed_dead() {
        assert!(hit_wall([1.5, 0.2, 0.3], [0.0, 0.1, 0.29]));
        assert!(hit_wall([0.0, 0.0, -2.0], [0.0, -0.1, -0.0]));
        // Slowing down, turning and hitting a floor or ceiling are not walls.
        assert!(!hit_wall([1.5, 0.2, 0.3], [1.4, 0.0, 0.29]));
        assert!(!hit_wall([1.5, 0.0, 0.0], [-0.3, 0.0, 0.0]));
        assert!(!hit_wall([0.05, -1.0, 0.0], [0.0, 0.0, 0.0]));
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
