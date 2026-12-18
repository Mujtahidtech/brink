// Haffa's languages. Loaded after the string files and before everything else; every page uses it.
// Haffa itself decides which language applies (see src-tauri/src/lang.rs) and says so at start
// and whenever it changes.
const RTL = ["ar"];
const FSI = "\u2068", PDI = "\u2069"; // keeps a name in another script from reordering the sentence

let lang = "en";

const isRtl = () => RTL.includes(lang);

/// The words for `key`, with each {name} filled in from `vars`.
function t(key, vars = {}) {
  const text = HAFFA_STRINGS[lang][key] ?? HAFFA_STRINGS.en[key];
  if (text == null) {
    console.error(`haffa: no words for ${key}`);
    return key;
  }
  return text.replace(/\{(\w+)\}/g, (_, name) => {
    const v = vars[name];
    return typeof v === "string" && isRtl() ? FSI + v + PDI : String(v);
  });
}

/// `key` in the plural form the language uses for `n`.
const tn = (key, n) => t(`${key}.${new Intl.PluralRules(lang).select(n)}`, { n });

const I18N_ATTRS = ["title", "aria-label"];

/// Fills in every element marked data-i18n (its text), data-i18n-title and data-i18n-aria-label.
function localize() {
  for (const el of document.querySelectorAll("[data-i18n]")) el.textContent = t(el.dataset.i18n);
  for (const attr of I18N_ATTRS) {
    for (const el of document.querySelectorAll(`[data-i18n-${attr}]`)) el.setAttribute(attr, t(el.getAttribute(`data-i18n-${attr}`)));
  }
}

/// Switches the page to a language: its words, and the direction they run in.
function setLanguage(next) {
  lang = HAFFA_STRINGS[next] ? next : "en";
  document.documentElement.lang = lang;
  document.documentElement.dir = isRtl() ? "rtl" : "ltr";
  localize();
}

/// For the pages that only show a word or two (the window preview and the level HUD).
async function followLanguage(changed) {
  const app = window.__TAURI__;
  const apply = (next) => (setLanguage(next), changed?.());
  apply(new URLSearchParams(location.search).get("lang") || "en");
  if (!app) return;
  await app.event.listen("haffa://language", (e) => apply(e.payload));
  apply(await app.core.invoke("get_language"));
}
