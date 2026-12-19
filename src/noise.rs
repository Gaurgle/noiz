use rand::Rng;

/// Pink noise — Voss-McCartney algorithm (16 octaves)
pub struct PinkNoise {
    rows: [f32; 16],
    running_sum: f32,
    index: u32,
    lp: f32, // single-pole lowpass state
}

impl PinkNoise {
    pub fn new() -> Self {
        Self {
            rows: [0.0; 16],
            running_sum: 0.0,
            index: 0,
            lp: 0.0,
        }
    }

    pub fn sample(&mut self, rng: &mut impl Rng) -> f32 {
        let num_rows = 16;
        self.index = self.index.wrapping_add(1);

        // Find which rows to update based on trailing zeros
        let changed = (self.index).trailing_zeros().min(num_rows - 1);
        let row = changed as usize;

        self.running_sum -= self.rows[row];
        let new_val: f32 = rng.gen_range(-1.0..1.0);
        self.running_sum += new_val;
        self.rows[row] = new_val;

        // Normalize (16 rows contribute, plus one white sample)
        let white: f32 = rng.gen_range(-1.0..1.0);
        let raw = (self.running_sum + white) / (num_rows as f32 + 1.0);
        // Gentle lowpass (about 5 kHz at 44.1-48 kHz) to soften the hiss. Lower coeff = warmer
        self.lp += 0.5 * (raw - self.lp);
        self.lp
    }
}

/// Brown noise — integrated white noise with drift limiting
pub struct BrownNoise {
    value: f32,
    lp: f32, // single-pole lowpass state
}

impl BrownNoise {
    pub fn new() -> Self {
        Self { value: 0.0, lp: 0.0 }
    }

    pub fn sample(&mut self, rng: &mut impl Rng) -> f32 {
        let step: f32 = rng.gen_range(-0.12..0.12);
        self.value = (self.value + step).clamp(-0.8, 0.8);
        // Single-pole lowpass to cut top-end. Lower coeff = darker
        self.lp += 0.06 * (self.value - self.lp);
        self.lp
    }
}

/// Clay noise: the midpoint between pink and brown, -4.5 dB per octave.
/// White noise runs through pole-zero pairs spaced two octaves apart, then a
/// lowpass that sits between those of pink and brown.
pub struct ClayNoise {
    stages: [ClayStage; CLAY_STAGES],
    lp: f32,
    lp_coeff: f32,
    gain: f32,
}

#[derive(Clone, Copy)]
struct ClayStage {
    pole: f32,
    zero: f32,
    x1: f32,
    y1: f32,
}

const CLAY_STAGES: usize = 5;
const CLAY_LOWPASS_HZ: f32 = 1500.0;
/// Puts the loudness between pink and brown, with peaks below full scale.
const CLAY_GAIN: f32 = 6.2;

impl ClayNoise {
    pub fn new(sample_rate: f32) -> Self {
        let coeff = |hz: f32| (-std::f32::consts::TAU * hz / sample_rate).exp();
        let stages: [ClayStage; CLAY_STAGES] = std::array::from_fn(|i| {
            let pole_hz = 45.0 * 4f32.powi(i as i32);
            ClayStage {
                pole: coeff(pole_hz),
                // The exponent sets the slope: 0.5 is pink, 1.0 is brown
                zero: coeff(pole_hz * 4f32.powf(0.75)),
                x1: 0.0,
                y1: 0.0,
            }
        });
        // Unity gain at DC, then make up for white noise spreading its power
        // over a wider band at higher rates: same level on every device
        let unity: f32 = stages.iter().map(|s| (1.0 - s.pole) / (1.0 - s.zero)).product();
        Self {
            stages,
            gain: CLAY_GAIN * unity * (sample_rate / 48_000.0).sqrt(),
            lp: 0.0,
            lp_coeff: 1.0 - coeff(CLAY_LOWPASS_HZ),
        }
    }

    pub fn sample(&mut self, rng: &mut impl Rng) -> f32 {
        let mut x: f32 = rng.gen_range(-1.0..1.0);
        for s in &mut self.stages {
            let y = x - s.zero * s.x1 + s.pole * s.y1;
            s.x1 = x;
            s.y1 = y;
            x = y;
        }
        self.lp += self.lp_coeff * (x - self.lp);
        self.lp * self.gain
    }
}

/// Multi-source noise generator
pub struct NoiseGen {
    pub pink_l: PinkNoise,
    pub pink_r: PinkNoise,
    pub clay_l: ClayNoise,
    pub clay_r: ClayNoise,
    pub brown_l: BrownNoise,
    pub brown_r: BrownNoise,
}

impl NoiseGen {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            pink_l: PinkNoise::new(),
            pink_r: PinkNoise::new(),
            clay_l: ClayNoise::new(sample_rate),
            clay_r: ClayNoise::new(sample_rate),
            brown_l: BrownNoise::new(),
            brown_r: BrownNoise::new(),
        }
    }

    /// Generate a stereo sample (L, R) for the given noise mix.
    /// All generators run every sample to stay "warm" — avoids artifacts on crossfade.
    pub fn sample(&mut self, rng: &mut impl Rng, mix: &NoiseMix) -> (f32, f32) {
        let pl = self.pink_l.sample(rng);
        let pr = self.pink_r.sample(rng);
        let cl = self.clay_l.sample(rng);
        let cr = self.clay_r.sample(rng);
        let bl = self.brown_l.sample(rng);
        let br = self.brown_r.sample(rng);

        let l = pl * mix.pink + cl * mix.clay + bl * mix.brown;
        let r = pr * mix.pink + cr * mix.clay + br * mix.brown;

        (l, r)
    }
}

#[derive(Clone, Copy)]
pub struct NoiseMix {
    pub pink: f32,
    pub clay: f32,
    pub brown: f32,
}

impl NoiseMix {
    pub fn pink() -> Self {
        Self { pink: 1.0, clay: 0.0, brown: 0.0 }
    }
    pub fn clay() -> Self {
        Self { pink: 0.0, clay: 1.0, brown: 0.0 }
    }
    pub fn brown() -> Self {
        Self { pink: 0.0, clay: 0.0, brown: 1.0 }
    }

    /// Lerp between two mixes for crossfading
    pub fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        Self {
            pink: a.pink * (1.0 - t) + b.pink * t,
            clay: a.clay * (1.0 - t) + b.clay * t,
            brown: a.brown * (1.0 - t) + b.brown * t,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::SmallRng;
    use rand::SeedableRng;

    const BANDS: [f64; 9] = [63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
    const A_WEIGHT: [f64; 9] = [-26.2, -16.1, -8.6, -3.2, 0.0, 1.2, 1.0, -1.1, -6.6];

    /// Octave-band levels in dB, from a two-pole bandpass at each centre.
    fn band_levels(x: &[f32], rate: f64) -> [f64; 9] {
        BANDS.map(|hz| {
            let w = std::f64::consts::TAU * hz / rate;
            let alpha = w.sin() / (2.0 * std::f64::consts::SQRT_2);
            let (a0, a1, a2) = (1.0 + alpha, -2.0 * w.cos(), 1.0 - alpha);
            let (mut x1, mut x2, mut y1, mut y2, mut sum) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for &s in x {
                let s = f64::from(s);
                let y = (alpha * (s - x2) - a1 * y1 - a2 * y2) / a0;
                (x2, x1, y2, y1) = (x1, s, y1, y);
                sum += y * y;
            }
            10.0 * (sum / x.len() as f64).log10()
        })
    }

    /// Approximate A-weighted loudness from the octave bands.
    fn loudness(bands: &[f64; 9]) -> f64 {
        let power: f64 = bands.iter().zip(A_WEIGHT).map(|(b, a)| 10f64.powf((b + a) / 10.0)).sum();
        10.0 * power.log10()
    }

    fn render(mut next: impl FnMut(&mut SmallRng) -> f32, rate: f32) -> Vec<f32> {
        let mut rng = SmallRng::seed_from_u64(7);
        (0..rate as usize * 20).map(|_| next(&mut rng)).collect()
    }

    #[test]
    fn clay_sits_between_pink_and_brown() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let (mut p, mut c, mut b) = (PinkNoise::new(), ClayNoise::new(rate), BrownNoise::new());
            let pink = band_levels(&render(|r| p.sample(r), rate), f64::from(rate));
            let x = render(|r| c.sample(r), rate);
            let clay = band_levels(&x, f64::from(rate));
            let brown = band_levels(&render(|r| b.sample(r), rate), f64::from(rate));
            let peak = x.iter().fold(0f32, |m, s| m.max(s.abs()));

            // Tilt: how far the level falls from 63 Hz to 4 kHz
            let tilt = |b: &[f64; 9]| b[0] - b[6];
            assert!(tilt(&pink) + 3.0 < tilt(&clay) && tilt(&clay) < tilt(&brown));
            let (lp, lc, lb) = (loudness(&pink), loudness(&clay), loudness(&brown));
            assert!(lp < lc && lc < lb, "loudness {lp:.1} {lc:.1} {lb:.1}");
            assert!(peak < 1.0, "clips at full volume: {peak}");

            // Pink and brown have fixed coefficients, so their spectra shift
            // with the rate. They are tuned for 44.1-48 kHz: check each band there.
            if rate <= 48_000.0 {
                for i in 0..BANDS.len() {
                    let off = clay[i] - (pink[i] + brown[i]) / 2.0;
                    assert!(off.abs() < 2.5, "{} Hz is {off:.1} dB off the midpoint", BANDS[i]);
                }
            }
        }
    }
}
