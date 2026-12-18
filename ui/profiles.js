// Per-app profiles in the panel: the list in Settings and the editor. Loaded before app.js;
// nothing runs at load. App names only ever reach the page as text, never as HTML.

const PROFILE_GESTURES = { mediaStrip: "tile.media", topStrip: "tile.keyLight", windowGestures: "windows.top", dockGestures: "windows.dock" };
const SAME = "same"; // follows the settings used everywhere else

let editingProfile = null; // { id: the profile's bundle ID, or null for a new one, name }
let knownApps = [];

function describeProfile(s, p) {
  if (!p.enabled) return t("profiles.gesturesOff");
  const corners = CORNERS.filter((k) => p.corners[k] != null).map((k) => t("corner.assigned", { corner: cornerName(k), action: actionName(s, p.corners[k]) }));
  const gestures = Object.keys(PROFILE_GESTURES).filter((k) => p[k] != null).map((k) => t(p[k] ? "profiles.gestureOn" : "profiles.gestureOff", { gesture: t(PROFILE_GESTURES[k]) }));
  return [...corners, ...gestures].join(t("profiles.separator")) || t("profiles.sameEverywhere");
}

function renderProfiles(s) {
  const all = s.profiles || [];
  const inForce = state.profile?.bundleId;
  $("#profile-list").replaceChildren(
    ...all.map((p) => {
      const edit = make("button", { className: "small-btn", textContent: t("common.edit") });
      edit.setAttribute("aria-label", t("profiles.edit.label", { app: p.name }));
      edit.addEventListener("click", () => openProfile(p));
      const name = make("b", { className: "cut", textContent: p.name });
      if (p.bundleId === inForce) name.append(make("em", { className: "tag", textContent: t("profiles.inUse") }));
      return make("div", { className: "item" }, make("div", { className: "txt" }, name, make("span", { className: "cut", textContent: describeProfile(s, p) })), edit);
    }),
  );
  $("#no-profiles").hidden = all.length > 0;
}

// ---------- editor ----------

function option(value, textContent) {
  return make("option", { value, textContent });
}

function openProfile(p = null) {
  const s = state.settings;
  editingProfile = { id: p?.bundleId ?? null, name: p?.name || "" };
  $("#profile-title").textContent = p ? p.name : t("profiles.new");
  $("#p-bundle").value = p?.bundleId || "";
  $("#p-enabled").checked = p ? p.enabled : true;
  for (const el of $$("select[data-pcorner]")) {
    const k = el.dataset.pcorner;
    el.replaceChildren(
      option(SAME, t("profiles.same", { value: actionName(s, cornerAt(s, k)) })),
      make("optgroup", { label: t("actions.group.builtIn") }, ...CORNER_ACTIONS.map((v) => option(v, builtInName(v)))),
      make("optgroup", { label: t("actions.group.own") }, ...(s.customActions || []).map((a) => option(`custom:${a.id}`, actionName(s, `custom:${a.id}`)))),
    );
    const value = p?.corners[k] ?? SAME;
    if (![...el.options].some((o) => o.value === value)) el.append(option(value, actionName(s, value)));
    el.value = value;
  }
  for (const el of $$("select[data-pgesture]")) {
    const k = el.dataset.pgesture;
    el.replaceChildren(option(SAME, t("profiles.same", { value: t(s[k] ? "common.on" : "common.off") })), option("true", t("common.on")), option("false", t("common.off")));
    el.value = p?.[k] == null ? SAME : String(p[k]);
  }
  $("#profile-delete").hidden = !p;
  resetProfileDelete();
  showProfileProblems([]);
  renderApps();
  renderProfileEditor();
  showView("profile");
  loadApps();
}

async function loadApps() {
  knownApps = await api.invoke("list_apps").catch(() => []);
  renderApps();
}

/// The picker. Apps that have a profile already are left out, except the one being edited.
function renderApps() {
  const taken = new Set((state.settings.profiles || []).map((p) => p.bundleId.toLowerCase()));
  if (editingProfile?.id) taken.delete(editingProfile.id.toLowerCase());
  const free = knownApps.filter((a) => !taken.has(a.bundleId.toLowerCase()));
  const group = (label, running) => make("optgroup", { label }, ...free.filter((a) => a.running === running).map((a) => option(a.bundleId, a.name)));
  $("#p-app").replaceChildren(option("", t("profiles.app.other")), group(t("profiles.app.running"), true), group(t("profiles.app.installed"), false));
  matchApp();
}

const appFor = (id) => knownApps.find((a) => a.bundleId.toLowerCase() === id.trim().toLowerCase());

function matchApp() {
  $("#p-app").value = appFor($("#p-bundle").value)?.bundleId || "";
  if ($("#p-app").selectedIndex < 0) $("#p-app").value = "";
}

function renderProfileEditor() {
  $("#p-details").hidden = !$("#p-enabled").checked;
  fit();
}

function showProfileProblems(problems) {
  // The panel has one field for both: the name comes from the app.
  $("#p-error").textContent = problems.length ? problemText(problems[0].code) : "";
  $("#p-error").hidden = !problems.length;
}

async function saveProfile() {
  const bundleId = $("#p-bundle").value;
  const unchanged = editingProfile.id && bundleId.trim().toLowerCase() === editingProfile.id.toLowerCase();
  const profile = { bundleId, name: appFor(bundleId)?.name.slice(0, 60) || (unchanged ? editingProfile.name : ""), enabled: $("#p-enabled").checked, corners: {} };
  for (const el of $$("select[data-pcorner]")) profile.corners[el.dataset.pcorner] = el.value === SAME ? null : el.value;
  for (const el of $$("select[data-pgesture]")) profile[el.dataset.pgesture] = el.value === SAME ? null : el.value === "true";
  try {
    state.settings = await api.invoke("save_profile", { editing: editingProfile.id, profile });
    closeProfile();
  } catch (problems) {
    showProfileProblems(Array.isArray(problems) ? problems : [{ code: String(problems) }]);
    fit();
  }
}

function resetProfileDelete() {
  clearTimeout(resetProfileDelete.timer);
  delete $("#profile-delete").dataset.sure;
  $("#profile-delete").textContent = t("common.delete");
}

async function deleteProfile() {
  const btn = $("#profile-delete");
  if (!btn.dataset.sure) {
    btn.dataset.sure = "1";
    btn.textContent = t("common.reallyDelete");
    resetProfileDelete.timer = setTimeout(resetProfileDelete, 4000);
    return;
  }
  state.settings = await api.invoke("delete_profile", { bundleId: editingProfile.id });
  closeProfile();
}

function closeProfile() {
  editingProfile = null;
  render();
  showView("settings");
}

function initProfiles() {
  $("#p-app").addEventListener("change", (e) => {
    $("#p-bundle").value = e.target.value;
    showProfileProblems([]);
    if (!e.target.value) $("#p-bundle").focus();
  });
  $("#p-bundle").addEventListener("input", () => (matchApp(), showProfileProblems([])));
  $("#p-enabled").addEventListener("change", renderProfileEditor);
  // Haffa says when another profile comes into force. No restart, no polling.
  api.listen("haffa://profile", (p) => {
    if (!state) return;
    state.profile = p;
    renderStatus();
    renderProfiles(state.settings);
  });
}

// ---------- preview in a plain browser ----------

/// Stands in for the app's commands. The real checks are in src-tauri/src/profiles.rs.
function mockProfiles(cmd, args, s) {
  const is = (id) => (p) => p.bundleId.toLowerCase() === id.trim().toLowerCase();
  switch (cmd) {
    case "list_apps":
      return [["com.apple.Safari", "Safari", true], ["com.apple.dt.Xcode", "Xcode", true], ["com.apple.FinalCut", "Final Cut Pro", false], ["com.apple.Notes", "Notes", false]]
        .map(([bundleId, name, running]) => ({ bundleId, name, running }));
    case "save_profile": {
      const p = { ...args.profile, bundleId: args.profile.bundleId.trim() };
      p.name ||= p.bundleId;
      if (!/^[\w.-]+$/.test(p.bundleId)) throw [{ field: "bundleId", code: p.bundleId ? "bundleInvalid" : "bundleEmpty" }];
      const at = args.editing ? s.profiles.findIndex(is(args.editing)) : -1;
      if (s.profiles.some((x, i) => i !== at && is(p.bundleId)(x))) throw [{ field: "bundleId", code: "profileExists" }];
      s.profiles = at < 0 ? [...s.profiles, p] : s.profiles.map((x, i) => (i === at ? p : x));
      return s;
    }
    case "delete_profile":
      s.profiles = s.profiles.filter((p) => !is(args.bundleId)(p));
      return s;
  }
  return undefined;
}
