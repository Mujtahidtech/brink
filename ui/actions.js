// Custom actions in the panel: the list in Settings, the editor, and export/import.
// Loaded before app.js, which calls in here; nothing runs at load. Names and commands can come
// from an imported file, so they only ever reach the page as text, never as HTML.

const ACTION_TYPES = {
  shortcut: { label: "Shortcut", field: "shortcut" },
  app: { label: "Open app", field: "app" },
  url: { label: "Open address", field: "url" },
  keys: { label: "Key combo", field: "key" },
  shell: { label: "Shell command", field: "command" },
};
const MODS = [["control", "⌃"], ["option", "⌥"], ["shift", "⇧"], ["command", "⌘"]];
const KEY_LABELS = {
  Space: "Space", Enter: "↩", Tab: "⇥", Escape: "Esc", Backspace: "⌫", Delete: "⌦", Home: "↖", End: "↘", PageUp: "⇞", PageDown: "⇟",
  ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]",
  Backslash: "\\", IntlBackslash: "§", Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", Backquote: "`",
};
const NEW_ACTION = "new";

const keyLabel = (key) => KEY_LABELS[key] || key.replace(/^(Key|Digit)/, "");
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
  if (id == null) return CORNER_ACTIONS[value] || "Nothing";
  const a = findAction(s, id);
  if (!a) return "Deleted action";
  return a.type === "shell" && !s.allowShell ? `${a.name} (off)` : a.name;
}

function describeAction(s, a) {
  const what = a.type === "keys" ? comboLabel(a.key, a.mods) : a[ACTION_TYPES[a.type].field];
  return `${ACTION_TYPES[a.type].label}: ${what}${a.type === "shell" && !s.allowShell ? " (off)" : ""}`;
}

function renderActions(s) {
  $("#allow-shell").checked = !!s.allowShell;
  if (s.allowShell) $("#shell-confirm").hidden = true;
  $("#export-btn").disabled = !(s.customActions || []).length && !(s.profiles || []).length;
  // Rebuilt only when something changed, so an open menu isn't pulled away.
  const key = JSON.stringify([s.customActions, s.allowShell]);
  if (renderActions.key === key) return;
  renderActions.key = key;

  const own = s.customActions || [];
  for (const el of $$("select[data-corner]")) {
    const builtIn = Object.entries(CORNER_ACTIONS).map(([value, textContent]) => make("option", { value, textContent }));
    const mine = own.map((a) => make("option", { value: `custom:${a.id}`, textContent: actionName(s, `custom:${a.id}`) }));
    el.replaceChildren(
      make("optgroup", { label: "Built in" }, ...builtIn),
      make("optgroup", { label: "Your actions" }, ...mine, make("option", { value: NEW_ACTION, textContent: "New action…" })),
    );
  }

  $("#action-list").replaceChildren(
    ...own.map((a) => {
      const edit = make("button", { className: "small-btn", textContent: "Edit" });
      edit.setAttribute("aria-label", `Edit ${a.name}`);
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
  $("#editor-title").textContent = action ? "Edit action" : "New action";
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
  $("#record-btn").textContent = recording ? "Press the keys…" : editing?.key ? keyLabel(editing.key) : "Record keys";
  $("#record-btn").classList.toggle("on", recording);
  for (const b of $$("[data-mod]")) {
    const on = !!editing?.mods.includes(b.dataset.mod);
    b.classList.toggle("on", on);
    b.setAttribute("aria-pressed", on);
  }
  fit();
}

function showProblems(problems) {
  for (const p of $$("#view-editor [data-error]")) {
    const found = problems.find((x) => x.field === p.dataset.error);
    p.textContent = found ? found.message : "";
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
    showProblems(Array.isArray(problems) ? problems : [{ field: "name", message: String(problems) }]);
    fit();
  }
}

function resetDelete() {
  clearTimeout(resetDelete.timer);
  delete $("#delete-btn").dataset.sure;
  $("#delete-btn").textContent = "Delete";
}

async function deleteEdited() {
  const btn = $("#delete-btn");
  if (!btn.dataset.sure) {
    const value = `custom:${editing.id}`;
    const everywhere = [state.settings, ...(state.settings.profiles || [])]; // app profiles use it too
    const used = everywhere.flatMap((s) => Object.keys(CORNER_NAMES).filter((k) => s.corners[k] === value));
    btn.dataset.sure = "1";
    btn.textContent = used.length ? `Delete? It's on ${used.length} corner${used.length > 1 ? "s" : ""}` : "Really delete?";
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
  $("#share-title").textContent = exporting ? "Export" : "Import";
  $("#share-hint").textContent = exporting
    ? "Copy this and keep it or share it. It holds your app profiles and everything in your actions, shell commands too."
    : "Paste an export. Shell commands, and addresses that open other apps, are left out until you add them yourself. An app that has a profile here keeps it.";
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
  toast("Copied");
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
      line(`${r.added} action${r.added === 1 ? "" : "s"} and ${r.profiles} app profile${r.profiles === 1 ? "" : "s"} added.`),
      ...r.notes.map((s) => line(`${s}.`)),
      ...r.skipped.map((s) => line(`Skipped ${s}.`)),
      ...(r.held.length ? [line("Left out. These can run commands or make other apps do things. Read each one, and add it only if you trust it:")] : []),
      ...r.held.map(heldAction),
    );
  } catch (message) {
    error.textContent = String(message);
    error.hidden = false;
  }
  fit();
}

/// One action an import left out: all of its text, and a button that adds it.
function heldAction(action) {
  const { label, field } = ACTION_TYPES[action.type];
  const error = make("p", { className: "error", hidden: true });
  const add = make("button", { className: "small-btn", textContent: "Add this action" });
  add.addEventListener("click", async () => {
    try {
      state.settings = (await api.invoke("save_action", { id: null, action })).settings;
      add.disabled = true;
      add.textContent = "Added";
      error.hidden = true;
      render();
    } catch (problems) {
      error.textContent = action.type !== "shell" || state.settings.allowShell ? problems[0]?.message || String(problems) : "Turn on shell commands in Settings first, then add it here.";
      error.hidden = false;
      fit();
    }
  });
  return make("div", { className: "stripped" }, make("b", { textContent: `${action.name} (${label.toLowerCase()})` }), make("pre", { textContent: action[field] }), error, add);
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

function initActions() {
  $("#f-type").replaceChildren(...Object.entries(ACTION_TYPES).map(([value, t]) => make("option", { value, textContent: t.label })));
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
      if (!a.name.trim()) problems.push({ field: "name", message: "Give it a name" });
      if (!a[field].trim()) problems.push({ field, message: "Fill this in" });
      else if (a.type === "url" && !/^[a-z][a-z0-9+.-]*:\S+$/i.test(a.url)) problems.push({ field, message: "Enter a full address, like https://example.com" });
      if (isShell(a) && !s.allowShell) problems.push({ field, message: "Turn on shell commands first" });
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
      try { file = JSON.parse(args.json); } catch { throw "That isn't a Haffa actions export"; }
      const risky = (a) => isShell(a) || (a.type === "url" && !/^(https?|mailto):/i.test(a.url));
      const safe = file.actions.filter((a) => !risky(a));
      for (const { id, ...action } of safe) mockActions("save_action", { id: null, action }, s);
      return { added: safe.length, held: file.actions.filter(risky), skipped: [], profiles: 0, notes: [], settings: s };
    }
  }
  return null;
}
