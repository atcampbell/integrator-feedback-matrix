use crate::modules::comb_enharmonic::CombEnharmonic;
use crate::modules::dc_block::DcBlock;
use crate::modules::phaser::crossfade;

pub struct CombMulti {
    dc_block: DcBlock,
    feedback: f64,
    filters: Vec<CombEnharmonic>,
    value: f64,
}

impl CombMulti {
    pub fn new(sample_rate: f64, num_channels: u32) -> CombMulti {
        let mut filters: Vec<CombEnharmonic> = Vec::new();

        for _i in 0..num_channels {
            filters.push(CombEnharmonic::new(sample_rate))
        }

        CombMulti {
            dc_block: DcBlock::new(sample_rate),
            feedback: 0.5,
            filters,
            value: 0.0,
        }
    }

    pub fn process(&mut self, input: f64) -> f64 {
        let mut out = crossfade(input, self.value, self.feedback);

        for filter in self.filters.iter_mut() {
            out = filter.process(out).tanh();
        }

        out += input;
        self.value = self.dc_block.process(out);
        out
    }
}
