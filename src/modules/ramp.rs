/// Moves in a straight line from its current value to a target over a fixed
/// number of samples, then holds the target.
///
/// Unlike a one-pole smoother (`Integrator`), which covers a fraction of the
/// remaining distance each sample and so never quite arrives, a ramp arrives
/// exactly when asked, with no long tail. That suits jumping to a new state
/// in a set time, such as randomising the network.
pub struct Ramp {
    value: f64,
    target: f64,
    step: f64,
    remaining: usize,
}

impl Ramp {
    pub fn new(value: f64) -> Ramp {
        Ramp {
            value,
            target: value,
            step: 0.0,
            remaining: 0,
        }
    }

    /// Start moving from the current value to `target`, arriving after
    /// `samples` samples. 0 jumps straight there. Calling this mid-ramp starts
    /// a new ramp from wherever the value is now.
    pub fn set_target(&mut self, target: f64, samples: usize) {
        self.target = target;
        if samples == 0 {
            self.value = target;
            self.step = 0.0;
            self.remaining = 0;
        } else {
            self.step = (target - self.value) / samples as f64;
            self.remaining = samples;
        }
    }

    /// Advance by one sample and return the new value.
    pub fn process(&mut self) -> f64 {
        if self.remaining > 0 {
            self.remaining -= 1;
            // Land exactly on the target, whatever rounding has built up.
            self.value = if self.remaining == 0 {
                self.target
            } else {
                self.value + self.step
            };
        }
        self.value
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn is_moving(&self) -> bool {
        self.remaining > 0
    }
}
