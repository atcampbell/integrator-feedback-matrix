use crate::modules::dc_block::DcBlock;
use crate::modules::integrator::Integrator;
use crate::modules::matrix::Matrix;
use crate::modules::phaser::Phaser;
use crate::modules::random_param::RandomParam;
use crate::shared_params::{NetworkState, Params, PointWriter, SharedNetworkState};
use std::f64::consts::FRAC_PI_2;
// TODO not using rusts random here update to use rand::random
use crate::modules::comb_multi::CombMulti;
use web_sys::js_sys::Math::random;

const INTEGRATOR_COEF: f64 = 0.99;
const ALLPASS_CHANNELS: u32 = 16;
const PARAM_SLEW: f64 = 0.999;
const DAMPING_MAX_HZ: f64 = 20_000.0;
const DAMPING_MIN_HZ: f64 = 200.0;

fn stereo_position(channel: usize, num_channels: usize) -> f64 {
    if num_channels > 1 {
        channel as f64 / (num_channels - 1) as f64
    } else {
        0.5
    }
}

fn apply_random_param(param: &mut RandomParam, params: &Params, names: [&str; 2]) {
    let [value, random] = names;
    if let Some(amount) = params.get(value) {
        param.set_value(amount);
    }
    if let Some(amount) = params.get(random) {
        param.set_random(amount);
    }
}

fn to_audio_f32(sample: f64) -> f32 {
    // sample as f32
    sample.clamp(-1.0, 1.0) as f32
}

pub struct Channel {
    dc_block: DcBlock,
    integrator: Integrator,
    allpass: Phaser,
    pan_left: f64,
    pan_right: f64,
    level_offset: f64,
    comb: CombMulti,
}

impl Channel {
    pub fn new(sample_rate: f64, pan: f64) -> Channel {
        // Equal-power panning: cos/sin keep the level constant across the field.
        let pan_angle = pan * FRAC_PI_2;

        Channel {
            dc_block: DcBlock::new(sample_rate),
            integrator: Integrator::new(INTEGRATOR_COEF),
            allpass: Phaser::new(sample_rate, ALLPASS_CHANNELS, -0.0),
            // filters,
            pan_left: pan_angle.cos(),
            pan_right: pan_angle.sin(),
            level_offset: random(),
            comb: CombMulti::new(sample_rate, ALLPASS_CHANNELS),
        }
    }

    /// `level` is this channel's gain for this sample, 0–1.
    pub fn process(&mut self, input: f64, drive: f64, level: f64) -> f64 {
        let mut out = self.allpass.process(input);
        out = self.dc_block.process(out);
        out = (out * drive).tanh();
        out *= level;
        self.integrator.process(out);
        out
    }
}

pub struct Synth {
    matrix: Matrix,
    channels: Vec<Channel>,
    cross_feedback: f64,
    cross_feedback_smoothing: Integrator,
    drive: f64,
    drive_smoothing: Integrator,
    delay_time: RandomParam,
    delay_feedback: f64,
    delay_feedback_smoothing: Integrator,
    integrator_coefficients: RandomParam,
    phaser_feedback: f64,
    phaser_feedback_smoothing: Integrator,
    phaser_damping_hz: f64,
    phaser_damping_smoothing: Integrator,
    phaser_depth: f64,
    phaser_depth_smoothing: Integrator,
    phaser_coefficients: RandomParam,
    channel_level_offset: f64,
    channel_level_offset_smoothing: Integrator,
    current_cross_feedback: f64,
    level_sums: Vec<f64>,
    level_samples: usize,
}

impl Synth {
    pub fn new(sample_rate: f64, num_channels: u32) -> Self {
        let mut channels: Vec<Channel> = Vec::new();

        for i in 0..num_channels {
            let pan = stereo_position(i as usize, num_channels as usize);
            channels.push(Channel::new(sample_rate, pan));
        }

        Synth {
            matrix: Matrix::new(num_channels),
            channels,
            cross_feedback: 1.0,
            cross_feedback_smoothing: Integrator::new(PARAM_SLEW),
            drive: 1.0,
            drive_smoothing: Integrator::new(PARAM_SLEW),
            delay_time: RandomParam::new(num_channels as usize, 0.0),
            delay_feedback: 0.0,
            delay_feedback_smoothing: Integrator::with_value(PARAM_SLEW, 0.0),
            integrator_coefficients: RandomParam::new(num_channels as usize, 0.0),
            phaser_feedback: 0.0,
            phaser_feedback_smoothing: Integrator::with_value(PARAM_SLEW, 0.0),
            phaser_damping_hz: DAMPING_MAX_HZ,
            phaser_damping_smoothing: Integrator::with_value(PARAM_SLEW, DAMPING_MAX_HZ),
            phaser_depth: 1.0,
            phaser_depth_smoothing: Integrator::with_value(PARAM_SLEW, 1.0),
            phaser_coefficients: RandomParam::new(num_channels as usize, 0.5),
            channel_level_offset: 0.0,
            channel_level_offset_smoothing: Integrator::with_value(PARAM_SLEW, 0.0),
            current_cross_feedback: 1.0,
            level_sums: vec![0.0; num_channels as usize],
            level_samples: 0,
        }
    }

    pub fn apply_params(&mut self, params: &Params) {
        apply_random_param(
            &mut self.integrator_coefficients,
            params,
            ["integrator", "integrator_random"],
        );
        if let Some(amount) = params.get("phaser_feedback") {
            self.set_phaser_feedback(amount);
        }
        if let Some(amount) = params.get("phaser_damping") {
            self.set_phaser_damping(amount);
        }
        if let Some(amount) = params.get("phaser_depth") {
            self.set_phaser_depth(amount);
        }
        if let Some(amount) = params.get("cross_feedback") {
            self.set_cross_feedback(amount);
        }
        apply_random_param(
            &mut self.phaser_coefficients,
            params,
            ["phaser_coefficients", "phaser_coefficients_random"],
        );
        if let Some(amount) = params.get("drive") {
            self.set_drive(amount);
        }
        if let Some(amount) = params.get("channel_level_offset") {
            self.set_channel_level_offset(amount);
        }
        apply_random_param(
            &mut self.delay_time,
            params,
            ["delay_samps", "delay_samps_random"],
        );
        if let Some(amount) = params.get("delay_feedback") {
            self.set_delay_feedback(amount);
        }
    }

    /// Copy the network's current state into `state` for the UI, and start
    /// measuring levels afresh. Call once per audio buffer, after processing
    /// it. Only allocates the first time, when the vectors are first sized.
    pub fn write_state(&mut self, state: &SharedNetworkState) {
        let n = self.channels.len();
        let samples = self.level_samples.max(1) as f64;
        state.with(|state: &mut NetworkState| {
            state.num_channels = n;
            state.weights.resize(n * n, 0.0);
            state.integrators.resize(n, 0.0);
            state.levels.resize(n, 0.0);
            for i in 0..n {
                for j in 0..n {
                    state.weights[i * n + j] =
                        self.matrix
                            .effective_weight(i, j, self.current_cross_feedback);
                }
                state.integrators[i] = self.channels[i].integrator.get_value();
                state.levels[i] = (self.level_sums[i] / samples).sqrt();
            }
        });
        self.level_sums.fill(0.0);
        self.level_samples = 0;
    }

    fn delay_samps_from_amount(amount: f64) -> f64 {
        2000f64.powf(amount.clamp(0.0, 1.0))
    }

    fn integrator_coefficient_from_amount(amount: f64) -> f64 {
        let x = 1.0 + 2.2 * amount.clamp(0.0, 1.0);
        1.0 - 10f64.powf(-x)
    }

    fn phaser_coefficient_from_amount(amount: f64) -> f64 {
        amount.clamp(0.0, 1.0) * 2.0 - 1.0
    }

    fn set_delay_feedback(&mut self, amount: f64) {
        self.delay_feedback = amount.clamp(0.0, 1.0) * 2.0 - 1.0;
    }

    fn set_channel_level_offset(&mut self, amount: f64) {
        self.channel_level_offset = amount.clamp(0.0, 1.0);
    }

    fn set_cross_feedback(&mut self, amount: f64) {
        self.cross_feedback = 10f64.powf(-3.0 + 4.0 * amount.clamp(0.0, 1.0));
    }

    fn set_drive(&mut self, amount: f64) {
        self.drive = 10f64.powf(-1.0 + 2.0 * amount.clamp(0.0, 1.0));
    }

    fn set_phaser_feedback(&mut self, amount: f64) {
        self.phaser_feedback = amount.clamp(0.0, 1.0) * 2.0 - 1.0;
    }

    fn set_phaser_depth(&mut self, amount: f64) {
        self.phaser_depth = amount.clamp(0.0, 1.0) * 2.0 - 1.0;
    }

    fn set_phaser_damping(&mut self, amount: f64) {
        self.phaser_damping_hz =
            DAMPING_MAX_HZ * (DAMPING_MIN_HZ / DAMPING_MAX_HZ).powf(amount.clamp(0.0, 1.0));
    }

    pub fn randomise_matrix(&mut self) {
        self.matrix.randomise();
        for channel in self.channels.iter_mut() {
            channel.level_offset = random();
        }
        self.delay_time.randomise();
        self.integrator_coefficients.randomise();
        self.phaser_coefficients.randomise();
    }

    pub fn process(&mut self, writer: &mut PointWriter) -> (f32, f32) {
        let integrator_outs = self
            .channels
            .iter()
            .map(|c| c.integrator.get_value())
            .collect();

        let cross_feedback = self.cross_feedback_smoothing.process(self.cross_feedback);
        self.current_cross_feedback = cross_feedback;
        self.matrix.process_matrix(integrator_outs, cross_feedback);

        let matrix_outs = self.matrix.get_outs();
        let drive = self.drive_smoothing.process(self.drive);
        let channel_level_offset = self
            .channel_level_offset_smoothing
            .process(self.channel_level_offset);
        self.delay_time.tick();
        self.integrator_coefficients.tick();
        self.phaser_coefficients.tick();
        let delay_feedback = self.delay_feedback_smoothing.process(self.delay_feedback);
        let phaser_feedback = self.phaser_feedback_smoothing.process(self.phaser_feedback);
        let phaser_damping_hz = self
            .phaser_damping_smoothing
            .process(self.phaser_damping_hz);
        let phaser_depth = self.phaser_depth_smoothing.process(self.phaser_depth);

        let mut left = 0.0;
        let mut right = 0.0;

        for (i, (channel, &m)) in self.channels.iter_mut().zip(matrix_outs).enumerate() {
            let delay_samps = Self::delay_samps_from_amount(self.delay_time.amount(i));
            channel.allpass.set_delay_samps(delay_samps);
            channel.allpass.set_delay_feedback(delay_feedback);
            channel.allpass.set_feedback(phaser_feedback);
            channel.allpass.set_damping_hz(phaser_damping_hz);
            channel.allpass.set_depth(phaser_depth);
            channel
                .allpass
                .set_coefficient(Self::phaser_coefficient_from_amount(
                    self.phaser_coefficients.amount(i),
                ));
            channel
                .integrator
                .set_coefficient(Self::integrator_coefficient_from_amount(
                    self.integrator_coefficients.amount(i),
                ));
            let level = 1.0 - channel_level_offset * channel.level_offset;
            let out = channel.process(m, drive, level);
            self.level_sums[i] += out * out;
            left += out * channel.pan_left;
            right += out * channel.pan_right;
        }
        self.level_samples += 1;

        let gain = 0.6 / (self.channels.len() as f64).sqrt();
        let left_out = to_audio_f32(left * gain);
        let right_out = to_audio_f32(right * gain);

        // Send the output to the scope: x = left, y = right, z = mid.
        writer.push(left_out, right_out, (left_out + right_out) * 0.5);

        (left_out, right_out)
    }
}
