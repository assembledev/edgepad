use super::*;
use crate::device::DeviceKind;

fn touchpad(name: &str) -> DeviceSummary {
    DeviceSummary {
        path: PathBuf::from(name),
        name: name.to_string(),
        vendor: 1,
        product: 2,
        kind: DeviceKind::Touchpad,
        slot_range: None,
        x_range: None,
        y_range: None,
    }
}

#[test]
fn auto_selection_reports_the_selected_touchpad() {
    let (path, check) = auto_selection(Ok(touchpad("/input/event2")));
    assert_eq!(path, Some(PathBuf::from("/input/event2")));
    assert_eq!(check.status, CheckStatus::Ok);
    assert!(check.detail.contains("/input/event2"));
}

#[test]
fn ambiguous_touchpads_are_reported_without_selecting_one() {
    let (path, check) = auto_selection(Err(DeviceResolveError::AmbiguousTouchpads {
        input_root: "/input".into(),
        candidates: vec![touchpad("/input/event1"), touchpad("/input/event2")],
    }));
    assert_eq!(path, None);
    assert_eq!(check.status, CheckStatus::Fail);
    assert!(check.detail.contains("/input/event1, /input/event2"));
}

#[test]
fn discovery_failures_distinguish_empty_unreadable_and_unsuitable_devices() {
    for (error, detail) in [
        (
            DeviceResolveError::NoEventDevices {
                input_root: "/input".into(),
            },
            "no event devices found",
        ),
        (
            DeviceResolveError::NoReadableEventDevices {
                input_root: "/input".into(),
                event_node_count: 2,
            },
            "2 event node(s) found under /input, but none were readable",
        ),
        (
            DeviceResolveError::NoTouchpadCandidates {
                input_root: "/input".into(),
                readable_count: 1,
            },
            "no touchpad candidates among 1 readable",
        ),
        (
            DeviceResolveError::Discovery {
                input_root: "/input".into(),
                source: io::ErrorKind::PermissionDenied.into(),
            },
            "failed to list /input",
        ),
    ] {
        let (path, check) = auto_selection(Err(error));
        assert_eq!(path, None);
        assert_eq!(check.status, CheckStatus::Fail);
        assert!(check.detail.contains(detail), "{}", check.detail);
    }
}

#[test]
fn failed_input_access_does_not_skip_the_uinput_probe() {
    let dir = crate::doctor::test_support::TestDir::new();
    let event = dir.path().join("event0");
    let uinput = dir.path().join("uinput");
    std::fs::write(&uinput, "").unwrap();
    let result = check(
        &DeviceConfig::Path(event.clone()),
        &dir.path().join("unused-input-root"),
        &uinput,
    );
    assert_eq!(result.access.touchpad_path, Some(event));
    assert_eq!(result.access.uinput_path, uinput);
    assert!(!result.access.both_devices_open);
    assert_eq!(
        result
            .checks
            .iter()
            .map(|check| (check.label, check.status))
            .collect::<Vec<_>>(),
        [
            ("touchpad", CheckStatus::Warn),
            ("input", CheckStatus::Fail),
            ("uinput", CheckStatus::Ok),
        ],
    );
}
