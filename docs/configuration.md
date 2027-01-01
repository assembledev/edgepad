# Configuration

Edgepad reads `~/.config/edgepad/edgepad.toml`, or
`$XDG_CONFIG_HOME/edgepad/edgepad.toml` when that variable is set. Use
`edgepad daemon --config <file>` to select another file for a foreground run.
The release installer records the resolved config path in the user service. If you
change `XDG_CONFIG_HOME`, run the installer again to update that path.

The [built-in NixOS module](nix.md) generates `/etc/edgepad/<username>.toml`
from `services.edgepad.users.<name>.settings`.

The [example config](../examples/edgepad.toml.example) has bindings for all four
edges using notification commands. Replace those commands with your own.

## Gestures

A gesture starts in an edge zone and runs its action when the finger lifts.
Zones are `left`, `right`, `top`, and `bottom`. Directions are `up`, `down`,
`left`, `right`, `tap`, and `double-tap`.

For example, swipe right from the top edge to show a notification:

```toml
[[gestures]]
zone = "top"
direction = "right"
action = ["notify-send", "edgepad", "top-right"]
```

Each zone/direction pair can have one binding. Edges without bindings remain
available for normal touchpad input.

## Sliders

Sliders repeat actions while your finger moves. Left and right edges use
`up`/`down`; top and bottom edges use `left`/`right`.

```toml
[[sliders]]
zone = "left"
step = 0.04
up = ["pamixer", "-i", "3"]
down = ["pamixer", "-d", "3"]
```

`step` is the distance between actions as a fraction of the corresponding
touchpad axis. The default, `0.04`, means one step per 4% of travel. Smaller values
produce more steps for the same movement.

An edge can have one slider alongside tap and double-tap bindings. It cannot
have both a slider and a directional swipe binding. Once a slider emits a step,
lifting the finger won't also trigger a tap.

Sliders also accept optional `on_release` and `on_cancel` actions:

```toml
[[sliders]]
zone = "bottom"
step = 0.12
left = ["desktop-shell", "alttab", "prev"]
right = ["desktop-shell", "alttab", "next"]
on_release = ["desktop-shell", "alttab", "commit"]
on_cancel = ["desktop-shell", "alttab", "cancel"]
```

The first emitted step starts the interaction. Lifting that finger runs
`on_release` once, after its final step. Palm rejection, buttonpad promotion
to pointer input, and lost input (`SYN_DROPPED`) run `on_cancel` once.
A touch below the step threshold remains eligible for the usual tap rules.
Once a slider with hooks accepts a finger, overlapping fingers on that slider
are ignored until they lift.

The action worker reserves capacity for the ending command before accepting
the first step. If capacity is unavailable, that interaction is skipped.
Movement commands can still be dropped under load. Hook actions are captured at
the first accepted step, so an interaction retains its original ending command
across configuration reloads. Slider bindings without hooks use ordinary
step dispatch.

On daemon exit, active interactions receive cancellation commands. The worker
allows up to one second for queued actions to finish, then interrupts the
running command and allows up to one further second for cleanup. Command
failure, an unresponsive command, or forcible process termination can prevent
external cleanup. Hook commands should finish promptly.

## Native keys and shortcuts

Use `key` for one key or `keys` for a keyboard shortcut. Edgepad sends key
events through a virtual keyboard without launching an external command.

```toml
[[sliders]]
zone = "left"
up = { key = "KEY_VOLUMEUP" }
down = { key = "KEY_VOLUMEDOWN" }

[[sliders]]
zone = "right"
up = { key = "KEY_BRIGHTNESSUP" }
down = { key = "KEY_BRIGHTNESSDOWN" }

[[gestures]]
zone = "top"
direction = "tap"
action = { key = "KEY_PLAYPAUSE" }
```

To switch tabs in a browser, slide left for Ctrl+Shift+Tab or right for Ctrl+Tab:

```toml
[[sliders]]
zone = "bottom"
step = 0.10
left = { keys = ["KEY_LEFTCTRL", "KEY_LEFTSHIFT", "KEY_TAB"] }
right = { keys = ["KEY_LEFTCTRL", "KEY_TAB"] }
```

List at least two distinct keys, modifiers first. Edgepad presses the keys in
order and releases them in reverse order. Each slider step sends the entire
shortcut. Gestures and slider hooks accept the same syntax.

Any named `KEY_*` keyboard code recognized by the bundled `evdev` version
is supported, except `KEY_RESERVED` and `KEY_UNKNOWN`. Examples include
`KEY_MUTE`, `KEY_MICMUTE`, `KEY_NEXTSONG`, `KEY_KBDILLUMUP`, `KEY_F24`,
and `KEY_ENTER`. Use the exact, case-sensitive names from the
[evdev KeyCode documentation](https://docs.rs/evdev/0.13.2/evdev/struct.KeyCode.html).
`BTN_*` codes (mouse, joystick, and other buttons) are not supported.
The virtual keyboard advertises all supported keyboard codes, so adding a
key binding during reload does not require recreating the device.
The desktop or focused application determines what the shortcut does.
Invalid key names fail configuration parsing. Native keys use `/dev/uinput`,
just like the virtual touchpad.

The keyboard is prepared during daemon startup only when native actions are
configured. Reloads can add or remove native actions; old queued actions and
slider hooks keep their original binding and device until finished. If a new
keyboard cannot be created during reload, the old config remains active.
A failed write discards the device; the next key action recreates it without
replaying the failed action. `doctor` lists native key bindings separately;
its normal device-access checks still cover `/dev/uinput`. Shutdown summaries
report totals in `actions:`, external commands in `commands:`, and native key
counters in `media_keys:`.

## Actions

A command action is an array containing a program and its arguments. The program must
be installed and available on the user service's `PATH`, or specified by its
full path. Run `edgepad doctor` to check for missing commands.

Commands are not passed through a shell. If you need pipes, redirection, or other
shell syntax, invoke a shell explicitly:

```toml
[[gestures]]
zone = "bottom"
direction = "tap"
action = ["sh", "-c", "date >> /tmp/edgepad-actions.log"]
```

Run edgepad as a user service for desktop actions. A daemon started with `sudo`
runs actions in root's environment.

## Device and edge widths

Put these settings **before** any `[[gestures]]` or `[[sliders]]` tables:

```toml
device = "auto"
edge_width = 0.10
left_edge_width = 0.08
right_edge_width = 0.12
```

`auto` selects the touchpad when exactly one readable candidate is found. If
there are several, run `edgepad devices` and set an explicit path, such as
`device = "/dev/input/event7"`.

`edge_width` defaults to `0.10`: 10% of the relevant touchpad dimension for each
edge. `left_edge_width`, `right_edge_width`, `top_edge_width`, and
`bottom_edge_width` override individual edges. Omitted overrides use `edge_width`.
Only edges with bindings reserve space for gestures.

## Single-finger mode

By default, an edge gesture starts only when one finger lands on the touchpad
by itself. If two fingers land together, both work normally for scrolling or
zooming. If you add a finger during an edge gesture, the gesture continues
and the new finger works normally until you lift it. Touches recognized as
palms don't count as fingers.

To allow new edge gestures while another finger is down, put this above the
first `[[gestures]]` or `[[sliders]]` section and reload Edgepad:

```toml
single_finger = false
```

## Palm rejection

Edgepad can ignore accidental touches when your touchpad tells it which
touches come from your palm. Run `edgepad doctor` to check whether your
touchpad supports this. The check doesn't measure how reliably it detects palms.

`palm_rejection` defaults to `true`. It is a top-level setting, placed above
the first `[[gestures]]` or `[[sliders]]` header. In TOML, keys after a header
belong to that section.

```toml
palm_rejection = false
```

Setting it to `false` restores contact handling without palm classification.
Restart the service after changing this setting.

## Tap and swipe sensitivity

These are also top-level settings, placed before the binding tables. Distances
are normalized to the touchpad's axes rather than measured in raw device units.

| Setting | Default | Meaning |
| --- | --- | --- |
| `tap_min_duration_ms` | `40` | Minimum tap duration. Set to `0` to allow very short taps. |
| `tap_max_duration_ms` | `180` | A tap must end before this duration; longer contacts are holds. |
| `swipe_min_distance` | `0.02` | Per-axis travel needed to become a swipe: 2% of the axis. |
| `double_tap_timeout_ms` | `300` | Maximum time from the first tap's release to the second tap's start. |
| `double_tap_max_distance` | `0.04` | Maximum Euclidean distance between the first tap's release and the second tap's start, in normalized coordinates. |

A contact stops qualifying as a tap once it reaches the swipe distance, even if
it returns to its starting point.

Double taps must land on the same edge within both the time and distance limits.
If an edge has both `tap` and `double-tap` bindings, the single-tap action waits
for the double-tap window to expire, unless another interaction rules out the
second tap first. Edges without a double-tap binding run taps immediately on
release. See [double-tap recognition](double-tap.md) for the full behavior.

## Apply changes

On NixOS, edit the settings in Nix and rebuild.
For a manually edited TOML file, reload the service:

```bash
systemctl --user reload edgepad.service
```

Edgepad validates the whole file before applying it. An invalid reload leaves
the previous configuration running; check errors with:

```bash
journalctl --user -u edgepad.service -b
```

A reload waits for active touches and pending tap sequences to finish. Changing
`device` or `palm_rejection` requires `systemctl --user restart edgepad.service`.

## Check without starting the daemon

`edgepad doctor --config-only --config /path/to/edgepad.toml` checks configuration
and action executables using the calling process's `PATH`, without running actions
or inspecting devices and services. Exit codes: `0` checks passed, `1` action
executables unavailable, `2` invalid or unusable configuration. Missing action
tools do not prevent the daemon from running other bindings.
