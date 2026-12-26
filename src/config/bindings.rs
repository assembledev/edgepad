//! Typed bindings describe actions; the actions module owns execution.
//! Slider directions map onto negative/positive actions along the zone's axis.

use std::sync::Arc;

use crate::core::{Gesture, GestureDirection, SliderAxis, SliderDirection, Zone};
use crate::media_keys::MediaKey;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GestureBindingConfig {
    pub zone: Zone,
    pub direction: GestureDirection,
    pub action: ActionConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SliderBindingConfig {
    pub zone: Zone,
    pub axis: SliderAxis,
    pub step: f32,
    pub negative: ActionConfig,
    pub positive: ActionConfig,
    pub on_release: Option<ActionConfig>,
    pub on_cancel: Option<ActionConfig>,
}

/// Commands, native key presses, and diagnostic gesture logging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionConfig {
    Log,
    Command { argv: Vec<String> },
    Key { key: MediaKey },
    Chord { keys: Arc<[MediaKey]> },
}

/// Compatibility names for the original public binding types.
pub type GestureActionConfig = ActionConfig;
pub type CommandActionConfig = ActionConfig;

impl ActionConfig {
    pub fn new<I, S>(argv: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::command(argv)
    }

    pub fn command_argv(&self) -> Option<&[String]> {
        match self {
            Self::Command { argv } => Some(argv),
            _ => None,
        }
    }

    pub fn media_key(&self) -> Option<MediaKey> {
        match self {
            Self::Key { key } => Some(*key),
            _ => None,
        }
    }

    pub fn native_keys(&self) -> Option<&[MediaKey]> {
        match self {
            Self::Key { key } => Some(std::slice::from_ref(key)),
            Self::Chord { keys } => Some(keys),
            _ => None,
        }
    }
}

pub(crate) fn validate_slider_actions(sliders: &[SliderBindingConfig]) -> Result<(), String> {
    for slider in sliders {
        if slider
            .actions()
            .any(|action| matches!(action, ActionConfig::Log))
        {
            return Err("slider actions must be commands or native keys".to_string());
        }
    }
    Ok(())
}

/// Enumerate bindings including terminal slider hooks, without allocating.
pub(crate) fn media_key_count(
    gestures: &[GestureBindingConfig],
    sliders: &[SliderBindingConfig],
) -> usize {
    gestures
        .iter()
        .filter(|binding| binding.action.native_keys().is_some())
        .count()
        + sliders
            .iter()
            .flat_map(SliderBindingConfig::actions)
            .filter(|action| action.native_keys().is_some())
            .count()
}

impl SliderBindingConfig {
    fn actions(&self) -> impl Iterator<Item = &ActionConfig> {
        [
            Some(&self.negative),
            Some(&self.positive),
            self.on_release.as_ref(),
            self.on_cancel.as_ref(),
        ]
        .into_iter()
        .flatten()
    }

    pub fn action_for(&self, direction: SliderDirection) -> &ActionConfig {
        match direction {
            SliderDirection::Up | SliderDirection::Left => &self.negative,
            SliderDirection::Down | SliderDirection::Right => &self.positive,
        }
    }

    pub fn direction_is_valid(&self, direction: SliderDirection) -> bool {
        match self.axis {
            SliderAxis::Vertical => {
                matches!(direction, SliderDirection::Up | SliderDirection::Down)
            }
            SliderAxis::Horizontal => {
                matches!(direction, SliderDirection::Left | SliderDirection::Right)
            }
        }
    }
}

impl GestureBindingConfig {
    pub fn matches(&self, gesture: &Gesture) -> bool {
        self.zone == gesture.zone && self.direction == gesture.direction
    }
}

impl ActionConfig {
    pub fn command<I, S>(argv: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let argv = argv.into_iter().map(Into::into).collect::<Vec<_>>();
        if argv.is_empty() {
            return Err("command action requires at least a program".to_string());
        }
        Ok(Self::Command { argv })
    }
}

#[cfg(test)]
mod tests;
