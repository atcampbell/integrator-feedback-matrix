use crate::modules::dc_block::DcBlock;
use crate::modules::integrator::Integrator;
use crate::modules::matrix::Matrix;
use crate::modules::phaser::Phaser;
use crate::modules::random_param::RandomParam;
use crate::shared_params::{NetworkState, Params, PointWriter, SharedNetworkState};
use std::f64::consts::FRAC_PI_2;
// TODO not using rusts random here update to use rand::random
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
    drive: RandomParam,
    delay_time: RandomParam,
    delay_feedback: RandomParam,
    integrator_coefficients: RandomParam,
    phaser_feedback: RandomParam,
    phaser_damping: RandomParam,
    phaser_depth: RandomParam,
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
            drive: RandomParam::new(num_channels as usize, 0.5),
            delay_time: RandomParam::new(num_channels as usize, 0.0),
            delay_feedback: RandomParam::new(num_channels as usize, 0.5),
            integrator_coefficients: RandomParam::new(num_channels as usize, 0.0),
            phaser_feedback: RandomParam::new(num_channels as usize, 0.5),
            phaser_damping: RandomParam::new(num_channels as usize, 0.0),
            phaser_depth: RandomParam::new(num_channels as usize, 0.5),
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
        apply_random_param(
            &mut self.phaser_feedback,
            params,
            ["phaser_feedback", "phaser_feedback_random"],
        );
        apply_random_param(
            &mut self.phaser_damping,
            params,
            ["phaser_damping", "phaser_damping_random"],
        );
        apply_random_param(
            &mut self.phaser_depth,
            params,
            ["phaser_depth", "phaser_depth_random"],
        );
        if let Some(amount) = params.get("cross_feedback") {
            self.set_cross_feedback(amount);
        }
        apply_random_param(
            &mut self.phaser_coefficients,
            params,
            ["phaser_coefficients", "phaser_coefficients_random"],
        );
        apply_random_param(&mut self.drive, params, ["drive", "drive_random"]);
        if let Some(amount) = params.get("channel_level_offset") {
            self.set_channel_level_offset(amount);
        }
        apply_random_param(
            &mut self.delay_time,
            params,
            ["delay_samps", "delay_samps_random"],
        );
        apply_random_param(
            &mut self.delay_feedback,
            params,
            ["delay_feedback", "delay_feedback_random"],
        );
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

    fn delay_feedback_from_amount(amount: f64) -> f64 {
        amount.clamp(0.0, 1.0) * 2.0 - 1.0
    }

    fn set_channel_level_offset(&mut self, amount: f64) {
        self.channel_level_offset = amount.clamp(0.0, 1.0);
    }

    fn set_cross_feedback(&mut self, amount: f64) {
        self.cross_feedback = 10f64.powf(-3.0 + 4.0 * amount.clamp(0.0, 1.0));
    }

    fn drive_from_amount(amount: f64) -> f64 {
        10f64.powf(-1.0 + 2.0 * amount.clamp(0.0, 1.0))
    }

    fn phaser_feedback_from_amount(amount: f64) -> f64 {
        amount.clamp(0.0, 1.0) * 2.0 - 1.0
    }

    fn phaser_depth_from_amount(amount: f64) -> f64 {
        amount.clamp(0.0, 1.0) * 2.0 - 1.0
    }

    fn damping_hz_from_amount(amount: f64) -> f64 {
        DAMPING_MAX_HZ * (DAMPING_MIN_HZ / DAMPING_MAX_HZ).powf(amount.clamp(0.0, 1.0))
    }

    pub fn randomise_matrix(&mut self) {
        self.matrix.randomise();
        for channel in self.channels.iter_mut() {
            channel.level_offset = random();
        }
        self.delay_time.randomise();
        self.integrator_coefficients.randomise();
        self.phaser_coefficients.randomise();
        self.phaser_feedback.randomise();
        self.phaser_damping.randomise();
        self.phaser_depth.randomise();
        self.delay_feedback.randomise();
        self.drive.randomise();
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
        self.drive.tick();
        let channel_level_offset = self
            .channel_level_offset_smoothing
            .process(self.channel_level_offset);
        self.delay_time.tick();
        self.integrator_coefficients.tick();
        self.phaser_coefficients.tick();
        self.delay_feedback.tick();
        self.phaser_feedback.tick();
        self.phaser_damping.tick();
        self.phaser_depth.tick();

        let mut left = 0.0;
        let mut right = 0.0;

        for (i, (channel, &m)) in self.channels.iter_mut().zip(matrix_outs).enumerate() {
            let delay_samps = Self::delay_samps_from_amount(self.delay_time.amount(i));
            channel.allpass.set_delay_samps(delay_samps);
            channel
                .allpass
                .set_delay_feedback(Self::delay_feedback_from_amount(
                    self.delay_feedback.amount(i),
                ));
            channel
                .allpass
                .set_feedback(Self::phaser_feedback_from_amount(
                    self.phaser_feedback.amount(i),
                ));
            channel
                .allpass
                .set_damping_hz(Self::damping_hz_from_amount(self.phaser_damping.amount(i)));
            channel
                .allpass
                .set_depth(Self::phaser_depth_from_amount(self.phaser_depth.amount(i)));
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
            let drive = Self::drive_from_amount(self.drive.amount(i));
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
