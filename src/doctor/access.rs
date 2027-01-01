use std::path::Path;

use crate::diagnostics::{command_output, CommandOutput};

use super::devices::DeviceAccess;
use super::{CheckStatus, DoctorCheck, DoctorSection};

mod observe;

pub(super) fn check(devices: &DeviceAccess) -> Vec<DoctorCheck> {
    let mut checks = Vec::new();
    if let Some(path) = devices.touchpad_path.as_deref() {
        checks.push(check_tags(path, devices));
        checks.push(check_acl(path, devices));
    }
    checks.push(seat_check(
        devices.both_devices_open,
        command_output("loginctl", &["session-status", "--no-pager"]),
    ));
    checks
}

fn check_tags(touchpad_path: &Path, devices: &DeviceAccess) -> DoctorCheck {
    let touchpad = observe::udevadm_current_tags(touchpad_path);
    let uinput = observe::udevadm_current_tags(&devices.uinput_path);
    tags_check(
        touchpad_path,
        &devices.uinput_path,
        devices.both_devices_open,
        touchpad,
        uinput,
    )
}

fn tags_check(
    touchpad_path: &Path,
    uinput_path: &Path,
    device_access_ok: bool,
    touchpad: Result<Vec<String>, String>,
    uinput: Result<Vec<String>, String>,
) -> DoctorCheck {
    let (status, detail) = match (touchpad, uinput) {
        (Ok(touchpad_tags), Ok(uinput_tags))
            if has_tag(&touchpad_tags, "uaccess")
                && has_tag(&touchpad_tags, "seat")
                && has_tag(&uinput_tags, "uaccess")
                && has_tag(&uinput_tags, "seat") =>
        {
            (
                CheckStatus::Ok,
                format!(
                    "Device rules for the active user apply to {} and {}",
                    touchpad_path.display(),
                    uinput_path.display()
                ),
            )
        }
        (Ok(touchpad_tags), Ok(uinput_tags)) => (
            access_model_gap_status(device_access_ok),
            format!(
                "Device rules may not grant access at login.{}\nExpected udev tags: seat, uaccess\n{}: {}\n{}: {}",
                access_model_gap_note(device_access_ok),
                touchpad_path.display(),
                touchpad_tags.join(", "),
                uinput_path.display(),
                uinput_tags.join(", ")
            ),
        ),
        (Err(err), _) | (_, Err(err)) => (
            CheckStatus::Fail,
            format!("Could not check device rules.\n{err}"),
        ),
    };
    DoctorCheck::new(status, DoctorSection::Access, "rules", detail)
}

fn check_acl(touchpad_path: &Path, devices: &DeviceAccess) -> DoctorCheck {
    let Some(username) = observe::current_username() else {
        return DoctorCheck::new(
            CheckStatus::Warn,
            DoctorSection::Access,
            "user",
            "Could not identify your account to check device permissions.",
        );
    };
    let touchpad_acl = observe::getfacl_grants_user(touchpad_path, &username);
    let uinput_acl = observe::getfacl_grants_user(&devices.uinput_path, &username);
    acl_check(
        touchpad_path,
        &devices.uinput_path,
        devices.both_devices_open,
        &username,
        touchpad_acl,
        uinput_acl,
    )
}

fn acl_check(
    touchpad_path: &Path,
    uinput_path: &Path,
    device_access_ok: bool,
    username: &str,
    touchpad_acl: Result<bool, String>,
    uinput_acl: Result<bool, String>,
) -> DoctorCheck {
    let (status, detail) = match (touchpad_acl, uinput_acl) {
        (Ok(true), Ok(true)) => (
            CheckStatus::Ok,
            format!(
                "{username} has read and write access to {} and {}",
                touchpad_path.display(),
                uinput_path.display()
            ),
        ),
        (Ok(touchpad_ok), Ok(uinput_ok)) => {
            let missing = if touchpad_ok {
                uinput_path.display().to_string()
            } else if uinput_ok {
                touchpad_path.display().to_string()
            } else {
                "both devices".to_string()
            };
            (
                access_model_gap_status(device_access_ok),
                format!(
                    "No direct read/write permission for {username} on {missing}.{}",
                    access_model_gap_note(device_access_ok)
                ),
            )
        }
        (Err(err), _) | (_, Err(err)) => (
            CheckStatus::Warn,
            format!("Could not check your device permissions.\n{err}"),
        ),
    };
    DoctorCheck::new(status, DoctorSection::Access, "user", detail)
}

fn seat_check(device_access_ok: bool, observation: Result<CommandOutput, String>) -> DoctorCheck {
    let (status, detail) = match observation {
        Ok(output)
            if output.status_success
                && output.stdout.contains("State: active")
                && output.stdout.contains("Seat: seat") =>
        {
            (CheckStatus::Ok, "Your local session is active".to_string())
        }
        Ok(output) if output.status_success => (
            access_model_gap_status(device_access_ok),
            format!(
                "No active local login detected.{}",
                access_model_gap_note(device_access_ok)
            ),
        ),
        Ok(output) => (
            access_model_gap_status(device_access_ok),
            format!(
                "Could not check your login session.{}\nloginctl: {}",
                access_model_gap_note(device_access_ok),
                output.stderr_or_stdout()
            ),
        ),
        Err(err) => (
            access_model_gap_status(device_access_ok),
            format!(
                "Could not check your login session.{}\n{err}",
                access_model_gap_note(device_access_ok)
            ),
        ),
    };
    DoctorCheck::new(status, DoctorSection::Session, "login", detail)
}

fn has_tag(tags: &[String], wanted: &str) -> bool {
    tags.iter().any(|tag| tag == wanted)
}

// Group membership can grant working access without logind-managed ACLs.
fn access_model_gap_status(device_access_ok: bool) -> CheckStatus {
    if device_access_ok {
        CheckStatus::Warn
    } else {
        CheckStatus::Fail
    }
}

fn access_model_gap_note(device_access_ok: bool) -> &'static str {
    if device_access_ok {
        " Edgepad can still open both devices."
    } else {
        ""
    }
}

#[cfg(test)]
mod tests;
