# Releasing Haffa

Nothing here has been used yet: there is no public release. The workflow is ready, and it
publishes nothing by itself. Tagging, publishing, notarizing and spending are Mahmoud's decisions
(AGENTS.md), each with his explicit word.

## What the workflow does

`.github/workflows/release.yml` runs when a tag like `v0.1.0` is pushed. It stops unless the tag is
the version in `package.json` and the commit is on `main`. Then it:

1. checks the licence files are up to date and runs every test;
2. builds one app for Apple silicon and Intel (`pnpm build:universal`), with an ad hoc signature;
3. checks the app (`scripts/check-bundle.sh`): identity, version, both architectures, licence files,
   and that nothing in it names a folder of the Mac that built it;
4. collects the files below (`scripts/release-files.sh`) and keeps them with the workflow run.

It has read-only access to the repo, so it can't create a release. The repo is public, so anyone
signed in to GitHub can download a run's files: pushing a tag already hands them out. That is why
the source is always next to the app.

A pull request that touches the release tooling runs the same steps as a dry run and keeps nothing.

## The files

| File | What it is |
|---|---|
| `Haffa-<version>-universal.dmg`, `.zip` | The app, for Apple silicon and Intel. |
| `Haffa-<version>-source.tar.gz` | The Corresponding Source (GPL-3.0, section 6): the commit the app was built from, its build scripts, and the source of every Rust crate in `Cargo.lock`. `COMMIT` names the commit. |
| `LICENSE`, `NOTICE` | GPL-3.0 and attribution. |
| `THIRD_PARTY_LICENSES.md`, `THIRD_PARTY_LICENSE_TEXTS.txt` | What else is in the app, and every full licence text. Both are inside the app too. |
| `SHA256SUMS` | Checksums. `shasum -a 256 -c SHA256SUMS` checks them. |

To build from the source archive, follow "Building from source" in the README inside it. Cargo takes
the crates from the archive, without a network. `pnpm install` still fetches the Tauri command line
tool, which is a build tool and not part of the app.

## Trying it on a Mac

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
APPLE_SIGNING_IDENTITY=- pnpm build:universal
scripts/check-bundle.sh src-tauri/target/universal-apple-darwin/release/bundle/macos/Haffa.app arm64 x86_64
scripts/release-files.sh        # into dist/, which git ignores
```

## Changing the version

Change it in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`
and the preview in `ui/app.js`. `pnpm test` fails until they agree. Give CHANGELOG.md a heading for it.

After changing a dependency, run `pnpm third-party` and commit the result. CI fails when it is stale.

## Steps for a release

1. Mahmoud approves the release, in writing, for that version.
2. Merge the version and changelog to `main`, with CI green.
3. Tag that commit `v<version>` and push only that tag. (Never `git push --tags`: a clone also has
   upstream Brink's tags. The workflow refuses them, but they don't belong here.)
4. Download the run's files and check `SHA256SUMS`.
5. Try the app on a Mac, including a fresh Accessibility grant.
6. Mahmoud publishes: a GitHub Release on that tag with **every** file above, the source too.

## Still open

- **Signing and notarizing** need a paid Apple Developer account. Until then macOS blocks the first
  start of a downloaded Haffa: the user has to allow it in System Settings → Privacy & Security →
  Open Anyway. An ad hoc signature also changes with every build, so each update needs the
  Accessibility grant again.
- **Homebrew**, and the repo's final name.
