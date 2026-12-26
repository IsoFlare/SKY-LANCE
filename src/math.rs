//! The few 3x3 rotations the visuals need. Matrices are row major and turn column vectors.

pub type M3 = [[f32; 3]; 3];

pub fn mul(a: M3, b: M3) -> M3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}

pub fn apply(m: M3, v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

pub fn rx(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

pub fn ry(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

pub fn rz(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// The order a model part turns in: z, then y, then x (`Rz * Ry * Rx`).
pub fn zyx(x: f32, y: f32, z: f32) -> M3 {
    mul(mul(rz(z), ry(y)), rx(x))
}

/// Angles `[x, y, z]` with `m == rz(z) * ry(y) * rx(x)`.
pub fn euler_zyx(m: M3) -> [f32; 3] {
    let s = (-m[2][0]).clamp(-1.0, 1.0);
    if s.abs() < 0.999_999 {
        [m[2][1].atan2(m[2][2]), s.asin(), m[1][0].atan2(m[0][0])]
    } else {
        [(s * m[0][1]).atan2(m[1][1]), s.asin(), 0.0]
    }
}

/// Angles `[x, y, z]` with `m == rx(x) * ry(y) * rz(z)`, the order a held item turns in.
pub fn euler_xyz(m: M3) -> [f32; 3] {
    let s = m[0][2].clamp(-1.0, 1.0);
    if s.abs() < 0.999_999 {
        [(-m[1][2]).atan2(m[2][2]), s.asin(), (-m[0][1]).atan2(m[0][0])]
    } else {
        [m[2][1].atan2(m[1][1]), s.asin(), 0.0]
    }
}

#[cfg(test)]
pub fn close(a: M3, b: M3) -> bool {
    a.iter().flatten().zip(b.iter().flatten()).all(|(x, y)| (x - y).abs() < 1e-3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_angles_round_trip_including_the_poles() {
        let angles = [-3.0, -1.5708, -0.7, 0.0, 0.4, 1.5708, 2.9];
        for &x in &angles {
            for &y in &angles {
                for &z in &angles {
                    let m = zyx(x, y, z);
                    let [a, b, c] = euler_zyx(m);
                    assert!(close(m, zyx(a, b, c)), "zyx {x} {y} {z}");
                    let n = mul(mul(rx(x), ry(y)), rz(z));
                    let [a, b, c] = euler_xyz(n);
                    assert!(close(n, mul(mul(rx(a), ry(b)), rz(c))), "xyz {x} {y} {z}");
                }
            }
        }
    }
}
