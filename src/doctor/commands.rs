use std::collections::BTreeMap;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::config::{ActionConfig, EdgepadConfig};
use crate::core::{GestureDirection, SliderAxis, SliderDirection, Zone};

use super::labels::{gesture_name, slider_direction_name, zone_name};
use super::{CheckStatus, DoctorCheck, DoctorSection};

pub(super) fn check(config: &EdgepadConfig) -> Vec<DoctorCheck> {
    check_with_path(config, env::var_os("PATH").as_deref())
}

fn check_with_path(config: &EdgepadConfig, search_path: Option<&OsStr>) -> Vec<DoctorCheck> {
    if !config.has_bindings() {
        return Vec::new();
    }
    let mut usages = command_usages(config)
        .into_iter()
        .map(|(program, bindings)| (action_program_name(&program), program, bindings))
        .collect::<Vec<_>>();
    usages.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    let mut checks: Vec<_> = usages
        .into_iter()
        .map(|(_, program, bindings)| command_check(&program, &bindings, search_path))
        .collect();
    let mut keys = BTreeMap::<String, Vec<String>>::new();
    for (label, action) in binding_actions(config) {
        if let Some(chord) = action.native_keys() {
            let name = chord
                .iter()
                .map(|key| key.name())
                .collect::<Vec<_>>()
                .join("+");
            keys.entry(name).or_default().push(label);
        }
    }
    for (key, bindings) in keys {
        checks.push(DoctorCheck::new(
            CheckStatus::Ok,
            DoctorSection::Actions,
            "key",
            format!("{} -> {key}", bindings.join(", ")),
        ));
    }
    checks
}

fn command_check(program: &str, bindings: &[String], search_path: Option<&OsStr>) -> DoctorCheck {
    let (status, detail) = match action_executable_status(program, search_path) {
        ActionExecutableStatus::Found(path) => (CheckStatus::Ok, path.display().to_string()),
        ActionExecutableStatus::RelativePathExecutable => (
            CheckStatus::Warn,
            format!("Use the full path to {program} so the Edgepad service can find it."),
        ),
        ActionExecutableStatus::Missing(message) => (CheckStatus::Fail, message),
    };
    DoctorCheck::new(
        status,
        DoctorSection::Actions,
        "command",
        format!("{detail}\nUsed by: {}", bindings.join("\n         ")),
    )
}

fn binding_actions(config: &EdgepadConfig) -> Vec<(String, &ActionConfig)> {
    let mut actions = Vec::new();
    for binding in &config.gestures {
        actions.push((
            gesture_binding_label(binding.zone, binding.direction),
            &binding.action,
        ));
    }
    for slider in &config.sliders {
        for (name, action) in [
            ("on_release", &slider.on_release),
            ("on_cancel", &slider.on_cancel),
        ] {
            if let Some(action) = action {
                actions.push((
                    format!("{} slider ({name})", zone_name(slider.zone)),
                    action,
                ));
            }
        }
        let directions = match slider.axis {
            SliderAxis::Vertical => [SliderDirection::Up, SliderDirection::Down],
            SliderAxis::Horizontal => [SliderDirection::Left, SliderDirection::Right],
        };
        for direction in directions {
            actions.push((
                slider_binding_label(slider.zone, direction),
                slider.action_for(direction),
            ));
        }
    }
    actions
}

fn command_usages(config: &EdgepadConfig) -> BTreeMap<String, Vec<String>> {
    let mut usages = BTreeMap::<String, Vec<String>>::new();
    for (label, action) in binding_actions(config) {
        if let Some(program) = action.command_argv().and_then(|argv| argv.first()) {
            usages.entry(program.clone()).or_default().push(label);
        }
    }
    usages
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActionExecutableStatus {
    Found(PathBuf),
    RelativePathExecutable,
    Missing(String),
}

fn action_executable_status(program: &str, search_path: Option<&OsStr>) -> ActionExecutableStatus {
    if program.contains('/') {
        return path_executable_status(Path::new(program));
    }

    match find_executable_in_path(program, search_path) {
        Some(path) => ActionExecutableStatus::Found(path),
        None => ActionExecutableStatus::Missing(format!(
            "{program} not found in PATH.\nInstall it or use its full path in the config."
        )),
    }
}

fn path_executable_status(path: &Path) -> ActionExecutableStatus {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.permissions().mode() & 0o111 != 0 => {
            if path.is_absolute() {
                ActionExecutableStatus::Found(path.to_path_buf())
            } else {
                ActionExecutableStatus::RelativePathExecutable
            }
        }
        Ok(metadata) if metadata.is_file() => ActionExecutableStatus::Missing(format!(
            "{} exists but is not executable",
            path.display()
        )),
        Ok(_) => ActionExecutableStatus::Missing(format!("{} is not a file", path.display())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            ActionExecutableStatus::Missing(format!("{} not found", path.display()))
        }
        Err(err) => {
            ActionExecutableStatus::Missing(format!("failed to inspect {}: {err}", path.display()))
        }
    }
}

fn find_executable_in_path(program: &str, path_env: Option<&OsStr>) -> Option<PathBuf> {
    let path_env = path_env?;
    env::split_paths(path_env)
        .map(|dir| dir.join(program))
        .find(|candidate| {
            fs::metadata(candidate)
                .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
}

fn action_program_name(program: &str) -> String {
    Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(program)
        .to_string()
}

fn gesture_binding_label(zone: Zone, direction: GestureDirection) -> String {
    format!(
        "{} on the {} edge",
        gesture_name(direction),
        zone_name(zone)
    )
}

fn slider_binding_label(zone: Zone, direction: SliderDirection) -> String {
    format!(
        "Slide {} on the {} edge",
        slider_direction_name(direction),
        zone_name(zone)
    )
}

#[cfg(test)]
mod tests;
