# Changelog

Haffa's changes. Upstream Brink's history up to 1.0.11 is in the git log.

## Unreleased (0.1.0)

Haffa's own version numbers start here, at 0.1.0. Builds so far carried upstream's 1.0.11.

### Slice 5: Arabic and English, and getting ready to release

- The panel, the level HUD and the window preview are in English and Arabic. They follow the Mac's
  language, or the one picked in Settings → General → Language. Arabic runs right to left; the
  trackpad drawing keeps its real sides.
- New backdrop artwork of Haffa's own, in its gold and teal, instead of upstream's ribbons. The
  setting is now called "Haffa"; a saved choice carries over.
- Release builds no longer contain the folder names of the Mac that built them.
- The app carries the full licence text of everything compiled into it.
- A workflow builds the files for a release when a version is tagged: the app for Apple silicon and
  Intel, its complete source, licences and checksums. It publishes nothing. See docs/RELEASING.md.
- The settings file stays version 3. The language is a new entry in it.

### Slice 4: app profiles and the gesture lab

- App profiles: give an app its own corner actions, or switch single gestures or all of them off
  while it is in front. What a profile doesn't set, and every app without one, follows the global
  settings. Pick the app from a list or enter its bundle ID.
- Profiles switch as soon as another app comes to the front, with no restart and no extra
  permission. Each switch is in the log, which names only apps that have a profile.
- Gesture lab (Settings → Gesture lab): the trackpad live, with its zones, your fingers and each
  change of the engine's state. Off until you switch it on, off again when the page or the panel
  closes, and nothing is recorded or sent anywhere.
- The settings file is version 3. Versions 1 and 2 upgrade by themselves and keep every value. A
  file from a newer Haffa is still never written over.
- Export and import include app profiles. The rules for imported actions are unchanged; an
  imported profile never replaces one you have, and its corners only get actions from that
  import, never a held-back one. Exports are version 2: Slice 3 builds refuse them, and Slice 3
  exports still import.

### Slice 3: custom actions

- Make your own corner actions: run a Shortcut, open an app or an address, press a key combo, or
  run a shell command. Corners offer them beside the eleven built-in actions.
- Shell commands are off by default. Turning them on shows a warning and takes a second click.
- An action runs once at a time and has a time limit (60 seconds, 10 minutes for a Shortcut).
  Haffa then stops it and everything it started, so a hanging command can't pile up processes.
- Export and import actions as JSON. An import never adds shell commands or addresses that
  open other apps (anything but http, https and mailto): each one is shown, and only added if
  you choose it.
- The settings file has a version now (2). Settings from Slices 1 and 2 upgrade by themselves and
  keep every value.
- A settings file from a newer Haffa is never written over. The panel says that changes won't
  be kept.
- Custom actions that share an id in the settings file are told apart on load.
- A corner action or custom action this version can't read is ignored, instead of resetting every
  setting.

### Slice 2: reliability

- Gestures keep working after sleep: on wake Haffa registers the trackpad again and starts from
  a clean gesture state (upstream issue brink-releases#2). Sleep, wake and every registration
  are in the log.
- Trackpads and Magic Mice can disconnect and reconnect without a restart.
- A private macOS API that changes turns off the feature that needs it, with a log line,
  instead of crashing Haffa. The keyboard light then falls back to its keys.
- Removed the `release` command, whose script was already gone.

### Slice 1: rebrand to Haffa

- Renamed to Haffa (حافة), bundle ID `tech.mujtahid.haffa`. Settings, log and cache folders
  move to `tech.mujtahid.haffa`; upstream Brink's settings are copied once on first launch.
- Removed the updater completely: no update check, no network request on launch, no upstream
  endpoint or signing key. Removed "Check for Updates", "Restart to update" and the website link.
- New app icon, menu bar glyph and DMG background, rendered from SVG by `pnpm icons`.
- Settings → About: copyright, upstream attribution, GPL-3.0 and no-warranty line. LICENSE,
  NOTICE, THIRD_PARTY_LICENSES.md and the liquid-glass licence ship inside the app.
- CI builds and tests on macOS for every pull request to main.
- `pnpm build:signed` signs local builds with a stable identity so Accessibility survives rebuilds.
