use crate::dc_block::DcBlock;
use crate::delay::ms_to_samps;
use crate::delay_line::DelayLine;

pub struct CombFilter {
    delay_time_samps: f64,
    feedback: f64,
    feedforward: f64,
    sample_rate: f64,
    write_pos: usize,
    // balance: f64,
    dc_block: DcBlock,
    ff_delay: DelayLine,
    fb_delay: DelayLine,
}

impl CombFilter {
    pub fn new(sample_rate: f64) -> CombFilter {
        let delay_time_samps = 20.0;

        let ff_delay = DelayLine::new(sample_rate as usize);
        let fb_delay = DelayLine::new(sample_rate as usize);

        CombFilter {
            dc_block: DcBlock::new(sample_rate),
            feedback: 0.5,
            feedforward: 0.5,
            write_pos: 0,
            sample_rate,
            delay_time_samps,
            ff_delay,
            fb_delay
            // balance,
            // delay_time_samps,
        }
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let ff = self.ff_delay.read(self.delay_time_samps);
        self.ff_delay.write(input * self.feedforward);


        let y = input + ff + self.fb_delay.read(self.delay_time_samps);
        self.fb_delay.write(y * self.feedback);

        y
    }

    pub fn set_delay_samps(&mut self, input: f64) {
        self.delay_time_samps = input;
    }
}