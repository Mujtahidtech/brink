// Every language has every word, and nothing in the pages is written outside ui/i18n.
// Runs on Node alone: node --test tests/*.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const LANGUAGES = ["en", "ar"];
const PAGES = ["index.html", "hud.html", "preview.html"];
const SCRIPTS = ["app.js", "actions.js", "profiles.js", "lab.js", "hud.js", "preview.js"];
const CATEGORIES = ["zero", "one", "two", "few", "many", "other"];

const page = vm.createContext({ console, Intl, URLSearchParams, location: { search: "" }, document: { documentElement: {}, querySelectorAll: () => [] } });
for (const lang of LANGUAGES) vm.runInContext(read(`ui/i18n/${lang}.js`), page);
vm.runInContext(read("ui/i18n/i18n.js"), page);
const strings = page.HAFFA_STRINGS;

const html = Object.fromEntries(PAGES.map((f) => [f, read(`ui/${f}`).replace(/<!--[\s\S]*?-->|<style>[\s\S]*?<\/style>/g, "")]));
/// The scripts without comments. (No string in them has "//" after a space.)
const js = Object.fromEntries(SCRIPTS.map((f) => [f, read(`ui/${f}`).replace(/\/\*[\s\S]*?\*\//g, "").replace(/(^|\s)\/\/.*$/gm, "")]));
const allJs = Object.values(js).join("\n");
/// Rust sources without their tests.
const rust = (path) => read(`src-tauri/src/${path}`).split("#[cfg(test)]")[0];

const plural = (key) => {
  const at = key.lastIndexOf(".");
  return CATEGORIES.includes(key.slice(at + 1)) ? key.slice(0, at) : null;
};
/// Plural keys of a language, as { base: [category, ...] }. Only keys with an ".other" count.
const plurals = (lang) => {
  const found = {};
  for (const key of Object.keys(strings[lang])) {
    const base = plural(key);
    if (base && strings[lang][`${base}.other`] != null) (found[base] ||= []).push(key.slice(base.length + 1));
  }
  return found;
};
const single = (lang) => Object.keys(strings[lang]).filter((k) => !(plural(k) in plurals(lang))).sort();
const holes = (text) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

test("only the known languages exist", () => {
  assert.deepEqual(Object.keys(strings).sort(), [...LANGUAGES].sort());
});

test("every language has the same keys", () => {
  for (const lang of LANGUAGES) {
    assert.deepEqual(single(lang), single("en"), lang);
    assert.deepEqual(Object.keys(plurals(lang)).sort(), Object.keys(plurals("en")).sort(), lang);
  }
});

test("no key is written twice", () => {
  for (const lang of LANGUAGES) {
    const keys = [...read(`ui/i18n/${lang}.js`).matchAll(/^ {2}"([^"]+)":/gm)].map((m) => m[1]);
    assert.equal(keys.length, Object.keys(strings[lang]).length, lang);
    assert.deepEqual(keys.filter((k, i) => keys.indexOf(k) !== i), [], lang);
  }
});

test("plurals have exactly the forms their language uses", () => {
  for (const lang of LANGUAGES) {
    const forms = [...new Intl.PluralRules(lang).resolvedOptions().pluralCategories].sort();
    for (const [base, have] of Object.entries(plurals(lang))) assert.deepEqual(have.sort(), forms, `${lang} ${base}`);
  }
});

test("translations fill in the same values", () => {
  for (const lang of LANGUAGES) {
    for (const key of single(lang)) assert.deepEqual(holes(strings[lang][key]), holes(strings.en[key]), `${lang} ${key}`);
    // A plural form may say the number in words ("one corner").
    for (const base of Object.keys(plurals(lang))) {
      for (const c of CATEGORIES) assert.ok(holes(strings[lang][`${base}.${c}`] ?? "").every((h) => h === "n"), `${lang} ${base}.${c}`);
      assert.deepEqual(holes(strings[lang][`${base}.other`]), ["n"], `${lang} ${base}`);
    }
  }
});

test("nothing is empty, and Arabic is in Arabic", () => {
  // Names that Apple leaves in Latin letters too, and patterns without words.
  const latin = /^(corner\.action\.(missionControl|spotlight)|general\.magicMouse|key\.(control|option|shift|command))$/;
  for (const lang of LANGUAGES) for (const [key, text] of Object.entries(strings[lang])) assert.ok(text.trim(), `${lang} ${key}`);
  for (const [key, text] of Object.entries(strings.ar)) {
    const words = text.replace(/\{\w+\}/g, "");
    if (/\p{L}/u.test(words) && !latin.test(key)) assert.match(words, /\p{Script=Arabic}/u, key);
  }
});

test("left-to-right marks come in pairs", () => {
  for (const [key, text] of Object.entries(strings.ar)) assert.equal(text.split("\u2066").length, text.split("\u2069").length, key);
});

// ---------- the pages use them ----------

const exact = new Set();
for (const text of Object.values(html)) for (const m of text.matchAll(/data-i18n(?:-[a-z-]+)?="([^"]+)"/g)) exact.add(m[1]);
for (const m of allJs.matchAll(/"([a-z]\w*(?:\.\w+)+)"/g)) if (m[1] in strings.en) exact.add(m[1]);
// t("key"), t(x ? "a" : "b"), tn("key") and t(`start.${...}`), which stands for every key that fits.
const direct = [...allJs.matchAll(/\bt\("([^"]+)"/g)].map((m) => m[1]);
const counted = [...allJs.matchAll(/\btn\("([^"]+)"/g)].map((m) => m[1]);
const patterns = [...allJs.matchAll(/`([a-z][\w.]*\.)\$\{[^`]*?\}([\w.]*)`/g)].map(([, a, b]) => new RegExp(`^${a.replaceAll(".", "\\.")}\\w+${b.replaceAll(".", "\\.")}$`));

test("every key the pages use exists", () => {
  for (const key of [...exact, ...direct]) assert.ok(key in strings.en, key);
  for (const key of counted) assert.ok(`${key}.other` in strings.en, key);
  for (const p of patterns) assert.ok(Object.keys(strings.en).some((k) => p.test(k)), String(p));
});

test("no key is left over", () => {
  const used = (key) => exact.has(key) || counted.includes(plural(key)) || patterns.some((p) => p.test(key));
  assert.deepEqual(Object.keys(strings.en).filter((k) => !used(k)), []);
});

test("the pages hold no words of their own", () => {
  // The app's name as a window title, and languages, which are always named in themselves.
  const allowed = /^(Haffa( level| preview)?|English|العربية|50%)$/;
  for (const [file, text] of Object.entries(html)) {
    const words = [...text.matchAll(/>([^<>]*\p{L}[^<>]*)</gu)].map((m) => m[1].trim()).filter((w) => !allowed.test(w));
    assert.deepEqual(words, [], file);
    assert.doesNotMatch(text, / (title|aria-label|alt)="/, file);
  }
});

test("the scripts hold no words of their own", () => {
  // Example data of the browser preview, and key names macOS prints on the keys.
  const allowed = new Set(["Start Focus", "Morning", "Safari", "Xcode", "Final Cut Pro", "Notes", "Esc", "Escape"]);
  for (const [file, text] of Object.entries(js)) {
    const found = [...text.matchAll(/"([^"\n]*)"|`([^`]*)`/g)]
      .map((m) => m[1] ?? m[2].replace(/\$\{[^}]*\}/g, ""))
      .filter((s) => /^\p{Lu}\p{Ll}+([ ’'][\p{L} ]|$|[.…?:])/u.test(s.trim()) && !allowed.has(s))
      // Key codes and event names: one word, no sentence.
      .filter((s) => !/^(Space|Enter|Tab|Backspace|Delete|Home|End|Minus|Equal|Quote|Comma|Period|Slash|Semicolon|Backslash|Backquote)$/.test(s));
    assert.deepEqual(found, [], file);
  }
});

test("nothing in the scripts hides t()", () => {
  for (const [file, text] of Object.entries(js)) assert.doesNotMatch(text, /function \w*\(([^)]*\W)?t(\W[^)]*)?\)|\(t\) =>|\bt =>|(const|let|var) t\b/, file);
});

// ---------- the app's side ----------

test("the panel has words for every problem the app reports, and no others", () => {
  const source = rust("custom.rs") + rust("profiles.rs");
  const codes = new Set();
  const forms = [/then_some\("(\w+)"\)/g, /problem\("\w+",\s*"(\w+)"\)/g, /Some\("(\w+)"\)/g, /Err\("(\w+)"\)/g, /skip\("(\w+)"\)/g, /code: "(\w+)"/g, /line_problem\(\w+, "(\w+)"\)/g, /map_err\(\|_\| "(\w+)"\)/g];
  for (const form of forms) for (const m of source.matchAll(form)) codes.add(m[1]);
  assert.ok(codes.size > 20);
  const worded = Object.keys(strings.en).filter((k) => k.startsWith("problem.")).map((k) => k.slice(8)).filter((k) => k !== "unknown");
  assert.deepEqual([...codes].sort(), worded.sort());
});

test("the preview has words for every place a window can go, and no others", () => {
  const source = rust("mac/window.rs");
  const start = source.indexOf("fn plan(");
  const plan = source.slice(start, source.indexOf("\n}\n", start));
  const spots = new Set([...plan.matchAll(/"(\w+)"/g)].map((m) => m[1]));
  const worded = Object.keys(strings.en).filter((k) => k.startsWith("spot.")).map((k) => k.slice(5));
  assert.deepEqual([...spots].sort(), worded.sort());
});

test("every corner action and gesture state has a name", () => {
  const list = (file, name) => [...js[file].match(new RegExp(`const ${name} = \\[([^\\]]*)\\]`))[1].matchAll(/"(\w+)"/g)].map((m) => m[1]);
  const named = (prefix) => Object.keys(strings.en).filter((k) => k.startsWith(prefix) && !k.slice(prefix.length).includes(".")).map((k) => k.slice(prefix.length));
  assert.deepEqual(list("app.js", "CORNER_ACTIONS").sort(), named("corner.action.").sort());
  assert.deepEqual(list("lab.js", "PHASES").sort(), named("lab.phase.").sort());
  assert.deepEqual(list("app.js", "HAPTICS").sort(), named("haptic.").sort());
});

test("the app and the panel offer the same languages", () => {
  const offered = [...html["index.html"].match(/<select data-key="language"[\s\S]*?<\/select>/)[0].matchAll(/value="(\w+)"/g)].map((m) => m[1]);
  assert.deepEqual(offered.sort(), ["system", ...LANGUAGES].sort());
  const known = [...rust("lang.rs").matchAll(/Language::\w+ => "(\w+)"/g)].map((m) => m[1]);
  assert.deepEqual([...new Set(known)].sort(), ["system", ...LANGUAGES].sort());
});

// ---------- t() itself ----------

const say = (lang, code) => vm.runInContext(`setLanguage(${JSON.stringify(lang)}); ${code}`, page);

test("sets the page's language and direction", () => {
  assert.equal(say("ar", "document.documentElement.dir + document.documentElement.lang"), "rtlar");
  assert.equal(say("en", "document.documentElement.dir + document.documentElement.lang"), "ltren");
  assert.equal(say("tlh", "document.documentElement.lang"), "en");
});

test("fills in values, and keeps names in one piece in Arabic", () => {
  assert.equal(say("en", `t("status.profile", { app: "Safari" })`), "Safari profile");
  assert.equal(say("ar", `t("status.profile", { app: "Safari" })`), "ملف \u2068Safari\u2069");
  // A name is only ever text: what looks like a hole or a pattern in it stays as it is.
  assert.equal(say("en", `t("status.profile", { app: "{app} $& $1" })`), "{app} $& $1 profile");
});

test("picks the plural", () => {
  const ar = (n) => say("ar", `tn("lab.fingers", ${n})`);
  assert.deepEqual([0, 1, 2, 3, 11].map(ar), ["لا أصابع", "إصبع واحد", "إصبعان", "3 أصابع", "11 إصبعًا"]);
  assert.deepEqual([0, 1, 2].map((n) => say("en", `tn("lab.fingers", ${n})`)), ["0 fingers", "1 finger", "2 fingers"]);
});
