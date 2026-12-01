use edgepad::config::{DeviceConfig, EdgepadConfig, GestureActionConfig};
use edgepad::core::{GestureDirection, SliderAxis, Zone};

#[test]
fn release_example_config_parses_and_uses_axis_appropriate_gestures() {
    let config = EdgepadConfig::parse(include_str!("../examples/edgepad.toml.example"))
        .expect("release example config should parse");

    assert_eq!(config.device, DeviceConfig::Auto);
    assert_eq!(config.gestures.len(), 8);
    assert_eq!(config.sliders.len(), 2);

    for slider in &config.sliders {
        assert!(
            matches!(slider.zone, Zone::Left | Zone::Right),
            "release example sliders should use side zones: {slider:?}"
        );
        assert_eq!(slider.axis, SliderAxis::Vertical);
        assert!(!slider.negative.command_argv().unwrap().is_empty());
        assert!(!slider.positive.command_argv().unwrap().is_empty());
    }

    for binding in &config.gestures {
        match binding.zone {
            Zone::Left | Zone::Right => {
                assert!(
                    matches!(binding.direction, GestureDirection::Tap),
                    "side zones with sliders should only use tap gestures: {binding:?}"
                );
            }
            Zone::Top => {
                assert!(
                    matches!(
                        binding.direction,
                        GestureDirection::Left
                            | GestureDirection::Right
                            | GestureDirection::Tap
                            | GestureDirection::DoubleTap
                    ),
                    "top examples should use horizontal or tap gestures: {binding:?}"
                );
            }
            Zone::Bottom => {
                assert!(
                    matches!(
                        binding.direction,
                        GestureDirection::Left | GestureDirection::Right
                    ),
                    "bottom examples should use horizontal gestures: {binding:?}"
                );
            }
        }
        assert!(
            matches!(binding.action, GestureActionConfig::Command { .. }),
            "example gestures should run command argv actions: {binding:?}"
        );
    }
}

#[test]
fn release_udev_rules_use_uaccess_for_touchpad_and_uinput() {
    let rules = include_str!("../packaging/70-edgepad.rules");

    assert!(rules.contains(r#"ENV{ID_INPUT_TOUCHPAD}=="1""#));
    assert!(rules.contains(r#"TAG+="uaccess""#));
    assert!(rules.contains(r#"KERNEL=="uinput""#));
    assert!(rules.contains(r#"OPTIONS+="static_node=uinput""#));
}

#[test]
fn release_user_service_runs_installed_user_binary_with_config() {
    let service = include_str!("../packaging/edgepad.service");

    assert!(
        service.contains(
            "ExecStart=%h/.local/bin/edgepad daemon --config %h/.config/edgepad/edgepad.toml"
        ),
        "service was: {service}"
    );
    assert!(service.contains("WantedBy=default.target"));
    assert!(service.contains("Restart=on-failure"));
    assert!(service.contains("Type=notify"));
    assert!(service.contains("NotifyAccess=main"));
    assert!(service.contains("TimeoutStartSec=45s"));
    assert!(service.contains("ExecReload=kill -HUP $MAINPID"));
}

#[test]
fn release_workflow_publishes_required_assets_and_checksums() {
    let workflow = include_str!("../.github/workflows/release.yml");

    for required in [
        "Verify tag matches Cargo version",
        "v$PACKAGE_VERSION",
        "nix build --quiet .#release",
        "gh release create \"$TAG_NAME\" result/*",
        "--generate-notes",
        "--draft",
    ] {
        assert!(
            workflow.contains(required),
            "release workflow should mention {required}"
        );
    }
    let package = include_str!("../nix/release.nix");
    for required in [
        "edgepad-x86_64-unknown-linux-musl",
        "70-edgepad.rules",
        "edgepad.service",
        "edgepad.toml.example",
        "sha256sum",
        "checksums",
        "readelf -l",
        "INTERP",
        "--version",
    ] {
        assert!(
            package.contains(required),
            "release package should mention {required}"
        );
    }
}

#[test]
fn ci_uses_the_locked_dependency_graph_for_rust_checks() {
    let workflow = include_str!("../.github/workflows/ci.yml");

    assert!(workflow.contains("cargo clippy --locked --all-targets -- -D warnings"));
    assert!(workflow.contains("cargo test --locked"));
}
