use crate::modules::ramp::Ramp;
use web_sys::js_sys::Math::random;

pub struct Matrix {
    channels: u32,
    /// The weights in use: `matrix[i][j]` is the weight from channel `j` into
    /// channel `i`.
    matrix: Vec<Vec<f64>>,
    /// While gliding to new weights after `randomise`: the weights it started
    /// from and the ones it's heading to. `glide` runs from 0 to 1.
    start: Vec<Vec<f64>>,
    target: Vec<Vec<f64>>,
    glide: Ramp,
    outputs: Vec<f64>,
}

fn random_weight() -> f64 {
    random() * 2000.0 - 1000.0
}

impl Matrix {
    pub fn new(channels: u32) -> Matrix {
        let size = channels as usize;
        let mut matrix = Matrix {
            channels,
            matrix: vec![vec![0.0; size]; size],
            start: vec![vec![0.0; size]; size],
            target: vec![vec![0.0; size]; size],
            glide: Ramp::new(1.0),
            outputs: vec![0.0; size],
        };
        matrix.randomise(0);
        matrix
    }

    /// Pick new random weights, between -1000 and 1000. The matrix crossfades
    /// from its current weights to the new ones in a straight line, arriving
    /// after `glide_samples` samples (0 switches immediately). Randomising
    /// mid-glide starts a new glide from wherever the weights are now.
    pub fn randomise(&mut self, glide_samples: usize) {
        for i in 0..self.matrix.len() {
            for j in 0..self.matrix.len() {
                self.start[i][j] = self.matrix[i][j];
                self.target[i][j] = random_weight();
            }
        }
        if glide_samples == 0 {
            for (row, target) in self.matrix.iter_mut().zip(&self.target) {
                row.copy_from_slice(target);
            }
            self.glide = Ramp::new(1.0);
        } else {
            self.glide = Ramp::new(0.0);
            self.glide.set_target(1.0, glide_samples);
        }
    }

    /// Advance a glide in progress by one sample.
    fn advance_glide(&mut self) {
        if !self.glide.is_moving() {
            return;
        }
        let t = self.glide.process();
        for i in 0..self.matrix.len() {
            for j in 0..self.matrix.len() {
                let start = self.start[i][j];
                self.matrix[i][j] = start + (self.target[i][j] - start) * t;
            }
        }
    }

    /// `cross_feedback` scales only the cross-channel weights (where `i != j`), so it
    /// sets how strongly channels drive each other. Each channel's feedback
    /// into itself (the diagonal, `i == j`) is left unscaled.
    pub fn process_matrix(&mut self, input: Vec<f64>, cross_feedback: f64) {
        self.advance_glide();
        for i in 0..self.channels {
            let mut out = 0.0;
            for j in 0..self.channels {
                let mut weight = self.matrix[i as usize][j as usize];
                if i != j {
                    weight *= cross_feedback;
                }
                out += input[j as usize] * weight;
            }
            self.outputs[i as usize] = out;
        }
    }

    /// The weight from channel `j` into channel `i` as `process_matrix` uses
    /// it: cross-channel weights are scaled by `cross_feedback`, each
    /// channel's feedback into itself is not.
    pub fn effective_weight(&self, i: usize, j: usize, cross_feedback: f64) -> f64 {
        let weight = self.matrix[i][j];
        if i != j { weight * cross_feedback } else { weight }
    }

    pub fn get_outs(&self) -> &Vec<f64> {
        &self.outputs
    }
}
