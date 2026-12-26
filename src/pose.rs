//! The third-person tumble: the whole body turns the way a Riptide spin turns it.

use crate::math::{M3, apply, euler_zyx, mul, rx, ry, zyx};

/// The player's feet in model texels (1.501 blocks below the model's origin), which the
/// spin turns about.
const FEET: [f32; 3] = [0.0, 24.016, 0.0];

/// How much of the gliding tilt the game has already applied (`fallFlyingScale`).
pub fn glide_scale(ticks: u32, partial: f32) -> f32 {
    if ticks == 0 {
        return 0.0;
    }
    let t = ticks as f32 + partial;
    (t * t / 100.0).min(1.0)
}

/// One frame of the tumble, for a player looking `pitch` degrees down.
#[derive(Clone, Copy, Debug)]
pub struct Tumble(M3);

impl Tumble {
    pub fn new(age: f32, pitch: f32, glide: f32) -> Self {
        // While gliding the game already tips the body forward; only add what is missing.
        let tilt = ((1.0 - glide) * (90.0 + pitch)).to_radians();
        let turn = (age * 75.0).rem_euclid(360.0).to_radians();
        Self(mul(rx(tilt), ry(turn)))
    }

    /// A child of the model's root, `[x, y, z, x_rot, y_rot, z_rot]`, turned about the feet.
    pub fn turn(&self, [x, y, z, xr, yr, zr]: [f32; 6]) -> [f32; 6] {
        let p = apply(self.0, [x - FEET[0], y - FEET[1], z - FEET[2]]);
        let [a, b, c] = euler_zyx(mul(self.0, zyx(xr, yr, zr)));
        [p[0] + FEET[0], p[1] + FEET[1], p[2] + FEET[2], a, b, c]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A vertex of a part drawn in entity space, the way the game's living renderer places it:
    /// `body * S(-s, -s, s) * T(0, -1.501, 0) * T(part) * R(part) * v`.
    fn drawn(body: M3, part: [f32; 6], v: [f32; 3]) -> [f32; 3] {
        let [x, y, z, xr, yr, zr] = part;
        let r = apply(zyx(xr, yr, zr), v);
        let model = [(x + r[0]) / 16.0, (y + r[1]) / 16.0 - 1.501, (z + r[2]) / 16.0];
        apply(body, [-0.9375 * model[0], -0.9375 * model[1], 0.9375 * model[2]])
    }

    #[test]
    fn the_tumble_matches_the_games_riptide_spin() {
        let parts = [
            [0.0, 0.0, 0.0, 0.3, -0.4, 0.1],
            [-5.0, 2.0, 0.0, -1.2, 0.2, 0.3],
            [1.9, 12.0, 0.0, 0.8, 0.0, -0.05],
        ];
        for &age in &[0.0, 1.3, 7.75, 1234.5] {
            for &pitch in &[-60.0f32, 0.0, 35.0] {
                for &glide in &[0.0, 0.36, 1.0] {
                    let tumble = Tumble::new(age, pitch, glide);
                    let spin = mul(
                        rx((-90.0 - pitch).to_radians()),
                        ry((age * -75.0).rem_euclid(360.0).to_radians()),
                    );
                    // What the game itself draws while gliding, before the hook.
                    let gliding = rx((glide * (-90.0 - pitch)).to_radians());
                    for part in parts {
                        for v in [[0.0, 0.0, 0.0], [4.0, -8.0, 2.0], [-1.0, 3.0, -2.0]] {
                            let want = drawn(spin, part, v);
                            let got = drawn(gliding, tumble.turn(part), v);
                            for i in 0..3 {
                                assert!(
                                    (want[i] - got[i]).abs() < 2e-3,
                                    "{age} {pitch} {glide}: {want:?} {got:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn gliding_eases_in_like_the_game() {
        assert_eq!(glide_scale(0, 0.9), 0.0);
        assert!((glide_scale(5, 0.0) - 0.25).abs() < 1e-6);
        assert_eq!(glide_scale(30, 0.0), 1.0);
    }
}
