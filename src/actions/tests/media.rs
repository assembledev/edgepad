use super::*;
use crate::media_keys::{MediaEventDevice, MediaKey};
use evdev::InputEvent;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

#[derive(Default)]
struct DeviceState {
    created: AtomicUsize,
    dropped: AtomicUsize,
    fail_create: AtomicBool,
    events: Mutex<Vec<(u16, i32)>>,
}

struct FakeDevice(Arc<DeviceState>);

impl MediaEventDevice for FakeDevice {
    fn emit(&mut self, events: &[InputEvent]) -> io::Result<()> {
        self.0
            .events
            .lock()
            .unwrap()
            .extend(events.iter().map(|event| (event.code(), event.value())));
        Ok(())
    }
}

impl Drop for FakeDevice {
    fn drop(&mut self) {
        self.0.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

fn factory(state: Arc<DeviceState>) -> MediaDeviceFactory {
    Arc::new(move || -> Result<Box<dyn MediaEventDevice>, String> {
        if state.fail_create.load(Ordering::SeqCst) {
            return Err("injected create failure".to_string());
        }
        state.created.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(FakeDevice(state.clone())))
    })
}

fn key(name: &str) -> ActionConfig {
    ActionConfig::Key {
        key: MediaKey::parse(name).unwrap(),
    }
}

fn native_binding() -> GestureBindingConfig {
    binding(Zone::Top, GestureDirection::Tap, key("KEY_PLAYPAUSE"))
}

fn wait_until(predicate: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !predicate() {
        assert!(Instant::now() < deadline, "worker did not finish in time");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn startup_reload_and_removal_manage_keyboard_only_for_native_bindings() {
    let state = Arc::new(DeviceState::default());
    let (sender, _receiver) = mpsc::channel();
    let mut dispatcher = ActionDispatcher::with_runner_and_factory(
        vec![],
        vec![],
        4,
        RecordingRunner {
            sender,
            status: ActionCommandStatus::success(),
        },
        factory(state.clone()),
        Duration::ZERO,
    )
    .unwrap();
    dispatcher.prepare_media_keyboard().unwrap();
    assert_eq!(state.created.load(Ordering::SeqCst), 0);

    state.fail_create.store(true, Ordering::SeqCst);
    assert!(dispatcher
        .reconfigure(vec![native_binding()], vec![])
        .is_err());
    assert!(dispatcher.bindings.is_empty());
    assert!(dispatcher.media.active.is_none());

    state.fail_create.store(false, Ordering::SeqCst);
    dispatcher
        .reconfigure(vec![native_binding()], vec![])
        .unwrap();
    assert_eq!(state.created.load(Ordering::SeqCst), 1);
    dispatcher.prepare_media_keyboard().unwrap();
    dispatcher
        .reconfigure(vec![native_binding()], vec![])
        .unwrap();
    assert_eq!(state.created.load(Ordering::SeqCst), 1);
    dispatcher.reconfigure(vec![], vec![]).unwrap();
    assert_eq!(state.dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn native_startup_failure_is_retryable_without_hardware() {
    let state = Arc::new(DeviceState::default());
    state.fail_create.store(true, Ordering::SeqCst);
    let (sender, _receiver) = mpsc::channel();
    let dispatcher = ActionDispatcher::with_runner_and_factory(
        vec![native_binding()],
        vec![],
        4,
        RecordingRunner {
            sender,
            status: ActionCommandStatus::success(),
        },
        factory(state.clone()),
        Duration::ZERO,
    )
    .unwrap();
    assert!(dispatcher.prepare_media_keyboard().is_err());
    state.fail_create.store(false, Ordering::SeqCst);
    dispatcher.prepare_media_keyboard().unwrap();
    assert_eq!(state.created.load(Ordering::SeqCst), 1);
    dispatcher.shutdown();
    assert_eq!(state.dropped.load(Ordering::SeqCst), 1);
}

#[test]
fn queued_keys_and_old_slider_hooks_survive_removing_bindings() {
    let state = Arc::new(DeviceState::default());
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let slider = SliderBindingConfig {
        zone: Zone::Left,
        axis: crate::core::SliderAxis::Vertical,
        step: 0.04,
        negative: key("KEY_VOLUMEUP"),
        positive: key("KEY_VOLUMEDOWN"),
        on_release: Some(key("KEY_MUTE")),
        on_cancel: None,
    };
    let mut dispatcher = ActionDispatcher::with_runner_and_factory(
        vec![
            native_binding(),
            binding(
                Zone::Right,
                GestureDirection::Tap,
                ActionConfig::command(["hold"]).unwrap(),
            ),
        ],
        vec![slider],
        8,
        GatedRunner {
            started: started_tx,
            release: release_rx,
        },
        factory(state.clone()),
        Duration::ZERO,
    )
    .unwrap();
    dispatcher.prepare_media_keyboard().unwrap();
    assert_eq!(state.created.load(Ordering::SeqCst), 1);
    dispatcher.dispatch_gesture(gesture(Zone::Right, GestureDirection::Tap));
    assert_eq!(
        started_rx.recv_timeout(Duration::from_secs(1)).unwrap(),
        ["hold"]
    );
    dispatcher.dispatch_gesture(gesture(Zone::Top, GestureDirection::Tap));
    dispatcher.dispatch_slider_step(slider_step(Zone::Left, SliderDirection::Up));

    dispatcher.reconfigure(vec![], vec![]).unwrap();
    assert_eq!(state.dropped.load(Ordering::SeqCst), 0);
    // Re-adding keys while the old actions retain the keyboard must reuse it.
    dispatcher
        .reconfigure(vec![native_binding()], vec![])
        .unwrap();
    assert_eq!(state.created.load(Ordering::SeqCst), 1);
    dispatcher.reconfigure(vec![], vec![]).unwrap();
    dispatcher.dispatch_slider_end(SliderEnd {
        zone: Zone::Left,
        slot: 0,
        tracking_id: 42,
        kind: SliderEndKind::Release,
    });
    release_tx.send(()).unwrap();
    wait_until(|| {
        dispatcher.stats().succeeded_keys == 3 && state.dropped.load(Ordering::SeqCst) == 1
    });
    let stats = dispatcher.shutdown();
    assert_eq!(stats.queued_commands, 1);
    assert_eq!(stats.succeeded_commands, 1);
    assert_eq!(stats.queued_keys, 3);
    assert_eq!(stats.started_keys, 3);
    assert_eq!(stats.succeeded_keys, 3);
    assert_eq!(stats.failed_keys, 0);
    assert_eq!(stats.dropped_keys, 0);
    assert_eq!(
        *state.events.lock().unwrap(),
        [(164, 1), (164, 0), (115, 1), (115, 0), (113, 1), (113, 0),]
    );
}
