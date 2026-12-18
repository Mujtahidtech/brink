# Slice 3 — Custom actions

Status: Mahmoud approved continuing 2026-12-18. Zatona directs/reviews, Claude implements all code on Mahmoud's Mac, Mahmoud approves the merge after review. No merge without that word.

## Why

Upstream corners offer 11 fixed assignable actions. Haffa's first real differentiation: let the user assign their own actions to corners (and any existing assignable gesture), so the tool fits their workflow instead of a fixed menu.

## Scope

1. **Action types** (user-defined, stored in settings):
   - Run a macOS Shortcut by name.
   - Open an app or URL.
   - Key combo (recorded in panel).
   - Shell command — only behind an explicit opt-in toggle with a clear warning in the panel; never enabled by default, never imported from shared configs without re-confirmation.
2. **Panel UI**: assign custom action per corner alongside built-ins; list/edit/delete custom actions; validation with inline errors (empty name, bad URL, unknown Shortcut name is allowed but warned).
3. **Engine**: gesture engine stays pure Rust; custom actions resolve through a tested mapping layer; unknown/deleted action = no-op + log, never crash.
4. **Settings**: versioned schema addition with migration from Slice 1/2 settings; export/import of custom actions as JSON (shell commands stripped on import unless re-confirmed).
5. **Tests**: mapping layer, settings migration, validation, import stripping shell commands. Existing tests stay green; hardware tests stay ignored/listed.
6. Docs: README + CHANGELOG + PROJECT_PLAN updated; docs/SLICE3_SPEC.md committed as first commit of the branch.

## Out of scope

Per-app profiles / gesture lab (Slice 4), i18n (Slice 5), release/notarization/version bump/repo rename, launching against real permissions without Mahmoud.

## Working rules

Branch slice-3/custom-actions, draft PR early, push after every commit, CI green, account MahmoudSaber1 only, upstream fetch-only, small reviewable commits, no telemetry, nothing leaves the Mac.

## Acceptance

pnpm test/build pass with exact outputs in PR; CI green; evidence for each action type + shell opt-in gating + import stripping; manual test plan for Mahmoud; stop at PR-ready for review.
