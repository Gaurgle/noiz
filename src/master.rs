/// Furthest tilt, reached toward the ends of the spectrum.
pub const TILT_MAX_DB: f32 = 4.5;

/// Three gentle first-order stages instead of one, so the response is close to
/// a straight line. They sit symmetrically around 1 kHz, which stays at 0 dB.
const STAGE_HZ: [f32; 3] = [1000.0 / 6.0, 1000.0, 6000.0];

/// Stereo tilt filter. Positive dB lifts the treble and lowers the bass.
pub struct Tilt {
    warp: [f32; 3],
    coeffs: [[f32; 3]; 3], // b0, b1, a1 per stage
    state: [[f32; 2]; 3],
    db: f32,
}

impl Tilt {
    pub fn new(sample_rate: f32, db: f32) -> Self {
        let mut tilt = Self {
            warp: STAGE_HZ.map(|hz| (std::f32::consts::PI * hz / sample_rate).tan()),
            coeffs: [[0.0; 3]; 3],
            state: [[0.0; 2]; 3],
            db,
        };
        tilt.update();
        tilt
    }

    /// Moves toward `target_db` by at most `max_step` dB.
    pub fn glide(&mut self, target_db: f32, max_step: f32) {
        if self.db != target_db {
            self.db += (target_db - self.db).clamp(-max_step, max_step);
            self.update();
        }
    }

    fn update(&mut self) {
        // Each stage swings from -db/3 in the bass to +db/3 in the treble
        let g = 10f32.powf(self.db / 3.0 / 20.0);
        self.coeffs = self.warp.map(|k| {
            let a0 = 1.0 + g * k;
            [(g + k) / a0, (k - g) / a0, (g * k - 1.0) / a0]
        });
    }

    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut io = [l, r];
        for ([b0, b1, a1], state) in self.coeffs.iter().zip(&mut self.state) {
            for (x, z) in io.iter_mut().zip(state) {
                let y = b0 * *x + *z;
                *z = b1 * *x - a1 * y;
                *x = y;
            }
        }
        (io[0], io[1])
    }
}

const LOW_CUT_HZ: f64 = 25.0;

/// Pole-pair Qs of an 8th-order Butterworth: 48 dB per octave, flat passband.
const LOW_CUT_Q: [f64; 4] = [0.509_796, 0.601_345, 0.899_976, 2.562_915];

/// Fixed stereo low cut that removes inaudible rumble. It runs in f64, because
/// f32 biquads lose precision this far below the sample rate.
pub struct LowCut {
    coeffs: [[f64; 3]; 4], // b0, a1, a2 per stage; b1 = -2 b0, b2 = b0
    state: [[[f64; 2]; 2]; 4],
}

impl LowCut {
    pub fn new(sample_rate: f32) -> Self {
        let k = (std::f64::consts::PI * LOW_CUT_HZ / f64::from(sample_rate)).tan();
        Self {
            coeffs: LOW_CUT_Q.map(|q| {
                let a0 = 1.0 + k / q + k * k;
                [1.0 / a0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0]
            }),
            state: [[[0.0; 2]; 2]; 4],
        }
    }

    pub fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut io = [f64::from(l), f64::from(r)];
        for ([b0, a1, a2], state) in self.coeffs.iter().zip(&mut self.state) {
            for (x, z) in io.iter_mut().zip(state) {
                let y = b0 * *x + z[0];
                z[0] = -2.0 * b0 * *x - a1 * y + z[1];
                z[1] = b0 * *x - a2 * y;
                *x = y;
            }
        }
        (io[0] as f32, io[1] as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gain in dB for a sine at `hz`, measured after the filter settles.
    fn gain_db(db: f32, hz: f32, rate: f32) -> f32 {
        let mut tilt = Tilt::new(rate, db);
        sine_gain_db(|x| tilt.process(x, 0.0).0, hz, rate)
    }

    fn sine_gain_db(mut filter: impl FnMut(f32) -> f32, hz: f32, rate: f32) -> f32 {
        let n = rate as usize;
        let (mut dry, mut wet) = (0.0f64, 0.0f64);
        for i in 0..2 * n {
            let x = (std::f64::consts::TAU * f64::from(hz) * i as f64 / f64::from(rate)).sin() as f32;
            let y = filter(x);
            if i >= n {
                dry += f64::from(x * x);
                wet += f64::from(y * y);
            }
        }
        (10.0 * (wet / dry).log10()) as f32
    }

    #[test]
    fn pivots_at_1_khz_and_stays_within_4_5_db() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for db in [-4.5, 4.5] {
                let sign = db / 4.5;
                let at = |hz| gain_db(db, hz, rate) * sign;
                assert!(at(1000.0).abs() < 0.15, "pivot {}", at(1000.0));
                let low = at(20.0);
                let high = at(20_000.0);
                assert!((-4.55..-4.2).contains(&low), "low {low}");
                assert!((4.1..4.55).contains(&high), "high {high}");
            }
        }
    }

    #[test]
    fn low_cut_is_48_db_per_octave_at_25_hz() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let gain = |hz| {
                let mut cut = LowCut::new(rate);
                sine_gain_db(|x| cut.process(x, 0.0).0, hz, rate)
            };
            assert!((gain(25.0) + 3.0).abs() < 0.1, "corner {}", gain(25.0));
            assert!((gain(12.5) + 48.2).abs() < 0.5, "octave below {}", gain(12.5));
            // The lowest binaural tone and everything above pass through
            for hz in [30.0, 63.0, 1000.0, 15_000.0] {
                assert!(gain(hz).abs() < 0.3, "{hz} Hz {}", gain(hz));
            }
        }
    }

    #[test]
    fn slope_is_smooth() {
        let bands = [63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
        let gains = bands.map(|hz| gain_db(4.5, hz, 48_000.0));
        for pair in gains.windows(2) {
            let step = pair[1] - pair[0];
            // A single first-order stage would peak at about 2 dB per octave
            assert!(step > 0.5 && step < 1.3, "{gains:.2?}");
        }
    }

    #[test]
    fn flat_tilt_leaves_the_signal_alone() {
        let mut tilt = Tilt::new(48_000.0, 0.0);
        for x in [0.5, -0.3, 0.9, 0.0] {
            let (l, r) = tilt.process(x, -x);
            assert!((l - x).abs() < 1e-6 && (r + x).abs() < 1e-6);
        }
    }

    #[test]
    fn glide_stops_on_target() {
        let mut tilt = Tilt::new(48_000.0, 0.0);
        for _ in 0..100 {
            tilt.glide(1.5, 0.1);
        }
        assert_eq!(tilt.db, 1.5);
    }
}
