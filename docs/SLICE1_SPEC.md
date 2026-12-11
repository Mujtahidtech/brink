# Slice 1 — Rebrand to Haffa (حافة) + remove updater + CI

Status: APPROVED by Mahmoud 2026-12-11. Shadow directs/reviews, Claude implements all code on Mahmoud's Mac, Mahmoud approves the merge («ادمج») after Shadow reviews measured results. No merge without that word.

## Decisions (Mahmoud, 2026-12-11)

- Product name: **Haffa** (Arabic: حافة — "edge"). Repo stays `Mujtahidtech/brink` for now (rename is a separate, later decision; do not rename the repo in this slice).
- Bundle ID: `tech.mujtahid.haffa`
- Updater: **removed entirely** in v1. No update check, no network call on launch. Revisit as opt-in only when we have our own release channel.
- Signing: stable local development signing identity (free, self-signed / Apple Development if already available) so Accessibility permission survives rebuilds. No paid Apple Developer enrolment in this slice. Document the exact identity used and how to recreate it.
- Licence: GPL-3.0 stays. Upstream attribution stays. No upstream name/icon/branding in the shipped app.

## Why

Slice 0 audit found the build still points at upstream's updater endpoint with upstream's minisign key — our build could replace itself with upstream Brink, and checking for updates breaks our rule "nothing leaves the Mac". Rebranding also removes trademark risk (GPL grants no trademark rights) and gives us our own bundle ID/settings namespace before any feature work.

## Scope

1. Rename user-visible product to Haffa everywhere it ships:
   - `tauri.conf.json` productName, window/panel titles, tray/menu labels, About/legal line.
   - Settings/cache/log paths and file names that carry "brink" → "haffa" (audit found ~221 mentions across 41 files + 8 icons; classify each: user-visible, internal identifier, or upstream attribution/history — only the first two change; attribution and git history stay).
   - README, CONTRIBUTING, SECURITY: our name, our repo, GPL-3.0, upstream credit line ("Based on Brink by MuhammadaliMS, GPL-3.0"), NOTICE file if needed.
2. New app icon (all 8 sizes/assets): simple edge/trackpad mark, distinct from upstream. Generate programmatically (SVG → PNG set) so it is reproducible; keep source SVG in repo. No upstream artwork.
3. Bundle ID → `tech.mujtahid.haffa`. Settings migration: if old Brink settings exist, either migrate once or start fresh — pick one, document it, test it. No silent data loss without a note in README.
4. Remove updater completely:
   - Tauri updater plugin/config, endpoint, minisign pubkey, update-check code/UI, related deps if unused.
   - Prove no network call on launch (code grep + runtime observation).
   - Remove `zerowing.in` URLs and upstream release links from shipped UI/docs except attribution.
5. Legal/licence surface:
   - About/legal line in panel: copyright, no-warranty, GPL-3.0, upstream attribution.
   - Keep `ui/vendor/LICENSE-liquid-glass` (MIT). Bundle third-party crate licences (e.g. cargo-about) or document why deferred.
6. CI: GitHub Actions on the fork — build + `pnpm test` (and Rust tests) on macOS runner for PRs to main. No release publishing, no signing secrets in CI in this slice.
7. Docs: update `docs/PROJECT_PLAN.md` status, README build/run instructions with the stable signing identity steps.

## Out of scope

- Any gesture/feature change, sleep/wake fix (Slice 2), custom actions (Slice 3), i18n (Slice 5).
- Repo rename, Homebrew, DMG release, notarization, paid developer account.
- Launching the built app against real Accessibility permission without Mahmoud present. Build + tests only; Mahmoud does the first real launch.

## Working rules (from AGENTS.md)

- Branch per PR: `slice-1/rebrand-haffa`. Draft PR early. Push after every commit. Nothing unpushed overnight.
- GitHub CLI/agent account: `MahmoudSaber1` only. Never `MahmoudSaber2`. Upstream remote fetch-only (push disabled — keep it that way).
- Keep changes small/reviewable so upstream fixes stay cherry-pickable; do not reformat untouched files.
- Grep any connector-fetched file for `credential:` before use.

## Acceptance criteria (measurable, all required)

1. `pnpm install`, `pnpm test`, `pnpm build:local` pass; exact outputs in PR description (test counts, including the 6 ignored hardware tests noted as ignored).
2. Grep evidence in PR: no `zerowing`, no upstream updater endpoint, no minisign pubkey, no updater plugin in shipped code/config. Remaining "brink" mentions listed and justified (attribution/history only).
3. Bundle ID in built app is `tech.mujtahid.haffa`; product name Haffa; new icon present in bundle.
4. No network call on launch: code-level proof (no updater/http client path reachable at startup) stated in PR.
5. CI green on the PR (build + tests).
6. Settings behaviour (migrate or fresh) documented + tested.
7. Signing identity documented; two consecutive local rebuilds keep the same identity (report the identity name/hash, not secrets).
8. Draft PR opened early, final PR description contains: what changed, test evidence, grep evidence, risks, screenshots of panel/About if obtainable without launching against real permissions — otherwise say so plainly.
9. Stop after PR is ready. Shadow reviews, Mahmoud says «ادمج» or not. No merge, no release, no publish in this slice.

## Risks carried from Slice 0 (not fixed here, do not regress)

- CoreBrightness selectors unchecked (~levels.rs:278-306) — Slice 2.
- Now Playing helper inside `/usr/bin/perl` loophole — monitor.
- Sleep/wake issue #2 (Intel reporter) — Slice 2.
