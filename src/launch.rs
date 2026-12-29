//! Letting go of a charged spear: the player's own screen launches them at once, and tells
//! the world, which checks it, wears the spear, spins and plays the sound.

use crate::{Shared, gear, rules, visuals};
use mod_api::*;

pub const CHANNEL: &str = "sky_lance:launch";

#[derive(Wire, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launch {
    pub off_hand: bool,
}

/// Which hand let go: the one holding the released stack, the main hand first.
fn used_hand(used: &ItemStack, main: Option<&ItemStack>, off: Option<&ItemStack>) -> Option<Hand> {
    let same = |held: Option<&ItemStack>| held == Some(used);
    let like = |held: Option<&ItemStack>| held.is_some_and(|held| held.item() == used.item());
    if same(main) {
        Some(Hand::Main)
    } else if same(off) {
        Some(Hand::Off)
    } else if like(main) {
        Some(Hand::Main)
    } else {
        like(off).then_some(Hand::Off)
    }
}

pub fn on_release(shared: &Shared, host: &mut dyn ClientHost, event: &mut ReleaseUsingEvent<'_>) {
    // Without the mod on the server there is nothing to launch with.
    let Some(token) = shared.channel.get() else {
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
    // The release also runs for other players this screen sees; only launch our own.
    if event.entity != Some(body.id() as i32) {
        return;
    }
    let Some(living) = view.living(body) else {
        return;
    };
    let main = living.with_hand_item(view, Hand::Main, |held| held.project()).flatten();
    let off = living.with_hand_item(view, Hand::Off, |held| held.project()).flatten();
    let Some(hand) = used_hand(event.stack, main.as_ref(), off.as_ref()) else {
        return;
    };
    let glider = living
        .with_equipment(view, EquipmentSlot::Chest, |worn| worn.project())
        .flatten()
        .is_some_and(|chest| gear::usable_glider(view, &chest));
    let ready = rules::may_launch(&rules::Launcher {
        alive: body.is_alive(view).unwrap_or(false),
        spectator: player.is_spectator(view).unwrap_or(false),
        riding: body.vehicle(view).is_some(),
        glider,
        spear_breaking: gear::breaking(view, event.stack),
        held: rules::held_ticks(event.time_left),
        wind_up: gear::wind_up(view, event.stack),
    });
    if !ready {
        return;
    }
    let Some(look) = crate::look(view, body) else {
        return;
    };
    let speed = rules::strength(event.stack.item().id(view).unwrap_or_default());
    let grounded = body.on_ground(view).unwrap_or(false);
    let velocity = body.delta_movement(view).unwrap_or_default();
    let mut push = look.map(|v| v * speed);
    if !grounded {
        push = rules::air_push(velocity, push);
    }
    let _ = body.push(host, push);
    if grounded {
        let _ = body.move_by(host, [0.0, rules::GROUND_HOP, 0.0], MoveCause::SelfMovement);
    }
    visuals::ensure_models(shared, host);
    shared.spin().start(body.id(), std::array::from_fn(|i| velocity[i] + push[i]));
    event.used = true;
    let _ = token.send(host, &Launch { off_hand: hand == Hand::Off });
}

pub fn on_server(shared: &Shared, message: Launch, ctx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = ctx.player().map_err(|e| format!("Sky Lance: {e:?}"))?;
    let host = ctx.server_host().map_err(|e| format!("Sky Lance: {e:?}"))?;
    let body = player.entity();
    let view: &dyn ServerHost = host;
    let Some(living) = view.living(body) else {
        return Ok(());
    };
    let (hand, slot) = if message.off_hand {
        (Hand::Off, EquipmentSlot::OffHand)
    } else {
        (Hand::Main, EquipmentSlot::MainHand)
    };
    let Some(spear) = living.with_hand_item(view, hand, |held| held.project()).flatten() else {
        return Ok(());
    };
    let glider = living
        .with_equipment(view, EquipmentSlot::Chest, |worn| worn.project())
        .flatten()
        .is_some_and(|chest| gear::usable_glider(view, &chest));
    // The client counted the charge; the world checks everything else.
    let allowed = body.is_alive(view) == Some(true)
        && player.is_spectator(view) != Some(true)
        && body.vehicle(view).is_none()
        && glider
        && gear::is_spear(view, &spear)
        && !gear::breaking(view, &spear);
    let Some(now) = body.tick_count(view).filter(|_| allowed) else {
        return Ok(());
    };
    {
        let mut last = shared.cooldowns();
        let id = player.uuid();
        if rules::on_cooldown(last.get(&id).copied(), now) {
            return Ok(());
        }
        last.insert(id, now);
    }
    let Some(look) = crate::look(view, body) else {
        return Ok(());
    };
    let speed = rules::strength(spear.item().id(view).unwrap_or_default());
    let at = body.position(view);
    let level = body.level(view);
    let _ = living.hurt_and_break(host, slot, 1);
    let _ = living.set_riptiding(host, rules::SPIN_TICKS as i32, rules::SPIN_DAMAGE, Some(&spear));
    if let (Some(level), Some(at)) = (level, at) {
        let _ = level.play_sound(host, rules::sound(speed), at, SoundSource::Players, 1.0, 1.0, None);
    }
    // Sends the launch to the players watching; the launcher's own screen already moved.
    let _ = body.push(host, look.map(|v| v * speed));
    Ok(())
}
