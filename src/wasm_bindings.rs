// When the `wee_alloc` feature is enabled, this uses `wee_alloc` as the global
// allocator.
//
// If you don't want to use `wee_alloc`, you can safely delete this.
#[cfg(feature = "wee_alloc")]
#[global_allocator]
static ALLOC: wee_alloc::WeeAlloc = wee_alloc::WeeAlloc::INIT;

use crate::audio_engine;
use crate::shared_params::{Params, PointBuffer, SharedNetworkState, Trigger};
use cpal::Stream;
use cpal::traits::StreamTrait;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

const MAX_POINTS: usize = 8192;

// This is like the `main` function, except for JavaScript.
#[wasm_bindgen(start)]
pub fn main_js() -> Result<(), JsValue> {
    // This provides better error messages in debug mode.
    // It's disabled in release mode so it doesn't bloat up the file size.
    #[cfg(debug_assertions)]
    console_error_panic_hook::set_once();

    Ok(())
}

#[wasm_bindgen]
pub struct Handle {
    stream: Stream,
    params: Params,
    points: PointBuffer,
    network_state: SharedNetworkState,
    randomise_matrix: Trigger,
}

#[wasm_bindgen]
impl Handle {
    /// Update one named parameter. Throws in JS if the name is unknown.
    pub fn set_param(&self, name: &str, value: f64) -> Result<(), JsValue> {
        self.params
            .set(name, value)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Resume audio after `pause`. The synth carries on from where it was.
    pub fn play(&self) -> Result<(), JsValue> {
        self.stream
            .play()
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Suspend audio without destroying the synth, so its state (including
    /// the matrix weights) is kept for the next `play`.
    pub fn pause(&self) -> Result<(), JsValue> {
        self.stream
            .pause()
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Give the feedback matrix new random weights. If audio is paused, this
    /// happens when it resumes.
    pub fn randomise_matrix(&self) {
        self.randomise_matrix.fire();
    }

    /// The network's latest state: matrix weights, integrator values and
    /// channel levels, as written by the audio callback.
    pub fn network_state(&self) -> NetworkSnapshot {
        self.network_state.with(|state| NetworkSnapshot {
            num_channels: state.num_channels,
            weights: state.weights.clone(),
            integrators: state.integrators.clone(),
            levels: state.levels.clone(),
        })
    }

    /// Drain every point generated since the last call. The x, y and z
    /// arrays are taken together so they always line up.
    pub fn take_points(&self) -> Points {
        let (x, y, z) = self.points.take();
        Points { x, y, z }
    }
}

/// A copy of the network's state for JS. Each getter returns a
/// `Float64Array`. `weights` is row by row: `weights[i * num_channels + j]` is
/// the weight from channel `j` into channel `i`.
#[wasm_bindgen]
pub struct NetworkSnapshot {
    num_channels: usize,
    weights: Vec<f64>,
    integrators: Vec<f64>,
    levels: Vec<f64>,
}

#[wasm_bindgen]
impl NetworkSnapshot {
    #[wasm_bindgen(getter)]
    pub fn num_channels(&self) -> usize {
        self.num_channels
    }

    #[wasm_bindgen(getter)]
    pub fn weights(&self) -> Vec<f64> {
        self.weights.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn integrators(&self) -> Vec<f64> {
        self.integrators.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn levels(&self) -> Vec<f64> {
        self.levels.clone()
    }
}

/// One batch of scope points, split by axis. In JS each getter returns a
/// `Float32Array`; `x[i]`, `y[i]` and `z[i]` are the same point.
#[wasm_bindgen]
pub struct Points {
    x: Vec<f32>,
    y: Vec<f32>,
    z: Vec<f32>,
}

#[wasm_bindgen]
impl Points {
    #[wasm_bindgen(getter)]
    pub fn x(&self) -> Vec<f32> {
        self.x.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn y(&self) -> Vec<f32> {
        self.y.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn z(&self) -> Vec<f32> {
        self.z.clone()
    }
}

/// Start the synth. `names[i]` is a parameter name and `values[i]` its
/// starting value; later updates go through `Handle::set_param`.
#[wasm_bindgen]
pub fn start(names: Vec<String>, values: Vec<f64>) -> Result<Handle, JsValue> {
    let params = Params::new(names, values).map_err(|e| JsValue::from_str(&e))?;
    let points = PointBuffer::new(MAX_POINTS);
    let network_state = SharedNetworkState::new();
    let randomise_matrix = Trigger::new();

    let stream = audio_engine::start(
        params.clone(),
        points.clone(),
        network_state.clone(),
        randomise_matrix.clone(),
    )
    .map_err(|e| JsValue::from_str(&e))?;

    Ok(Handle {
        stream,
        params,
        points,
        network_state,
        randomise_matrix,
    })
}
