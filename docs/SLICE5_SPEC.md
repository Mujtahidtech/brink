# Slice 5: Arabic/English panel + release prep

Status: Mahmoud approved continuing 2026-12-18. Zatona directs/reviews, Claude implements all code on Mahmoud's Mac, Mahmoud approves the merge after review. No merge without that word.

## Scope

1. **Arabic/English panel**: full i18n of the panel with correct RTL layout. Follows the system language, with a manual override. Every string externalized. Screenshots in Arabic and English through the mock backend.
2. **Version 0.1.0** everywhere.
3. **Release pipeline prep, without publishing**: an Actions workflow that runs on a tag; universal build; Corresponding Source and full third-party licence texts; checksums; documented. No tag, no release, no notarization.
4. **No local path in the release binary**: remove the `CARGO_MANIFEST_DIR` leak.
5. **Original artwork**: replace upstream's backdrop/ribbon images with original Haffa artwork or a plain design.
6. **Tests**: i18n completeness; existing tests stay green.

## Out of scope

Publishing, Homebrew, repo rename, launching against real permissions.

## Working rules

Branch slice-5/i18n-release-prep, draft PR early, push after every commit, CI green, account MahmoudSaber1 only, upstream fetch-only, no telemetry, nothing leaves the Mac.

## Acceptance

Exact test/build outputs in the PR; CI green; Arabic and English screenshots; proof that the release binary holds no local path; stop at PR-ready for Zatona's review. No merge without Mahmoud's explicit merge word.
