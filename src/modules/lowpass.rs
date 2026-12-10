use std::f64::consts::PI;

const PASS_THROUGH_HZ: f64 = 20_000.0;

pub struct Lowpass {
    cutoff_hz: f64,
    y: f64,
    sample_rate: f64,
}

impl Lowpass {
    pub fn new(sample_rate: f64) -> Self {
        Lowpass {
            cutoff_hz: 0.0,
            y: 0.0,
            sample_rate,
        }
    }

    pub fn process(&mut self, x: f64) -> f64 {
        self.y = ((1.0 - self.cutoff_hz) * x) + (self.cutoff_hz * self.y);
        self.y
    }

    // could clear up naming if just using this as integrator
    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) {
        let top_hz = PASS_THROUGH_HZ.min(self.sample_rate / 2.0);
        let coefficient = |hz: f64| (hz * (-2.0 * PI / self.sample_rate)).exp();
        let top = coefficient(top_hz);
        let c = coefficient(cutoff_hz.abs().min(top_hz));
        self.cutoff_hz = ((c - top) / (1.0 - top)).max(0.0);
    }
}
