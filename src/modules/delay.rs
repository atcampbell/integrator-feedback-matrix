use crate::modules::dc_block::DcBlock;
use crate::modules::delay_line::DelayLine;

const MAX_DELAY_MS: f64 = 5000.0;

pub struct Delay {
    delay_line: DelayLine,
    max_delay_samps: f64,
    delay_time_samps: f64,
    feedback: f64,
    sample_rate: f64,
    balance: f64,
    dc_block: DcBlock,
}

fn crossfade(in1: f64, in2: f64, crossfade: f64) -> f64 {
    ((1.0 - crossfade) * in1) + (crossfade * in2)
}

pub fn ms_to_samps(sample_rate: f64, ms: f64) -> f64 {
    ms / (1000.0 / sample_rate)
}

impl Delay {
    pub fn new(sample_rate: f64, delay_time_ms: f64, balance: f64) -> Delay {
        let max_delay_samps = ms_to_samps(sample_rate, MAX_DELAY_MS);
        let delay_line = DelayLine::new(max_delay_samps as usize);

        let delay_time_samps = ms_to_samps(sample_rate, delay_time_ms) % max_delay_samps;

        web_sys::console::error_1(
            &format!("Delay buffer len samps: {}", max_delay_samps as usize).into(),
        );
        web_sys::console::error_1(&format!("Delay time samps: {}", delay_time_samps).into());

        Delay {
            dc_block: DcBlock::new(sample_rate),
            feedback: 0.8,
            delay_line,
            max_delay_samps,
            sample_rate,
            balance,
            delay_time_samps,
        }
    }

    pub fn set_ms(&mut self, ms: f64) {
        self.delay_time_samps = ms_to_samps(self.sample_rate, ms) % self.max_delay_samps;
    }

    pub fn process(&mut self, input: f64) -> f64 {
        // read first, then write: the order a feedback loop needs
        let delayed_sig = self
            .dc_block
            .process(self.delay_line.read(self.delay_time_samps));
        let mut out = input + (delayed_sig * self.feedback);
        self.delay_line.write(out);
        out = crossfade(input, out, self.balance);
        out
    }
}
