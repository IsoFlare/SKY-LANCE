//! Lunge in flight. The game switches the Lunge enchantment off while gliding. With this, holding
//! Attack or Use with a Lunge spear keeps shooting you forward where you look, for as long as you
//! hold it.

use crate::{Shared, gear, rules};
use mod_api::*;
use std::sync::atomic::Ordering;

pub const CHANNEL: &str = "sky_lance:lunge";
/// Starts every line said over the hotbar, so the version running is never in doubt.
pub const NAME: &str = "Sky Lance 1.2.0";

/// A lunge made in flight.
#[derive(Wire, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunge {
    pub level: i32,
}

/// What the player holds and wears, as either side sees it, and whether a usable Elytra is on.
/// None without a spear in the main hand. `flying` is left for the caller to settle.
fn lunger(host: &dyn Host, player: PlayerRef, living: LivingRef) -> Option<(rules::Lunger, bool)> {
    let body = player.entity();
    let spear = living.with_hand_item(host, Hand::Main, |held| held.project()).flatten()?;
    if !gear::is_spear(host, &spear) {
        return None;
    }
    let elytra = living
        .with_equipment(host, EquipmentSlot::Chest, |worn| worn.project())
        .flatten()
        .is_some_and(|chest| gear::usable_glider(host, &chest));
    let state = rules::Lunger {
        alive: body.is_alive(host) == Some(true),
        spectator: player.is_spectator(host) == Some(true),
        riding: body.vehicle(host).is_some(),
        in_water: body.is_in_water(host) == Some(true),
        flying: false,
        level: gear::enchantment_level(host, &spear, "minecraft:lunge"),
        spear_breaking: gear::breaking(host, &spear),
        creative: player.is_creative(host) == Some(true),
        food: player.food(host).map_or(0, |food| food.level),
    };
    Some((state, elytra))
}

/// Flying the creative way, as this side knows it.
fn creative_flying(host: &dyn Host, player: PlayerRef) -> bool {
    player.abilities(host).is_some_and(|abilities| abilities.flying)
}

/// Whether a game button is held: the on-screen ones, a controller's, or a mouse button.
fn held(host: &dyn ClientHost, mapping: &str) -> bool {
    host.vanilla_key_mapping(mapping)
        .and_then(|found| found.is_down(host))
        .unwrap_or(false)
}

fn say(host: &mut dyn ClientHost, what: &str) {
    let _ = host.set_overlay_message(Text::literal(format!("{NAME}: {what}")), false);
}

/// The player's own screen, every tick: a lunge as soon as Attack or Use goes down, then two a
/// second for as long as it stays down.
pub fn client_tick(shared: &Shared, host: &mut dyn ClientHost) {
    let pressed = shared.pressed.swap(false, Ordering::Relaxed);
    let Some(token) = shared.lunge.get() else {
        return;
    };
    let view: &dyn ClientHost = host;
    // With a screen open the buttons belong to the screen.
    let playing = view.playing();
    let down = playing && (held(view, "key.attack") || held(view, "key.use"));
    if !shared.pacer().tick(down, playing && pressed) {
        return;
    }
    let Some(player) = view.local_player() else {
        return;
    };
    let body = player.entity();
    let Some(living) = view.living(body) else {
        return;
    };
    let Some((mut state, elytra)) = lunger(view, player, living) else {
        return;
    };
    state.flying = creative_flying(view, player) || (elytra && body.pose(view) == Some("fall_flying"));
    if let Some(why) = rules::refusal(&state) {
        if let Some(text) = rules::explain(why)
            && shared.pacer().warn_once()
        {
            say(host, text);
        }
        return;
    }
    let Some(look) = crate::look(view, body) else {
        return;
    };
    let velocity = body.delta_movement(view).unwrap_or_default();
    if !host.has_channel(&PayloadId(CHANNEL.into())) {
        if shared.pacer().warn_once() {
            say(host, "the server needs Sky Lance too");
        }
        return;
    }
    let speed = rules::lunge_strength(state.level);
    let push = rules::air_push(velocity, look.map(|v| v * speed));
    let _ = body.push(host, push);
    let _ = token.send(host, &Lunge { level: state.level });
    let chain = shared.pacer().lunged();
    say(host, &format!("lunge x{chain}"));
}

/// The world: checks the lunge, then takes its cost and sounds it.
pub fn on_server(shared: &Shared, _message: Lunge, ctx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = ctx.player().map_err(|e| format!("Sky Lance: {e:?}"))?;
    let host = ctx.server_host().map_err(|e| format!("Sky Lance: {e:?}"))?;
    let body = player.entity();
    let view: &dyn ServerHost = host;
    let Some(living) = view.living(body) else {
        return Ok(());
    };
    let Some((mut state, elytra)) = lunger(view, player, living) else {
        return Ok(());
    };
    // The client saw the flight; a player standing on the ground is certainly not gliding.
    state.flying = creative_flying(view, player) || (elytra && body.on_ground(view) != Some(true));
    let Some(now) = body.tick_count(view).filter(|_| rules::may_lunge(&state)) else {
        return Ok(());
    };
    {
        let mut last = shared.lunges();
        let id = player.uuid();
        if rules::on_cooldown(last.get(&id).copied(), now) {
            return Ok(());
        }
        last.insert(id, now);
    }
    let speed = rules::lunge_strength(state.level);
    let look = crate::look(view, body);
    let at = body.position(view);
    let level = body.level(view);
    let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, 1);
    let _ = player.add_exhaustion(host, rules::LUNGE_EXHAUSTION);
    if let (Some(level), Some(at)) = (level, at) {
        let _ = level.play_sound(host, rules::lunge_sound(state.level), at, SoundSource::Players, 1.0, 1.0, None);
    }
    // Sends the dash to the players watching; the lunger's own screen already moved.
    if let Some(look) = look {
        let _ = body.push(host, look.map(|v| v * speed));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_name_says_the_version_it_is() {
        assert_eq!(super::NAME, concat!("Sky Lance ", env!("CARGO_PKG_VERSION")));
    }
}
