# Slice 2 — Reliability: sleep/wake, device reconnect, crash-proof private APIs

Status: Mahmoud said «كمل» 2026-12-12. Shadow directs/reviews, Claude implements all code on Mahmoud's Mac, Mahmoud approves the merge («ادمج») after Shadow reviews measured results. No merge without that word.

## Why

Upstream issue `MuhammadaliMS/brink-releases#2`: gestures stop working after sleep until the app is restarted (Intel MacBook Pro 2019, macOS 26.7.3). Slice 0 audit also found CoreBrightness selectors sent without a responds-check (~levels.rs:278-306): if Apple renames a selector the app throws an ObjC exception and crashes instead of disabling the feature — violating AGENTS.md rule 6 (private frameworks dlopen'd with graceful degradation). This slice makes Haffa survive sleep/wake, trackpad disconnect/reconnect, and private-API drift without a restart or a crash.

## Scope

1. **Sleep/wake watchdog**
   - Observe `NSWorkspaceWillSleepNotification` / `NSWorkspaceDidWakeNotification` (and screens sleep/wake if relevant).
   - On wake: tear down and re-register the MultitouchSupport contact-frame callback / restart MT devices cleanly; reset the gesture engine to Idle; re-check Accessibility trust.
   - No duplicate callbacks after repeated sleep/wake cycles; no leaked MT device handles.
   - Log each transition (sleep, wake, re-register result) to the Haffa log.
2. **Device reconnect**
   - Handle trackpad/Magic Mouse disconnect + reconnect (Bluetooth drop, lid close/open, external trackpad plug) without restart: re-enumerate MT devices on change, re-register callbacks, engine back to Idle.
   - If no device is present, idle gracefully (no busy loop, no crash) and recover when one appears.
3. **Crash-proof private API calls**
   - Every private selector/framework call gets a responds-to / symbol check before use; on missing selector/symbol, disable that feature only and log it — never throw across the FFI boundary.
   - Specifically fix the CoreBrightness path flagged in Slice 0; audit the other private frameworks (MultitouchSupport, DisplayServices, MediaRemote helper) for the same pattern and fix or document each.
   - Wrap ObjC calls that can throw in an exception guard where a check is not possible.
4. **Stale release script cleanup** (carried from Slice 1 review): remove the dangling release command in package.json whose script file was deleted.
5. **Tests**
   - Engine state-machine tests for wake/reset transitions using synthetic frames (pure Rust, no hardware).
   - Unit tests for the selector-check helper (present → call, missing → feature disabled, no panic).
   - Existing 46 tests stay green; 6 hardware tests stay ignored and listed.

## Out of scope

- Custom actions (Slice 3), per-app profiles / gesture lab (Slice 4), i18n (Slice 5).
- Now Playing perl-helper replacement (monitor only).
- Version bump / release / notarization / repo rename.
- Launching against real Accessibility permission without Mahmoud present. Build + tests + CI only; Mahmoud does the real sleep/wake test on his Mac after merge.

## Working rules (from AGENTS.md)

- Branch per PR: `slice-2/reliability`. Draft PR early. Push after every commit. Nothing unpushed overnight.
- GitHub CLI/agent account: `MahmoudSaber1` only. Never `MahmoudSaber2`. Upstream remote fetch-only.
- Keep changes small/reviewable for upstream cherry-picks; do not reformat untouched files.
- Grep any connector-fetched file for `credential:` before use.
- CI must run green on the PR (Actions are enabled now).

## Acceptance criteria (measurable, all required)

1. `pnpm install`, `pnpm test`, `pnpm build:local` pass locally; exact outputs in PR description (test counts, ignored hardware tests listed).
2. CI green on the PR.
3. Code evidence in PR: wake handler re-registers MT callback exactly once per wake; engine reset to Idle; no duplicate registration path.
4. Selector-check evidence: grep/list of every private selector call site with its guard; CoreBrightness path fixed.
5. Stale release command removed; `pnpm` scripts all point at existing files.
6. Log lines for sleep/wake/reconnect transitions shown in PR (from a unit/integration run or code reference).
7. Draft PR opened early; final description: what changed, test evidence, CI link, risks, and the manual test plan for Mahmoud (sleep → wake → edge slide works without restart; disconnect/reconnect trackpad).
8. Stop after PR ready. Shadow reviews, Mahmoud says «ادمج» or not. No merge, no release, no publish in this slice.
