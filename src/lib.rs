//! Sky Lance: wearing an Elytra, hold use with a spear and let go to be flung forward like a
//! Riptide Trident, no water or rain needed. In flight, holding Attack or Use with a Lunge spear
//! keeps dashing.

mod gear;
mod hand;
mod launch;
mod lunge;
mod math;
mod pose;
mod rules;
mod spin;
mod visuals;

use launch::Launch;
use lunge::Lunge;
use mod_api::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock, RwLockReadGuard};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// State the hooks, the spear's part, the channel and the layer share.
#[derive(Default)]
pub struct Shared {
    channel: OnceLock<ToServer<Launch>>,
    lunge: OnceLock<ToServer<Lunge>>,
    spin: Mutex<spin::Spin>,
    cooldowns: Mutex<HashMap<u128, i32>>,
    lunges: Mutex<HashMap<u128, i32>>,
    /// The game reported an Attack or Use press since the last tick.
    pressed: AtomicBool,
    pacer: Mutex<rules::Pacer>,
    living: RwLock<HashSet<String>>,
    models: Mutex<Option<visuals::Models>>,
}

impl Shared {
    fn spin(&self) -> MutexGuard<'_, spin::Spin> {
        lock(&self.spin)
    }
    fn cooldowns(&self) -> MutexGuard<'_, HashMap<u128, i32>> {
        lock(&self.cooldowns)
    }
    fn lunges(&self) -> MutexGuard<'_, HashMap<u128, i32>> {
        lock(&self.lunges)
    }
    fn pacer(&self) -> MutexGuard<'_, rules::Pacer> {
        lock(&self.pacer)
    }
    fn models(&self) -> MutexGuard<'_, Option<visuals::Models>> {
        lock(&self.models)
    }
    fn living_types(&self) -> RwLockReadGuard<'_, HashSet<String>> {
        self.living.read().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The unit vector `body` looks along. The game answers `view_vector` only where it runs the
/// world, not on the player's screen, so this works it out from the rotation, which both answer.
fn look(host: &dyn Host, body: EntityRef) -> Option<[f64; 3]> {
    body.rotation(host).map(|[yaw, pitch]| rules::look_vector(yaw, pitch))
}

#[derive(Default)]
struct SkyLance {
    shared: Arc<Shared>,
}

/// Added to every spear: letting go of a charged one launches.
struct Spear {
    shared: Arc<Shared>,
}

#[mod_api::sunrise_part]
impl ItemPart for Spear {
    fn release_using(&self, host: HostSide, event: &mut ReleaseUsingEvent<'_>) {
        // The launcher's own screen decides; the channel carries it to the world.
        if let HostSide::Client(host) = host {
            launch::on_release(&self.shared, host, event);
        }
    }
}

#[mod_api::sunrise_mod]
impl Hooks for SkyLance {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        let shared = self.shared.clone();
        let channel = r
            .payload_handlers()
            .registrar("1")
            .optional()
            .play_to_server_typed::<Launch>(
                PayloadId(launch::CHANNEL.into()),
                move |message: Launch, ctx: &mut dyn IPayloadContext| launch::on_server(&shared, message, ctx),
            );
        let _ = self.shared.channel.set(channel);
        let shared = self.shared.clone();
        let lunge = r
            .payload_handlers()
            .registrar("1")
            .optional()
            .play_to_server_typed::<Lunge>(
                PayloadId(lunge::CHANNEL.into()),
                move |message: Lunge, ctx: &mut dyn IPayloadContext| lunge::on_server(&shared, message, ctx),
            );
        let _ = self.shared.lunge.set(lunge);
        r.item_part_tag("minecraft:spears", Spear { shared: self.shared.clone() });
    }

    fn interaction_key_mapping_triggered(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut InteractionKeyMappingTriggeredEvent,
    ) -> Flow {
        // Noted for this tick's lunge: a quick tap can be over before the tick looks at the button.
        if matches!(event.key, InteractionKey::Attack | InteractionKey::Use)
            && event.attempt == InteractionAttempt::Press
            && !event.cancelled
        {
            self.shared.pressed.store(true, Ordering::Relaxed);
        }
        Flow::Continue
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        spin::tick(&self.shared, host);
        lunge::client_tick(&self.shared, host);
    }

    fn living_model_posed(&self, _cx: &dyn LoopContext, event: &mut LivingModelPosedEvent<'_>) {
        // The player's body and armour; not a parrot on the shoulder or a head worn as a hat.
        if !event.layer.starts_with("minecraft:player") {
            return;
        }
        if event.entity.living.as_ref().is_none_or(|living| living.pose == Pose::SpinAttack) {
            return;
        }
        let glide = {
            let spin = self.shared.spin();
            if !spin.spinning(event.entity.id) {
                return;
            }
            spin.glide
        };
        let glide = pose::glide_scale(glide, event.entity.partial);
        let tumble = pose::Tumble::new(event.entity.age, event.entity.pitch, glide);
        let mut next = event.model.root().first_child;
        while let Some(index) = next {
            let Some(part) = event.model.part_at(index) else {
                break;
            };
            let (sibling, mut pose) = (part.next_sibling, part.pose());
            [pose.x, pose.y, pose.z, pose.x_rot, pose.y_rot, pose.z_rot] =
                tumble.turn([pose.x, pose.y, pose.z, pose.x_rot, pose.y_rot, pose.z_rot]);
            event.model.set_pose(index, pose);
            next = sibling;
        }
    }

    fn render_hand(&self, host: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
        let render = &mut event.render;
        let Some(stack) = render.stack else {
            return Flow::Continue;
        };
        let spinning = self.shared.spin().spinning(render.player_entity_id as u32);
        if event.cancelled
            || !spinning
            || render.swing > 0.0
            || host.local_item_use().is_some_and(|using| using.hand == render.hand)
            // Maps and crossbows keep their own pose, and a spin the game already shows is enough.
            || matches!(stack.item().id(host), Some("minecraft:filled_map" | "minecraft:crossbow"))
            || host.local_player().and_then(|player| player.entity().pose(host)) == Some("spin_attack")
        {
            return Flow::Continue;
        }
        let left = host.gui_options().main_hand_left != (render.hand == Hand::Off);
        (render.translation, render.rotation) =
            hand::spin(render.translation, render.rotation, render.scale, render.equip, left);
        Flow::Continue
    }

    fn register_entity_layers(&self, _context: &RegistrationContext, event: &mut RegisterEntityLayersEvent<'_>) {
        let layers = &mut event.layers;
        let mut living: HashSet<String> = layers
            .entity_types()
            .iter()
            .filter(|kind| layers.is_living(kind))
            .cloned()
            .collect();
        living.insert("minecraft:player".into());
        *self.shared.living.write().unwrap_or_else(PoisonError::into_inner) = living;
        *self.shared.models() = None;
        let layer: Arc<dyn EntityRenderLayer> = Arc::new(visuals::SpinLayer::new(self.shared.clone()));
        for model in [PlayerModel::Wide, PlayerModel::Slim] {
            if layers.add(LayerTarget::Player(model), layer.clone()).is_ok() {
                // The layer draws these itself, except during a spin.
                let _ = layers.hide(LayerTarget::Player(model), StockLayer::Cape);
                let _ = layers.hide(LayerTarget::Player(model), StockLayer::Wings);
            }
        }
    }

    fn client_resources_reloaded(&self, _host: &dyn ClientReloadHost, _event: &mut ClientResourcesReloadedEvent) {
        *self.shared.models() = None;
    }
}
