use crate::shared_params::{Params, PointBuffer, SharedNetworkState, Trigger};
use crate::synth::Synth;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample, Stream};
use web_sys::console;

const CHANNEL_COUNTS: [usize; 8] = [2, 3, 4, 6, 8, 16, 32, 64];
const DEFAULT_CHANNELS: usize = 16;

fn channel_count(params: &Params) -> usize {
    params
        .get("num_channels")
        .map(|value| value.round() as usize)
        .filter(|count| CHANNEL_COUNTS.contains(count))
        .unwrap_or(DEFAULT_CHANNELS)
}

pub fn start(
    params: Params,
    points: PointBuffer,
    network_state: SharedNetworkState,
    randomise_matrix: Trigger,
) -> Result<Stream, String> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("failed to find a default output device")?;
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let config = supported.config();

    match supported.sample_format() {
        cpal::SampleFormat::I16 => build_stream::<i16>(
            &device,
            config,
            params,
            points,
            network_state,
            randomise_matrix,
        ),
        cpal::SampleFormat::F32 => build_stream::<f32>(
            &device,
            config,
            params,
            points,
            network_state,
            randomise_matrix,
        ),
        cpal::SampleFormat::U16 => build_stream::<u16>(
            &device,
            config,
            params,
            points,
            network_state,
            randomise_matrix,
        ),
        other => Err(format!("unsupported sample format: {:?}", other)),
    }
}

fn build_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    params: Params,
    points: PointBuffer,
    network_state: SharedNetworkState,
    randomise_matrix: Trigger,
) -> Result<Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let sample_rate = config.sample_rate as f64;
    let channels = config.channels as usize;

    let mut num_channels = channel_count(&params);
    let mut synth = Synth::new(sample_rate, num_channels);

    let err_fn = |err| console::error_1(&format!("an error occurred on stream: {}", err).into());

    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let wanted = channel_count(&params);
                if wanted != num_channels {
                    num_channels = wanted;
                    synth = Synth::new(sample_rate, num_channels);
                }
                if randomise_matrix.take() {
                    synth.randomise_matrix();
                }
                synth.apply_params(&params);
                let mut writer = points.writer();
                write_data(data, channels, || synth.process(&mut writer));
                synth.write_state(&network_state);
            },
            err_fn,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

fn write_data<T>(output: &mut [T], channels: usize, mut next_frame: impl FnMut() -> (f32, f32))
where
    T: SizedSample + FromSample<f32>,
{
    for frame in output.chunks_mut(channels) {
        let (left, right) = next_frame();
        match frame {
            [mono] => *mono = T::from_sample((left + right) * 0.5),
            [l, r, rest @ ..] => {
                *l = T::from_sample(left);
                *r = T::from_sample(right);
                for s in rest {
                    *s = T::from_sample(0.0f32);
                }
            }
            [] => {}
        }
    }
}
