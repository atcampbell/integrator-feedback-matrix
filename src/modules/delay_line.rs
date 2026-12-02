pub struct DelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
}

impl DelayLine {
    pub fn new(max_samps: usize) -> DelayLine {
        let buffer = vec![0.0; max_samps as usize];

        DelayLine {
            write_pos: 0,
            buffer
        }
    }

    fn linear_interpolation(&self, delay_time_samps: f64) -> f64 {
        let n = self.buffer.len();

        // remember delay time is being used to calculate where to read relative to the write position...
        // split the delay into whole samples and a fraction, e.g. 150.37 -> 150 and 0.37
        let whole = delay_time_samps.floor();
        let frac = delay_time_samps - whole;
        let whole = whole as usize;

        // the two samples either side of the read point, measured back from write_pos:
        // `whole` samples ago and `whole + 1` samples ago, wrapped into the buffer
        // TODO replace mod with power of two & bit mask
        let index_a = (self.write_pos + n - whole) % n;
        let index_b = (self.write_pos + n - whole - 1) % n;

        // frac = 0 gives all of a, frac = 1 gives all of b
        let interpolated = (1.0 - frac) * self.buffer[index_a] + frac * self.buffer[index_b];
        interpolated
    }

    pub fn read(&self, delay_time_samps: f64) -> f64 {
        self.linear_interpolation(delay_time_samps)
    }

    pub fn write(&mut self, input: f64) {
        self.buffer[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) % self.buffer.len();
    }
}