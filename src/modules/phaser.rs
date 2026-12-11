use crate::modules::allpass::Allpass;
use crate::modules::dc_block::DcBlock;
use crate::modules::delay_line::DelayLine;
use crate::modules::lowpass::Lowpass;
use crate::modules::utils::crossfade;

const MAX_GAIN: f64 = 0.99;

pub struct Phaser {
    allpasses: Vec<Allpass>,
    feedback: f64,
    value: f64,
    dc_block: DcBlock,
    delay: DelayLine,
    delay_samples: f64,
    delay_feedback: f64,
    damping: Lowpass,
    depth: f64,
}

impl Phaser {
    pub fn new(sample_rate: f64, stages: usize) -> Self {
        Phaser {
            allpasses: (0..stages).map(|_| Allpass::new(0.0)).collect(),
            feedback: 0.0,
            value: 0.0,
            dc_block: DcBlock::new(sample_rate),
            delay: DelayLine::new(sample_rate as usize),
            delay_samples: 1.0,
            delay_feedback: 0.0,
            damping: Lowpass::new(sample_rate),
            depth: 0.0,
        }
    }

    pub fn set_feedback(&mut self, feedback: f64) {
        self.feedback = feedback.clamp(-MAX_GAIN, MAX_GAIN);
    }

    pub fn set_delay_samples(&mut self, delay_samples: f64) {
        self.delay_samples = delay_samples.max(1.0);
    }

    pub fn set_delay_feedback(&mut self, delay_feedback: f64) {
        self.delay_feedback = delay_feedback.clamp(-MAX_GAIN, MAX_GAIN);
    }

    pub fn set_damping_hz(&mut self, hz: f64) {
        self.damping.set_cutoff_hz(hz);
    }

    pub fn set_depth(&mut self, depth: f64) {
        self.depth = depth.clamp(-1.0, 1.0);
    }

    pub fn set_coefficient(&mut self, g: f64) {
        let g = g.clamp(-MAX_GAIN, MAX_GAIN);
        for allpass in self.allpasses.iter_mut() {
            allpass.set_g(g);
        }
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let mut out = crossfade(input, self.value, self.feedback);

        for allpass in self.allpasses.iter_mut() {
            out = allpass.process(out);
        }

        let delayed = self.delay.read(self.delay_samples);
        let v = out + self.delay_feedback * delayed;
        self.delay.write(v);
        let wet = -self.delay_feedback * v + delayed;

        self.value = self.damping.process(self.dc_block.process(input + wet));

        input + self.depth * wet
    }
}
