// Custom actions in the panel: the list in Settings, the editor, and export/import.
// Loaded before app.js, which calls in here; nothing runs at load. Names and commands can come
// from an imported file, so they only ever reach the page as text, never as HTML.

const ACTION_TYPES = {
  shortcut: { field: "shortcut" },
  app: { field: "app" },
  url: { field: "url" },
  keys: { field: "key" },
  shell: { field: "command" },
};
const typeName = (type) => t(`actions.type.${type}`);
const MODS = [["control", "⌃"], ["option", "⌥"], ["shift", "⇧"], ["command", "⌘"]];
const KEY_LABELS = {
  Enter: "↩", Tab: "⇥", Escape: "Esc", Backspace: "⌫", Delete: "⌦", Home: "↖", End: "↘", PageUp: "⇞", PageDown: "⇟",
  ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", IntlBackslash: "§", Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", Backquote: "`",
};
const NEW_ACTION = "new";

const keyLabel = (key) => (key === "Space" ? t("key.space") : KEY_LABELS[key]) || key.replace(/^(Key|Digit)/, "");
const comboLabel = (key, mods) => MODS.filter(([m]) => (mods || []).includes(m)).map(([, sign]) => sign).join("") + (key ? keyLabel(key) : "");

function make(tag, props = {}, ...children) {
  const el = Object.assign(document.createElement(tag), props);
  el.append(...children);
  return el;
}

const customId = (value) => (value.startsWith("custom:") ? +value.slice(7) : null);
const findAction = (s, id) => (s.customActions || []).find((a) => a.id === id);

/// What a corner's value reads as: a built-in's name, or the user's own.
function actionName(s, value) {
  const id = customId(value);
  if (id == null) return builtInName(value);
  const a = findAction(s, id);
  if (!a) return t("actions.deleted");
  return a.type === "shell" && !s.allowShell ? t("actions.disabled", { name: a.name }) : a.name;
}

function describeAction(s, a) {
  const what = a.type === "keys" ? comboLabel(a.key, a.mods) : a[ACTION_TYPES[a.type].field];
  const text = t("actions.describe", { type: typeName(a.type), what });
  return a.type === "shell" && !s.allowShell ? t("actions.disabled", { name: text }) : text;
}

function renderActions(s) {
  $("#allow-shell").checked = !!s.allowShell;
  if (s.allowShell) $("#shell-confirm").hidden = true;
  $("#export-btn").disabled = !(s.customActions || []).length && !(s.profiles || []).length;
  // Rebuilt only when something changed, so an open menu isn't pulled away.
  const key = JSON.stringify([lang, s.customActions, s.allowShell]);
  if (renderActions.key === key) return;
  renderActions.key = key;

  const own = s.customActions || [];
  for (const el of $$("select[data-corner]")) {
    const builtIn = CORNER_ACTIONS.map((value) => make("option", { value, textContent: builtInName(value) }));
    const mine = own.map((a) => make("option", { value: `custom:${a.id}`, textContent: actionName(s, `custom:${a.id}`) }));
    el.replaceChildren(
      make("optgroup", { label: t("actions.group.builtIn") }, ...builtIn),
      make("optgroup", { label: t("actions.group.own") }, ...mine, make("option", { value: NEW_ACTION, textContent: t("actions.group.new") })),
    );
  }

  $("#action-list").replaceChildren(
    ...own.map((a) => {
      const edit = make("button", { className: "small-btn", textContent: t("common.edit") });
      edit.setAttribute("aria-label", t("actions.edit.label", { name: a.name }));
      edit.addEventListener("click", () => openEditor(a));
      return make("div", { className: "item" }, make("div", { className: "txt" }, make("b", { textContent: a.name }), make("span", { className: "cut", textContent: describeAction(s, a) })), edit);
    }),
  );
  $("#no-actions").hidden = own.length > 0;
}

// ---------- editor ----------

let editing = null; // { id, corner, from, key, mods }
let recording = false;
let shortcutNames = null; // null: not known, so nothing to warn about

function openEditor(action, corner = null) {
  editing = { id: action?.id ?? null, corner, from: corner ? "main" : "settings", key: action?.key || "", mods: [...(action?.mods || [])] };
  $("#editor-title").textContent = t(action ? "editor.edit" : "editor.new");
  $("#f-name").value = action?.name || "";
  $("#f-type").value = action?.type || "shortcut";
  for (const f of ["shortcut", "app", "url", "command"]) $(`#f-${f}`).value = action?.[f] || "";
  $('#f-type option[value="shell"]').disabled = !state.settings.allowShell && action?.type !== "shell";
  $("#delete-btn").hidden = !action;
  resetDelete();
  setRecording(false);
  showProblems([]);
  renderEditor();
  showView("editor");
  $("#f-name").focus();
  loadShortcuts();
}

async function loadShortcuts() {
  shortcutNames = await api.invoke("list_shortcuts").catch(() => null);
  $("#shortcut-names").replaceChildren(...(shortcutNames || []).map((value) => make("option", { value })));
  renderEditor();
}

function renderEditor() {
  const type = $("#f-type").value;
  for (const row of $$("[data-for]")) row.hidden = row.dataset.for !== type;
  const name = $("#f-shortcut").value.trim();
  $("#shortcut-warning").hidden = !name || !shortcutNames || shortcutNames.includes(name);
  $("#record-btn").textContent = recording ? t("editor.keys.recording") : editing?.key ? keyLabel(editing.key) : t("editor.keys.record");
  $("#record-btn").classList.toggle("on", recording);
  for (const b of $$("[data-mod]")) {
    const on = !!editing?.mods.includes(b.dataset.mod);
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", on);
  }
  fit();
}

/// What the app says is wrong, in words. It sends a code for each thing.
function problemText(code) {
  const key = `problem.${code}`;
  return t(HAFFA_STRINGS.en[key] ? key : "problem.unknown");
}

function showProblems(problems) {
  for (const p of $$("#view-editor [data-error]")) {
    const found = problems.find((x) => x.field === p.dataset.error);
    p.textContent = found ? problemText(found.code) : "";
    p.hidden = !found;
  }
}

function setRecording(on) {
  recording = on;
  renderEditor();
}

function onRecordKey(e) {
  if (!recording) return;
  e.preventDefault();
  e.stopPropagation();
  if (/^(Meta|Control|Alt|Shift)(Left|Right)$|^(CapsLock|Fn)$/.test(e.code) || !e.code) return; // wait for the key itself
  editing.key = e.code;
  editing.mods = [e.ctrlKey && "control", e.altKey && "option", e.shiftKey && "shift", e.metaKey && "command"].filter(Boolean);
  setRecording(false);
}

async function saveEditor() {
  const type = $("#f-type").value;
  const { field } = ACTION_TYPES[type];
  const action = { name: $("#f-name").value, type };
  if (type === "keys") Object.assign(action, { key: editing.key, mods: editing.mods });
  else action[field] = $(`#f-${field}`).value;
  const { id, corner, from } = editing;
  try {
    const saved = await api.invoke("save_action", { id, action });
    state.settings = saved.settings;
    if (corner) await setCorner(corner, `custom:${saved.id}`);
    closeEditor(from);
  } catch (problems) {
    showProblems(Array.isArray(problems) ? problems : [{ field: "name", code: String(problems) }]);
    fit();
  }
}

function resetDelete() {
  clearTimeout(resetDelete.timer);
  delete $("#delete-btn").dataset.sure;
  $("#delete-btn").textContent = t("common.delete");
}

async function deleteEdited() {
  const btn = $("#delete-btn");
  if (!btn.dataset.sure) {
    const value = `custom:${editing.id}`;
    const everywhere = [state.settings, ...(state.settings.profiles || [])]; // app profiles use it too
    const used = everywhere.flatMap((s) => CORNERS.filter((k) => s.corners[k] === value));
    btn.dataset.sure = "1";
    btn.textContent = used.length ? tn("editor.deleteUsed", used.length) : t("common.reallyDelete");
    resetDelete.timer = setTimeout(resetDelete, 4000);
    return;
  }
  const { id, from } = editing;
  state.settings = await api.invoke("delete_action", { id });
  closeEditor(from);
}

function closeEditor(view) {
  setRecording(false);
  editing = null;
  render();
  showView(view);
}

// ---------- export and import ----------

async function openShare(exporting) {
  $("#share-title").textContent = t(exporting ? "share.export" : "share.import");
  $("#share-hint").textContent = t(exporting ? "share.export.hint" : "share.import.hint");
  const text = $("#share-text");
  text.readOnly = exporting;
  text.value = exporting ? await api.invoke("export_actions") : "";
  $("#copy-btn").hidden = !exporting;
  $("#import-btn").hidden = exporting;
  $("#share-error").hidden = true;
  $("#share-result").replaceChildren();
  showView("share");
  text.focus();
  if (exporting) text.select();
}

async function copyExport() {
  const text = $("#share-text");
  try {
    await navigator.clipboard.writeText(text.value);
  } catch {
    text.select();
    document.execCommand("copy");
  }
  toast(t("share.copied"));
}

async function runImport() {
  const error = $("#share-error");
  error.hidden = true;
  try {
    const r = await api.invoke("import_actions", { json: $("#share-text").value });
    state.settings = r.settings;
    render();
    const line = (textContent) => make("p", { className: "hint", textContent });
    $("#share-result").replaceChildren(
      line(`${tn("share.addedActions", r.added)} ${tn("share.addedProfiles", r.profiles)}`),
      ...r.notes.map((n) => line(t(`share.cornerOff.${n.corner}`, { name: n.name }))),
      ...r.skipped.map((x) => line(t("share.skipped", { name: x.name ?? t(`share.unnamed.${x.kind}`, { n: x.number }), why: problemText(x.code) }))),
      ...(r.held.length ? [line(t("share.held"))] : []),
      ...r.held.map(heldAction),
    );
  } catch (code) {
    error.textContent = problemText(String(code));
    error.hidden = false;
  }
  fit();
}

/// One action an import left out: all of its text, and a button that adds it.
function heldAction(action) {
  const { field } = ACTION_TYPES[action.type];
  const error = make("p", { className: "error", hidden: true });
  const add = make("button", { className: "small-btn", textContent: t("share.held.add") });
  add.addEventListener("click", async () => {
    try {
      state.settings = (await api.invoke("save_action", { id: null, action })).settings;
      add.disabled = true;
      add.textContent = t("share.held.added");
      error.hidden = true;
      render();
    } catch (problems) {
      error.textContent = action.type !== "shell" || state.settings.allowShell ? problemText(problems[0]?.code) : t("share.held.shellOff");
      error.hidden = false;
      fit();
    }
  });
  return make("div", { className: "stripped" }, make("b", { textContent: t("share.held.action", { name: action.name, type: typeName(action.type) }) }), make("pre", { textContent: action[field] }), error, add);
}

// ---------- wiring ----------

/// Buttons with a data-action that app.js doesn't handle itself.
function onActionButton(name) {
  switch (name) {
    case "action-new": return openEditor(null);
    case "action-save": return saveEditor();
    case "action-delete": return deleteEdited();
    case "action-cancel": return closeEditor(editing?.from || "settings");
    case "action-record": return setRecording(!recording);
    case "actions-export": return openShare(true);
    case "actions-import": return openShare(false);
    case "share-copy": return copyExport();
    case "share-import": return runImport();
    case "share-back": return showView("settings");
    case "shell-on": return patch({ allowShell: true });
    case "shell-cancel": return ($("#shell-confirm").hidden = true), fit();
  }
}

function relabelActions() {
  const type = $("#f-type").value;
  $("#f-type").replaceChildren(...Object.keys(ACTION_TYPES).map((value) => make("option", { value, textContent: typeName(value) })));
  if (type) $("#f-type").value = type;
}

function initActions() {
  $("#f-type").addEventListener("change", () => (setRecording(false), showProblems([])));
  $("#f-shortcut").addEventListener("input", renderEditor);
  // Physical key names ("KeyK") match what the app presses, whatever the keyboard layout.
  document.addEventListener("keydown", onRecordKey, true);
  window.addEventListener("blur", () => recording && setRecording(false));
  for (const b of $$("[data-mod]")) {
    b.addEventListener("click", () => {
      const m = b.dataset.mod;
      editing.mods = editing.mods.includes(m) ? editing.mods.filter((x) => x !== m) : [...editing.mods, m];
      renderEditor();
    });
  }
  // Turning shell commands on takes a second, informed click. Turning them off doesn't.
  $("#allow-shell").addEventListener("change", (e) => {
    if (!e.target.checked) return patch({ allowShell: false });
    e.target.checked = false;
    $("#shell-confirm").hidden = false;
    fit();
  });
}

// ---------- preview in a plain browser ----------

/// Stands in for the app's commands. The real checks are in src-tauri/src/custom.rs.
function mockActions(cmd, args, s) {
  const isShell = (a) => a.type === "shell";
  switch (cmd) {
    case "list_shortcuts": return ["Start Focus", "Morning"];
    case "export_actions": return JSON.stringify({ haffaActions: 2, actions: s.customActions, profiles: s.profiles }, null, 2);
    case "save_action": {
      const a = args.action, { field } = ACTION_TYPES[a.type], problems = [];
      if (!a.name.trim()) problems.push({ field: "name", code: "nameEmpty" });
      if (!a[field].trim()) problems.push({ field, code: { shortcut: "shortcutEmpty", app: "appEmpty", url: "urlInvalid", key: "keyEmpty", command: "commandEmpty" }[field] });
      else if (a.type === "url" && !/^[a-z][a-z0-9+.-]*:\S+$/i.test(a.url)) problems.push({ field, code: "urlInvalid" });
      if (isShell(a) && !s.allowShell) problems.push({ field, code: "shellOff" });
      if (problems.length) throw problems;
      const id = args.id ?? Math.max(0, ...s.customActions.map((x) => x.id)) + 1;
      s.customActions = args.id == null ? [...s.customActions, { id, ...a }] : s.customActions.map((x) => (x.id === id ? { id, ...a } : x));
      return { id, settings: s };
    }
    case "delete_action":
      s.customActions = s.customActions.filter((a) => a.id !== args.id);
      for (const { corners } of [s, ...s.profiles]) for (const k in corners) if (corners[k] === `custom:${args.id}`) corners[k] = "off";
      return s;
    case "import_actions": {
      let file;
      try { file = JSON.parse(args.json); } catch { throw "importInvalid"; }
      const risky = (a) => isShell(a) || (a.type === "url" && !/^(https?|mailto):/i.test(a.url));
      const safe = file.actions.filter((a) => !risky(a));
      for (const { id, ...action } of safe) mockActions("save_action", { id: null, action }, s);
      return { added: safe.length, held: file.actions.filter(risky), skipped: [], profiles: 0, notes: [], settings: s };
    }
  }
  return null;
}
