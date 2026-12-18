// The version is written in several files. They must agree: the release workflow compares the tag
// with package.json only.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("one version everywhere", () => {
  const { version } = JSON.parse(read("package.json"));
  assert.match(version, /^\d+\.\d+\.\d+$/);
  assert.equal(JSON.parse(read("src-tauri/tauri.conf.json")).version, version, "tauri.conf.json");
  assert.equal(read("src-tauri/Cargo.toml").match(/^version = "(.+)"$/m)[1], version, "Cargo.toml");
  assert.equal(read("src-tauri/Cargo.lock").match(/name = "haffa"\nversion = "(.+)"/)[1], version, "Cargo.lock");
  assert.equal(read("ui/app.js").match(/^ {2}version: "(.+)",$/m)[1], version, "the preview in ui/app.js");
});
