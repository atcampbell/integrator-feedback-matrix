use crate::modules::dc_block::DcBlock;
use crate::modules::delay_line::DelayLine;
use crate::modules::lowpass::Lowpass;

// TODO move into own file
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

// TODO move into utils package
pub fn crossfade(in1: f64, in2: f64, crossfade: f64) -> f64 {
    ((1.0 - crossfade) * in1) + (crossfade * in2)
}

pub struct Phaser {
    allpass: Vec<Allpass>,
    feedback: f64,
    value: f64,
    dc_block: DcBlock,
    delay: DelayLine,
    delay_samps: f64,
    delay_feedback: f64,
    damping: Lowpass,
    depth: f64,
}

impl Phaser {
    pub fn new(sample_rate: f64, num_channels: u32, feedback: f64) -> Phaser {
        // The coefficient is set every sample by `set_coefficient`.
        let mut allpass: Vec<Allpass> = Vec::new();
        for _i in 0..num_channels {
            allpass.push(Allpass::new(0.0))
        }

        Phaser {
            value: 0.0,
            dc_block: DcBlock::new(sample_rate),
            feedback,
            allpass,
            delay: DelayLine::new(sample_rate as usize),
            delay_samps: 250.0,
            delay_feedback: 0.99,
            damping: Lowpass::new(sample_rate),
            depth: 1.0,
        }
    }

    pub fn set_feedback(&mut self, feedback: f64) {
        self.feedback = feedback;
    }

    pub fn set_delay_samps(&mut self, delay_samps: f64) {
        self.delay_samps = delay_samps.max(1.0);
    }

    pub fn set_delay_feedback(&mut self, delay_feedback: f64) {
        self.delay_feedback = delay_feedback.clamp(-0.99, 0.99);
    }

    pub fn set_damping_hz(&mut self, hz: f64) {
        self.damping.set_cutoff_hz(hz);
    }

    pub fn set_depth(&mut self, depth: f64) {
        self.depth = depth.clamp(-1.0, 1.0);
    }

    pub fn set_coefficient(&mut self, g: f64) {
        let g = g.clamp(-0.99, 0.99);
        for filter in self.allpass.iter_mut() {
            filter.set_g(g);
        }
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let mut out = crossfade(input, self.value, self.feedback);

        for filter in self.allpass.iter_mut() {
            out = filter.process(out);
        }

        let delayed = self.delay.read(self.delay_samps);
        let v = out + self.delay_feedback * delayed;
        self.delay.write(v);
        let wet = -self.delay_feedback * v + delayed;

        self.value = self.damping.process(self.dc_block.process(input + wet));

        input + self.depth * wet
    }
}
