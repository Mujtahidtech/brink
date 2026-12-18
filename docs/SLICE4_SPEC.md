# Slice 4 — Per-app profiles + gesture lab

Status: Mahmoud approved continuing 2026-12-18. Zatona directs/reviews, Claude implements all code on Mahmoud's Mac, Mahmoud approves the merge after review. No merge without that word.

## Scope

1. **Per-app profiles**: assign corner actions / enable-disable gestures per frontmost app (bundle ID), falling back to the global profile; panel UI to add an app (picker or bundle ID), edit, delete; profile switch logged, no restart.
2. **Gesture lab**: live visualiser in the panel showing touch points, edge zones and engine state transitions in real time; purely local, no recording leaves the Mac, off by default.
3. **Settings**: schema v3 with migration from v2; future-version protection preserved; export/import includes profiles (custom-action import rules unchanged).
4. **Tests**: profile resolution (app / global fallback / disabled), migration, lab state mapping. Existing tests green, hardware tests ignored/listed.
5. **Docs**: README, CHANGELOG, PROJECT_PLAN.

## Out of scope

i18n, release/notarization/version/repo rename, launching against real permissions without Mahmoud.

## Working rules

Branch slice-4/profiles-gesture-lab, draft PR early, push after every commit, CI green, account MahmoudSaber1 only, upstream fetch-only, no telemetry, nothing leaves the Mac.

## Acceptance

Exact test/build outputs in the PR; CI green; evidence for profile fallback + lab; manual test plan for Mahmoud; stop at PR-ready for Zatona's review. No merge without Mahmoud's explicit merge word.
