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
            "No input devices found",
        ),
        (
            DeviceResolveError::NoReadableEventDevices {
                input_root: "/input".into(),
                event_node_count: 2,
            },
            "couldn't read any input devices in /input (2 found)",
        ),
        (
            DeviceResolveError::NoTouchpadCandidates {
                input_root: "/input".into(),
                readable_count: 1,
            },
            "No touchpad found. Input devices Edgepad could read: 1",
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
fn palm_rejection_requires_a_tool_axis_that_includes_palm() {
    let tool = AbsoluteAxisCode::ABS_MT_TOOL_TYPE;
    let x = AbsoluteAxisCode::ABS_MT_POSITION_X;
    let support = |axis, max| {
        palm_rejection_support(Ok([(axis, AbsInfo::new(0, 0, max, 0, 0, 0))].into_iter()))
    };
    assert_eq!(support(tool, 2), "supported by this touchpad");
    assert!(support(tool, 1).contains("can't tell palms from fingers"));
    assert_eq!(support(x, 1000), support(tool, 1));

    let unreadable: io::Result<std::iter::Empty<_>> = Err(io::ErrorKind::PermissionDenied.into());
    assert!(palm_rejection_support(unreadable).contains("could not check"));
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
        [("input", CheckStatus::Fail), ("output", CheckStatus::Ok)],
    );
}
