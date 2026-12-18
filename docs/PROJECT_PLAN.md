# Brink-inspired macOS trackpad tool — project plan

Date: 2026-12-11
Owner/director: Shadow (research, specs, review, verification)
Implementer: Claude (all code, plugins/skills, builds on Mahmoud's Mac)
Approver: Mahmoud (name, repo, merge, release — explicit word each time)

## What Brink actually is (verified 2026-12-11)

- Site: https://zerowing.in/brink/ — free macOS 13+ menu-bar app, universal, signed/notarized.
- It is ALREADY Rust + Tauri 2, and the source is ALREADY public:
  https://github.com/MuhammadaliMS/brink (created 2026-11-11, updated 2026-12-09)
- License: GPL-3.0. Use/study/change/share allowed; anything distributed
  built on it must be open source under GPL-3.0. Name/branding is the
  author's — a fork needs its own name and icon.
- Releases live in MuhammadaliMS/brink-releases; Homebrew cask exists.

So binary reverse engineering (REA) is NOT needed for the app itself.
REA stays useful only as a fallback if a shipped build ever diverges
from the public source. The honest, fast path is: study the source,
fork legally under GPL-3.0, rebrand, extend. A clean-room rewrite
inspired only by behaviour is the alternative — weeks more work,
same private APIs, no licence obligation, likely worse gesture feel.

## Feature map (from site + README + releases, 2026-12-11)

Edges:
- Right slide: volume (own liquid-glass HUD with %)
- Left slide: brightness of screen under pointer; external monitors
  via DDC/CI, darker-than-zero dimming, BetterDisplay/MonitorControl aware
- Top slide: keyboard backlight
- Bottom: drag to scrub media (seek bar), tap thirds prev/play/next,
  optional swipe-to-skip, double-tap play/pause
Corners: double-tap any corner, 11 actions (mute, mic mute, Mission
Control, lock, screenshot, Spotlight, media...)
Windows: two-finger swipe on window top to fill/half/quarter + preview,
Dock gestures, side-by-side resize (optional)
Feel: haptic ticks (Off/Light/Medium/Strong), Fine Control (Shift+Option
quarter steps), Precise Sliding, pointer hold, Active Area
(full/3-4/1-2/1-4), Swap Sides, Require Fn/Option, edge width
Platform: Magic Mouse mode, Magic Trackpad, Light/Dark, liquid-glass
panel (NSGlassEffectView on macOS 26), Open at Login, auto-update
(Tauri updater, minisign), Accessibility permission required.

## How it works (author's dev.to write-up, 2026-11-03)

- Raw touches: private MultitouchSupport via dlopen/dlsym
  (MTDeviceCreateList, MTRegisterContactFrameCallback, MTDeviceStart);
  missing symbol disables a feature instead of crashing.
- Gesture engine: pure-Rust state machine (Idle / Candidate / Sliding /
  Lost 180ms / Spent), unit-tested with synthetic frames.
  src-tauri/src/engine.rs is the heart; windows.rs likewise pure.
- Native feel: media keys posted as system-defined NSEvents via
  CGEventPost (macOS draws HUD / quarter steps with Shift+Option);
  haptics via MTActuator; pointer hold via CGEventTap swallowing
  mouse-moved/drag during a slide.
- Private frameworks: MultitouchSupport, DisplayServices,
  CoreBrightness, MediaRemote — all dlopen'd.
- Now Playing helper: helper/nowplaying.m runs inside /usr/bin/perl
  because macOS only lets Apple processes read Now Playing.
- Panel/HUD: plain HTML/JS in Tauri WebView (ui/), liquid-glass vendored (MIT).

## Known gaps / open issues (2026-12-11)

- brink-releases#2: gestures dead after sleep until app restart
  (MacBook Pro 2019 i9, macOS 26.7.3) — wake/reconnect handling.
- Palm rejection on large trackpads: author openly asking for reports.
- No per-app profiles, no custom actions/shortcuts, fixed edge jobs,
  English-only panel, no Windows/Linux (by design).

## Differentiation candidates (our added value, pick with Mahmoud)

1. Per-app profiles: edges/corners remap per frontmost app
   (e.g. bottom edge = timeline scrub in editors, tab switch in browsers).
2. Custom actions: run Shortcut, shell command, open app/URL,
   send any key combo — corners AND edges fully remappable.
3. Arabic RTL panel + full i18n (EN/AR first) — nobody ships this.
4. Sleep/wake + device reconnect watchdog (fixes upstream issue #2),
   with a visible "gestures paused — tap to re-arm" state.
5. Gesture lab: live trackpad visualiser in settings so users see
   zones/fingers and tune edge width/active area with feedback.
6. Extra sliders: scroll speed / zoom / tab switching / desktop
   switching / colour temperature (Night Shift) as assignable edges.
7. Stats-free privacy page + reproducible builds + signed releases
   from GitHub Actions; Homebrew cask from day one.

## Status (2026-12-18)

- Slice 0: done (audit).
- Slice 1: merged (Mujtahidtech/brink#1). Product is now Haffa (حافة),
  bundle ID `tech.mujtahid.haffa`, updater removed. Spec: docs/SLICE1_SPEC.md.
- Slice 2: merged (Mujtahidtech/brink#2). Spec: docs/SLICE2_SPEC.md.
- Slice 3: merged (Mujtahidtech/brink#3). Corners only: they are the one
  gesture with an assignable action today. Spec: docs/SLICE3_SPEC.md.
- Slice 4: merged (Mujtahidtech/brink#4).
  Profiles cover corners and gesture switches; other jobs for an edge (like
  timeline scrub or tab switch) are still an idea. Test on the Mac still to
  do. Spec: docs/SLICE4_SPEC.md.
- Slice 5: implemented on branch `slice-5/i18n-release-prep`, PR
  Mujtahidtech/brink#5, awaiting Zatona's review and Mahmoud's merge word.
  Nothing is tagged, released or notarized. Spec: docs/SLICE5_SPEC.md, how to
  release: docs/RELEASING.md.
- Decisions 1-3 below are settled (fork under GPL-3.0, name Haffa, repo
  Mujtahidtech/brink for now). 4-5 are still open.

## Proposed slices (Claude implements, Shadow reviews, Mahmoud merges)

- Slice 0 (audit, no code): clone upstream on the Mac, build unsigned,
  run tests, map modules, confirm licence obligations, report.
- Slice 1 (rebrand fork): new name/icon/bundle id, GPL-3.0 kept,
  attribution to upstream, CI (fmt/clippy/test/build), README.
- Slice 2 (reliability): sleep/wake + reconnect watchdog + tests.
- Slice 3 (custom actions): Shortcut/command/app/key-combo actions.
- Slice 4 (per-app profiles + gesture lab).
- Slice 5 (i18n AR/EN + release pipeline: notarization needs Apple
  Developer account decision; unsigned + Homebrew cask meanwhile).

## Decisions needed from Mahmoud

1. Fork under GPL-3.0 (recommended) vs clean-room rewrite.
2. Product name.
3. Repo home: personal GitHub vs Mujtahidtech org.
4. Which differentiation features are must-have for v1.
5. Apple Developer account for signing/notarization (paid) or ship
   unsigned first.
