//! Run configured actions off the input thread.
//!
//! A single worker preserves action order. Its bounded queue drops new actions
//! when full, so a slow command cannot block touchpad forwarding or grow an
//! unlimited backlog of slider steps.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::config::{
    media_key_count, validate_slider_actions, ActionConfig, GestureActionConfig,
    GestureBindingConfig, SliderBindingConfig,
};
use crate::core::{Gesture, SliderEnd, SliderEndKind, SliderStep, Zone};
use crate::media_keys::{create_keyboard, MediaDeviceFactory, MediaKeys};
use crate::proxy::GestureHandler;

mod command;
mod process;
mod stats;
#[cfg(test)]
mod test_support;
mod worker;

pub use command::{ActionCommandRunner, ActionCommandStatus, ActionShutdownToken};
pub use process::ProcessCommandRunner;
pub use stats::ActionDispatcherStats;

use command::{ActionSource, KeyboardHandle, QueuedAction};
use worker::{ActionWorker, QueuePermit};

#[derive(Debug)]
struct SliderSession {
    zone: Zone,
    slot: i32,
    tracking_id: i32,
    on_release: Option<QueuedAction>,
    on_cancel: Option<QueuedAction>,
    terminal: Option<QueuePermit>,
}

/// Dropping the dispatcher requests cancellation and waits up to one second
/// for its worker, just as `shutdown` does.
#[derive(Debug)]
pub struct ActionDispatcher {
    bindings: Vec<GestureBindingConfig>,
    sliders: Vec<SliderBindingConfig>,
    worker: ActionWorker,
    sessions: Vec<SliderSession>,
    lifecycle_used: bool,
    media: MediaLifecycle,
}

impl ActionDispatcher {
    pub fn new(bindings: Vec<GestureBindingConfig>, queue_capacity: usize) -> Result<Self, String> {
        Self::with_runner(bindings, queue_capacity, ProcessCommandRunner)
    }

    pub fn new_with_sliders(
        bindings: Vec<GestureBindingConfig>,
        sliders: Vec<SliderBindingConfig>,
        queue_capacity: usize,
    ) -> Result<Self, String> {
        Self::with_runner_and_sliders(bindings, sliders, queue_capacity, ProcessCommandRunner)
    }

    pub fn with_runner<R>(
        bindings: Vec<GestureBindingConfig>,
        queue_capacity: usize,
        runner: R,
    ) -> Result<Self, String>
    where
        R: ActionCommandRunner,
    {
        Self::with_runner_and_sliders(bindings, Vec::new(), queue_capacity, runner)
    }

    pub fn with_runner_and_sliders<R>(
        bindings: Vec<GestureBindingConfig>,
        sliders: Vec<SliderBindingConfig>,
        queue_capacity: usize,
        runner: R,
    ) -> Result<Self, String>
    where
        R: ActionCommandRunner,
    {
        Self::with_runner_and_factory(
            bindings,
            sliders,
            queue_capacity,
            runner,
            Arc::new(create_keyboard),
            Duration::from_millis(100),
        )
    }

    fn with_runner_and_factory<R: ActionCommandRunner>(
        bindings: Vec<GestureBindingConfig>,
        sliders: Vec<SliderBindingConfig>,
        queue_capacity: usize,
        runner: R,
        factory: MediaDeviceFactory,
        settle_delay: Duration,
    ) -> Result<Self, String> {
        validate_slider_actions(&sliders)?;
        let mut media = MediaLifecycle::new(factory, settle_delay);
        media.configure(media_key_count(&bindings, &sliders) != 0, false)?;
        Ok(Self {
            bindings,
            sliders,
            worker: ActionWorker::start(queue_capacity, runner)?,
            sessions: Vec::new(),
            lifecycle_used: false,
            media,
        })
    }

    pub fn dispatch_gesture(&mut self, gesture: Gesture) {
        let Some(binding) = self
            .bindings
            .iter()
            .find(|binding| binding.matches(&gesture))
        else {
            self.worker.stats.increment_unmatched_gestures();
            eprintln!(
                "edgepad action unmatched: {}",
                ActionSource::Gesture(gesture)
            );
            return;
        };

        self.worker.stats.increment_matched_gestures();
        match &binding.action {
            GestureActionConfig::Log => {
                self.worker.stats.increment_log_actions();
                eprintln!("edgepad action log: {}", ActionSource::Gesture(gesture));
            }
            action => {
                self.worker
                    .enqueue(ActionSource::Gesture(gesture), self.media.action(action));
            }
        }
    }

    pub fn dispatch_slider_step(&mut self, step: SliderStep) {
        let Some(slider) = self
            .sliders
            .iter()
            .find(|slider| slider.zone == step.zone && slider.direction_is_valid(step.direction))
        else {
            self.worker.stats.increment_unmatched_slider_steps();
            eprintln!(
                "edgepad slider unmatched: {}",
                ActionSource::SliderStep(step)
            );
            return;
        };

        self.worker.stats.increment_matched_slider_steps();
        if slider.on_release.is_some() || slider.on_cancel.is_some() {
            let existing = self.sessions.iter().find(|session| {
                session.slot == step.slot && session.tracking_id == step.tracking_id
            });
            if let Some(session) = existing {
                if session.terminal.is_none() {
                    return;
                }
            } else {
                let occupied = self
                    .sessions
                    .iter()
                    .any(|session| session.zone == step.zone && session.terminal.is_some());
                let mut terminal = if occupied {
                    None
                } else {
                    self.worker.reserve()
                };
                if !occupied && terminal.is_none() {
                    self.worker.stats.increment_dropped(
                        slider.action_for(step.direction).native_keys().is_some(),
                    );
                }
                if terminal.is_some()
                    && !self.worker.enqueue(
                        ActionSource::SliderStep(step),
                        self.media.action(slider.action_for(step.direction)),
                    )
                {
                    terminal = None;
                }
                self.lifecycle_used = true;
                self.sessions.push(SliderSession {
                    zone: step.zone,
                    slot: step.slot,
                    tracking_id: step.tracking_id,
                    on_release: slider
                        .on_release
                        .as_ref()
                        .map(|action| self.media.action(action)),
                    on_cancel: slider
                        .on_cancel
                        .as_ref()
                        .map(|action| self.media.action(action)),
                    terminal,
                });
                return;
            }
        }
        self.worker.enqueue(
            ActionSource::SliderStep(step),
            self.media.action(slider.action_for(step.direction)),
        );
    }

    pub fn dispatch_slider_end(&mut self, end: SliderEnd) {
        let Some(index) = self.sessions.iter().position(|session| {
            session.zone == end.zone
                && session.slot == end.slot
                && session.tracking_id == end.tracking_id
        }) else {
            return;
        };
        let session = self.sessions.remove(index);
        let action = match end.kind {
            SliderEndKind::Release => session.on_release,
            SliderEndKind::Cancel => session.on_cancel,
        };
        if let (Some(action), Some(permit)) = (action, session.terminal) {
            self.worker
                .enqueue_reserved(ActionSource::SliderEnd(end), action, permit);
        }
    }

    pub fn stats(&self) -> ActionDispatcherStats {
        self.worker.stats.snapshot()
    }

    /// Replace bindings for future dispatches. Already queued commands keep
    /// their original action and keyboard handle across reload.
    pub fn reconfigure(
        &mut self,
        bindings: Vec<GestureBindingConfig>,
        sliders: Vec<SliderBindingConfig>,
    ) -> Result<(), String> {
        validate_slider_actions(&sliders)?;
        self.media
            .configure(media_key_count(&bindings, &sliders) != 0, true)?;
        self.bindings = bindings;
        self.sliders = sliders;
        Ok(())
    }

    /// Called within the daemon startup retry loop, before grabbing the touchpad.
    pub fn prepare_media_keyboard(&self) -> Result<(), String> {
        self.media.prepare()
    }

    pub fn shutdown(mut self) -> ActionDispatcherStats {
        while let Some(session) = self.sessions.last() {
            self.dispatch_slider_end(SliderEnd {
                zone: session.zone,
                slot: session.slot,
                tracking_id: session.tracking_id,
                kind: SliderEndKind::Cancel,
            });
        }
        if self.lifecycle_used {
            self.worker.drain();
        }
        self.worker.shutdown()
    }
}

/// The active config, queued actions and outstanding slider hooks own refs to
/// one keyboard. Removing the last binding releases the config's ref; older
/// actions keep it alive until they finish. Only the worker emits key events.
struct MediaLifecycle {
    active: Option<KeyboardHandle>,
    previous: Weak<Mutex<MediaKeys>>,
    factory: MediaDeviceFactory,
    settle_delay: Duration,
}

impl std::fmt::Debug for MediaLifecycle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaLifecycle")
            .field("active", &self.active.is_some())
            .finish_non_exhaustive()
    }
}

impl MediaLifecycle {
    fn new(factory: MediaDeviceFactory, settle_delay: Duration) -> Self {
        Self {
            active: None,
            previous: Weak::new(),
            factory,
            settle_delay,
        }
    }

    fn configure(&mut self, enabled: bool, prepare_now: bool) -> Result<(), String> {
        if !enabled {
            self.active = None;
        } else if self.active.is_none() {
            let keyboard = self.previous.upgrade().unwrap_or_else(|| {
                Arc::new(Mutex::new(MediaKeys::new(
                    self.factory.clone(),
                    self.settle_delay,
                )))
            });
            if prepare_now {
                keyboard
                    .lock()
                    .map_err(|_| "media keyboard lock poisoned".to_string())?
                    .prepare()?;
            }
            self.previous = Arc::downgrade(&keyboard);
            self.active = Some(keyboard);
        }
        Ok(())
    }

    fn prepare(&self) -> Result<(), String> {
        if let Some(keyboard) = &self.active {
            keyboard
                .lock()
                .map_err(|_| "media keyboard lock poisoned".to_string())?
                .prepare()?;
        }
        Ok(())
    }

    fn action(&self, action: &ActionConfig) -> QueuedAction {
        let keyboard = || {
            self.active
                .as_ref()
                .expect("native binding has a keyboard")
                .clone()
        };
        match action {
            ActionConfig::Command { argv } => QueuedAction::Command(argv.clone()),
            ActionConfig::Key { key } => QueuedAction::Key {
                key: *key,
                keyboard: keyboard(),
            },
            ActionConfig::Chord { keys } => QueuedAction::Chord {
                keys: keys.clone(),
                keyboard: keyboard(),
            },
            ActionConfig::Log => unreachable!("log actions are handled before queueing"),
        }
    }
}

impl GestureHandler for ActionDispatcher {
    fn handle_slider_end(&mut self, end: SliderEnd) {
        self.dispatch_slider_end(end);
    }

    fn handle_gesture(&mut self, gesture: Gesture) {
        self.dispatch_gesture(gesture);
    }

    fn handle_slider_step(&mut self, step: SliderStep) {
        self.dispatch_slider_step(step);
    }
}

#[cfg(test)]
mod tests;
