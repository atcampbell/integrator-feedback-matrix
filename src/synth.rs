use crate::channel::Channel;
use crate::modules::impulse::Impulse;
use crate::modules::integrator::Integrator;
use crate::modules::matrix::Matrix;
use crate::modules::random_param::{PARAM_SLEW, RandomParam};
use crate::modules::utils::{bipolar, random};
use crate::shared_params::{NetworkState, Params, PointWriter, SharedNetworkState};

const CONTROL_INTERVAL: usize = 32;
const IMPULSE_AMPLITUDE: f64 = 1.0;
const DEFAULT_CROSS_FEEDBACK: f64 = 0.75;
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
    sample.clamp(-1.0, 1.0) as f32
}

pub struct Synth {
    matrix: Matrix,
    matrix_inputs: Vec<f64>,
    impulse: Impulse,
    channels: Vec<Channel>,
    cross_feedback: f64,
    cross_feedback_smoothing: Integrator,
    integrator_coefficients: RandomParam,
    drive: RandomParam,
    channel_level_offset: f64,
    channel_level_offset_smoothing: Integrator,
    phaser_coefficients: RandomParam,
    phaser_feedback: RandomParam,
    delay_samples: RandomParam,
    delay_feedback: RandomParam,
    phaser_damping: RandomParam,
    phaser_depth: RandomParam,
    drives: Vec<f64>,
    level_sums: Vec<f64>,
    level_samples: usize,
    control_countdown: usize,
}

impl Synth {
    pub fn new(sample_rate: f64, num_channels: usize) -> Self {
        let channels = (0..num_channels)
            .map(|i| Channel::new(sample_rate, stereo_position(i, num_channels)))
            .collect();

        let mut impulse = Impulse::new(IMPULSE_AMPLITUDE);
        impulse.trigger();

        Synth {
            matrix: Matrix::new(num_channels),
            matrix_inputs: vec![0.0; num_channels],
            impulse,
            channels,
            cross_feedback: DEFAULT_CROSS_FEEDBACK,
            cross_feedback_smoothing: Integrator::with_value(PARAM_SLEW, DEFAULT_CROSS_FEEDBACK),
            integrator_coefficients: RandomParam::new(num_channels, 0.0),
            drive: RandomParam::new(num_channels, 0.5),
            channel_level_offset: 0.0,
            channel_level_offset_smoothing: Integrator::new(PARAM_SLEW),
            phaser_coefficients: RandomParam::new(num_channels, 0.5),
            phaser_feedback: RandomParam::new(num_channels, 0.5),
            delay_samples: RandomParam::new(num_channels, 0.0),
            delay_feedback: RandomParam::new(num_channels, 0.5),
            phaser_damping: RandomParam::new(num_channels, 0.0),
            phaser_depth: RandomParam::new(num_channels, 0.5),
            drives: vec![1.0; num_channels],
            level_sums: vec![0.0; num_channels],
            level_samples: 0,
            control_countdown: 0,
        }
    }

    pub fn apply_params(&mut self, params: &Params) {
        if let Some(amount) = params.get("cross_feedback") {
            self.cross_feedback = amount.clamp(0.0, 1.0);
        }
        apply_random_param(
            &mut self.integrator_coefficients,
            params,
            ["integrator_coefficients", "integrator_coefficients_random"],
        );
        apply_random_param(&mut self.drive, params, ["drive", "drive_random"]);
        if let Some(amount) = params.get("channel_level_offset") {
            self.channel_level_offset = amount.clamp(0.0, 1.0);
        }
        apply_random_param(
            &mut self.phaser_coefficients,
            params,
            ["phaser_coefficients", "phaser_coefficients_random"],
        );
        apply_random_param(
            &mut self.phaser_feedback,
            params,
            ["phaser_feedback", "phaser_feedback_random"],
        );
        apply_random_param(
            &mut self.delay_samples,
            params,
            ["delay_samples", "delay_samples_random"],
        );
        apply_random_param(
            &mut self.delay_feedback,
            params,
            ["delay_feedback", "delay_feedback_random"],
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
    }

    /// Copy the network's current state into `state` for the UI, and start
    /// measuring levels afresh. Call once per audio buffer, after processing
    /// it. Only allocates the first time, when the vectors are first sized.
    pub fn write_state(&mut self, state: &SharedNetworkState) {
        let n = self.channels.len();
        let samples = self.level_samples.max(1) as f64;
        let cross_feedback =
            Self::cross_feedback_from_amount(self.cross_feedback_smoothing.value());
        state.with(|state: &mut NetworkState| {
            state.num_channels = n;
            state.weights.resize(n * n, 0.0);
            state.integrators.resize(n, 0.0);
            state.levels.resize(n, 0.0);
            for i in 0..n {
                for j in 0..n {
                    state.weights[i * n + j] = self.matrix.effective_weight(i, j, cross_feedback);
                }
                state.integrators[i] = self.channels[i].integrator.value();
                state.levels[i] = (self.level_sums[i] / samples).sqrt();
            }
        });
        self.level_sums.fill(0.0);
        self.level_samples = 0;
    }

    fn cross_feedback_from_amount(amount: f64) -> f64 {
        10f64.powf(-3.0 + 4.0 * amount)
    }

    fn integrator_coefficient_from_amount(amount: f64) -> f64 {
        1.0 - 10f64.powf(-(1.0 + 2.2 * amount))
    }

    fn drive_from_amount(amount: f64) -> f64 {
        10f64.powf(-1.0 + 2.0 * amount)
    }

    fn delay_samples_from_amount(amount: f64) -> f64 {
        2000f64.powf(amount)
    }

    fn damping_hz_from_amount(amount: f64) -> f64 {
        DAMPING_MAX_HZ * (DAMPING_MIN_HZ / DAMPING_MAX_HZ).powf(amount)
    }

    pub fn randomise_matrix(&mut self) {
        self.matrix.randomise();
        for channel in self.channels.iter_mut() {
            channel.level_offset = random();
        }
        self.integrator_coefficients.randomise();
        self.drive.randomise();
        self.phaser_coefficients.randomise();
        self.phaser_feedback.randomise();
        self.delay_samples.randomise();
        self.delay_feedback.randomise();
        self.phaser_damping.randomise();
        self.phaser_depth.randomise();
    }

    pub fn process(&mut self, writer: &mut PointWriter) -> (f32, f32) {
        let impulse = self.impulse.process();
        for (input, channel) in self.matrix_inputs.iter_mut().zip(&self.channels) {
            *input = channel.integrator.value() + impulse;
        }

        let cross_feedback = Self::cross_feedback_from_amount(
            self.cross_feedback_smoothing.process(self.cross_feedback),
        );
        let matrix_outs = self.matrix.process(&self.matrix_inputs, cross_feedback);

        self.integrator_coefficients.tick();
        self.drive.tick();
        let channel_level_offset = self
            .channel_level_offset_smoothing
            .process(self.channel_level_offset);
        self.phaser_coefficients.tick();
        self.phaser_feedback.tick();
        self.delay_samples.tick();
        self.delay_feedback.tick();
        self.phaser_damping.tick();
        self.phaser_depth.tick();

        let update_controls = self.control_countdown == 0;
        self.control_countdown = if update_controls {
            CONTROL_INTERVAL - 1
        } else {
            self.control_countdown - 1
        };

        let mut left = 0.0;
        let mut right = 0.0;

        for (i, (channel, &m)) in self.channels.iter_mut().zip(matrix_outs).enumerate() {
            if update_controls {
                channel
                    .integrator
                    .set_coefficient(Self::integrator_coefficient_from_amount(
                        self.integrator_coefficients.amount(i),
                    ));
                self.drives[i] = Self::drive_from_amount(self.drive.amount(i));
                let phaser = &mut channel.phaser;
                phaser.set_coefficient(bipolar(self.phaser_coefficients.amount(i)));
                phaser.set_feedback(bipolar(self.phaser_feedback.amount(i)));
                phaser.set_delay_samples(Self::delay_samples_from_amount(
                    self.delay_samples.amount(i),
                ));
                phaser.set_delay_feedback(bipolar(self.delay_feedback.amount(i)));
                phaser.set_damping_hz(Self::damping_hz_from_amount(self.phaser_damping.amount(i)));
                phaser.set_depth(bipolar(self.phaser_depth.amount(i)));
            }
            let level = 1.0 - channel_level_offset * channel.level_offset;
            let out = channel.process(m, self.drives[i], level);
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
