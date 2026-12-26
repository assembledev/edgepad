//! Native keys and shortcuts through an independent uinput keyboard.
use std::fmt;
use std::io;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use evdev::{uinput::VirtualDevice, AttributeSet, EventType, InputEvent, KeyCode};

// Linux input-event-codes.h: KEY_MAX. evdev 0.13.2 keeps its key count
// and name table private, but exposes the canonical names through Debug.
const LINUX_KEY_MAX: u16 = 0x2ff;

fn is_keyboard_key(code: KeyCode) -> bool {
    code != KeyCode::KEY_RESERVED
        && code != KeyCode::KEY_UNKNOWN
        && format!("{code:?}").starts_with("KEY_")
}

fn keyboard_capabilities() -> AttributeSet<KeyCode> {
    let mut keys = AttributeSet::new();
    for raw in 0..=LINUX_KEY_MAX {
        let code = KeyCode::new(raw);
        if is_keyboard_key(code) {
            keys.insert(code);
        }
    }
    keys
}

/// A named Linux keyboard key supported by evdev (not a BTN_* code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaKey(KeyCode);

impl MediaKey {
    pub fn parse(name: &str) -> Result<Self, String> {
        name.parse::<KeyCode>()
            .ok()
            .filter(|code| name.starts_with("KEY_") && is_keyboard_key(*code))
            .map(Self)
            .ok_or_else(|| format!("unsupported media key {name:?}"))
    }

    pub fn code(self) -> KeyCode {
        self.0
    }

    pub fn name(self) -> String {
        format!("{:?}", self.0)
    }
}

pub(crate) trait MediaEventDevice: Send {
    fn emit(&mut self, events: &[InputEvent]) -> io::Result<()>;
}

impl MediaEventDevice for VirtualDevice {
    fn emit(&mut self, events: &[InputEvent]) -> io::Result<()> {
        VirtualDevice::emit(self, events)
    }
}

pub(crate) type MediaDeviceFactory =
    Arc<dyn Fn() -> Result<Box<dyn MediaEventDevice>, String> + Send + Sync>;

pub(crate) fn create_keyboard() -> Result<Box<dyn MediaEventDevice>, String> {
    let keys = keyboard_capabilities();
    let device = VirtualDevice::builder()
        .map_err(|err| format!("open media keyboard uinput: {err}"))?
        .name("edgepad media keys")
        .with_keys(&keys)
        .map_err(|err| format!("configure media keyboard: {err}"))?
        .build()
        .map_err(|err| format!("create media keyboard: {err}"))?;
    Ok(Box::new(device))
}

pub(crate) struct MediaKeys {
    device: Option<Box<dyn MediaEventDevice>>,
    factory: MediaDeviceFactory,
    ready_at: Option<Instant>,
    settle_delay: Duration,
}

impl fmt::Debug for MediaKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaKeys")
            .field("device_open", &self.device.is_some())
            .finish_non_exhaustive()
    }
}

impl MediaKeys {
    pub(crate) fn new(factory: MediaDeviceFactory, settle_delay: Duration) -> Self {
        Self {
            device: None,
            factory,
            ready_at: None,
            settle_delay,
        }
    }

    pub(crate) fn prepare(&mut self) -> Result<(), String> {
        if self.device.is_none() {
            self.device = Some((self.factory)()?);
            self.ready_at = Some(Instant::now() + self.settle_delay);
        }
        Ok(())
    }

    pub(crate) fn press(&mut self, keys: &[MediaKey]) -> Result<(), String> {
        self.prepare()?;
        // Give udev/libinput time to discover a newly created device. This is
        // a bounded best effort, not a compositor readiness handshake.
        if let Some(ready_at) = self.ready_at.take() {
            thread::sleep(ready_at.saturating_duration_since(Instant::now()));
        }
        let device = self.device.as_mut().expect("prepared media keyboard");
        let result = emit_shortcut(device.as_mut(), keys);
        if result.is_err() {
            // Do not replay a possibly delivered key. Closing the device
            // removes its pressed state; the next action creates a fresh one.
            self.device = None;
            self.ready_at = None;
        }
        result
    }
}

fn emit_shortcut(device: &mut dyn MediaEventDevice, keys: &[MediaKey]) -> Result<(), String> {
    let mut emit = |key: MediaKey, value| {
        device.emit(&[InputEvent::new(EventType::KEY.0, key.code().0, value)])
    };
    let mut held = 0;
    let mut result = Ok(());
    for &key in keys {
        // A failed write may have sent the key but not its SYN_REPORT.
        held += 1;
        if let Err(err) = emit(key, 1) {
            result = Err(format!("key down {}: {err}", key.name()));
            break;
        }
    }
    for &key in keys[..held].iter().rev() {
        if let Err(err) = emit(key, 0) {
            let _ = emit(key, 0);
            if result.is_ok() {
                result = Err(format!("key up {}: {err}", key.name()));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    #[test]
    fn media_key_names_are_validated() {
        for name in [
            "KEY_VOLUMEUP",
            "KEY_BRIGHTNESSDOWN",
            "KEY_PLAYPAUSE",
            "KEY_MICMUTE",
            "KEY_KBDILLUMUP",
            "KEY_A",
            "KEY_ENTER",
            "KEY_F24",
            "KEY_POWER",
        ] {
            let key = MediaKey::parse(name).unwrap();
            assert_eq!(key.code(), name.parse::<KeyCode>().unwrap());
            assert_eq!(key.name(), name);
        }
        for name in [
            "KEY_RESERVED",
            "KEY_UNKNOWN",
            "BTN_LEFT",
            "BTN_GAMEPAD",
            "KEY_DOES_NOT_EXIST",
            "key_a",
            "30",
        ] {
            assert!(MediaKey::parse(name).is_err(), "{name}");
        }
    }

    #[test]
    fn keyboard_capabilities_match_parseable_keyboard_codes() {
        let keys = keyboard_capabilities();
        for raw in 0..=LINUX_KEY_MAX {
            let code = KeyCode::new(raw);
            let name = format!("{code:?}");
            assert_eq!(
                keys.contains(code),
                MediaKey::parse(&name).is_ok(),
                "{name}"
            );
        }
        assert!(keys.contains(KeyCode::KEY_A));
        assert!(keys.contains(KeyCode::KEY_VOLUMEUP));
        assert!(!keys.contains(KeyCode::BTN_LEFT));
    }

    struct Recorder {
        events: Arc<Mutex<Vec<(u16, u16, i32)>>>,
        fail_at: Option<usize>,
    }

    impl MediaEventDevice for Recorder {
        fn emit(&mut self, events: &[InputEvent]) -> io::Result<()> {
            assert_eq!(events.len(), 1);
            let event = events[0];
            let mut recorded = self.events.lock().unwrap();
            recorded.push((event.event_type().0, event.code(), event.value()));
            if self.fail_at == Some(recorded.len()) {
                return Err(io::Error::other("injected write failure"));
            }
            Ok(())
        }
    }

    #[test]
    fn shortcut_failure_releases_only_attempted_keys_and_never_replays() {
        let keys = [
            KeyCode::KEY_LEFTCTRL,
            KeyCode::KEY_LEFTSHIFT,
            KeyCode::KEY_TAB,
        ]
        .map(MediaKey);
        for (fail_at, expected) in [
            (2, vec![(0, 1), (1, 1), (1, 0), (0, 0)]),
            (
                5,
                vec![(0, 1), (1, 1), (2, 1), (2, 0), (1, 0), (1, 0), (0, 0)],
            ),
        ] {
            let events = Arc::new(Mutex::new(Vec::new()));
            let mut recorder = Recorder {
                events: events.clone(),
                fail_at: Some(fail_at),
            };
            assert!(emit_shortcut(&mut recorder, &keys).is_err());
            assert_eq!(
                *events.lock().unwrap(),
                expected
                    .into_iter()
                    .map(|(i, v): (usize, i32)| (EventType::KEY.0, keys[i].code().0, v))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn key_press_releases_and_recreates_after_error_without_replaying() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let created = Arc::new(AtomicUsize::new(0));
        let factory: MediaDeviceFactory = Arc::new({
            let events = events.clone();
            let created = created.clone();
            move || -> Result<Box<dyn MediaEventDevice>, String> {
                Ok(Box::new(Recorder {
                    events: events.clone(),
                    fail_at: (created.fetch_add(1, Ordering::SeqCst) == 0).then_some(2),
                }))
            }
        });
        let mut keys = MediaKeys::new(factory, Duration::ZERO);
        keys.prepare().unwrap();
        assert_eq!(created.load(Ordering::SeqCst), 1);
        let key = MediaKey::parse("KEY_VOLUMEUP").unwrap();
        assert!(keys.press(&[key]).is_err());
        assert!(keys.device.is_none());
        keys.press(&[key]).unwrap();
        keys.press(&[key]).unwrap();
        assert_eq!(created.load(Ordering::SeqCst), 2);
        assert_eq!(
            *events.lock().unwrap(),
            [1, 0, 0, 1, 0, 1, 0].map(|value| (EventType::KEY.0, key.code().0, value))
        );
    }

    #[test]
    #[ignore = "requires /dev/uinput and permission to create a virtual keyboard"]
    fn live_media_keyboard_can_emit_key_press() {
        let mut keys = MediaKeys::new(Arc::new(create_keyboard), Duration::from_millis(100));
        keys.prepare().unwrap();
        keys.press(&[MediaKey::parse("KEY_MUTE").unwrap()]).unwrap();
    }
}
