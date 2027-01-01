use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};

use evdev::Device;

use crate::config::{resolve_auto_touchpad, DeviceConfig, DeviceResolveError};
use crate::device::{format_device_line, DeviceSummary};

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
    let (touchpad_path, selection) = match device {
        DeviceConfig::Path(path) => (
            Some(path.clone()),
            DoctorCheck::new(
                CheckStatus::Warn,
                DoctorSection::Device,
                "touchpad",
                format!(
                    "skipped because explicit device was provided: {}",
                    path.display()
                ),
            ),
        ),
        DeviceConfig::Auto => auto_selection(resolve_auto_touchpad(input_root)),
    };
    let (input_open, input) = check_input(touchpad_path.as_deref());
    let (uinput_open, uinput) = check_uinput(uinput_path);
    DeviceChecks {
        checks: vec![selection, input, uinput],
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
            let detail = format_device_line(&device);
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
            format!("no event devices found under {}", input_root.display())
        }
        DeviceResolveError::NoReadableEventDevices {
            input_root,
            event_node_count,
        } => format!(
            "{event_node_count} event node(s) found under {}, but none were readable",
            input_root.display()
        ),
        DeviceResolveError::NoTouchpadCandidates { readable_count, .. } => {
            format!("no touchpad candidates among {readable_count} readable event device(s)")
        }
        DeviceResolveError::AmbiguousTouchpads { candidates, .. } => format!(
            "multiple touchpad candidates found; pass --device explicitly: {}",
            crate::diagnostics::candidate_paths(&candidates)
        ),
    }
}

fn check_input(path: Option<&Path>) -> (bool, DoctorCheck) {
    let Some(path) = path else {
        return (
            false,
            DoctorCheck::new(
                CheckStatus::Fail,
                DoctorSection::Device,
                "input",
                "skipped because no touchpad event node is selected",
            ),
        );
    };
    let (opened, detail) = match Device::open(path) {
        Ok(_) => (
            true,
            format!("{} can be opened by current user", path.display()),
        ),
        Err(err) => (false, format!("failed to open {}: {err}", path.display())),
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

fn check_uinput(path: &Path) -> (bool, DoctorCheck) {
    let (opened, detail) = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(_) => (true, format!("{} is readable and writable", path.display())),
        Err(err) if err.kind() == io::ErrorKind::NotFound => (
            false,
            format!(
                "{} is missing; load the uinput kernel module",
                path.display()
            ),
        ),
        Err(err) => (
            false,
            format!("failed to open {} read/write: {err}", path.display()),
        ),
    };
    let status = if opened {
        CheckStatus::Ok
    } else {
        CheckStatus::Fail
    };
    (
        opened,
        DoctorCheck::new(status, DoctorSection::Device, "uinput", detail),
    )
}

#[cfg(test)]
mod tests;
