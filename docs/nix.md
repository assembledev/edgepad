# Edgepad on NixOS

Add the following to `configuration.nix` on `nixos-unstable`. Replace `alice`
with your username.

```nix
{
  services.edgepad = {
    enable = true;
    users.alice.settings = {
      sliders = [
        {
          zone = "left";
          up.key = "KEY_VOLUMEUP";
          down.key = "KEY_VOLUMEDOWN";
        }
        {
          zone = "right";
          up.key = "KEY_BRIGHTNESSUP";
          down.key = "KEY_BRIGHTNESSDOWN";
        }
      ];
      gestures = [
        {
          zone = "left";
          direction = "tap";
          action.key = "KEY_MUTE";
        }
      ];
    };
  };
}
```

Rebuild NixOS. Edgepad starts with your graphical session. Slide along the
left edge to adjust volume, tap it to mute, or slide along the right edge
to adjust brightness.

Each user needs at least one gesture or slider. `settings` accepts the
[TOML configuration keys](configuration.md).

```sh
edgepad status --config "/etc/edgepad/$USER.toml"
edgepad doctor --config "/etc/edgepad/$USER.toml"
```

## Migrating from the flake modules

The Edgepad NixOS and Home Manager flake modules are deprecated. They will
remain available until Edgepad ships in a stable NixOS release.

> [!NOTE]
> Keep using the [flake modules](https://github.com/assembledev/edgepad/blob/v0.4.2/docs/nix.md)
> if your nixpkgs revision lacks `services.edgepad` or you rely on
> `accessMode = "group"`. The built-in module uses logind to grant device
> access to the active local user instead of adding users to the `input` group.

1. Move your Home Manager bindings to `services.edgepad.users.<name>.settings`
   in NixOS. Use TOML keys such as `edge_width` and `on_release` instead of
   `edgeWidth` and `onRelease`.
2. Remove both Edgepad module imports and the `services.edgepad` block in
   Home Manager. In NixOS, keep `services.edgepad.enable = true;` and remove
   the old device access options.
3. Remove the Edgepad flake input unless you override the package.
4. If you use Home Manager separately from NixOS, run `home-manager switch`
   to remove the old service. A NixOS rebuild alone won't remove it.
5. Rebuild NixOS.

## Using the development version

Set `inputs.edgepad.url = "github:assembledev/edgepad";` in `flake.nix`.
Pass `inputs` through `specialArgs` and override the package:

```nix
{ inputs, pkgs, ... }:
{
  services.edgepad.package = inputs.edgepad.packages.${pkgs.stdenv.hostPlatform.system}.edgepad;
}
```
