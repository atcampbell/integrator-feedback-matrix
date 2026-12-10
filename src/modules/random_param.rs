use crate::modules::integrator::Integrator;
use crate::modules::ramp::Ramp;
use web_sys::js_sys::Math::random;

/// Smoothing for the value and random controls (~20ms at 48kHz).
const CONTROL_SLEW: f64 = 0.999;

/// A parameter that can differ per channel. Each channel's amount is:
///
///     value + random * offset
///
/// - `value` is shared by every channel.
/// - `offset` is a fixed random number per channel, -1 to 1, so `random` adds
///   or subtracts a different amount on each channel. New offsets are picked
///   by `randomise`.
///
/// Everything is in the slider's 0–1 range, and the result is clamped to 0–1.
/// The caller maps it to the real parameter, so random means the same thing on
/// every parameter whatever its mapping. Random is scaled by half, so at full
/// it covers the whole range from a centred value.
pub struct RandomParam {
    value: f64,
    random: f64,
    value_smoothing: Integrator,
    random_smoothing: Integrator,
    /// Each channel's random offset, -1 to 1. A ramp, so new offsets from
    /// `randomise` arrive in exactly the glide time.
    offsets: Vec<Ramp>,
    /// Each channel's amount for the current sample, set by `tick`.
    amounts: Vec<f64>,
}

fn random_offset() -> f64 {
    random() * 2.0 - 1.0
}

impl RandomParam {
    /// `value` is the starting 0–1 value; random starts at 0.
    pub fn new(num_channels: usize, value: f64) -> RandomParam {
        let offsets = (0..num_channels).map(|_| Ramp::new(random_offset())).collect();

        RandomParam {
            value,
            random: 0.0,
            value_smoothing: Integrator::with_value(CONTROL_SLEW, value),
            random_smoothing: Integrator::with_value(CONTROL_SLEW, 0.0),
            offsets,
            amounts: vec![value; num_channels],
        }
    }

    pub fn set_value(&mut self, value: f64) {
        self.value = value.clamp(0.0, 1.0);
    }

    pub fn set_random(&mut self, random: f64) {
        self.random = random.clamp(0.0, 1.0);
    }

    /// Pick a new random offset for every channel. Each moves in a straight
    /// line to its new value, arriving after `glide_samples` samples.
    pub fn randomise(&mut self, glide_samples: usize) {
        for offset in self.offsets.iter_mut() {
            offset.set_target(random_offset(), glide_samples);
        }
    }

    /// Advance the smoothing by one sample and work out every channel's
    /// amount. Call once per sample, before reading `amount`.
    pub fn tick(&mut self) {
        let value = self.value_smoothing.process(self.value);
        let random = self.random_smoothing.process(self.random) * 0.5;

        for i in 0..self.amounts.len() {
            let offset = self.offsets[i].process();
            self.amounts[i] = (value + random * offset).clamp(0.0, 1.0);
        }
    }

    /// Channel `channel`'s 0–1 amount for the current sample.
    pub fn amount(&self, channel: usize) -> f64 {
        self.amounts[channel]
    }
}
