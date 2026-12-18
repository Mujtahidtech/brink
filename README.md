# Haffa (حافة)

Turn the edges of your MacBook trackpad into controls. Slide the right edge for volume, the left
for brightness, the top for the keyboard light, and use the bottom edge as a media player.
Everything else on the trackpad works as before.

Haffa ("edge" in Arabic) is Mujtahid Tech's fork of [Brink](https://github.com/MuhammadaliMS/brink)
by MuhammadaliMS, under the same GPL-3.0 licence. It is not made or endorsed by Brink's author.
macOS 13 or later, Apple silicon and Intel. In English and Arabic.
There is no public release yet: build it from source.

**Privacy:** Haffa makes no network requests. No updater, no telemetry, no account. The only
links it opens by itself are the licence and source pages in Settings → About, in your browser,
when you click them. Custom actions you make do what you tell them to, which can include opening
an address.

## What it does

| Where | What |
|---|---|
| Right edge | Volume. Haffa shows its own HUD with the percentage. |
| Left edge | Brightness of the screen under the pointer, including external monitors over DDC/CI, and darker than the monitor's own zero. Works alongside BetterDisplay and MonitorControl. |
| Top edge | Keyboard backlight. |
| Bottom edge | Drag to scrub what's playing (YouTube, Spotify, Music...) with a seek bar. Tap the left, middle or right third for previous, play/pause, next. |
| Corners | Double-tap a corner for one of eleven built-in actions (mute, mic mute, Mission Control, lock screen, screenshot...) or one of your own. |
| Windows | Two-finger swipes on the top of a window to fill, halve or quarter it, with a live preview. Optional. |

Hold Shift-Option while sliding for quarter steps. Settings live in the menu bar panel.

## Languages

The panel, the HUD and the window preview are in English and Arabic, and follow the Mac's language.
Settings → General → Language picks one yourself. In Arabic the panel runs right to left; the
trackpad drawing doesn't, because its left edge is on the left in every language.

Every word is in `ui/i18n`, one file per language. To add one, copy `en.js`, translate it, add the
language to `src-tauri/src/lang.rs`, the pages and the menu in `index.html`, and `pnpm test` says what
is missing.

## App profiles

Settings → App profiles → Add an app. Pick an app, or enter its bundle ID (`osascript -e 'id of app
"Safari"'` prints it). While that app is in front, its profile can:

- give any corner another action, or none;
- turn the media edge, the key light edge, window gestures or Dock gestures on or off;
- switch every gesture off, so the trackpad is all the app's. Haffa's window shortcuts
  (Control-Option keys) are off there too.

Anything set to "Same" follows your global settings, and so does every app without a profile. The
change is immediate when you switch apps. Opening Haffa's panel keeps the profile of the app behind
it, and the panel's header shows which one is in use. Pausing Haffa pauses it everywhere.

The log has a line for each profile switch (`haffa: profile com.apple.Safari`, `haffa: profile
global`). Apps without a profile are never named in it.

## Gesture lab

Settings → Gesture lab shows your trackpad live: the zones where gestures start, your fingers, and
what the engine makes of them (ready, deciding, sliding, finger lost, ignored). Use it to see why a
gesture did or didn't start. It is off until you switch it on and stops when you leave the page or
the panel closes. Touches are drawn and forgotten: none are saved, logged or sent anywhere. It
shows trackpads, not the Magic Mouse.

## Custom actions

Settings → Custom actions → New action, or "New action…" in a corner's menu. An action can:

| Type | What it runs |
|---|---|
| Shortcut | A macOS Shortcut, by name. An unknown name is allowed, with a warning. |
| Open app | An app by name, or by full path ending in `.app`. |
| Open address | `https://`, `mailto:` or an app's own scheme. `file:`, `javascript:` and `data:` are refused. |
| Key combo | One key with any of ⌃⌥⇧⌘, recorded in the panel. It presses the same physical key on any keyboard layout. |
| Shell command | A command for `zsh`. Only while "Allow shell commands" is on. |

**Shell commands are off by default.** A command can do anything you can, so turning them on shows
a warning and takes a second click. Turning them off again keeps the actions in the list, but they
do nothing.

**Nothing piles up.** An action runs once at a time: a double-tap while it is still going is
ignored. Haffa stops a command after 60 seconds (a Shortcut after 10 minutes), together with
everything it started. Background jobs (`&`) end with their command, and quitting Haffa stops
whatever is still running.

**Export and Import** move actions and app profiles between Macs as JSON text that you copy and paste. An import
never adds a shell command, or an address other than `http`, `https` and `mailto` (an app's own
scheme can make that app do something). It shows you each one it left out, and you add the ones
you trust. An app that already has a profile keeps it, and an imported profile's corners only get
actions that came with it: a corner whose action was left out does nothing until you set it.

A corner whose action was deleted, is invalid or is switched off does nothing, and the log says
why. The log has an action's number, never its name, address or command. Export includes your
shell commands, so check it for anything private before you share it.

## Building from source

You need macOS 13+, the Xcode command line tools, [Rust](https://rustup.rs) and Node.js with
[pnpm](https://pnpm.io).

```bash
pnpm install
pnpm dev            # run Haffa from source
pnpm test           # the translation checks and the Rust tests (6 hardware tests are ignored unless run by hand)
pnpm build:local    # an unsigned Haffa.app in src-tauri/target/release/bundle/macos
pnpm build:universal # an app and .dmg for Apple silicon and Intel (needs both rustup targets)
pnpm icons          # re-render the icons and backdrops from assets-src
pnpm third-party    # rewrite the third-party licence files after changing a dependency
```

How a release is put together: [docs/RELEASING.md](docs/RELEASING.md).

### A stable signing identity (keeps the Accessibility grant)

Haffa needs Accessibility access to read the trackpad and post keys. macOS ties that grant to
the app's code signature, so an unsigned build (`build:local`) looks like a new app after every
rebuild and has to be granted again. Sign local builds with the same identity every time and
the grant survives rebuilds:

```bash
security find-identity -v -p codesigning     # pick one, copy its 40-character SHA-1
APPLE_SIGNING_IDENTITY=<SHA-1> pnpm build:signed
codesign -d -r- src-tauri/target/release/bundle/macos/Haffa.app   # check the requirement
```

Any "Apple Development" certificate works (Xcode → Settings → Accounts → Manage Certificates →
+ creates one for free with any Apple ID; no paid developer programme needed). Use its SHA-1
rather than its name, because the keychain can hold two certificates with the same name. To
recreate the identity on another Mac, create a new Apple Development certificate there the same
way: the grant then has to be given once on that Mac. The identity used for the Slice 1 builds is
recorded (by name and SHA-1, never the key) in that slice's pull request. No keys or
certificates are in this repo or in CI.

If gestures don't respond after switching identities, remove Haffa from System Settings →
Privacy & Security → Accessibility and add it back.

### Settings, and moving over from Brink

Haffa keeps its settings in `~/Library/Application Support/tech.mujtahid.haffa/settings.json`
and its log in `~/Library/Logs/tech.mujtahid.haffa/haffa.log`. The first time it runs, if it has
no settings yet and upstream Brink's `in.zerowing.brink/settings.json` is there, Haffa copies
those preferences once. Brink's file is never changed or deleted. The setup guide shows again,
because Haffa is a separate app to macOS and needs its own Accessibility grant. Accessibility
grants and Open at Login do not carry over from Brink.

If the settings file was written by a newer Haffa, this one uses what it understands and never
writes to the file. The panel says so, and changes last until Haffa quits.

## How it's put together

Haffa is a [Tauri 2](https://tauri.app) app: Rust underneath, the panel and the HUD in plain
HTML and JavaScript.

| Path | What's there |
|---|---|
| `src-tauri/src/engine.rs` | The gesture engine: trackpad frames in, effects out. Pure Rust with no macOS calls, so it's fully unit-tested. Start here. |
| `src-tauri/src/windows.rs` | The window-gesture recognizer, also pure. |
| `src-tauri/src/watchdog.rs` | When to register the trackpad again: after sleep, a reconnect, or a device that stopped. Pure too. |
| `src-tauri/src/profiles.rs` | App profiles: from the app in front to the settings in force. Pure too. |
| `src-tauri/src/lab.rs` | What the gesture lab shows, from engine frames. Pure too. |
| `src-tauri/src/lang.rs` | Which language to show. |
| `src-tauri/src/settings.rs` | Every setting and its default. |
| `src-tauri/src/mac/` | The macOS side: raw touches (MultitouchSupport), keys and haptics, levels, DDC/CI, media, the HUD, window moves. |
| `src-tauri/helper/nowplaying.m` | A small helper that reads and controls Now Playing (macOS only lets Apple processes read it, so it runs inside `/usr/bin/perl`). |
| `ui/` | The menu bar panel (`index.html`, `app.js`, and `actions.js`, `profiles.js`, `lab.js` for their pages) and the level HUD (`hud.html`, `hud.js`). |
| `ui/i18n/` | Every word, in each language. |
| `tests/` | Checks that run on Node alone: translations are complete, and the version is the same everywhere. |
| `assets-src/` | The icon and backdrop sources (SVG). `scripts/make-icons.swift` renders them. |
| `scripts/` | Building, the release files, icon rendering and the third-party licence files. |

Some macOS frameworks Haffa uses are private (MultitouchSupport, DisplayServices,
CoreBrightness, MediaRemote). They're opened at runtime with `dlopen`, so a missing symbol on a
future macOS turns a feature off instead of crashing the app. Calls to private Objective-C
classes go through `src-tauri/src/mac/guard.rs`, which does the same for a missing selector or an
exception. Either way the log says what is off.

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md).
Security issues: [SECURITY.md](SECURITY.md).

## License

[GPL-3.0](LICENSE). You can use, study, change and share Haffa; anything you distribute that's
built on it must be open source under the same license. Haffa comes with no warranty. See
[NOTICE](NOTICE) for attribution and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for the
crates compiled into the app (full texts in
[THIRD_PARTY_LICENSE_TEXTS.txt](THIRD_PARTY_LICENSE_TEXTS.txt)).

Based on [Brink](https://github.com/MuhammadaliMS/brink) by MuhammadaliMS, GPL-3.0.

The glass in the panel and HUD is [liquid-glass](https://github.com/MuhammadaliMS/liquid-glass),
vendored in `ui/vendor` under the [MIT license](ui/vendor/LICENSE-liquid-glass).
