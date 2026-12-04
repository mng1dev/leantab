# LeanTab

LeanTab is a macOS app switcher written in Rust. It replaces `Cmd+Tab` with a flat, square panel inspired by Omarchy. Themes use TOML or JSON and reload after file changes.

LeanTab switches between apps, not individual windows. It uses public AppKit, ApplicationServices, and CoreGraphics APIs without private APIs.

## Screenshots

The default theme uses a vertical list and small grayscale icons.

![LeanTab vertical list with grayscale icons and a purple selection row](images/leantab-list.png)

Monogram mode replaces icons with app abbreviations. You can also use a grid.

| Monogram list | Optional grid |
| --- | --- |
| ![LeanTab with typographic monograms](images/leantab-monogram.png) | ![LeanTab's optional grid layout](images/leantab-grid.png) |

### Theme presets

The same panel can take on a completely different look with a theme file. These complete presets are included in the repository.

| [macOS-inspired](themes/macos.toml) | [Solarized Light](themes/solarized-light.toml) | [Nord](themes/nord.toml) |
| --- | --- | --- |
| ![LeanTab's macOS-inspired preset with native icons in a rounded dark grid](images/leantab-theme-macos.png) | ![LeanTab's Solarized Light preset with native icons and a blue selection row](images/leantab-theme-solarized-light.png) | ![LeanTab's Nord preset with a compact text-only blue grid](images/leantab-theme-nord.png) |
| Native icons, a system font, and a rounded grid reminiscent of the stock macOS switcher. | A warm light list with native icons and blue accents. | A compact, icon-free grid using the Nord color palette. |

Preview a preset without installing the global shortcut.

```sh
cargo run -- --preview --theme themes/macos.toml
```

## Features

- LeanTab intercepts `Cmd+Tab`. Releasing `Cmd` activates the selected app and restores its minimized windows.
- LeanTab orders apps by recent use and updates that order while it runs.
- The borderless panel does not take focus. It appears across Spaces and over fullscreen apps.
- The vertical list uses small grayscale icons, monospace labels, selection markers, and number hints.
- Both layouts support `native`, `grayscale`, `monogram`, and `none` icon styles.
- Typing filters apps by fuzzy matches. The `/` key opens a persistent search field.
- Theme files can override every style setting. LeanTab validates changes before applying them.
- The app has no Dock icon and does not use a webview.
- The build scripts create a `.app` bundle and an optional per-user LaunchAgent.

## Build and run

You need macOS 13 or newer and a recent Rust toolchain.

```sh
cd /Users/alessandro/git/leantab
cargo test
cargo run
```

Use the app bundle so macOS can associate permissions with a consistent application path.

```sh
make app
open dist/LeanTab.app
```

macOS will request Accessibility permission. If LeanTab cannot create the event tap, also enable Input Monitoring. Open System Settings, select Privacy & Security, and enable both permissions for LeanTab. Restart LeanTab after changing them.

Changing the binary's path can make macOS treat it as a different permission client. Run the installed `.app` instead of alternating between that bundle and `cargo run`.

Local builds use an ad-hoc signature with a stable identifier-based requirement, so Accessibility and Input Monitoring grants survive subsequent rebuilds. If you installed an older version, remove and re-add LeanTab in both permission lists once after upgrading. To package with a certificate instead, set `LEANTAB_SIGNING_IDENTITY` to its Keychain identity before running `make app` or `make install`.

### Launch at login

```sh
make install
```

This command installs `~/Applications/LeanTab.app` and `~/Library/LaunchAgents/dev.mng1.leantab.plist`, then starts LeanTab. It does not require administrator access.

Stop LeanTab and disable launch at login with this command.

```sh
launchctl bootout "gui/$(id -u)/dev.mng1.leantab"
```

## Keys

| Key | Action |
| --- | --- |
| `Cmd+Tab` | Open LeanTab and select the next app. Press again to cycle. |
| `Cmd+Shift+Tab` | Cycle backward. When opening LeanTab, select the previous app. |
| Release `Cmd` | Activate the selected app. |
| `←` or `→` | Select the previous or next app. |
| `↑` or `↓` | Select the previous or next app in a list. In a grid, move between rows. |
| `H`, `J`, `K`, or `L` | Navigate with Vim keys while search is inactive. |
| `1` to `9` | Select a visible app by its number. |
| Printable characters | Start fuzzy filtering. |
| `/` | Start filtering without entering a character. |
| `Backspace` | Delete a filter character. |
| `Esc` | Exit the filter. If the filter is inactive, close LeanTab. |
| `Return` | Activate the selected app immediately. |
| `Cmd+Q` | Quit the selected app. |
| `Cmd+H` | Hide the selected app. |
| Mouse click | Close LeanTab without switching apps. |

After filtering starts, you can release `Cmd` and continue typing. `Tab` and the arrow keys still change the selection. `Cmd` plus a number key selects an app while filtering. `Return` opens the selected app. `Esc` returns to the full app list.

## Themes

Create the default user theme with this command.

```sh
target/debug/leantab --init
# Or, after installing the app:
~/Applications/LeanTab.app/Contents/MacOS/leantab --init
```

The default path is `~/.config/leantab/theme.toml`.

LeanTab respects `XDG_CONFIG_HOME`. To use another location, set `LEANTAB_THEME` or pass `--theme PATH`. LeanTab parses paths ending in `.json` as JSON and all other paths as TOML.

LeanTab checks for theme changes every 350 ms. Every field is optional and overrides the built-in default. LeanTab logs invalid edits and keeps the last valid theme active.

Validate or preview a theme without installing the global shortcut.

```sh
cargo run -- --check-theme
cargo run -- --theme themes/default.toml --check-theme
cargo run -- --preview
```

The `--preview` option renders the current running applications without requesting permissions or intercepting `Cmd+Tab`. Press `Ctrl+C` to stop a preview started from a terminal.

### Example

```toml
[window]
background = "#181920"
border_color = "#7AA2F7"
border_width = 2.0
corner_radius = 0.0
padding = 12.0
width = 520.0
header_height = 28.0

[font]
family = "JetBrains Mono" # Or "System"
size = 13.0
weight = "medium" # light, regular, medium, semibold, bold, heavy

[item]
layout = "list" # "list" or "grid"
icon_style = "grayscale" # "grayscale", "native", "monogram", or "none"
width = 112.0 # Grid only
height = 30.0
spacing = 2.0
icon_size = 16.0
icon_opacity = 0.6 # Selected grayscale icons return to full opacity
label_height = 18.0
background = "#181920"
border_color = "#181920"
border_width = 0.0
corner_radius = 0.0
label_color = "#C0CAF5"
glyph_color = "#C0CAF5"
glyph_size = 12.0
hidden_opacity = 0.5
max_columns = 5 # Grid only
max_rows = 10 # List only

[item.selected]
background = "#292E42"
border_color = "#7AA2F7"
border_width = 1.0
label_color = "#FFFFFF"
glyph_color = "#7AA2F7"

[header]
text_color = "#565F89"
accent_color = "#7AA2F7"
empty_color = "#F7768E"
```

Colors support `#RGB`, `#RGBA`, `#RRGGBB`, and `#RRGGBBAA`. Dimensions use AppKit points rather than physical pixels. See [`themes/default.toml`](themes/default.toml) for the complete annotated example.

JSON themes use the same keys.

```json
{
  "window": { "background": "#101014", "border_width": 1.5 },
  "font": { "family": "System", "size": 14 },
  "item": { "layout": "list", "icon_style": "monogram", "max_rows": 12 }
}
```

## Commands

```sh
make build       # Build the debug binary
make test        # Run unit tests
make run         # Run with Cargo
make app         # Build the release binary and dist/LeanTab.app
make install     # Install in ~/Applications and enable launch at login
make clean       # Remove build artifacts
```

Run `leantab --help` to see the CLI options.

## Current limitations

- LeanTab starts with an empty MRU history and learns it from frontmost-app changes. It does not save the history across restarts.
- LeanTab switches apps, not individual windows. It has no per-window selection UI.
- Until MRU history is established, LeanTab uses the order returned by `NSWorkspace`.
- Secure Input and permission changes can interfere with global event taps. LeanTab re-enables disabled taps, but you may need to restart it after changing permissions.
- The default packaging script uses a local ad-hoc signature. Distribution to other Macs requires a Developer ID signature and notarization.

## Project layout

- `images/` contains the screenshots used in this README.
- `src/input.rs` installs the CoreGraphics event tap and requests permissions.
- `src/controller.rs` manages the switcher state and keyboard actions.
- `src/apps.rs` discovers apps, caches grayscale icons, generates monograms, and ranks fuzzy matches.
- `src/ui.rs` renders the AppKit list and grid.
- `src/theme.rs` parses, validates, and reloads TOML and JSON themes.
- `scripts/package.sh` creates the release `.app` bundle.
- `scripts/install.sh` installs the app and per-user LaunchAgent.
