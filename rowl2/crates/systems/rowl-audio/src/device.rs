//! The speakers of a computer or phone.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, Device, DeviceDescription, ErrorKind, FromSample, InterfaceType, SampleFormat,
    SizedSample, StreamConfig, SupportedBufferSize,
};

use crate::desk::Desk;
use crate::mixer::Mixer;
use crate::output::{BUFFER, Message, Report, Speakers};

pub(crate) struct Stream(cpal::Stream);

impl Stream {
    pub(crate) fn rest(&self, rest: bool) -> Result<(), String> {
        let done = match rest {
            true => self.0.pause(),
            false => self.0.play(),
        };
        done.map_err(|error| error.to_string())
    }
}

/// Whether it is a Bluetooth device. Names such as `default` hide what is behind them.
fn is_bluetooth(about: &DeviceDescription) -> Option<bool> {
    match about.interface_type() {
        InterfaceType::Bluetooth => return Some(true),
        InterfaceType::Unknown | InterfaceType::Virtual => {}
        _ => return Some(false),
    }
    let mut words = about.name().to_lowercase();
    let generic = ["", "pipewire", "pulse"].contains(&words.trim());
    let generic = generic || words.starts_with("default");
    for more in about.driver().into_iter().chain(about.extended()) {
        words.push(' ');
        words.push_str(&more.to_lowercase());
    }
    let known = ["bluetooth", "bluez", "a2dp"];
    match known.iter().any(|word| words.contains(word)) {
        true => Some(true),
        false if generic => None,
        false => Some(false),
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut mixer: Mixer,
    report: &Arc<Report>,
    lost: (&Sender<Message>, u64),
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    // Made here, since the thread of the sound must not ask for memory.
    let mut scratch = vec![0.0; 1024 * channels];
    let (told, errors) = (Arc::clone(report), Arc::clone(report));
    let (lost, number) = (lost.0.clone(), lost.1);
    let fill = move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
        let time = info.timestamp();
        let latency = time.playback.saturating_duration_since(time.callback);
        told.latency_ns
            .store(latency.as_nanos() as u64, Ordering::Relaxed);
        for out in out.chunks_mut(scratch.len()) {
            let sound = &mut scratch[..out.len()];
            mixer.render(sound, channels);
            for (out, one) in out.iter_mut().zip(sound) {
                *out = T::from_sample_(*one);
            }
        }
    };
    let failed = move |error: cpal::Error| match error.kind() {
        ErrorKind::Xrun => {
            errors.late.fetch_add(1, Ordering::Relaxed);
        }
        ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => tracing::debug!("sound: {error}"),
        ErrorKind::DeviceNotAvailable
        | ErrorKind::StreamInvalidated
        | ErrorKind::HostUnavailable => {
            tracing::info!("the speakers are gone: {error}");
            let _ = lost.send(Message::Lost(number));
        }
        _ => tracing::warn!("sound: {error}"),
    };
    device.build_output_stream::<T, _, _>(config, fill, failed, None)
}

pub(crate) fn open(
    desk: &mut Desk,
    report: &Arc<Report>,
    lost: (&Sender<Message>, u64),
) -> Result<Stream, String> {
    let device = cpal::default_host().default_output_device();
    let device = device.ok_or("there are no speakers")?;
    let usual = device.default_output_config();
    let usual = usual.map_err(|error| error.to_string())?;
    if usual.channels() == 0 || usual.sample_rate() == 0 {
        return Err("the speakers do not say how they work".to_owned());
    }
    let buffer = match usual.buffer_size() {
        // Android's own size is the fast one.
        _ if cfg!(target_os = "android") => BufferSize::Default,
        SupportedBufferSize::Range { min, max } => {
            BufferSize::Fixed(BUFFER.clamp(*min, (*max).max(*min)))
        }
        SupportedBufferSize::Unknown => BufferSize::Default,
    };
    let sizes = [buffer, BufferSize::Default];
    let mut why = String::new();
    for size in &sizes[usize::from(matches!(buffer, BufferSize::Default))..] {
        let mut config = usual.config();
        config.buffer_size = *size;
        let rate = config.sample_rate;
        let mixer = desk.connect(rate, Arc::clone(&report.numbers));
        let stream = match usual.sample_format() {
            SampleFormat::I16 => build::<i16>(&device, config, mixer, report, lost),
            SampleFormat::I32 => build::<i32>(&device, config, mixer, report, lost),
            SampleFormat::I24 => build::<cpal::I24>(&device, config, mixer, report, lost),
            SampleFormat::U16 => build::<u16>(&device, config, mixer, report, lost),
            SampleFormat::F64 => build::<f64>(&device, config, mixer, report, lost),
            SampleFormat::U8 => build::<u8>(&device, config, mixer, report, lost),
            _ => build::<f32>(&device, config, mixer, report, lost),
        };
        match stream.and_then(|stream| stream.play().map(|()| stream)) {
            Ok(stream) => {
                let about = device.description().ok();
                let frames = stream.buffer_size().unwrap_or(BUFFER);
                let speakers = Speakers {
                    name: about
                        .as_ref()
                        .map_or_else(String::new, |about| about.name().to_owned()),
                    rate,
                    latency: Duration::from_secs_f64(f64::from(frames) / f64::from(rate.max(1))),
                    bluetooth: about.as_ref().and_then(is_bluetooth),
                };
                tracing::debug!("{speakers:?}");
                report.set(Some(speakers));
                return Ok(Stream(stream));
            }
            Err(error) => why = error.to_string(),
        }
    }
    desk.disconnect();
    Err(why)
}
