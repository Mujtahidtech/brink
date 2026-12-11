# AGENTS.md — working rules for this repo

This is Mujtahid Tech's fork of Brink (upstream:
https://github.com/MuhammadaliMS/brink), GPL-3.0. Keep the licence,
keep upstream attribution, never copy upstream branding into our
releases — our product gets its own name/icon before any public release.

## Roles

- **Mahmoud** approves: merges, releases, publishing, spending,
  account/permission changes. No merge without his explicit word.
- **Shadow (شادو)** directs: research, specs, acceptance criteria,
  review, verification, closing. Shadow does not write product code.
- **Claude** implements: all code, plugins/skills, builds and tests
  on Mahmoud's Mac.

## Rules

1. Spec + measurable acceptance criteria before code, per slice.
2. One branch per PR; push after every commit; draft PR early;
   nothing unpushed overnight.
3. No merge without Mahmoud's explicit «ادمج» for that PR, after
   Shadow's review of measured results (tests/build/live check).
4. Library/security updates are never merged on trust: show the
   audit/scan output and test results.
5. GitHub account for CLI/agent work on this repo: MahmoudSaber1
   (muhtahidtech-manager only if Mahmoud designates it later).
   MahmoudSaber2 is GitHub Desktop only — never CLI/agent tools.
6. Private macOS frameworks stay dlopen'd with graceful degradation:
   a missing symbol disables a feature, never crashes the app.
7. Gesture engine stays pure Rust, unit-tested with synthetic frames;
   every gesture change ships with tests.
8. Docs updated as features land (README, CHANGELOG, this file).
9. No telemetry, no account, nothing leaves the Mac — privacy is a
   product feature.
10. Upstream sync: fetch upstream regularly; our changes stay in
    reviewable commits so upstream fixes can be cherry-picked.

## Plan

See docs/PROJECT_PLAN.md for the feature map, differentiation
candidates and slice order.
