//! Lunge in flight. The game switches the Lunge enchantment off while gliding; with this, a jab
//! with a Lunge spear still shoots you forward there, where you look, at the same cost.

use crate::{Shared, gear, rules};
use mod_api::*;

pub const CHANNEL: &str = "sky_lance:lunge";

/// A jab in flight that lunged.
#[derive(Wire, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lunge {
    pub level: i32,
}

/// What the jabbing player holds and wears, as either side sees it.
fn lunger(host: &dyn Host, player: PlayerRef, living: LivingRef) -> Option<rules::Lunger> {
    let body = player.entity();
    let spear = living.with_hand_item(host, Hand::Main, |held| held.project()).flatten()?;
    if !gear::is_spear(host, &spear) {
        return None;
    }
    let glider = living
        .with_equipment(host, EquipmentSlot::Chest, |worn| worn.project())
        .flatten()
        .is_some_and(|chest| gear::usable_glider(host, &chest));
    let state = rules::Lunger {
        alive: body.is_alive(host) == Some(true),
        spectator: player.is_spectator(host) == Some(true),
        riding: body.vehicle(host).is_some(),
        in_water: body.is_in_water(host) == Some(true),
        gliding: glider,
        level: gear::enchantment_level(host, &spear, "minecraft:lunge"),
        spear_breaking: gear::breaking(host, &spear),
        creative: player.is_creative(host) == Some(true),
        food: player.food(host).map_or(0, |food| food.level),
    };
    Some(state)
}

/// The player's own screen: a jab the game is about to make.
pub fn on_jab(shared: &Shared, host: &mut dyn ClientHost) {
    let Some(token) = shared.lunge.get() else {
        return;
    };
    if !host.has_channel(&PayloadId(CHANNEL.into())) {
        return;
    }
    let view: &dyn ClientHost = host;
    let Some(player) = view.local_player() else {
        return;
    };
    let body = player.entity();
    let Some(living) = view.living(body) else {
        return;
    };
    let Some(mut state) = lunger(view, player, living) else {
        return;
    };
    state.gliding &= body.pose(view) == Some("fall_flying");
    if !rules::may_lunge(&state) {
        return;
    }
    let Some(look) = body.view_vector(view) else {
        return;
    };
    let velocity = body.delta_movement(view).unwrap_or_default();
    let speed = rules::lunge_strength(state.level);
    let push = rules::air_push(velocity, look.map(|v| v * speed));
    let _ = body.push(host, push);
    let _ = token.send(host, &Lunge { level: state.level });
}

/// The world: checks the jab, then takes its cost and sounds it.
pub fn on_server(shared: &Shared, _message: Lunge, ctx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = ctx.player().map_err(|e| format!("Sky Lance: {e:?}"))?;
    let host = ctx.server_host().map_err(|e| format!("Sky Lance: {e:?}"))?;
    let body = player.entity();
    let view: &dyn ServerHost = host;
    let Some(living) = view.living(body) else {
        return Ok(());
    };
    let Some(mut state) = lunger(view, player, living) else {
        return Ok(());
    };
    // The client saw the glide; a player on the ground is certainly not in one.
    state.gliding &= body.on_ground(view) != Some(true);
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
    let look = body.view_vector(view);
    let at = body.position(view);
    let level = body.level(view);
    let _ = living.hurt_and_break(host, EquipmentSlot::MainHand, 1);
    let _ = player.add_exhaustion(host, rules::LUNGE_EXHAUSTION * state.level as f32);
    if let (Some(level), Some(at)) = (level, at) {
        let _ = level.play_sound(host, rules::lunge_sound(state.level), at, SoundSource::Players, 1.0, 1.0, None);
    }
    // Sends the dash to the players watching; the lunger's own screen already moved.
    if let Some(look) = look {
        let _ = body.push(host, look.map(|v| v * speed));
    }
    Ok(())
}
