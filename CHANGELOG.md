# Changelog

Haffa's changes. Upstream Brink's history up to 1.0.11 is in the git log.

## Unreleased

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
