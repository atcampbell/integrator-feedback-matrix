use crate::modules::utils::random_bipolar;

const MAX_WEIGHT: f64 = 1000.0;

pub struct Matrix {
    weights: Vec<Vec<f64>>,
    outputs: Vec<f64>,
}

impl Matrix {
    pub fn new(num_channels: usize) -> Self {
        let mut matrix = Matrix {
            weights: vec![vec![0.0; num_channels]; num_channels],
            outputs: vec![0.0; num_channels],
        };
        matrix.randomise();
        matrix
    }

    pub fn randomise(&mut self) {
        for row in self.weights.iter_mut() {
            for weight in row.iter_mut() {
                *weight = random_bipolar() * MAX_WEIGHT;
            }
        }
    }

    /// Mix `inputs` through the weights, with every weight off the diagonal
    /// scaled by `cross_feedback`. Returns one output per channel.
    pub fn process(&mut self, inputs: &[f64], cross_feedback: f64) -> &[f64] {
        for (i, (row, output)) in self.weights.iter().zip(self.outputs.iter_mut()).enumerate() {
            let mut sum = 0.0;
            for (j, (&weight, &input)) in row.iter().zip(inputs).enumerate() {
                let weight = if i == j {
                    weight
                } else {
                    weight * cross_feedback
                };
                sum += input * weight;
            }
            *output = sum;
        }
        &self.outputs
    }

    pub fn effective_weight(&self, i: usize, j: usize, cross_feedback: f64) -> f64 {
        let weight = self.weights[i][j];
        if i == j {
            weight
        } else {
            weight * cross_feedback
        }
    }
}
