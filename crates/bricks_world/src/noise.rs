//! Small deterministic noise functions. Same seed and inputs give the same output on every
//! platform (pure integer hashing plus f32 arithmetic without platform-specific intrinsics).

/// 64-bit mix (SplitMix64 finaliser).
#[inline]
pub fn hash64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Hash of a seed and a 2D integer lattice point, mapped to 0.0..1.0.
#[inline]
pub fn hash2(seed: u64, x: i32, z: i32) -> f32 {
    let h = hash64(seed ^ hash64((x as u32 as u64) | ((z as u32 as u64) << 32)));
    (h >> 40) as f32 / (1u64 << 24) as f32
}

#[inline]
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Value noise in 0.0..1.0 with lattice spacing 1.
pub fn value2(seed: u64, x: f32, z: f32) -> f32 {
    let (x0, z0) = (x.floor(), z.floor());
    let (tx, tz) = (smooth(x - x0), smooth(z - z0));
    let (ix, iz) = (x0 as i32, z0 as i32);
    let a = hash2(seed, ix, iz);
    let b = hash2(seed, ix + 1, iz);
    let c = hash2(seed, ix, iz + 1);
    let d = hash2(seed, ix + 1, iz + 1);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * tz
}

/// Fractal sum of `octaves` value-noise layers, normalised to 0.0..1.0.
pub fn fbm2(seed: u64, x: f32, z: f32, octaves: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += value2(seed.wrapping_add(o as u64 * 0x1000_0001), x * freq, z * freq) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_range() {
        for i in 0..1000 {
            let x = i as f32 * 0.37 - 100.0;
            let z = i as f32 * -0.11 + 7.0;
            let v = fbm2(42, x, z, 4);
            assert_eq!(v, fbm2(42, x, z, 4));
            assert!((0.0..=1.0).contains(&v), "{v}");
        }
    }

    #[test]
    fn seed_changes_output() {
        let a: Vec<f32> = (0..20).map(|i| value2(1, i as f32 * 0.5, 0.3)).collect();
        let b: Vec<f32> = (0..20).map(|i| value2(2, i as f32 * 0.5, 0.3)).collect();
        assert_ne!(a, b);
    }

    #[test]
    fn continuous_across_lattice() {
        let l = value2(7, 2.999_99, 5.5);
        let r = value2(7, 3.000_01, 5.5);
        assert!((l - r).abs() < 1e-3);
    }
}
