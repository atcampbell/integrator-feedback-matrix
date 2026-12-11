pub struct Allpass {
    prev: f64,
    g: f64,
}

impl Allpass {
    pub fn new(g: f64) -> Allpass {
        Allpass { prev: 0.0, g }
    }

    pub fn set_g(&mut self, g: f64) {
        self.g = g;
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let v = input + self.g * self.prev;
        let out = -self.g * v + self.prev;
        self.prev = v;
        out
    }
}
