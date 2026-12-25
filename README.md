# edgepad

Touchpad edge gestures for Linux/Wayland. Use the edges to control volume, adjust
brightness, switch workspaces, or run any command. The center stays available for
normal pointer movement.

https://github.com/user-attachments/assets/af1e9c88-6032-4106-a86f-a00e3550fd96

Gestures start with a finger on the touchpad's left, right, top, or bottom edge.
Swipes, taps, and double taps run an action when you lift your finger; sliders
repeat an action as you move along an edge.

## Install

### Debian 13+ and Ubuntu 24.04+ (amd64)

Download the `.deb` from the [latest release](https://github.com/assembledev/edgepad/releases/latest)
and open it in your software installer.

If you used `install.sh`, [uninstall that copy](#shell-script) first.

### Shell installer

On an **x86_64 Linux desktop with systemd**, run:

```bash
curl -fsSL https://raw.githubusercontent.com/assembledev/edgepad/main/install.sh | sh
```

The installer puts `edgepad` in `~/.local/bin`, creates a config, sets up device
access, and starts a user service. It asks for `sudo` to install the udev rules.

Run the installer again to update. To preview changes, append
`-s -- --dry-run` to `sh`. Set `EDGEPAD_VERSION` to install a specific release.

### NixOS

On `nixos-unstable`, enable [`services.edgepad`](docs/nix.md) in your NixOS configuration.

## Try it

Slide up or down along the **left edge** to adjust volume, or tap it to
toggle mute. Slide along the **right edge** to adjust brightness.

Run `edgepad status` to check the service and see which edges are active.
With the built-in NixOS module, pass `--config "/etc/edgepad/$USER.toml"` to `status` and `doctor`.

## Configure gestures

To play or pause media with a tap on the **top edge**, append this to
`~/.config/edgepad/edgepad.toml`:

```toml
[[gestures]]
zone = "top"
direction = "tap"
action = { key = "KEY_PLAYPAUSE" }
```

Reload after editing:

```bash
systemctl --user reload edgepad.service
```

If the config is invalid, edgepad keeps the previous one and logs the error.
On NixOS, edit your [Nix configuration](docs/nix.md) and rebuild instead.

See the [default bindings](packaging/edgepad.toml) or the
[configuration guide](docs/configuration.md) for keyboard shortcuts, custom
commands, swipes, double taps, and sensitivity settings.

## Troubleshooting

If the pointer misbehaves, stop Edgepad to release the touchpad.

```bash
systemctl --user stop edgepad.service
```

Start it again with `systemctl --user start edgepad.service`.

For other problems, check the diagnostics and logs.

```bash
edgepad doctor
journalctl --user -u edgepad.service -b
```

If Edgepad finds multiple touchpads, run `edgepad devices`, set `device` to
the desired `/dev/input/eventX` path, then run `systemctl --user restart edgepad.service`.

The [capture guide](docs/dump-capture.md) explains how to record a gesture for debugging.

## Uninstall

On NixOS, remove `services.edgepad` and rebuild.

### Debian package

Remove `edgepad` in your software manager or run `sudo apt remove edgepad`.
Reboot to clear any remaining device permissions.

### Shell script

```bash
curl -fsSL https://raw.githubusercontent.com/assembledev/edgepad/main/install.sh | sh -s -- --uninstall
```

Add `--purge` to delete your config too.

## Further reading

- [Configuration](docs/configuration.md) and [example config](examples/edgepad.toml.example).
- [NixOS](docs/nix.md) — installation and configuration.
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
