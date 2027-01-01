use std::path::Path;

use crate::config::{
    inspect_config_path, load_edgepad_config, ConfigPathError, DeviceConfig, EdgepadConfig,
};

use super::labels::device_config_value_label;
use super::{CheckStatus, DoctorCheck, DoctorSection};

pub(super) struct ConfigurationChecks {
    pub checks: Vec<DoctorCheck>,
    pub loaded: Option<EdgepadConfig>,
    pub device: DeviceConfig,
}

pub(super) fn check(
    config_path: Option<&Path>,
    device_override: Option<&DeviceConfig>,
) -> ConfigurationChecks {
    let mut checks = Vec::new();
    let loaded = load_config(config_path, &mut checks);
    let (device, device_check) = select_device(loaded.as_ref(), device_override);
    checks.push(device_check);
    ConfigurationChecks {
        checks,
        loaded,
        device,
    }
}

fn load_config(config_path: Option<&Path>, checks: &mut Vec<DoctorCheck>) -> Option<EdgepadConfig> {
    let path = match inspect_config_path(config_path) {
        Ok(path) => path,
        Err(err) => {
            let mut detail = err.to_string();
            if matches!(err, ConfigPathError::NotFound(_)) {
                detail.push_str("\nCreate the file or choose another one with --config <file>.");
            }
            checks.push(DoctorCheck::new(
                CheckStatus::Fail,
                DoctorSection::Config,
                "path",
                detail,
            ));
            return None;
        }
    };
    checks.push(DoctorCheck::new(
        CheckStatus::Ok,
        DoctorSection::Config,
        "path",
        path.display().to_string(),
    ));

    match load_edgepad_config(&path) {
        Ok(edgepad_config) => {
            checks.push(DoctorCheck::new(
                CheckStatus::Ok,
                DoctorSection::Config,
                "settings",
                format!(
                    "Default edge width: {}. Minimum tap: {} ms. Minimum swipe: {}.",
                    percent_label(edgepad_config.edge_width),
                    edgepad_config.tap_min_duration_ms,
                    percent_label(edgepad_config.swipe_min_distance)
                ),
            ));
            check_bindings(&edgepad_config, checks);
            Some(edgepad_config)
        }
        Err(err) => {
            checks.push(DoctorCheck::new(
                CheckStatus::Fail,
                DoctorSection::Config,
                "file",
                err,
            ));
            None
        }
    }
}

fn check_bindings(config: &EdgepadConfig, checks: &mut Vec<DoctorCheck>) {
    if !config.has_bindings() {
        checks.push(DoctorCheck::new(
            CheckStatus::Fail,
            DoctorSection::Config,
            "bindings",
            "Add at least one gesture or slider using [[gestures]] or [[sliders]].",
        ));
        return;
    }

    checks.push(DoctorCheck::new(
        CheckStatus::Ok,
        DoctorSection::Config,
        "bindings",
        format!(
            "{}, {} configured",
            gesture_binding_count_label(config.gestures.len()),
            slider_count_label(config.sliders.len())
        ),
    ));
    checks.push(DoctorCheck::new(
        CheckStatus::Ok,
        DoctorSection::Config,
        "edges",
        active_zones_detail(config),
    ));
}

fn select_device(
    loaded_config: Option<&EdgepadConfig>,
    device_override: Option<&DeviceConfig>,
) -> (DeviceConfig, DoctorCheck) {
    let (device, status, detail) = match (loaded_config, device_override) {
        (_, Some(device)) => {
            let detail = match loaded_config {
                Some(config) => format!(
                    "Using --device {} instead of {} from the config",
                    device_config_value_label(device),
                    device_config_value_label(&config.device)
                ),
                None => format!("Using --device {}", device_config_value_label(device)),
            };
            (device.clone(), CheckStatus::Warn, detail)
        }
        (Some(config), None) => (
            config.device.clone(),
            CheckStatus::Ok,
            match &config.device {
                DeviceConfig::Auto => "Automatic touchpad selection".to_string(),
                DeviceConfig::Path(path) => path.display().to_string(),
            },
        ),
        (None, None) => (
            DeviceConfig::Auto,
            CheckStatus::Warn,
            "No config loaded. Default: automatic touchpad selection.".to_string(),
        ),
    };
    (
        device,
        DoctorCheck::new(status, DoctorSection::Config, "device", detail),
    )
}

fn active_zones_detail(config: &EdgepadConfig) -> String {
    let widths = config.active_edge_widths();
    let mut active = Vec::new();
    let mut normal = Vec::new();
    for (edge, width) in [
        ("left", widths.left),
        ("right", widths.right),
        ("top", widths.top),
        ("bottom", widths.bottom),
    ] {
        if width > 0.0 {
            active.push(format!("{edge} {}", percent_label(width)));
        } else {
            normal.push(edge);
        }
    }
    let mut detail = format!("Gestures: {}", active.join(", "));
    if !normal.is_empty() {
        detail.push_str(&format!("\nNormal touchpad use: {}", normal.join(", ")));
    }
    detail
}

fn percent_label(value: f32) -> String {
    format!("{:.1}%", value * 100.0)
}

fn gesture_binding_count_label(count: usize) -> String {
    match count {
        1 => "1 gesture binding".to_string(),
        _ => format!("{count} gesture bindings"),
    }
}

fn slider_count_label(count: usize) -> String {
    match count {
        1 => "1 slider".to_string(),
        _ => format!("{count} sliders"),
    }
}

#[cfg(test)]
mod tests;
