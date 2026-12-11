use crate::modules::dc_block::DcBlock;
use crate::modules::integrator::Integrator;
use crate::modules::phaser::Phaser;
use std::f64::consts::FRAC_PI_2;
// TODO not using rusts random here update to use rand::random
use web_sys::js_sys::Math::random;

const INTEGRATOR_COEF: f64 = 0.99;
const ALLPASS_CHANNELS: u32 = 16;

pub struct Channel {
    dc_block: DcBlock,
    pub integrator: Integrator,
    pub phaser: Phaser,
    pub pan_left: f64,
    pub pan_right: f64,
    pub level_offset: f64,
}

impl Channel {
    pub fn new(sample_rate: f64, pan: f64) -> Channel {
        let pan_angle = pan * FRAC_PI_2;

        Channel {
            dc_block: DcBlock::new(sample_rate),
            integrator: Integrator::new(INTEGRATOR_COEF),
            phaser: Phaser::new(sample_rate, ALLPASS_CHANNELS, -0.0),
            // filters,
            pan_left: pan_angle.cos(),
            pan_right: pan_angle.sin(),
            level_offset: random(),
        }
    }

    pub fn process(&mut self, input: f64, drive: f64, level: f64) -> f64 {
        let mut out = self.phaser.process(input);
        out = self.dc_block.process(out);
        out = (out * drive).tanh();
        out *= level;
        self.integrator.process(out);
        out
    }
}
