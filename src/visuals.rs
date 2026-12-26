//! What a spinning player looks like from outside: the Elytra turned with the body, the
//! Riptide wind rings around it, and the cape tucked away for that one second.

use crate::Shared;
use mod_api::*;
use std::sync::Arc;

#[derive(Default)]
pub struct Models {
    elytra: Option<ModelPart>,
    rings: Option<ModelPart>,
}

/// Bakes the vanilla Elytra and spin models once per resource load.
pub fn ensure_models(shared: &Shared, host: &dyn ClientHost) {
    let mut models = shared.models();
    if models.is_none() {
        *models = Some(Models {
            elytra: host.bake_layer("minecraft:elytra#main"),
            rings: host.bake_layer("minecraft:spin_attack#main"),
        });
    }
}

/// Enters the spinning body's space: a Riptide spin turns the player about their feet.
fn enter(draw: &mut dyn BlockEntityDrawContext, age: f32, pitch: f32, scale: f32) {
    draw.push();
    draw.rotate_about([1.0, 0.0, 0.0], 90.0 + pitch, [0.0; 3]);
    draw.rotate_about([0.0, 1.0, 0.0], -(age * 75.0).rem_euclid(360.0), [0.0; 3]);
    let s = 0.9375 * scale;
    draw.scale([s, -s, -s]);
    draw.translate([0.0, -1.501, 0.0]);
}

fn draw_elytra(draw: &mut dyn BlockEntityDrawContext, elytra: &mut ModelPart, crouching: bool, [x, y, z]: [f32; 3]) {
    let drop = if crouching { 3.0 } else { 0.0 };
    for (name, side) in [("left_wing", 1.0), ("right_wing", -1.0)] {
        if let Some(wing) = elytra.get_child_mut(name) {
            wing.y = drop;
            wing.x_rot = x;
            wing.y_rot = y * side;
            wing.z_rot = z * side;
        }
    }
    draw.translate([0.0, 0.0, 0.125]);
    draw.model_part(elytra, "entity/equipment/wings/elytra", 0xFFFFFF);
}

fn draw_rings(draw: &mut dyn BlockEntityDrawContext, rings: &mut ModelPart, age: f32) {
    for (name, speed) in [("box0", 50.0), ("box1", 55.0)] {
        if let Some(ring) = rings.get_child_mut(name) {
            ring.y_rot = (age * -speed).rem_euclid(360.0).to_radians();
        }
    }
    draw.model_part(rings, "entity/trident/trident_riptide", 0xFFFFFF);
}

/// Draws the player's cape and Elytra in their stead, so both can give way during a spin.
pub struct SpinLayer {
    shared: Arc<Shared>,
}

impl SpinLayer {
    pub fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }
}

impl EntityRenderLayer for SpinLayer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        _model: Option<&dyn FrameModel>,
        draw: &mut dyn BlockEntityDrawContext,
        stock: &mut dyn StockLayerDraw,
    ) -> Result<(), String> {
        let spinning = {
            let spin = self.shared.spin();
            spin.spinning(entity.id).then(|| (spin.elytra, spin.crouching, spin.wings))
        };
        let living = entity.living.as_ref().filter(|living| living.pose != Pose::SpinAttack);
        let (Some(living), Some((elytra, crouching, wings))) = (living, spinning) else {
            let _ = stock.draw_stock_layer(StockLayer::Cape);
            let _ = stock.draw_stock_layer(StockLayer::Wings);
            return Ok(());
        };
        let mut models = self.shared.models();
        let models = models.get_or_insert_default();
        match models.elytra.as_mut().filter(|_| elytra) {
            Some(model) => {
                enter(draw, entity.age, entity.pitch, living.scale);
                draw_elytra(draw, model, crouching, wings.at(entity.partial));
                draw.pop();
            }
            None => {
                let _ = stock.draw_stock_layer(StockLayer::Wings);
            }
        }
        if let Some(rings) = models.rings.as_mut() {
            enter(draw, entity.age, entity.pitch, living.scale);
            draw_rings(draw, rings, entity.age);
            draw.pop();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{M3, apply, mul, rx, ry};

    /// Records the pose a layer draws with, as an affine map `v -> m v + t`.
    struct Pose3 {
        m: M3,
        t: [f32; 3],
        stack: Vec<(M3, [f32; 3])>,
    }

    impl BlockEntityDrawContext for Pose3 {
        fn push(&mut self) {
            self.stack.push((self.m, self.t));
        }
        fn pop(&mut self) {
            (self.m, self.t) = self.stack.pop().expect("pushed");
        }
        fn translate(&mut self, by: [f32; 3]) {
            let moved = apply(self.m, by);
            self.t = std::array::from_fn(|i| self.t[i] + moved[i]);
        }
        fn rotate_about(&mut self, axis: [f32; 3], degrees: f32, pivot: [f32; 3]) {
            assert_eq!(pivot, [0.0; 3]);
            let turn = if axis[0] == 1.0 { rx(degrees.to_radians()) } else { ry(degrees.to_radians()) };
            self.m = mul(self.m, turn);
        }
        fn scale(&mut self, by: [f32; 3]) {
            self.m = mul(self.m, [[by[0], 0.0, 0.0], [0.0, by[1], 0.0], [0.0, 0.0, by[2]]]);
        }
    }

    #[test]
    fn rings_and_elytra_share_the_spinning_bodys_space() {
        for (age, pitch) in [(0.0, 0.0), (13.4, -40.0), (800.25, 70.0)] {
            // A layer starts at T(feet) * RY(-body); body = 0 here.
            let mut draw = Pose3 { m: ry(0.0), t: [0.0; 3], stack: Vec::new() };
            enter(&mut draw, age, pitch, 1.0);
            let v = [0.3, -0.7, 0.2];
            let drawn = apply(draw.m, v);
            let got: [f32; 3] = std::array::from_fn(|i| drawn[i] + draw.t[i]);
            // The renderer: RY(180) RX(-90 - pitch) RY(-75 age) S(-s,-s,s) T(0,-1.501,0).
            let body = mul(
                mul(ry(180f32.to_radians()), rx((-90.0 - pitch).to_radians())),
                ry((age * -75.0f32).rem_euclid(360.0).to_radians()),
            );
            let want = apply(body, [-0.9375 * v[0], -0.9375 * (v[1] - 1.501), 0.9375 * v[2]]);
            for i in 0..3 {
                assert!((want[i] - got[i]).abs() < 1e-3, "{age} {pitch}: {want:?} {got:?}");
            }
            draw.pop();
            assert!(draw.stack.is_empty());
        }
    }
}
