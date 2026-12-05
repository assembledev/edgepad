# edgepad

Touchpad edge gestures for Linux/Wayland. Use the edges to control volume, adjust
brightness, switch workspaces, or run any command. The center stays available for
normal pointer movement.

Gestures start with a finger on the touchpad's left, right, top, or bottom edge.
Swipes, taps, and double taps run an action when you lift your finger; sliders
repeat an action as you move along an edge.

## Install

On an **x86_64 Linux desktop with systemd**, run:

```bash
curl -fsSL https://raw.githubusercontent.com/assembledev/edgepad/main/install.sh | sh
```

The installer puts `edgepad` in `~/.local/bin`, creates a config, sets up device
access, and starts a user service. It asks for `sudo` to install the udev rules.
It reports if `~/.local/bin` is missing from your `PATH`.

To preview the changes, append `-s -- --dry-run` to `sh`. Run the installer again
to update; it keeps your config.
The entry point resolves the latest release once and uses that tag's installer
and assets. Set `EDGEPAD_VERSION` to select a specific release instead.

**NixOS:** follow the [Nix setup](docs/nix.md). Use both the NixOS module for
device access and the Home Manager module for configuration and the user service.

## Try it

Check that edgepad is ready:

```bash
edgepad status
```

With a fresh release install of v0.4.1 or later, slide up or down along the
**left edge** to change volume, or tap it to toggle mute. Slide along the
**right edge** to change brightness. Edgepad sends keyboard events, so the
starter works wherever your desktop handles the corresponding media keys.
These bindings require no helper programs in Edgepad's service path.

If nothing happens, run `edgepad doctor` to check device access, missing commands,
and service health.

## Make it yours

The release installer writes this starter to `~/.config/edgepad/edgepad.toml`:

```toml
device = "auto"

[[sliders]]
zone = "left"
up = { key = "KEY_VOLUMEUP" }
down = { key = "KEY_VOLUMEDOWN" }

[[gestures]]
zone = "left"
direction = "tap"
action = { key = "KEY_MUTE" }

[[sliders]]
zone = "right"
up = { key = "KEY_BRIGHTNESSUP" }
down = { key = "KEY_BRIGHTNESSDOWN" }
```

You can also bind commands directly. For example, if your desktop has no
volume-key bindings and you use `pamixer`, set `up = ["pamixer", "-i", "3"]`
and `down = ["pamixer", "-d", "3"]` on the left slider and
`action = ["pamixer", "-t"]` on its mute gesture. Each list contains the
executable and its arguments. The installer also saves a notification-based
reference config at `~/.config/edgepad/edgepad.toml.example`.

Reload after editing:

```bash
systemctl --user reload edgepad.service
```

If the config is invalid, edgepad keeps the previous one and logs the error.
Home Manager users should edit their Nix configuration and apply it instead.

See the [configuration guide](docs/configuration.md) for swipes, double taps,
edge widths, and sensitivity settings, or start from the
[full example config](examples/edgepad.toml.example).

## Troubleshooting

If pointer movement behaves incorrectly, stop edgepad to release the touchpad:

```bash
systemctl --user stop edgepad.service
```

For other problems, check the diagnostics and logs:

```bash
edgepad doctor
journalctl --user -u edgepad.service -b
```

If more than one touchpad is found, run `edgepad devices`, set `device` to the
chosen `/dev/input/eventX` path in your config, and restart the service. Device
changes require a restart rather than a reload.

Start it again with `systemctl --user start edgepad.service`.
The [capture guide](docs/dump-capture.md) explains how to record a gesture for debugging.

## Uninstall

For installations made with the release installer:

```bash
curl -fsSL https://raw.githubusercontent.com/assembledev/edgepad/main/install.sh | sh -s -- --uninstall
```

Your config is kept. Add `--purge` to remove it too.

## Further reading

- [Configuration](docs/configuration.md) — gesture bindings and tuning.
- [Nix](docs/nix.md) — installation, modules, and development shell.
- [Device discovery](docs/device-discovery.md) and [event capture](docs/dump-capture.md).
- [Input forwarding](docs/passthrough-uinput.md), [double-tap recognition](docs/double-tap.md),
  and [replay format](docs/replay-format.md) — implementation and testing.

## Contributing

[Bug reports](https://github.com/assembledev/edgepad/issues) and pull requests are welcome.
For a touchpad issue, include your touchpad model, desktop or compositor, and
the gesture that reproduces it.

To try a change locally, run `nix develop` from your checkout, then run the checks below.

```bash
cargo build --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

When your change is ready, [open a pull request](https://github.com/assembledev/edgepad/compare)
and mention how you tested it.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
