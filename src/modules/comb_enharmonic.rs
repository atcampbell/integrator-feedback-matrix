use crate::modules::delay_line::DelayLine;

pub struct CombEnharmonic {
    comb_delay: DelayLine,
    allpass_delay: DelayLine,
    comb_feedback: f64,       // c
    allpass_coef: f64,        // k
    direct_gain: f64,         // g
    comb_delay_samps: f64,    // N
    allpass_delay_samps: f64, // M
}

impl CombEnharmonic {
    pub fn new(sample_rate: f64) -> CombEnharmonic {
        let comb_delay = DelayLine::new(sample_rate as usize);
        let allpass_delay = DelayLine::new(sample_rate as usize);

        CombEnharmonic {
            comb_delay,
            allpass_delay,

            comb_feedback: 0.99,
            allpass_coef: 0.99,
            direct_gain: 0.99,
            comb_delay_samps: 150.0,
            allpass_delay_samps: 5.0,
        }
    }

    pub fn set_comb_feedback(&mut self, comb_feedback: f64) {
        self.comb_feedback = comb_feedback;
    }

    pub fn set_allpass_coef(&mut self, allpass_coef: f64) {
        self.allpass_coef = allpass_coef;
    }

    pub fn set_direct_gain(&mut self, direct_gain: f64) {
        self.direct_gain = direct_gain;
    }

    pub fn set_comb_delay_samps(&mut self, comb_delay_samps: f64) {
        self.comb_delay_samps = comb_delay_samps;
    }

    pub fn set_allpass_delay_samps(&mut self, allpass_delay_samps: f64) {
        self.allpass_delay_samps = allpass_delay_samps;
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let comb_delayed = self.comb_delay.read(self.comb_delay_samps); // a(n − N)
        let allpass_delayed = self.allpass_delay.read(self.allpass_delay_samps); // v(n − M)

        // v(n) = c·a(n − N) − k·v(n − M)
        let allpass_state = self.comb_feedback * comb_delayed - self.allpass_coef * allpass_delayed;
        // s(n) = k·v(n) + v(n − M)
        let allpass_output = self.allpass_coef * allpass_state + allpass_delayed;
        // a(n) = x(n) + s(n)
        let comb_input = input + allpass_output;
        // y(n) = g·a(n) + s(n)
        let output = self.direct_gain * comb_input + allpass_output;

        self.comb_delay.write(comb_input);
        self.allpass_delay.write(allpass_state);

        output
    }
}
