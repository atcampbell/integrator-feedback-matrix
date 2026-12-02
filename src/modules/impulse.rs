pub struct Impulse {
    period_samps: usize,
    counter: usize,
    amplitude: f64,
}

impl Impulse {
    pub fn new(sample_rate: f64, period_ms: f64, amplitude: f64) -> Impulse {
        Impulse {
            period_samps: (period_ms / (1000.0 / sample_rate)) as usize,
            counter: 0,
            amplitude,
        }
    }

    pub fn process(&mut self) -> f64 {
        let out = if self.counter == 0 { self.amplitude } else { 0.0 };
        self.counter = (self.counter + 1) % self.period_samps;
        out
    }
}
