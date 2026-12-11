pub struct DelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
}

impl DelayLine {
    pub fn new(max_samples: usize) -> Self {
        DelayLine {
            buffer: vec![0.0; max_samples],
            write_pos: 0,
        }
    }

    pub fn read(&self, delay_samples: f64) -> f64 {
        let n = self.buffer.len();

        // Split the delay into whole samples and a fraction, e.g. 150.37 -> 150 and 0.37.
        let whole = delay_samples.floor();
        let frac = delay_samples - whole;
        let whole = whole as usize;

        // The samples `whole` and `whole + 1` back from the write position,
        // wrapped into the buffer.
        // TODO replace mod with power of two & bit mask
        let index_a = (self.write_pos + n - whole) % n;
        let index_b = (self.write_pos + n - whole - 1) % n;

        (1.0 - frac) * self.buffer[index_a] + frac * self.buffer[index_b]
    }

    pub fn write(&mut self, input: f64) {
        self.buffer[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) % self.buffer.len();
    }
}
