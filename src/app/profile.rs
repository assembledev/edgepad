//! Recognition profiles shared by replay and live commands.
//! CLI overrides are reapplied to daemon reload candidates before validation;
//! width overrides preserve which edges have bindings in a configured profile.

use std::path::{Path, PathBuf};

use edgepad::config::{
    inspect_config_path, load_edgepad_config, ConfigPathError, DeviceConfig, EdgepadConfig,
};
use edgepad::core::{EdgeWidths, EngineOptions, SliderSpec};
use edgepad::proxy::DEFAULT_EDGE_WIDTH;

pub(super) const CONFIG_PATH_HELP: &str =
    "TOML config path [default: $XDG_CONFIG_HOME/edgepad/edgepad.toml or ~/.config/edgepad/edgepad.toml]";

#[derive(Debug, Default, clap::Args)]
#[group(multiple = true)]
pub(super) struct RecognitionProfileArgs {
    #[arg(long = "config", value_name = "FILE", help = CONFIG_PATH_HELP, conflicts_with = "built_in_defaults")]
    pub(super) config_path: Option<PathBuf>,
    /// Use the built-in recognizer profile instead of a config
    #[arg(long)]
    pub(super) built_in_defaults: bool,
}

enum RecognitionProfileSource {
    Config(PathBuf),
    BuiltInDefaults,
}

pub(super) struct RecognitionProfile {
    source: RecognitionProfileSource,
    pub(super) device: Option<DeviceConfig>,
    pub(super) edge_widths: EdgeWidths,
    pub(super) engine_options: EngineOptions,
    pub(super) slider_specs: Vec<SliderSpec>,
}

impl RecognitionProfile {
    fn from_config(path: PathBuf, config: EdgepadConfig) -> Self {
        Self {
            source: RecognitionProfileSource::Config(path),
            device: Some(config.device.clone()),
            edge_widths: config.active_edge_widths(),
            engine_options: config.engine_options(),
            slider_specs: config.slider_specs(),
        }
    }

    fn built_in_defaults() -> Self {
        Self {
            source: RecognitionProfileSource::BuiltInDefaults,
            device: None,
            edge_widths: EdgeWidths::all(DEFAULT_EDGE_WIDTH),
            engine_options: EngineOptions::default(),
            slider_specs: Vec::new(),
        }
    }

    pub(super) fn override_edge_width(&mut self, width: f32) {
        match self.source {
            RecognitionProfileSource::BuiltInDefaults => {
                self.edge_widths = EdgeWidths::all(width);
            }
            RecognitionProfileSource::Config(_) => {
                self.edge_widths = EdgeWidths {
                    left: active_width_override(self.edge_widths.left, width),
                    right: active_width_override(self.edge_widths.right, width),
                    top: active_width_override(self.edge_widths.top, width),
                    bottom: active_width_override(self.edge_widths.bottom, width),
                };
            }
        }
    }

    pub(super) fn source_label(&self) -> String {
        match &self.source {
            RecognitionProfileSource::Config(path) => {
                format!("config {}", path.display())
            }
            RecognitionProfileSource::BuiltInDefaults => "built-in defaults".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, clap::Args)]
#[group(multiple = true)]
pub(super) struct DaemonConfigOverrides {
    /// Override touchpad device selection from config (auto or event node)
    #[arg(long, value_name = "DEVICE")]
    pub(super) device: Option<DeviceConfig>,
    /// Override edge zone width as a fraction of the touchpad axis
    #[arg(long = "edge-width", value_name = "F", value_parser = edgepad::config::parse_edge_width)]
    pub(super) edge_width: Option<f32>,
}

impl DaemonConfigOverrides {
    pub(super) fn apply(&self, config: &mut EdgepadConfig) {
        if let Some(device) = &self.device {
            config.device = device.clone();
        }
        if let Some(edge_width) = self.edge_width {
            config.override_edge_width(edge_width);
        }
    }
}

pub(super) fn load_daemon_config(
    path: Option<&Path>,
    overrides: &DaemonConfigOverrides,
) -> Result<(PathBuf, EdgepadConfig), String> {
    let path = profile_path(path, "daemon", "create it from edgepad.toml.example")?;
    let mut config = load_edgepad_config(&path)?;
    overrides.apply(&mut config);
    if !config.has_bindings() {
        return Err(format!(
            "daemon config {} has no bindings; add at least one [[gestures]] or [[sliders]] entry",
            path.display()
        ));
    }
    Ok((path, config))
}

pub(super) fn load_recognition_profile(
    profile_args: &RecognitionProfileArgs,
) -> Result<RecognitionProfile, String> {
    if profile_args.built_in_defaults {
        return Ok(RecognitionProfile::built_in_defaults());
    }

    let path = profile_path(
        profile_args.config_path.as_deref(),
        "recognition",
        "--built-in-defaults",
    )?;
    let config = load_edgepad_config(&path)?;
    if !config.has_bindings() {
        return Err(format!(
            "recognition config {} has no bindings; add at least one [[gestures]] or [[sliders]] entry, or pass --built-in-defaults",
            path.display()
        ));
    }

    Ok(RecognitionProfile::from_config(path, config))
}

fn profile_path(path: Option<&Path>, role: &str, missing_hint: &str) -> Result<PathBuf, String> {
    inspect_config_path(path).map_err(|err| match err {
        ConfigPathError::NoDefault(message) => message,
        ConfigPathError::NotFound(path) => format!(
            "{role} config not found: {}; pass --config <file> or {missing_hint}",
            path.display()
        ),
        ConfigPathError::NotFile(path) => {
            format!("{role} config path is not a file: {}", path.display())
        }
        ConfigPathError::Inspect { path, source } => {
            format!(
                "failed to inspect {role} config {}: {source}",
                path.display()
            )
        }
    })
}

fn active_width_override(active_width: f32, override_width: f32) -> f32 {
    if active_width > 0.0 {
        override_width
    } else {
        0.0
    }
}
