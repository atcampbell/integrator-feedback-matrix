pub struct Impulse {
    amplitude: f64,
    armed: bool,
}

impl Impulse {
    pub fn new(amplitude: f64) -> Impulse {
        Impulse {
            amplitude,
            armed: false,
        }
    }

    pub fn trigger(&mut self) {
        self.armed = true;
    }

    pub fn process(&mut self) -> f64 {
        if self.armed {
            self.armed = false;
            self.amplitude
        } else {
            0.0
        }
    }
}
