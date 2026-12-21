//! Input device discovery. Device ids are CPAL's stable `host:device` ids;
//! the webview only ever echoes ids it was given.

use cpal::traits::{DeviceTrait, HostTrait};
use serde::Serialize;

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

fn describe(device: &cpal::Device, default_id: Option<&str>) -> Option<AudioDevice> {
    let id = device.id().ok()?.to_string();
    let name = device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_else(|_| id.clone());
    Some(AudioDevice {
        is_default: default_id == Some(id.as_str()),
        id,
        name,
    })
}

fn default_id(host: &cpal::Host) -> Option<String> {
    host.default_input_device()
        .and_then(|d| d.id().ok())
        .map(|id| id.to_string())
}

pub fn list() -> AppResult<Vec<AudioDevice>> {
    let host = cpal::default_host();
    let default = default_id(&host);
    let devices = host
        .input_devices()
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let mut list: Vec<AudioDevice> = devices
        .filter_map(|d| describe(&d, default.as_deref()))
        .collect();
    list.sort_by(|a, b| b.is_default.cmp(&a.is_default).then(a.name.cmp(&b.name)));
    list.dedup_by(|a, b| a.id == b.id);
    Ok(list)
}

/// The requested device, or the system default input when `id` is None.
pub fn open(id: Option<&str>) -> AppResult<(cpal::Device, AudioDevice)> {
    let host = cpal::default_host();
    let default = default_id(&host);
    let device = match id {
        Some(id) => {
            if id.len() > 512 {
                return Err(AppError::InvalidInput("device id"));
            }
            let parsed = id
                .parse::<cpal::DeviceId>()
                .map_err(|_| AppError::InvalidInput("device id"))?;
            host.device_by_id(&parsed)
                .ok_or(AppError::DeviceUnavailable)?
        }
        None => host.default_input_device().ok_or(AppError::NoInputDevice)?,
    };
    let info = describe(&device, default.as_deref()).ok_or(AppError::DeviceUnavailable)?;
    Ok((device, info))
}
