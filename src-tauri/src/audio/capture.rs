//! Opening one CPAL input stream. The data callback is real-time: it only
//! converts samples to f32, averages channels to mono and pushes them into a
//! pre-allocated lock-free ring. No allocation, locking, logging or I/O.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use super::devices::{self, AudioDevice};
use crate::errors::{AppError, AppResult};

/// Seconds of capture-rate audio the callback can queue before the
/// processing thread must catch up. Overflow drops samples and is counted.
const QUEUE_SECONDS: usize = 2;

pub struct OpenStream {
    pub stream: cpal::Stream,
    pub consumer: rtrb::Consumer<f32>,
    pub rate: u32,
    pub channels: u16,
    pub device: AudioDevice,
    pub dropped: Arc<AtomicU64>,
}

pub fn open(
    device_id: Option<&str>,
    on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
) -> AppResult<OpenStream> {
    let (device, info) = devices::open(device_id)?;
    let supported = device.default_input_config().map_err(map_err)?;
    let rate = supported.sample_rate();
    let channels = supported.channels().max(1);
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let (producer, consumer) = rtrb::RingBuffer::new(rate as usize * QUEUE_SECONDS);
    let dropped = Arc::new(AtomicU64::new(0));

    let stream = match format {
        SampleFormat::F32 => build::<f32>(
            &device,
            config,
            producer,
            channels,
            dropped.clone(),
            on_error,
        ),
        SampleFormat::I16 => build::<i16>(
            &device,
            config,
            producer,
            channels,
            dropped.clone(),
            on_error,
        ),
        SampleFormat::I32 => build::<i32>(
            &device,
            config,
            producer,
            channels,
            dropped.clone(),
            on_error,
        ),
        SampleFormat::U16 => build::<u16>(
            &device,
            config,
            producer,
            channels,
            dropped.clone(),
            on_error,
        ),
        SampleFormat::I8 => build::<i8>(
            &device,
            config,
            producer,
            channels,
            dropped.clone(),
            on_error,
        ),
        SampleFormat::U8 => build::<u8>(
            &device,
            config,
            producer,
            channels,
            dropped.clone(),
            on_error,
        ),
        _ => {
            return Err(AppError::Unsupported(
                "This input's sample format is not supported",
            ));
        }
    }?;
    stream.play().map_err(map_err)?;
    Ok(OpenStream {
        stream,
        consumer,
        rate,
        channels,
        device: info,
        dropped,
    })
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut producer: rtrb::Producer<f32>,
    channels: u16,
    dropped: Arc<AtomicU64>,
    mut on_error: impl FnMut(cpal::ErrorKind) + Send + 'static,
) -> AppResult<cpal::Stream>
where
    T: SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    let ch = usize::from(channels);
    let scale = 1.0 / f32::from(channels);
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _| {
                let mut lost = 0u64;
                for frame in data.chunks_exact(ch) {
                    let mut sum = 0.0f32;
                    for &s in frame {
                        sum += f32::from_sample_(s);
                    }
                    if producer.push(sum * scale).is_err() {
                        lost += 1;
                    }
                }
                if lost > 0 {
                    dropped.fetch_add(lost, Ordering::Relaxed);
                }
            },
            move |err: cpal::Error| on_error(err.kind()),
            None,
        )
        .map_err(map_err)
}

pub fn map_err(err: cpal::Error) -> AppError {
    match err.kind() {
        cpal::ErrorKind::PermissionDenied => AppError::PermissionDenied,
        cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::DeviceBusy => {
            AppError::DeviceUnavailable
        }
        cpal::ErrorKind::HostUnavailable => AppError::NoInputDevice,
        cpal::ErrorKind::UnsupportedConfig => {
            AppError::Unsupported("This input's audio format is not supported")
        }
        _ => AppError::Internal(err.to_string()),
    }
}
