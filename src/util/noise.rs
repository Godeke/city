use crate::util::rng::Rng;

/// Deterministic 3D gradient noise (Perlin-style) for seamless planetary & regional terrain.
#[derive(Clone, Debug)]
pub struct Noise3D {
    perm: [u8; 512],
}

const GRADS: [[f32; 3]; 12] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
];

impl Noise3D {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::from_seed(seed ^ 0x51a7_3d01_992b_c4e7);
        let mut p = [0u8; 256];
        for (i, slot) in p.iter_mut().enumerate() {
            *slot = i as u8;
        }
        rng.shuffle(&mut p);
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Self { perm }
    }

    #[inline]
    fn fade(t: f32) -> f32 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    #[inline]
    fn lerp(a: f32, b: f32, t: f32) -> f32 {
        a + t * (b - a)
    }

    #[inline]
    fn grad(&self, hash: u8, x: f32, y: f32, z: f32) -> f32 {
        let g = GRADS[(hash as usize) % 12];
        g[0] * x + g[1] * y + g[2] * z
    }

    /// Single-octave 3D noise roughly in [-1.0, 1.0].
    pub fn sample(&self, x: f32, y: f32, z: f32) -> f32 {
        let xi = x.floor() as i32;
        let yi = y.floor() as i32;
        let zi = z.floor() as i32;

        let x0 = x - xi as f32;
        let y0 = y - yi as f32;
        let z0 = z - zi as f32;

        let u = Self::fade(x0);
        let v = Self::fade(y0);
        let w = Self::fade(z0);

        let x_i = (xi & 255) as usize;
        let y_i = (yi & 255) as usize;
        let z_i = (zi & 255) as usize;

        let p = &self.perm;
        let a = p[x_i] as usize + y_i;
        let aa = p[a] as usize + z_i;
        let ab = p[a + 1] as usize + z_i;
        let b = p[x_i + 1] as usize + y_i;
        let ba = p[b] as usize + z_i;
        let bb = p[b + 1] as usize + z_i;

        let n000 = self.grad(p[aa], x0, y0, z0);
        let n100 = self.grad(p[ba], x0 - 1.0, y0, z0);
        let n010 = self.grad(p[ab], x0, y0 - 1.0, z0);
        let n110 = self.grad(p[bb], x0 - 1.0, y0 - 1.0, z0);
        let n001 = self.grad(p[aa + 1], x0, y0, z0 - 1.0);
        let n101 = self.grad(p[ba + 1], x0 - 1.0, y0, z0 - 1.0);
        let n011 = self.grad(p[ab + 1], x0, y0 - 1.0, z0 - 1.0);
        let n111 = self.grad(p[bb + 1], x0 - 1.0, y0 - 1.0, z0 - 1.0);

        let nx00 = Self::lerp(n000, n100, u);
        let nx10 = Self::lerp(n010, n110, u);
        let nx01 = Self::lerp(n001, n101, u);
        let nx11 = Self::lerp(n011, n111, u);

        let nxy0 = Self::lerp(nx00, nx10, v);
        let nxy1 = Self::lerp(nx01, nx11, v);

        Self::lerp(nxy0, nxy1, w)
    }

    /// Fractional Brownian Motion in roughly [-1.0, 1.0].
    pub fn fbm(&self, x: f32, y: f32, z: f32, octaves: u32, lacunarity: f32, gain: f32) -> f32 {
        let mut amp = 1.0f32;
        let mut freq = 1.0f32;
        let mut sum = 0.0f32;
        let mut norm = 0.0f32;
        for _ in 0..octaves {
            sum += self.sample(x * freq, y * freq, z * freq) * amp;
            norm += amp;
            amp *= gain;
            freq *= lacunarity;
        }
        if norm > 0.0 { sum / norm } else { 0.0 }
    }

    /// Ridged multifractal noise in [0.0, 1.0], great for mountain ranges.
    pub fn ridged(&self, x: f32, y: f32, z: f32, octaves: u32) -> f32 {
        let mut amp = 0.5f32;
        let mut freq = 1.0f32;
        let mut sum = 0.0f32;
        let mut norm = 0.0f32;
        for _ in 0..octaves {
            let n = 1.0 - self.sample(x * freq, y * freq, z * freq).abs();
            sum += (n * n) * amp;
            norm += amp;
            amp *= 0.5;
            freq *= 2.05;
        }
        if norm > 0.0 { sum / norm } else { 0.0 }
    }
}
