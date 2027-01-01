use crate::diagnostics::{command_output, observe_user_service, ServiceObservation};

use super::{CheckStatus, DoctorCheck, DoctorSection};

pub(super) fn check(service_name: &str) -> Vec<DoctorCheck> {
    let manager = check_systemd_user();
    if manager.status != CheckStatus::Ok {
        return vec![manager];
    }
    vec![
        manager,
        unit_check(service_name, observe_user_service(service_name)),
    ]
}

fn unit_check(service_name: &str, observation: ServiceObservation) -> DoctorCheck {
    let (status, detail) = match observation {
        ServiceObservation::State(state) => {
            if state.load_state == "not-found" {
                (
                    CheckStatus::Fail,
                    format!("{service_name} is not installed for your account"),
                )
            } else if state.active_state == "active" {
                (
                    CheckStatus::Ok,
                    format!("{service_name} is active ({})", state.sub_state),
                )
            } else if state.active_state == "activating" {
                (CheckStatus::Warn, format!("{service_name} is starting"))
            } else if state.active_state == "inactive" {
                (
                    CheckStatus::Fail,
                    format!("{service_name} is stopped. Start it with:\nsystemctl --user start {service_name}"),
                )
            } else if state.active_state == "failed" {
                (
                    CheckStatus::Fail,
                    format!("{service_name} failed. Check the logs with:\njournalctl --user -u {service_name} -b"),
                )
            } else {
                (
                    CheckStatus::Warn,
                    format!("{service_name} status: {}", state.active_state),
                )
            }
        }
        ServiceObservation::QueryFailed(detail) => (
            CheckStatus::Warn,
            format!("Could not check {service_name}: {detail}"),
        ),
        ServiceObservation::Unavailable(detail) => (CheckStatus::Warn, detail),
    };
    DoctorCheck::new(status, DoctorSection::Service, "status", detail)
}

fn check_systemd_user() -> DoctorCheck {
    let (status, detail) = match command_output("systemctl", &["--user", "show-environment"]) {
        Ok(output) if output.status_success => (
            CheckStatus::Ok,
            "Your user services are accessible".to_string(),
        ),
        Ok(output) => (
            CheckStatus::Fail,
            format!(
                "Could not check your user services.\nsystemctl --user: {}",
                output.stderr_or_stdout()
            ),
        ),
        Err(err) => (
            CheckStatus::Fail,
            format!("Could not check your user services.\n{err}"),
        ),
    };
    DoctorCheck::new(status, DoctorSection::Session, "systemd", detail)
}

#[cfg(test)]
mod tests;
