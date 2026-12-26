//! The first-person spear during the spin, drawn as vanilla draws a held item in a Riptide spin.

use crate::math::{apply, euler_xyz, mul, rx, ry, rz};

/// The offset and turn (pitch, yaw, roll in degrees) that put the held item in the spin pose.
/// The game draws `T(offset) * Rx * Ry * Rz * S(scale)` and then its own rest pose, so the
/// rest pose is folded into the offset. `equip` is the inverse equip height; `left` the arm.
pub fn spin(
    offset: [f32; 3],
    rotation: [f32; 3],
    scale: f32,
    equip: f32,
    left: bool,
) -> ([f32; 3], [f32; 3]) {
    let inv = if left { -1.0 } else { 1.0 };
    let rest = [inv * 0.56, -0.52 - equip * 0.6, -0.72];
    let lift = [-0.4 * inv, 0.8, 0.3];
    let turn = mul(ry((65.0 * inv).to_radians()), rz((-85.0 * inv).to_radians()));
    let [p, y, r] = rotation.map(f32::to_radians);
    let theirs = mul(mul(rx(p), ry(y)), rz(r));
    let turned = apply(turn, rest);
    let moved = apply(theirs, std::array::from_fn(|i| rest[i] + lift[i] - turned[i]));
    (
        std::array::from_fn(|i| offset[i] + scale * moved[i]),
        euler_xyz(mul(theirs, turn)).map(f32::to_degrees),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::M3;

    fn rot([p, y, r]: [f32; 3]) -> M3 {
        mul(mul(rx(p.to_radians()), ry(y.to_radians())), rz(r.to_radians()))
    }

    fn game(t: [f32; 3], r: [f32; 3], s: f32, v: [f32; 3]) -> [f32; 3] {
        let v = apply(rot(r), [v[0] * s, v[1] * s, v[2] * s]);
        std::array::from_fn(|i| t[i] + v[i])
    }

    #[test]
    fn the_item_lands_where_vanillas_spin_pose_puts_it() {
        for left in [false, true] {
            let inv: f32 = if left { -1.0 } else { 1.0 };
            for equip in [0.0, 0.5] {
                for (t, r, s) in [
                    ([0.0; 3], [0.0; 3], 1.0),
                    ([0.1, -0.2, 0.3], [10.0, 25.0, -40.0], 0.8),
                ] {
                    let (nt, nr) = spin(t, r, s, equip, left);
                    let rest = [inv * 0.56, -0.52 - equip * 0.6, -0.72];
                    for v in [[0.0, 0.0, 0.0], [0.3, 0.5, -0.2]] {
                        // vanilla: rest, then lift, then RY(65) RZ(-85), inside what others set.
                        let turned = apply(mul(ry((65.0 * inv).to_radians()), rz((-85.0 * inv).to_radians())), v);
                        let lifted = [-0.4 * inv, 0.8, 0.3];
                        let want = game(t, r, s, std::array::from_fn(|i| rest[i] + lifted[i] + turned[i]));
                        // the mod's offset and turn, followed by the game's rest pose
                        let got = game(nt, nr, s, std::array::from_fn(|i| rest[i] + v[i]));
                        for i in 0..3 {
                            assert!((want[i] - got[i]).abs() < 1e-3, "{left} {equip}: {want:?} {got:?}");
                        }
                    }
                }
            }
        }
    }
}
