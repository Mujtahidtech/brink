// Gesture lab: the trackpad as the gesture engine sees it, live. Off until switched on here, off
// again when this view or the panel closes. Haffa sends what to draw while it is on; nothing is
// saved, and the few lines under the picture are gone when it goes off.

const PHASES = { idle: "Ready", candidate: "Deciding", sliding: "Sliding", lost: "Finger lost", spent: "Ignored" };
const PHASE_HELP = {
  idle: "No finger down.",
  candidate: "A finger is in a zone. It could become a slide, a swipe or a tap.",
  sliding: "The slide follows this finger.",
  lost: "The finger vanished mid-slide. Waiting a moment for it to come back.",
  spent: "Done, or not a gesture. Waiting for every finger to lift.",
};
const ZONE_NAMES = { left: "left edge", right: "right edge", top: "top edge", bottom: "bottom edge", topLeft: "top left corner", topRight: "top right corner", bottomLeft: "bottom left corner", bottomRight: "bottom right corner" };
// The drawing's size in SVG units, about a MacBook trackpad's shape.
const PAD = { w: 296, h: 186 };
const LAB_LINES = 6;

let labOn = false;

/// Where a point of the trackpad (0..1 from the bottom-left) goes in the drawing.
const padX = (x) => +(x * PAD.w).toFixed(1);
const padY = (y) => +((1 - y) * PAD.h).toFixed(1);

function svg(tag, attrs, text) {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  if (text) el.textContent = text;
  return el;
}

const zoneName = (shot) => [shot.corner, shot.zone].filter((z, i, all) => z && all.indexOf(z) === i).map((z) => ZONE_NAMES[z]).join(" or ");

async function setLab(on) {
  labOn = on;
  const shot = await api.invoke("set_lab", { on }).catch(() => null);
  if (labOn !== on) return; // switched again meanwhile
  labOn = !!shot;
  renderLab();
  if (shot) drawLab(shot);
}

/// The view switched on (empty) or off.
function renderLab() {
  $("#lab-on").checked = labOn;
  $("#lab-live").hidden = !labOn;
  $("#lab-off").hidden = labOn;
  $("#lab-zones").replaceChildren();
  $("#lab-touches").replaceChildren();
  $("#lab-log").replaceChildren();
  drawLab.zones = "";
  fit();
}

function drawLab(shot) {
  if (!labOn) return;
  const zones = JSON.stringify(shot.zones);
  if (drawLab.zones !== zones) {
    drawLab.zones = zones;
    // The first zone that holds a point wins, so it is drawn last, on top.
    $("#lab-zones").replaceChildren(
      ...[...shot.zones].reverse().map((z) => svg("rect", { "data-zone": z.zone, x: padX(z.x0), y: padY(z.y1), width: padX(z.x1 - z.x0), height: +((z.y1 - z.y0) * PAD.h).toFixed(1), rx: 4 })),
    );
  }
  for (const r of $$("#lab-zones rect")) r.classList.toggle("on", r.dataset.zone === shot.zone || r.dataset.zone === shot.corner);
  $("#lab-touches").replaceChildren(...shot.touches.map((t) => svg("circle", { cx: padX(t.x), cy: padY(t.y), r: 9 })));
  for (const el of $$("#lab-phases [data-phase]")) el.classList.toggle("on", el.dataset.phase === shot.phase);
  const n = shot.touches.length;
  $("#lab-fingers").textContent = n === 1 ? `1 finger at ${Math.round(shot.touches[0].x * 100)}%, ${Math.round(shot.touches[0].y * 100)}%` : `${n} fingers`;
  $("#lab-help").textContent = shot.zones.length ? PHASE_HELP[shot.phase] : "Gestures are off right now: Haffa is paused, or off in this app.";
  if (shot.from) labLine(`${PHASES[shot.from]} → ${PHASES[shot.phase]}${shot.zone ? ` (${zoneName(shot)})` : ""}`);
}

function labLine(textContent) {
  if (!labOn) return;
  const log = $("#lab-log");
  log.prepend(make("li", { textContent }));
  while (log.children.length > LAB_LINES) log.lastChild.remove();
}

function initLab() {
  $("#lab-phases").replaceChildren(
    ...Object.entries(PHASES).map(([phase, textContent]) => {
      const el = make("span", { textContent });
      el.dataset.phase = phase;
      return el;
    }),
  );
  $("#lab-on").addEventListener("change", (e) => setLab(e.target.checked));
  api.listen("haffa://lab", drawLab);
  api.listen("haffa://corner", (k) => labLine(`Double-tap: ${ZONE_NAMES[k]}`));
  // Haffa switches the lab off itself when the panel closes.
  api.listen("haffa://visible", (v) => {
    if (!v && labOn) (labOn = false), renderLab();
  });
}

/// In a plain browser: the zones of the default settings, no fingers.
function mockLab(on) {
  if (!on) return null;
  const z = (zone, x0, y0, x1, y1) => ({ zone, x0, y0, x1, y1 });
  return {
    touches: [], phase: "idle", zone: null, corner: null, from: null,
    zones: [z("topRight", 0.88, 0.8, 1, 1), z("left", 0, 0, 0.12, 1), z("right", 0.88, 0, 1, 1), z("bottom", 0.12, 0, 0.88, 0.1), z("top", 0.12, 0.9, 0.88, 1)],
  };
}
