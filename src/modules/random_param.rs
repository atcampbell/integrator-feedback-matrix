use crate::modules::integrator::Integrator;
use web_sys::js_sys::Math::random;

/// Smoothing for the value and random controls (~20ms at 48kHz).
const CONTROL_SLEW: f64 = 0.999;
/// How far full random can move a channel, as a fraction of the control's
/// range, either way. 0.5: with wrapping, full random covers the whole range.
/// The spread band drawn on each knob (js/knob.js) uses the same scale.
const RANDOM_SCALE: f64 = 0.5;

/// A parameter that can differ per channel. Each channel's amount is:
///
///     value + random * offset
///
/// - `value` is shared by every channel.
/// - `offset` is a fixed random number per channel, -1 to 1, so `random` adds
///   or subtracts a different amount on each channel. New offsets are picked
///   by `randomise`.
///
/// Everything is in the slider's 0–1 range. At full, `random` can move a
/// channel by up to half the control's range either way, and a result outside
/// 0–1 wraps round to the other end (1.1 becomes 0.1, -0.1 becomes 0.9) rather
/// than sticking at the edge. With the wrapping, full random spreads channels
/// evenly over the whole range; half random over half of it, centred on the
/// value. The caller maps it to the real
/// parameter, so random means the same thing on every parameter whatever its
/// mapping.
pub struct RandomParam {
    value: f64,
    random: f64,
    value_smoothing: Integrator,
    random_smoothing: Integrator,
    /// Each channel's random offset, -1 to 1.
    offsets: Vec<f64>,
    /// Each channel's amount for the current sample, set by `tick`.
    amounts: Vec<f64>,
}

fn random_offset() -> f64 {
    random() * 2.0 - 1.0
}

fn wrap_unit(x: f64) -> f64 {
    if (0.0..=1.0).contains(&x) {
        x
    } else {
        x.rem_euclid(1.0)
    }
}

impl RandomParam {
    /// `value` is the starting 0–1 value; random starts at 0.
    pub fn new(num_channels: usize, value: f64) -> RandomParam {
        let offsets = (0..num_channels).map(|_| random_offset()).collect();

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

    /// Pick a new random offset for every channel. Takes effect immediately.
    pub fn randomise(&mut self) {
        for offset in self.offsets.iter_mut() {
            *offset = random_offset();
        }
    }

    /// Advance the smoothing by one sample and work out every channel's
    /// amount. Call once per sample, before reading `amount`.
    pub fn tick(&mut self) {
        let value = self.value_smoothing.process(self.value);
        // Half the range either way at full random (see RANDOM_SCALE).
        let random = self.random_smoothing.process(self.random) * RANDOM_SCALE;

        for i in 0..self.amounts.len() {
            self.amounts[i] = wrap_unit(value + random * self.offsets[i]);
        }
    }

    /// Channel `channel`'s 0–1 amount for the current sample.
    pub fn amount(&self, channel: usize) -> f64 {
        self.amounts[channel]
    }
}
