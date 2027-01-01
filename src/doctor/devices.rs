use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};

use evdev::{AbsInfo, AbsoluteAxisCode, Device};

use crate::config::{resolve_auto_touchpad, DeviceConfig, DeviceResolveError};
use crate::core::MT_TOOL_PALM;
use crate::device::DeviceSummary;

use super::{CheckStatus, DoctorCheck, DoctorSection};

pub(super) struct DeviceAccess {
    pub touchpad_path: Option<PathBuf>,
    pub uinput_path: PathBuf,
    pub both_devices_open: bool,
}

pub(super) struct DeviceChecks {
    pub checks: Vec<DoctorCheck>,
    pub access: DeviceAccess,
}

pub(super) fn check(device: &DeviceConfig, input_root: &Path, uinput_path: &Path) -> DeviceChecks {
    let mut checks = Vec::new();
    let touchpad_path = match device {
        DeviceConfig::Path(path) => Some(path.clone()),
        DeviceConfig::Auto => {
            let (path, selection) = auto_selection(resolve_auto_touchpad(input_root));
            checks.push(selection);
            path
        }
    };
    let input_open = if let Some(path) = &touchpad_path {
        let (opened, input) = check_input(path);
        checks.push(input);
        opened
    } else {
        false
    };
    let (uinput_open, uinput) = check_uinput(uinput_path);
    checks.push(uinput);
    DeviceChecks {
        checks,
        access: DeviceAccess {
            touchpad_path,
            uinput_path: uinput_path.to_path_buf(),
            both_devices_open: input_open && uinput_open,
        },
    }
}

fn auto_selection(
    selection: Result<DeviceSummary, DeviceResolveError>,
) -> (Option<PathBuf>, DoctorCheck) {
    let (path, status, detail) = match selection {
        Ok(device) => {
            let detail = format!("{} ({})", device.name, device.path.display());
            (Some(device.path), CheckStatus::Ok, detail)
        }
        Err(err) => (None, CheckStatus::Fail, selection_error(err)),
    };
    (
        path,
        DoctorCheck::new(status, DoctorSection::Device, "touchpad", detail),
    )
}

fn selection_error(err: DeviceResolveError) -> String {
    match err {
        DeviceResolveError::Discovery { .. } => err.to_string(),
        DeviceResolveError::NoEventDevices { input_root } => {
            format!("No input devices found in {}", input_root.display())
        }
        DeviceResolveError::NoReadableEventDevices {
            input_root,
            event_node_count,
        } => format!(
            "Edgepad couldn't read any input devices in {} ({event_node_count} found).\nCheck your device permissions.",
            input_root.display()
        ),
        DeviceResolveError::NoTouchpadCandidates { readable_count, .. } => {
            format!("No touchpad found. Input devices Edgepad could read: {readable_count}.")
        }
        DeviceResolveError::AmbiguousTouchpads { candidates, .. } => format!(
            "Multiple touchpads found: {}\nChoose one with --device or set device in your config.",
            crate::diagnostics::candidate_paths(&candidates)
        ),
    }
}

fn check_input(path: &Path) -> (bool, DoctorCheck) {
    let (opened, detail) = match Device::open(path) {
        Ok(device) => (
            true,
            format!(
                "Edgepad can read {}\nPalm rejection: {}",
                path.display(),
                palm_rejection_support(device.get_absinfo())
            ),
        ),
        Err(err) if err.kind() == io::ErrorKind::NotFound => (
            false,
            format!(
                "{} not found. Run edgepad devices to find your touchpad.",
                path.display()
            ),
        ),
        Err(err) => (
            false,
            format!("Edgepad couldn't open {}: {err}", path.display()),
        ),
    };
    let status = if opened {
        CheckStatus::Ok
    } else {
        CheckStatus::Fail
    };
    (
        opened,
        DoctorCheck::new(status, DoctorSection::Device, "input", detail),
    )
}

fn palm_rejection_support(
    axes: io::Result<impl Iterator<Item = (AbsoluteAxisCode, AbsInfo)>>,
) -> &'static str {
    let Ok(mut axes) = axes else {
        return "could not check whether this touchpad supports it";
    };
    if axes.any(|(axis, info)| {
        axis == AbsoluteAxisCode::ABS_MT_TOOL_TYPE
            && (info.minimum()..=info.maximum()).contains(&MT_TOOL_PALM)
    }) {
        "supported by this touchpad"
    } else {
        "Edgepad can't tell palms from fingers on this touchpad"
    }
}

fn check_uinput(path: &Path) -> (bool, DoctorCheck) {
    let (opened, detail) = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(_) => (
            true,
            format!("Edgepad can open {} to send input to your desktop", path.display()),
        ),
        Err(err) if err.kind() == io::ErrorKind::NotFound => (
            false,
            format!(
                "{} is missing. Edgepad needs it to send input to your desktop.\nTry loading the driver with: sudo modprobe uinput",
                path.display()
            ),
        ),
        Err(err) => (
            false,
            format!("Edgepad needs read and write access to {}: {err}", path.display()),
        ),
    };
    let status = if opened {
        CheckStatus::Ok
    } else {
        CheckStatus::Fail
    };
    (
        opened,
        DoctorCheck::new(status, DoctorSection::Device, "output", detail),
    )
}

#[cfg(test)]
mod tests;
