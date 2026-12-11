// TODO not using rusts random here update to use rand::random
use web_sys::js_sys::Math;

pub fn crossfade(in1: f64, in2: f64, crossfade: f64) -> f64 {
    ((1.0 - crossfade) * in1) + (crossfade * in2)
}

/// Map 0–1 to -1–1.
pub fn bipolar(amount: f64) -> f64 {
    amount * 2.0 - 1.0
}

/// A random number from 0 to 1.
pub fn random() -> f64 {
    Math::random()
}

/// A random number from -1 to 1.
pub fn random_bipolar() -> f64 {
    bipolar(random())
}
