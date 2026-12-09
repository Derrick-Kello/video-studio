const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const dialog = window.__TAURI__.dialog;
const opener = window.__TAURI__.opener;

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const el = (tag, props = {}, ...kids) => {
  const n = Object.assign(document.createElement(tag), props);
  n.append(...kids);
  return n;
};

const store = {
  get: (k, d) => { try { return JSON.parse(localStorage.getItem(k)) ?? d; } catch { return d; } },
  set: (k, v) => localStorage.setItem(k, JSON.stringify(v)),
};

let info = null;
let media = [];
let current = null; // path of the clip shown in the library
const selected = new Set();

// ---------- motion ----------
const EASE_OUT = "cubic-bezier(0.23, 1, 0.32, 1)";
const EASE_IN_OUT = "cubic-bezier(0.77, 0, 0.175, 1)";
const calm = matchMedia("(prefers-reduced-motion: reduce)");
let keyboardLast = false; // keyboard-driven changes never animate
let lastPressed = null; // the button the pointer pressed last, for the busy sweep
addEventListener("keydown", () => (keyboardLast = true), true);
addEventListener("pointerdown", (e) => { keyboardLast = false; lastPressed = e.target.closest?.("button"); }, true);
const motion = (node, frames, opts) => (calm.matches || keyboardLast || !node?.animate ? null : node.animate(frames, opts));
// 4. Text that changes in place blurs through instead of snapping.
const morph = (node) => motion(node, [{ opacity: 0.35, filter: "blur(4px)", transform: "translateY(2px)" }, { opacity: 1, filter: "blur(0)", transform: "none" }], { duration: 260, easing: EASE_OUT });
// Replays a CSS entrance class on a container.
const replay = (node, cls) => { node.classList.remove(cls); void node.offsetWidth; node.classList.add(cls); };

addEventListener("pointerdown", () => document.documentElement.classList.add("pointer"), true);
addEventListener("keydown", () => document.documentElement.classList.remove("pointer"), true);

const appearance = localStorage.getItem("appearance") || "system";
$$("input[name=appearance]").forEach((r) => {
  r.checked = r.value === appearance;
  r.onchange = () => applyAppearance(r.value);
});

// ---------- log and busy state ----------
const logEl = $("#log");
// 1. The loading screen follows the job through its stages, using what the agent reports.
const making = (() => {
  const stages = ["Planning the video", "Choosing skills", "Building the scenes", "Rendering frames", "Finishing up"];
  let stage = -1, active = false;
  const set = (i, detail) => {
    if (!active) return;
    if (i > stage) {
      stage = i;
      $("#making-stage").textContent = stages[i];
      morph($("#making-stage"));
      $$("#making-steps li").forEach((li, n) => { li.classList.toggle("is-done", n < i); li.classList.toggle("is-now", n === i); });
    }
    if (detail) { $("#making-detail").textContent = detail; morph($("#making-detail")); }
  };
  const short = (t, n = 90) => (t.length > n ? t.slice(0, n - 1) + "..." : t);
  return {
    start(title = "") {
      active = true; stage = -1;
      $("#making").hidden = false;
      if (/^Rendering/.test(title)) set(3, "Rendering the frames of src/Generated.tsx");
      else set(0, "Reading your idea");
    },
    stop() { active = false; $("#making").hidden = true; },
    feed(line) {
      if (!active) return;
      let m;
      if (/^attached /.test(line)) set(0, "Studying the files you attached");
      else if (/^episode \d+ of /.test(line)) set(0, "Reading the series bible and earlier episodes");
      else if ((m = line.match(/^skill: (\S+)/))) set(1, `Using the ${m[1]} skill`);
      else if ((m = line.match(/^write: (.+)/))) set(2, "Writing " + m[1].split("/").pop());
      else if (/^\$ .*(remotion (render|still)|hyperframes|ffmpeg)/.test(line)) set(3, "Rendering the frames");
      else if (/^fitting /.test(line)) set(4, "Fitting it for vertical platforms");
      else if (/for the thumbnail/.test(line)) set(4, "Making the thumbnail");
      else if (/^agent finished/.test(line)) set(4, line.replace(/^agent /, "Agent "));
      else if ((m = line.match(/^agent: (.+)/s))) set(stage, short(m[1].split("\n")[0]));
    },
  };
})();

// The research tracker: real agent activity lights the steps up in order.
const planTrack = (() => {
  let step = -1, active = false;
  const short = (t, n = 110) => (t.length > n ? t.slice(0, n - 1) + "..." : t);
  const set = (i, detail) => {
    if (!active) return;
    if (i > step) {
      step = i;
      $$("#plan-steps li").forEach((li, n) => { li.classList.toggle("is-done", n < i); li.classList.toggle("is-now", n === i); });
    }
    if (detail) {
      $("#plan-now").textContent = detail;
      morph($("#plan-now"));
      const w = $("#chat-log .working .working-detail");
      if (w) { w.textContent = detail; morph(w); }
    }
  };
  return {
    start() { active = true; step = -1; $("#chat-plan-pane").classList.add("is-researching"); set(0, "Reading your request"); },
    stop(ok) {
      active = false;
      $("#chat-plan-pane").classList.remove("is-researching");
      $$("#plan-steps li").forEach((li) => { li.classList.toggle("is-done", ok); li.classList.remove("is-now"); });
      $("#plan-now").textContent = "";
    },
    feed(line) {
      if (!active) return;
      let m;
      if (/^\$ .*%\(license\)s/.test(line)) set(2, "Checking which videos are free to reuse");
      else if (/^\$ .*yt-dlp.*search_query|^skill: (search-youtube|yt-viral)/.test(line)) set(0, "Searching YouTube for what already works");
      else if (/^\$ .*yt-dlp.* -o |^\$ .*(ffmpeg|ffprobe)|^skill: (extract-frames|reverse-any-video|style-sampling)/.test(line)) set(1, "Studying the reference videos");
      else if (/^write: .*plan-\d+\.md/.test(line)) set(3, "Writing the plan");
      else if ((m = line.match(/^skill: (\S+)/))) set(step, `Using the ${m[1]} skill`);
      else if ((m = line.match(/^agent: (.+)/s))) set(step, short(m[1].split("\n")[0]));
    },
  };
})();

// Each line gets a kind from its prefix so skills, commands, agent messages and errors read apart.
const lineKind = (l) =>
  l.startsWith("skill: ") || l.startsWith("skills used:") || / skills on offer: /.test(l) ? "skill"
  : l.startsWith("$ ") ? "cmd"
  : l.startsWith("agent: ") ? "agent"
  : l.startsWith("write: ") ? "write"
  : /^(Error|agent error|.*failed)/i.test(l) ? "err"
  : /^(agent started|agent finished|episode \d)/.test(l) ? "step" : "";
function log(line) {
  making.feed(line);
  planTrack.feed(line);
  const atBottom = logEl.scrollHeight - logEl.scrollTop - logEl.clientHeight < 40;
  logEl.append(el("span", { className: "ln " + lineKind(line), textContent: line + "\n" }));
  while (logEl.childElementCount > 4000) logEl.firstElementChild.remove();
  if (atBottom) logEl.scrollTop = logEl.scrollHeight;
}
listen("log", (e) => log(e.payload));
$("#log-clear").onclick = () => logEl.replaceChildren();
$("#log-expand").onclick = (e) => {
  const tall = $("#log-panel").classList.toggle("is-tall");
  if (tall && $("#log-panel").classList.contains("is-collapsed")) $("#log-toggle").click();
  e.target.textContent = tall ? "Shrink" : "Expand";
};
$("#log-toggle").onclick = (e) => {
  const collapsed = $("#log-panel").classList.toggle("is-collapsed");
  e.target.textContent = collapsed ? "Show" : "Hide";
};

// The status island shows whatever is running; it glows only while a job is live.
const island = $("#island");
let clock = null;
function bill(title, state, mode = "", glow = false) {
  const before = $("#island-title-text").textContent + "|" + $("#busy").textContent;
  if (title) $("#island-title-text").textContent = title;
  $("#busy").textContent = state;
  if (before !== $("#island-title-text").textContent + "|" + state) morph($(".island-text"));
  for (const m of ["live", "done", "failed"]) island.classList.toggle("is-" + m, mode === m);
  island.classList.toggle("is-glow", mode === "live" && glow);
  $(".content").classList.toggle("is-making", mode === "live" && glow);
  clearInterval(clock);
  $("#island-time").textContent = "";
  if (mode === "live") {
    const start = Date.now();
    const tick = () => {
      const s = Math.floor((Date.now() - start) / 1000);
      $("#island-time").textContent = `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
    };
    tick();
    clock = setInterval(tick, 1000);
  }
}

async function task(label, fn, title = label, glow = false) {
  const pressed = lastPressed?.matches("[data-busy]") ? lastPressed : null;
  $$("[data-busy]").forEach((b) => (b.disabled = true));
  pressed?.setAttribute("aria-busy", "true");
  if (glow) making.start(title);
  bill(title, label + "...", "live", glow);
  if ($("#log-panel").classList.contains("is-collapsed")) $("#log-toggle").click();
  $("#create-screen").classList.toggle("is-generating", glow);
  try {
    const result = await fn();
    bill(null, "Finished", "done");
    return result;
  } catch (err) {
    log("Error: " + err);
    bill(null, String(err).slice(0, 160), "failed");
    throw err;
  } finally {
    $$("[data-busy]").forEach((b) => (b.disabled = false));
    pressed?.removeAttribute("aria-busy");
    if (glow) making.stop();
    $("#create-screen").classList.remove("is-generating");
  }
}
const quiet = (p) => p.catch(() => {});

// ---------- navigation ----------
// 6. One selection pill glides to the active page.
function movePill() {
  const tab = $(".tab.is-active");
  if (tab) $("#tab-pill").style.transform = `translateY(${tab.offsetTop}px)`;
}
requestAnimationFrame(() => { movePill(); requestAnimationFrame(() => $("#tab-pill").classList.remove("no-motion")); });

function show(view) {
  $$(".tab").forEach((t) => t.classList.toggle("is-active", t.dataset.view === view));
  movePill();
  $$(".view").forEach((v) => v.classList.toggle("is-active", v.id === "view-" + view));
  if (view === "library" || view === "publish" || view === "edit" || view === "chat") refreshMedia();
  if (view === "edit") renderTimeline();
  if (view === "chat") renderChat();
  if (view === "series") loadSeries();
}
$$(".tab").forEach((t) => (t.onclick = () => show(t.dataset.view)));

// ---------- providers: agents and local models already on this Mac ----------
function fillProviderSelect() {
  const sel = $("#provider");
  const prev = sel.value || store.get("lastProvider", "");
  sel.replaceChildren();
  const agents = el("optgroup", { label: "Agents on this machine" });
  for (const c of info.clis) {
    agents.append(el("option", { value: "cli:" + c.id, disabled: !c.path, textContent: c.path ? c.name : `${c.name} (not found)` }));
  }
  sel.append(agents);
  fillAccounts();
  if (info.ollama.length) {
    const local = el("optgroup", { label: "Local models (Ollama)" });
    for (const m of info.ollama) local.append(el("option", { value: "ollama:" + m, textContent: m }));
    sel.append(local);
  }
  const firstOk = [...sel.options].find((o) => !o.disabled);
  sel.value = [...sel.options].some((o) => o.value === prev && !o.disabled) ? prev : firstOk?.value ?? "";
  onProviderChange();
}

// Two agent slots share one model and account picker: the video agent and the thumbnail agent.
// Each remembers its own model per agent and its own Claude account.
const slots = {
  video: { list: "#cli-model-list", input: "#cli-model", account: "#account", accountRow: "#account-row", modelKey: "model:", accountKey: "claudeAccount", select: "#provider" },
  thumb: { list: "#thumb-model-list", input: "#thumb-model", account: "#thumb-account", accountRow: "#thumb-account-row", modelKey: "thumbModel:", accountKey: "thumbAccount", select: "#thumb-by" },
};
const slotAgent = (slot) => { const v = $(slots[slot].select).value; return v.startsWith("cli:") ? v.slice(4) : null; };

// Model lists per agent (Claude aliases, everything `opencode models` knows), fetched once each.
const modelCache = {};
async function loadModels(slot, id) {
  const cfg = slots[slot], list = $(cfg.list), input = $(cfg.input);
  const models = (modelCache[id] ??= await invoke("agent_models", { id }).catch(() => []));
  if (slotAgent(slot) !== id) return; // the user switched agents while this loaded
  list.hidden = !models.length;
  input.hidden = !!models.length;
  input.value = store.get(cfg.modelKey + id, "");
  if (!models.length) return;
  const groups = {};
  for (const m of models) (groups[m.includes("/") ? m.split("/")[0] : ""] ??= []).push(m);
  const option = (m, prefix) => el("option", { value: m, textContent: prefix ? m.slice(prefix.length + 1) : m });
  list.replaceChildren(el("option", { value: "", textContent: "Agent default" }),
    ...Object.entries(groups).map(([p, ms]) => p ? el("optgroup", { label: p }, ...ms.map((m) => option(m, p))) : ms.map((m) => option(m))).flat());
  list.value = models.includes(input.value) ? input.value : "";
}
const modelValue = (slot) => ($(slots[slot].list).hidden ? $(slots[slot].input).value.trim() : $(slots[slot].list).value);
for (const slot of Object.keys(slots)) {
  const save = () => { const id = slotAgent(slot); if (id) store.set(slots[slot].modelKey + id, modelValue(slot)); };
  $(slots[slot].list).onchange = save;
  $(slots[slot].input).onchange = save;
  $(slots[slot].account).onchange = () => store.set(slots[slot].accountKey, $(slots[slot].account).value);
}

function fillAccounts() {
  const accounts = info.claudeAccounts || [];
  for (const cfg of Object.values(slots)) {
    $(cfg.account).replaceChildren(...accounts.map((a) => el("option", { value: a.dir || "", textContent: a.email ? `${a.name} · ${a.email}` : a.name })));
    const saved = store.get(cfg.accountKey, "");
    if (accounts.some((a) => (a.dir || "") === saved)) $(cfg.account).value = saved;
  }
}
const showAccount = (slot) => { $(slots[slot].accountRow).hidden = slotAgent(slot) !== "claude" || (info.claudeAccounts || []).length < 2; };

function onProviderChange() {
  const v = $("#provider").value;
  store.set("lastProvider", v);
  const isCli = v.startsWith("cli:");
  $("#cli-model-row").hidden = !isCli;
  showAccount("video");
  if (isCli) loadModels("video", v.slice(4));
  $("#provider-note").textContent = !v
    ? "No AI tool found. Install and sign in to Claude Code, OpenCode, Codex, Gemini CLI, Cursor CLI or Qwen Code, or run Ollama, then restart."
    : isCli
      ? "Describe the look you want. The agent reads every installed skill, picks and combines the ones that fit, and renders the MP4."
      : "Local models write one Remotion scene, which the studio renders. Use a coding agent for skills like HyperFrames or Onetake.";
}
$("#provider").onchange = onProviderChange;

function providerPayload() {
  const [kind, ...rest] = $("#provider").value.split(":");
  const id = rest.join(":");
  if (kind === "cli") return { kind: "cli", id, model: modelValue("video") || null, account: id === "claude" ? $("#account").value || null : null };
  return { kind: "ollama", model: id };
}

// ---------- create ----------
function showVideo(video, empty, path, reveal = false) {
  video.src = convertFileSrc(path) + "?t=" + Date.now();
  video.hidden = false;
  empty.hidden = true;
  if (reveal && !calm.matches) replay(video, "reveal"); // 2. a new render sharpens in
}
// ---------- platforms: one generation, fitted to every selected platform ----------
const selectedPlatforms = () => $$("#platforms input:checked").map((i) => i.value);
const vertical = () => !selectedPlatforms().includes("youtube");

function fillPlatforms() {
  const saved = store.get("platforms", ["youtube"]);
  $("#platforms").replaceChildren(...info.platforms.map((p) => {
    const box = el("input", { type: "checkbox", value: p.id, checked: saved.includes(p.id) });
    box.onchange = () => {
      if (!selectedPlatforms().length) box.checked = true; // always at least one
      store.set("platforms", selectedPlatforms());
      updatePlan();
    };
    return el("label", {}, box, el("span", { className: "frame " + (p.vertical ? "frame-tall" : "frame-wide"), ariaHidden: "true" }), p.name);
  }));
  updatePlan();
}

function updatePlan() {
  const picked = selectedPlatforms();
  const names = (ids) => ids.map((id) => info.platforms.find((p) => p.id === id).name).join(", ");
  const shorts = picked.filter((id) => id !== "youtube");
  $("#plan-note").textContent = !vertical()
    ? shorts.length
      ? `Made once as a 16:9 video. The agent marks its best moment and FFmpeg fits that into one 9:16 cut for ${names(shorts)}.`
      : "Made as a 16:9 long-form video with the long-form template."
    : `Made once as a 9:16 short with the short-form template, ready for ${names(picked)}.`;
  $("#thumb-group").hidden = vertical(); // vertical platforms pick a frame themselves
}

function fillThumbnailAgents() {
  const sel = $("#thumb-by");
  const saved = store.get("thumbBy", "same");
  sel.replaceChildren(
    el("option", { value: "same", textContent: "Same agent as the video" }),
    el("option", { value: "frame", textContent: "A frame from the video (no AI)" }),
    el("optgroup", { label: "Another agent" }, ...info.clis.filter((c) => c.path).map((c) => el("option", { value: "cli:" + c.id, textContent: c.name }))),
  );
  sel.value = [...sel.options].some((o) => o.value === saved) ? saved : "same";
  sel.onchange = () => { store.set("thumbBy", sel.value); onThumbChange(); };
  onThumbChange();
}

function onThumbChange() {
  const id = slotAgent("thumb");
  $("#thumb-model-row").hidden = !id;
  showAccount("thumb");
  if (id) loadModels("thumb", id);
}

function thumbnailPayload() {
  const v = $("#thumb-by").value;
  if (!v.startsWith("cli:")) return { kind: v };
  const id = v.slice(4);
  return { kind: "agent", id, model: modelValue("thumb") || null, account: id === "claude" ? $("#thumb-account").value || null : null };
}

$("#create-form").onsubmit = (e) => {
  e.preventDefault();
  if (createMode() === "ranking") return makeRanking();
  const footage = footageRequest();
  if (footage && !footage.files.length) return log("Add your recordings first.");
  if (!$("#provider").value && !(footage && footage.files.length)) return log("Pick a model first (Setup lists what was found).");
  const idea = $("#idea").value.trim() || (footage ? "Edit my footage" : "");
  quiet(task("Generating", async () => {
    const out = await invoke("generate", {
      req: { provider: providerPayload(), idea: $("#idea").value, platforms: selectedPlatforms(), thumbnail: thumbnailPayload(), series: $("#series-pick").value || null,
        resources: attached.map(({ path, role, note }) => ({ path, role, note: note || "" })), footage },
    });
    log("Saved " + out.path);
    for (const v of out.variants) log(`Fitted for ${v.platforms.join(", ")}: ${v.path}`);
    if ($("#series-pick").value) loadSeries();
    showVideo($("#create-preview"), $("#create-empty"), out.path, true);
  }, idea ? (idea.length > 70 ? idea.slice(0, 68) + "..." : idea) : "Next episode of " + ($("#series-pick").selectedOptions[0]?.textContent.split(" (next")[0] || "the series"), true)).then(loadJobs);
};
// ---------- unfinished jobs: continue on another model, model or account ----------
const ago = (secs) => {
  const m = Math.max(0, Math.round((Date.now() / 1000 - secs) / 60));
  return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`;
};
function jobStatus(j) {
  if (j.running) return ["running", "Running now"];
  if (j.status === "running") return ["stopped", "Interrupted when the app closed"];
  if (j.status === "limit") return ["limit", `${j.last_agent || "The agent"} hit its usage limit ${ago(j.at)}`];
  return ["stopped", `Stopped ${ago(j.at)}: ${j.message}`];
}

async function loadJobs() {
  const list = await invoke("jobs_unfinished").catch(() => []);
  $("#unfinished").hidden = !list.length;
  $("#jobs-badge").hidden = !list.length;
  $("#jobs-badge").textContent = list.length;
  $("#jobs-badge").ariaLabel = `${list.length} unfinished job${list.length === 1 ? "" : "s"}`;
  $("#jobs-list").replaceChildren(...list.map((j) => {
    const [kind, text] = jobStatus(j);
    const go = el("button", { type: "button", textContent: "Continue", disabled: j.running });
    go.dataset.busy = "";
    go.onclick = () => continueJob(j);
    const drop = el("button", { type: "button", className: "plain", textContent: "Discard", disabled: j.running });
    drop.onclick = async () => { await invoke("job_discard", { id: j.id }).catch((e) => log("Error: " + e)); loadJobs(); };
    return el("li", {},
      el("span", { className: "job-title", textContent: j.idea, title: j.idea }),
      el("span", { className: "actions" }, drop, go),
      el("span", { className: "job-status " + kind }, el("span", { className: "dot" }), el("span", { textContent: text, title: text })));
  }));
}

function continueJob(j) {
  if (!$("#provider").value) return log("Pick a model above to continue with.");
  const title = "Continuing: " + (j.idea.length > 56 ? j.idea.slice(0, 54) + "..." : j.idea);
  quiet(task("Continuing", async () => {
    const out = await invoke("job_continue", { id: j.id, provider: providerPayload() });
    log("Saved " + out.path);
    showVideo($("#create-preview"), $("#create-empty"), out.path, true);
    for (const v of out.variants) log(`Fitted for ${v.platforms.join(", ")}: ${v.path}`);
    loadSeries();
  }, title, true)).then(loadJobs);
  setTimeout(loadJobs, 300); // shows it as running
}

$("#render-btn").onclick = () => quiet(task("Rendering", async () => {
  const out = await invoke("render", { vertical: vertical() });
  showVideo($("#create-preview"), $("#create-empty"), out.path);
}, "Rendering scene", true));
$("#studio-btn").onclick = () => quiet(task("Starting Remotion Studio", () => invoke("open_studio")));

// ---------- library ----------
const human = (b) => (b > 1e9 ? (b / 1e9).toFixed(1) + " GB" : b > 1e6 ? (b / 1e6).toFixed(1) + " MB" : Math.ceil(b / 1e3) + " KB");
const isVideo = (p) => /\.(mp4|mov|m4v|webm|mkv)$/i.test(p);

const svgIcon = (id) => {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("class", "icon");
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", "#" + id);
  svg.append(use);
  return svg;
};
const when = (secs) => new Date(secs * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });

function thumb(m) {
  if (isVideo(m.path)) return el("video", { src: convertFileSrc(m.path) + "#t=0.5", muted: true, preload: "metadata", ariaHidden: "true" });
  if (/\.(jpe?g|png|webp)$/i.test(m.path)) return el("img", { src: convertFileSrc(m.path), alt: "" });
  return svgIcon("i-library");
}

async function refreshMedia() {
  media = (await invoke("list_media")).filter((m) => isVideo(m.path) || /\.(jpe?g|png|webp)$/i.test(m.path));
  for (const p of [...selected]) if (!media.some((m) => m.path === p)) selected.delete(p);
  const list = $("#media");
  list.replaceChildren(...media.map((m) => {
    const box = el("input", { type: "checkbox", checked: selected.has(m.path), ariaLabel: "Tick " + m.name + " to join" });
    box.onclick = (e) => { e.stopPropagation(); box.checked ? selected.add(m.path) : selected.delete(m.path); };
    const li = el("li", { className: m.path === current ? "is-current" : "", tabIndex: 0, title: m.name },
      box, el("div", { className: "thumb" }, thumb(m)),
      el("span", { className: "name", textContent: m.name }),
      el("span", { className: "meta" }, el("span", { textContent: human(m.bytes) }), el("span", { textContent: when(m.modified) })));
    li.dataset.path = m.path;
    li.onclick = () => openClip(m.path);
    li.onkeydown = (e) => e.key === "Enter" && openClip(m.path);
    return li;
  }));
  replay(list, "cascade");
  if (!media.length) {
    list.append(el("li", { className: "empty-frames" }, el("b", { textContent: "No videos yet" }),
      "Generate one in Create, or import footage you shot to trim, reframe and publish it."));
  }
  $("#chat-pick").replaceChildren(...media.filter((m) => isVideo(m.path)).map((m) => el("option", { value: m.path, textContent: m.name })));
  const add = $("#ed-add");
  const keepAdd = add.value;
  add.replaceChildren(...media.filter((m) => isVideo(m.path)).map((m) => el("option", { value: m.path, textContent: m.name })));
  if ([...add.options].some((o) => o.value === keepAdd)) add.value = keepAdd;
  const up = $("#up-file");
  const keep = up.value;
  up.replaceChildren(...media.filter((m) => isVideo(m.path)).map((m) => el("option", { value: m.path, textContent: m.name })));
  if ([...up.options].some((o) => o.value === keep)) up.value = keep;
  if (up.value !== keep) loadMeta();
}

function openClip(path) {
  current = path;
  $$("#media li").forEach((li) => li.classList.toggle("is-current", li.dataset.path === path));
  const v = $("#lib-preview"), img = $("#lib-image");
  $("#lib-empty").hidden = true;
  if (isVideo(path)) { img.hidden = true; showVideo(v, $("#lib-empty"), path); }
  else { v.hidden = true; v.removeAttribute("src"); img.src = convertFileSrc(path); img.hidden = false; }
}

$("#refresh-btn").onclick = () => refreshMedia();
$("#import-btn").onclick = async () => {
  const picked = await dialog.open({ multiple: true, filters: [{ name: "Video", extensions: ["mp4", "mov", "m4v", "webm", "mkv"] }] });
  if (!picked?.length) return;
  await task("Importing", () => invoke("import_media", { paths: [].concat(picked) }));
  refreshMedia();
};
$("#reveal-btn").onclick = () => current && opener.revealItemInDir(current);

$$("[data-edit]").forEach((form) => (form.onsubmit = async (e) => {
  e.preventDefault();
  const op = form.dataset.edit;
  const f = Object.fromEntries(new FormData(form));
  let edit;
  if (op === "concat") {
    const inputs = media.map((m) => m.path).filter((p) => selected.has(p)).reverse(); // list is newest first
    if (inputs.length < 2) return log("Tick at least two clips to join.");
    edit = { op, inputs };
  } else {
    if (!current) return log("Select a clip first.");
    edit = { op, input: current, ...f };
    if (op === "soundtrack" || op === "subtitles") {
      const ext = op === "soundtrack" ? ["mp3", "wav", "m4a", "aac", "flac", "ogg"] : ["srt"];
      const file = await dialog.open({ filters: [{ name: op, extensions: ext }] });
      if (!file) return;
      edit[op === "soundtrack" ? "audio" : "srt"] = file;
    }
  }
  quiet(task("Editing with FFmpeg", async () => {
    const out = await invoke("edit", { edit });
    await refreshMedia();
    openClip(out.path);
  }));
}));

// ---------- resources attached to the prompt ----------
// Each: { path (inside ~/VideoStudio/attachments), name, kind, role: "asset" | "reference", note }
let attached = store.get("resources", []);
const saveAttached = () => store.set("resources", attached);
const kindIcon = { image: "i-file", video: "i-screen", audio: "i-audio", document: "i-file", file: "i-file" };

function renderAttached() {
  $("#res-list").hidden = !attached.length;
  $("#res-clear").hidden = !attached.length;
  $("#res-list").replaceChildren(...attached.map((r, i) => {
    const thumb = el("span", { className: "res-thumb" },
      r.kind === "image" ? el("img", { src: convertFileSrc(r.path), alt: "" })
      : r.kind === "video" ? el("video", { src: convertFileSrc(r.path) + "#t=1", muted: true, preload: "metadata" })
      : svgIcon(kindIcon[r.kind] || "i-file"));
    const note = el("input", { value: r.note || "", placeholder: r.role === "asset" ? "What it is, e.g. the product, front view" : "What to take from it, e.g. the pacing and colours", ariaLabel: "Note for " + r.name });
    note.onchange = () => { attached[i].note = note.value; saveAttached(); };
    const role = el("select", { ariaLabel: "How to use " + r.name },
      el("option", { value: "asset", textContent: "Use in video" }), el("option", { value: "reference", textContent: "Reference only" }));
    role.value = r.role;
    role.onchange = () => { attached[i].role = role.value; saveAttached(); renderAttached(); };
    const remove = el("button", { type: "button", className: "res-remove", ariaLabel: "Remove " + r.name }, svgIcon("i-close"));
    remove.onclick = () => { attached.splice(i, 1); saveAttached(); renderAttached(); };
    return el("li", {}, thumb, el("span", { className: "res-info" }, el("span", { className: "res-name", textContent: r.name }), note), role, remove);
  }));
}

async function attach(paths) {
  for (const p of paths) {
    try {
      const a = await invoke("add_attachment", { path: p });
      // Pictures, logos and music usually go in the video; other videos are usually a style to study.
      attached.push({ path: a.path, name: a.name, kind: a.kind, role: a.kind === "video" || a.kind === "document" ? "reference" : "asset", note: "" });
    } catch (e) { log("Error: " + e); }
  }
  saveAttached();
  renderAttached();
}

$("#res-add").onclick = async () => {
  const picked = await dialog.open({ multiple: true, title: "Attach files to this video" });
  if (picked) attach([].concat(picked));
};
$("#res-clear").onclick = () => { attached = []; saveAttached(); renderAttached(); };

// Files dropped on the window while Create is open become resources.
const onCreate = () => $("#view-create").classList.contains("is-active");
listen("tauri://drag-enter", () => onCreate() && $("#resources").classList.add("is-drop-target"));
listen("tauri://drag-leave", () => $("#resources").classList.remove("is-drop-target"));
listen("tauri://drag-drop", (e) => {
  $("#resources").classList.remove("is-drop-target");
  const paths = e.payload?.paths || [];
  if (!onCreate() || !paths.length) return;
  if (createMode() === "footage") {
    addFootage(paths.filter(isVideoFile));
    if (paths.some((p) => !isVideoFile(p))) attach(paths.filter((p) => !isVideoFile(p)));
  } else attach(paths);
});

renderAttached();

// ---------- chat: edit a video with the agent, or plan a new one ----------
const newChat = () => ({ id: `${Math.floor(Date.now() / 1000)}-${Math.random().toString(36).slice(2, 6)}`, versions: [], current: 0, messages: [], plan: null });
let chat = store.get("chat", null) || newChat();
chat.messages = chat.messages.filter((m) => !m.working); // a reply that was still running when the app closed
const saveChat = () => store.set("chat", chat);
const verName = (i) => (i === 0 ? "Original" : "v" + i);
const chatMode = () => $("input[name=chat-mode]:checked")?.value || "edit";
let chatBusy = false;
let shownMessages = chat.messages.length; // only bubbles added after this animate in

const PLAN_PROMPTS = [
  "Plan a video on why AI motion graphics look cheap, and how to beat the top videos on it",
  "Find what is working in the AI tools niche this month and plan my next video",
  "Plan a 60 second Short about black holes using Creative Commons space footage",
];

// Renders the agent's Markdown plan as DOM (text only, never HTML): headings, lists, quotes, paragraphs,
// **bold**, `code` and [links](https://...).
function planDom(md) {
  const inline = (text) => {
    const out = [];
    const re = /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)|(https?:\/\/[^\s)]+)/g;
    let last = 0, m;
    while ((m = re.exec(text))) {
      out.push(text.slice(last, m.index));
      if (m[1]) out.push(el("strong", { textContent: m[1] }));
      else if (m[2]) out.push(el("code", { textContent: m[2] }));
      else {
        const href = m[4] || m[5];
        const a = el("a", { href, textContent: m[3] || href });
        a.onclick = (e) => { e.preventDefault(); opener.openUrl(href); };
        out.push(a);
      }
      last = re.lastIndex;
    }
    out.push(text.slice(last));
    return out;
  };
  const nodes = [];
  let list = null, para = [];
  const flush = () => {
    if (para.length) nodes.push(el("p", {}, ...inline(para.join(" "))));
    para = [];
  };
  for (const raw of md.split("\n")) {
    const line = raw.trim();
    let m;
    if (!line) { flush(); list = null; continue; }
    if ((m = line.match(/^(#{1,4})\s+(.*)/))) {
      flush(); list = null;
      nodes.push(el(m[1].length <= 1 ? "h2" : m[1].length === 2 ? "h3" : "h4", {}, ...inline(m[2])));
    } else if ((m = line.match(/^([-*+]|\d+[.)])\s+(.*)/))) {
      flush();
      const tag = /\d/.test(m[1]) ? "ol" : "ul";
      if (!list || list.tagName.toLowerCase() !== tag) nodes.push((list = el(tag)));
      list.append(el("li", {}, ...inline(m[2])));
    } else if ((m = line.match(/^>\s?(.*)/))) {
      flush(); list = null;
      nodes.push(el("blockquote", {}, ...inline(m[1])));
    } else if (/^(-{3,}|\*{3,})$/.test(line)) {
      flush(); list = null;
    } else {
      list = null;
      para.push(line);
    }
  }
  flush();
  return nodes;
}

function renderPlanPane() {
  const body = $("#plan-body");
  $("#plan-actions").hidden = !chat.plan;
  if (chat.plan) {
    if (body.dataset.plan !== chat.plan.text) {
      body.dataset.plan = chat.plan.text;
      body.replaceChildren(...planDom(chat.plan.text));
      body.scrollTop = 0;
    }
    $("#plan-file").textContent = "Saved as " + chat.plan.file;
    return;
  }
  delete body.dataset.plan;
  const chip = (t) => {
    const b = el("button", { type: "button", className: "plan-prompt", textContent: t });
    b.onclick = () => { $("#chat-msg").value = t; syncSend(); $("#chat-msg").focus(); };
    return b;
  };
  body.replaceChildren(
    el("div", { className: "plan-empty" },
      el("h2", { textContent: "Research first, then make it" }),
      el("p", { textContent: "Name a topic, paste links, or open one of your videos in Edit for context. The agent searches YouTube, studies the videos that beat their own channel, downloads references, checks which footage is free to reuse, and writes a plan with titles, hooks, a script and a Shorts cut." }),
      el("div", { className: "plan-prompts" }, ...PLAN_PROMPTS.map(chip))));
}

function renderChatMode() {
  const plan = chatMode() === "plan";
  const view = $("#view-chat");
  if (view.dataset.mode === (plan ? "plan" : "edit")) return;
  view.dataset.mode = plan ? "plan" : "edit";
  $("#chat-edit-pane").hidden = plan;
  $("#chat-plan-pane").hidden = !plan;
  replay(plan ? $("#chat-plan-pane") : $("#chat-edit-pane"), "pane-in");
  $("#chat-lede").textContent = plan
    ? "Research what works on YouTube, then plan a better video to make in Create."
    : "Bring a video and tell the agent what to do with it. Each change is saved as a new version.";
  morph($("#chat-lede"));
  $("#chat-msg").placeholder = plan
    ? "What should the next video be about?"
    : "Cut the first 10 seconds, add captions, and make it vertical for TikTok";
  const seg = $(".chat-mode");
  seg.style.setProperty("--i", plan ? 1 : 0);
}

function syncSend() {
  $("#chat-send").disabled = chatBusy || !$("#chat-msg").value.trim();
}

function agentLabel() {
  const v = $("#provider").value;
  if (!v.startsWith("cli:")) return null;
  const name = $("#provider").selectedOptions[0]?.textContent || v.slice(4);
  return name + (modelValue("video") ? " · " + modelValue("video") : "");
}

function renderChat() {
  saveChat();
  renderChatMode();
  const video = chat.versions[chat.current];
  $("#chat-empty").hidden = !!video;
  $("#chat-video").hidden = !video;
  if (video && $("#chat-video").dataset.src !== video) {
    $("#chat-video").dataset.src = video;
    $("#chat-video").src = convertFileSrc(video) + "?t=" + Date.now();
  }
  $("#chat-versions").replaceChildren(...chat.versions.map((_, i) => {
    const b = el("button", { type: "button", textContent: verName(i), className: i === chat.current ? "is-current" : "", ariaPressed: String(i === chat.current) });
    b.onclick = () => { chat.current = i; renderChat(); };
    return b;
  }));
  renderPlanPane();

  const logEl = $("#chat-log");
  const plan = chatMode() === "plan";
  const bubble = (m, i) => {
    const li = el("li", { className: m.role + (m.working ? " working" : "") + (i >= shownMessages ? " is-new" : "") });
    if (m.working) {
      li.append(el("span", { className: "typing", ariaHidden: "true" }, el("i"), el("i"), el("i")),
        el("span", { className: "working-detail", textContent: m.text }));
    } else li.append(m.text);
    if (m.version) li.append(el("span", { className: "ver", textContent: "Saved as " + verName(m.version) }));
    if (m.plan) li.append(el("span", { className: "ver", textContent: "Plan ready, on the left" }));
    if (m.action === "agent") {
      const b = el("button", { type: "button", className: "small", textContent: "Choose an Agent" });
      b.onclick = () => { show("create"); $("#provider").focus(); };
      li.append(b);
    }
    return li;
  };
  logEl.replaceChildren(...(chat.messages.length
    ? chat.messages.map(bubble)
    : [el("li", { className: "chat-empty", textContent: plan
        ? "Tell the agent what you want to make. The plan builds on the left."
        : video ? "What should happen to this video?" : "Open a video to start." })]));
  shownMessages = chat.messages.length;
  logEl.scrollTop = logEl.scrollHeight;
  const agent = agentLabel();
  $("#chat-agent").textContent = agent ? agent : "No agent picked";
  $("#chat-agent").classList.toggle("is-missing", !agent);
  syncSend();
}

// Problems show up in the conversation itself, where the creator is looking.
function chatNote(text, action) {
  chat.messages.push({ role: "note", text, action });
  renderChat();
}

function startChatWith(path) {
  const keep = chat.plan;
  chat = newChat();
  chat.plan = keep;
  chat.versions = [path];
  shownMessages = 0;
  renderChat();
}

$$("input[name=chat-mode]").forEach((r) => {
  r.checked = r.value === store.get("chatMode", "edit");
  r.onchange = () => { store.set("chatMode", chatMode()); renderChat(); };
});
$("#chat-import").onclick = async () => {
  const picked = await dialog.open({ title: "Choose a video to work on", filters: [{ name: "Video", extensions: ["mp4", "mov", "m4v", "webm", "mkv"] }] });
  if (!picked) return;
  try { startChatWith((await invoke("add_attachment", { path: picked })).path); } catch (e) { chatNote("Could not import that video: " + e); }
};
$("#chat-use").onclick = () => $("#chat-pick").value && startChatWith($("#chat-pick").value);
$("#chat-new").onclick = () => { chat = newChat(); shownMessages = 0; renderChat(); $("#chat-msg").focus(); };
$("#chat-agent").onclick = () => { show("create"); $("#provider").focus(); };
$("#chat-msg").addEventListener("input", syncSend);
$("#plan-copy").onclick = async () => {
  await navigator.clipboard.writeText(chat.plan.text);
  $("#plan-copy").textContent = "Copied";
  setTimeout(() => ($("#plan-copy").textContent = "Copy"), 1400);
};
$("#plan-use").onclick = () => {
  $$("input[name=create-mode]").forEach((r) => (r.checked = r.value === "new"));
  onModeChange();
  $("#idea").value = chat.plan.text;
  show("create");
  $("#idea").focus();
};

$("#chat-form").onsubmit = (e) => {
  e.preventDefault();
  const message = $("#chat-msg").value.trim();
  if (!message || chatBusy) return;
  const plan = chatMode() === "plan";
  if (!chat.versions.length && !plan) return chatNote("Open a video first: pick one from the Library under the player, or import a file.");
  if (!agentLabel()) return chatNote("Chat needs a coding agent such as Claude Code, Codex or OpenCode. Local Ollama models cannot run tools.", "agent");
  const history = chat.messages.filter((m) => !m.working && m.role !== "note").map(({ role, text }) => ({ role, text }));
  chat.messages.push({ role: "user", text: message }, { role: "agent", text: plan ? "Reading your request" : "Working on it", working: true });
  $("#chat-msg").value = "";
  chatBusy = true;
  renderChat();
  if (plan) planTrack.start();
  let ok = false;
  quiet(task(plan ? "Researching and planning" : "Working on your video", async () => {
    try {
      const out = await invoke("chat_send", { chatId: chat.id, video: chat.versions[chat.current] || "", message, history, provider: providerPayload(), plan });
      const reply = { role: "agent", text: out.reply };
      if (out.plan) {
        chat.plan = { text: out.plan, file: out.planFile };
        reply.plan = true;
      }
      if (out.video) {
        chat.versions.push(out.video);
        chat.current = chat.versions.length - 1;
        reply.version = chat.current;
      }
      chat.messages.splice(-1, 1, reply);
      ok = true;
    } catch (err) {
      chat.messages.splice(-1, 1, { role: "agent", text: "That did not work: " + err });
      throw err;
    } finally {
      chatBusy = false;
      if (plan) planTrack.stop(ok);
      shownMessages = chat.messages.length - 1; // the reply animates in
      renderChat();
      if (ok && plan) replay($("#plan-body"), "unveil");
    }
  }, message.length > 60 ? message.slice(0, 58) + "..." : message, true));
};
$("#chat-msg").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey && !e.isComposing) { e.preventDefault(); $("#chat-form").requestSubmit(); }
});

// ---------- ranking: the trending countdown of clips ----------
let rankItems = store.get("rankItems", []); // { source, label, start, end }, best first
const shortSource = (src) => (/^https?:/i.test(src) ? src.replace(/^https?:\/\/(www\.)?/i, "") : src.split(/[\\/]/).pop());

function renderRanking() {
  store.set("rankItems", rankItems);
  $("#rk-list").hidden = !rankItems.length;
  $("#rk-clear").hidden = !rankItems.length;
  $("#rk-list").replaceChildren(...rankItems.map((it, i) => {
    const num = (v) => (v === "" || v == null ? "" : String(v));
    const field = (key, ph, w) => {
      const inp = el("input", { value: num(it[key]), placeholder: ph, ariaLabel: `${ph} for #${i + 1}` });
      inp.onchange = () => { const v = inp.value.trim(); it[key] = key === "label" ? v : v === "" ? null : Number(v); store.set("rankItems", rankItems); };
      return inp;
    };
    const btn = (icon, label, fn, disabled) => {
      const b = el("button", { type: "button", className: "res-remove", ariaLabel: label, title: label, disabled }, svgIcon(icon));
      b.onclick = fn;
      return b;
    };
    const move = (d) => () => { const [x] = rankItems.splice(i, 1); rankItems.splice(i + d, 0, x); renderRanking(); };
    return el("li", {},
      el("span", { className: "rk-rank", textContent: "#" + (i + 1) }),
      el("span", { className: "rk-src", textContent: shortSource(it.source), title: it.source }),
      el("span", { className: "rk-buttons" },
        btn("i-chevron", "Move up", move(-1), i === 0),
        btn("i-close", "Remove", () => { rankItems.splice(i, 1); renderRanking(); })),
      el("span", { className: "rk-fields" }, field("label", "Label (optional)"), field("start", "Start s"), field("end", "End s")));
  }));
}

function addRankSource(source) {
  if (rankItems.length >= 10) return log("A ranking holds up to 10 clips.");
  rankItems.push({ source, label: "", start: null, end: null });
  renderRanking();
}

$("#rk-link").addEventListener("keydown", (e) => {
  if (e.key !== "Enter") return;
  e.preventDefault();
  const link = $("#rk-link").value.trim();
  if (!/^https?:\/\//i.test(link)) return log("Paste a full link starting with https://");
  addRankSource(link);
  $("#rk-link").value = "";
});
$("#rk-file").onclick = async () => {
  const picked = await dialog.open({ multiple: true, title: "Add clips to the ranking", filters: [{ name: "Video", extensions: ["mp4", "mov", "m4v", "webm", "mkv"] }] });
  for (const p of [].concat(picked || [])) addRankSource(p);
};
$("#rk-clear").onclick = () => { rankItems = []; renderRanking(); };

function makeRanking() {
  const title = $("#rk-title").value.trim();
  if (!title) return log("Give the ranking a title, like \"the funniest cat fails\".");
  if (rankItems.length < 2) return log("Add at least two clips.");
  store.set("rkTitle", title);
  quiet(task("Making the ranking", async () => {
    const out = await invoke("make_ranking", { req: { title, items: rankItems, vertical: vertical(), voice: $("#rk-voice").value } });
    log("Saved " + out.path);
    showVideo($("#create-preview"), $("#create-empty"), out.path, true);
  }, "Ranking " + title, true));
}
$("#rk-title").value = store.get("rkTitle", "");
$("#rk-voice").value = store.get("rkVoice", "alba");
$("#rk-voice").onchange = () => store.set("rkVoice", $("#rk-voice").value);
renderRanking();

// ---------- clips (from ClipForge): the best moments of a long video as shorts ----------
function renderClips(clips) {
  $("#cl-results").hidden = !clips.length;
  $("#cl-results").replaceChildren(...clips.map((c, i) => {
    const play = el("button", { type: "button", className: "cl-play", ariaLabel: `Play clip ${i + 1}` },
      el("span", { className: "rk-rank", textContent: String(c.score), title: "Score out of 100" }),
      el("span", { className: "cl-title", textContent: `${i + 1}. ${c.title}` }),
      el("span", { className: "rk-src", textContent: `${c.moment}, ${Math.round(c.start)}s to ${Math.round(c.end)}s. ${c.rationale}` }));
    play.onclick = () => showVideo($("#cl-preview"), $("#cl-empty"), c.path, true);
    return el("li", {}, play);
  }));
}

$("#clips-form").onsubmit = (e) => {
  e.preventDefault();
  const source = $("#cl-source").value.trim();
  const [min, max] = $("#cl-length").value.split("-").map(Number);
  const req = { source, goal: $("#cl-goal").value, count: Number($("#cl-count").value), min, max, framing: $("#cl-framing").value };
  for (const k of ["goal", "count", "length", "framing"]) store.set("cl-" + k, $("#cl-" + k).value);
  quiet(task("Finding clips", async () => {
    const out = await invoke("find_clips", { req });
    if (out.note) log(out.note);
    store.set("cl-last", out.clips);
    renderClips(out.clips);
    if (out.clips[0]) showVideo($("#cl-preview"), $("#cl-empty"), out.clips[0].path, true);
  }, "Finding clips"));
};
$("#cl-file").onclick = async () => {
  const picked = await dialog.open({ title: "Choose a long video", filters: [{ name: "Video", extensions: ["mp4", "mov", "m4v", "webm", "mkv"] }] });
  if (picked) $("#cl-source").value = picked;
};
for (const k of ["goal", "count", "length", "framing"]) $("#cl-" + k).value = store.get("cl-" + k, $("#cl-" + k).value);
renderClips(store.get("cl-last", []));

// Library: download a video from its link.
$("#dl-btn").onclick = () => {
  const url = $("#dl-link").value.trim();
  if (!/^https?:\/\//i.test(url)) return log("Paste a full link starting with https://");
  quiet(task("Downloading", async () => {
    const out = await invoke("download_link", { url });
    $("#dl-link").value = "";
    await refreshMedia();
    openClip(out.path);
  }, "Downloading video"));
};
$("#dl-link").addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); $("#dl-btn").click(); } });

// ---------- edit my footage: the creator's own recordings ----------
let footageFiles = store.get("footage", []); // { path (inside ~/VideoStudio/attachments), name }
const createMode = () => $("input[name=create-mode]:checked")?.value || "new";
// A saved mode the app no longer has (Clips moved to its own page) falls back to New Video.
const createModeSaved = () => { const m = store.get("createMode", "new"); return $(`input[name=create-mode][value="${m}"]`) ? m : "new"; };
const isVideoFile = (p) => /\.(mp4|mov|m4v|webm|mkv|avi)$/i.test(p);

function footageRequest() {
  if (createMode() !== "footage") return null;
  return {
    files: footageFiles.map((f) => f.path),
    cut_pauses: $("#ft-cut").checked,
    tight: $("#ft-tight").value === "tight",
    captions: $("#ft-captions").checked,
    graphics: $("#ft-graphics").checked,
    sound: $("#ft-sound").checked,
    notes: $("#idea").value,
  };
}

function updateFootageNote() {
  $("#ft-tight-row").hidden = !$("#ft-cut").checked;
  const f = footageRequest();
  if (!f) return;
  const extras = [f.captions && "captions", f.graphics && "motion graphics", f.sound && "music and sound effects"].filter(Boolean);
  $("#ft-note").textContent = extras.length || f.notes.trim()
    ? `FFmpeg cuts the pauses first, then the agent adds ${extras.join(", ") || "what your notes ask for"} on top of your tightened clips.`
    : "Only cutting pauses runs on FFmpeg alone: fast, and no AI usage.";
}

function renderFootage() {
  store.set("footage", footageFiles);
  $("#ft-list").hidden = !footageFiles.length;
  $("#ft-clear").hidden = !footageFiles.length;
  $("#ft-list").replaceChildren(...footageFiles.map((f, i) => {
    const remove = el("button", { type: "button", className: "res-remove", ariaLabel: "Remove " + f.name }, svgIcon("i-close"));
    remove.onclick = () => { footageFiles.splice(i, 1); renderFootage(); };
    return el("li", { className: "footage-row" },
      el("span", { className: "res-thumb" }, el("video", { src: convertFileSrc(f.path) + "#t=1", muted: true, preload: "metadata" })),
      el("span", { className: "res-info" }, el("span", { className: "res-name", textContent: `${i + 1}. ${f.name}` })),
      el("span"), remove);
  }));
}

async function addFootage(paths) {
  for (const p of paths) {
    try {
      const a = await invoke("add_attachment", { path: p });
      footageFiles.push({ path: a.path, name: a.name });
    } catch (e) { log("Error: " + e); }
  }
  renderFootage();
}

function onModeChange() {
  const footage = createMode() === "footage";
  const ranking = createMode() === "ranking";
  store.set("createMode", createMode());
  $("#footage").hidden = !footage;
  // A ranking is rendered by the app itself, so the agent, idea and attachment controls step aside.
  $("#ranking").hidden = !ranking;
  for (const id of ["#agent-group", "#idea-field", "#resources", "#cli-model-hint"]) $(id).hidden = ranking;
  if (ranking) $("#thumb-group").hidden = true;
  else updatePlan();
  $("#idea-label").textContent = footage ? "Notes for the editor" : "Idea";
  $("#idea").required = !footage && !$("#series-pick").value;
  $("#idea").placeholder = footage
    ? "Optional. For example: keep the intro, cut the second take of the price part, punch in on the jokes."
    : "A 60 second explainer on how black holes form, in an 80s cel anime style, with a calm voiceover and captions";
  $("#idea").required = !footage && !ranking && !$("#series-pick").value;
  $("#create-form button.primary.large").textContent = ranking ? "Make Ranking" : footage ? "Edit Footage" : "Generate Video";
  $("#h-create").textContent = ranking ? "Ranking" : footage ? "Edit Footage" : "New Video";
  $("#h-create").nextElementSibling.textContent = ranking
    ? "Rank clips in the trending countdown format: links or files, a voice for each rank, credits on screen."
    : footage
      ? "Add your raw recordings. The studio cuts the pauses, and your model adds captions, graphics and sound if you ask."
      : "Describe it. Your model writes the animation and renders an MP4.";
  updateFootageNote();
}

$$("input[name=create-mode]").forEach((r) => (r.onchange = onModeChange));
for (const id of ["#ft-cut", "#ft-tight", "#ft-captions", "#ft-graphics", "#ft-sound"]) $(id).onchange = updateFootageNote;
$("#idea").addEventListener("input", updateFootageNote);
$("#ft-add").onclick = async () => {
  const picked = await dialog.open({ multiple: true, title: "Add your recordings", filters: [{ name: "Video", extensions: ["mp4", "mov", "m4v", "webm", "mkv", "avi"] }] });
  if (picked) addFootage([].concat(picked));
};
$("#ft-clear").onclick = () => { footageFiles = []; renderFootage(); };
$$("input[name=create-mode]").forEach((r) => (r.checked = r.value === createModeSaved()));
renderFootage();
onModeChange();

// ---------- series ----------
let seriesAll = [];
let seriesSel = null;

async function loadSeries() {
  seriesAll = await invoke("series_list");
  const pick = $("#series-pick");
  const keep = pick.value || store.get("seriesPick", "");
  pick.replaceChildren(el("option", { value: "", textContent: "One-off video" }),
    ...seriesAll.map((s) => el("option", { value: s.slug, textContent: `${s.title} (next: Ep ${s.episodes + 1})` })));
  pick.value = seriesAll.some((s) => s.slug === keep) ? keep : "";
  onSeriesPick();
  $("#series-list").replaceChildren(...(seriesAll.length ? seriesAll.map((s) => {
    const li = statusRow(s.title, `${s.episodes} episode${s.episodes === 1 ? "" : "s"} · next is Ep ${s.episodes + 1}`);
    li.className = "on" + (s.slug === seriesSel ? " is-current" : "");
    li.tabIndex = 0;
    li.onclick = () => openSeries(s.slug);
    li.onkeydown = (e) => e.key === "Enter" && openSeries(s.slug);
    return li;
  }) : [statusRow("No series yet", "", "create one on the right")]));
  if (seriesSel) openSeries(seriesSel);
}

async function openSeries(slug) {
  seriesSel = slug;
  $$("#series-list li").forEach((li, i) => li.classList.toggle("is-current", seriesAll[i]?.slug === slug));
  const s = seriesAll.find((x) => x.slug === slug);
  if (!s) return;
  const { episodes, next } = await invoke("series_episodes", { slug });
  $("#series-detail").hidden = false;
  $("#series-detail-title").textContent = `${s.title}: episode log`;
  $("#episode-list").replaceChildren(...(episodes.length ? episodes.map((e) =>
    el("li", {}, el("span", { className: "ep-no", textContent: "Ep " + e.number }), el("span", { className: "ep-title", textContent: e.title || "Untitled" }),
      el("span", { className: "ep-log", textContent: e.logline || "No logline recorded" })))
    : [el("li", { className: "empty", textContent: "No episodes yet. Episode 1 sets the characters, look and recurring segments." })]));
  replay($("#episode-list"), "cascade");
  $("#series-next").textContent = `Make Episode ${next}`;
}

function onSeriesPick() {
  const slug = $("#series-pick").value;
  store.set("seriesPick", slug);
  const s = seriesAll.find((x) => x.slug === slug);
  $("#idea").required = !s && createMode() !== "footage";
  $("#idea").placeholder = s
    ? `What happens in episode ${s.episodes + 1} of ${s.title}? Leave it empty to let the agent continue from the open threads.`
    : "A 60 second explainer on how black holes form, in an 80s cel anime style, with a calm voiceover and captions";
  $("#series-note").textContent = s ? `Episode ${s.episodes + 1}. The agent gets the bible, ${s.episodes} earlier episode note${s.episodes === 1 ? "" : "s"} and the series protocol, and writes this episode's note when it finishes.` : "";
  $("#series-note").hidden = !s;
}
$("#series-pick").onchange = onSeriesPick;

$("#series-next").onclick = () => {
  $("#series-pick").value = seriesSel;
  onSeriesPick();
  show("create");
  $("#idea").focus();
};
$("#series-bible").onclick = () => {
  const s = seriesAll.find((x) => x.slug === seriesSel);
  if (s) opener.revealItemInDir(s.dir + "/bible.md");
};
$("#series-form").onsubmit = (e) => {
  e.preventDefault();
  const fields = Object.fromEntries(new FormData(e.target));
  quiet(task("Creating series", async () => {
    const s = await invoke("series_create", { new: fields });
    e.target.reset();
    seriesSel = s.slug;
    await loadSeries();
  }, "New series: " + fields.title));
};

// ---------- edit: a manual timeline of segments ----------
// Each segment is a time range of a video file. Order on screen is the order of the export.
let timeline = store.get("timeline", []).map((t) => ({ ...t, key: t.key || crypto.randomUUID() }));
let sel = 0; // index of the selected timeline segment
let playing = -1; // index playing in "Play Timeline", or -1
const edVideo = $("#ed-video");
const fmt = (t) => `${Math.floor(t / 60)}:${(t % 60).toFixed(1).padStart(4, "0")}`;
const baseName = (p) => p.split(/[\\/]/).pop();

function saveTimeline() { store.set("timeline", timeline); }

function durationOf(path) {
  return new Promise((resolve, reject) => {
    const v = document.createElement("video");
    v.preload = "metadata";
    v.onloadedmetadata = () => resolve(v.duration);
    v.onerror = () => reject(new Error("could not read " + baseName(path)));
    v.src = convertFileSrc(path);
  });
}

async function addToTimeline(path) {
  const duration = await durationOf(path);
  timeline.push({ key: crypto.randomUUID(), input: path, start: 0, end: duration });
  sel = timeline.length - 1;
  saveTimeline();
  renderTimeline();
  cue(sel);
}

// Shows a segment in the preview, paused at its start.
function cue(i, autoplay = false) {
  const seg = timeline[i];
  if (!seg) return;
  const src = convertFileSrc(seg.input);
  edVideo.hidden = false;
  $("#ed-empty").hidden = true;
  const seek = () => { edVideo.currentTime = seg.start; if (autoplay) edVideo.play(); };
  if (edVideo.dataset.src !== src) {
    edVideo.dataset.src = src;
    edVideo.src = src;
    edVideo.addEventListener("loadedmetadata", seek, { once: true });
  } else seek();
}

edVideo.addEventListener("timeupdate", () => {
  if (playing < 0) return;
  const seg = timeline[playing];
  if (!seg || edVideo.currentTime < seg.end - 0.04) return;
  if (playing + 1 < timeline.length) { playing += 1; sel = playing; renderTimeline(); cue(playing, true); }
  else { playing = -1; edVideo.pause(); renderTimeline(); }
});
edVideo.addEventListener("pause", () => { if (playing >= 0 && !edVideo.ended) { playing = -1; renderTimeline(); } });

function renderTimeline() {
  const list = $("#timeline");
  const total = timeline.reduce((n, s) => n + (s.end - s.start), 0);
  $("#ed-total").textContent = timeline.length ? `${timeline.length} segment${timeline.length > 1 ? "s" : ""} · ${fmt(total)}` : "";
  if (!timeline.length) {
    list.replaceChildren(el("li", { className: "empty-timeline", textContent: "The timeline is empty." }));
    edVideo.hidden = true; $("#ed-empty").hidden = false; edVideo.removeAttribute("src"); delete edVideo.dataset.src;
    return;
  }
  sel = Math.min(sel, timeline.length - 1);
  // 9. Remember where each segment was, so moved ones can slide to their new place.
  const before = new Map([...list.children].map((li) => [li.dataset.key, li.getBoundingClientRect().left]));
  list.replaceChildren(...timeline.map((seg, i) => {
    const li = el("li", { draggable: true, tabIndex: 0, className: [i === sel && "is-sel", i === playing && "is-playing"].filter(Boolean).join(" "),
      ariaLabel: `${baseName(seg.input)}, ${fmt(seg.start)} to ${fmt(seg.end)}` },
      el("span", { className: "seg-name", textContent: baseName(seg.input) }),
      el("span", { className: "seg-time", textContent: `${fmt(seg.start)} to ${fmt(seg.end)}` }));
    li.style.flexGrow = Math.max(seg.end - seg.start, 0.5);
    li.onclick = () => { sel = i; playing = -1; renderTimeline(); cue(i); };
    li.ondragstart = (e) => { e.dataTransfer.setData("text/plain", String(i)); li.classList.add("is-dragging"); };
    li.ondragend = () => li.classList.remove("is-dragging");
    li.ondragover = (e) => { e.preventDefault(); li.classList.add("drop-before"); };
    li.ondragleave = () => li.classList.remove("drop-before");
    li.ondrop = (e) => { e.preventDefault(); moveSegment(Number(e.dataTransfer.getData("text/plain")), i); };
    li.dataset.key = seg.key;
    return li;
  }));
  if (before.size) {
    for (const li of list.children) {
      const was = before.get(li.dataset.key);
      if (was == null) motion(li, [{ opacity: 0, transform: "scale(0.96)" }, { opacity: 1, transform: "none" }], { duration: 220, easing: EASE_OUT });
      else if (Math.abs(was - li.getBoundingClientRect().left) > 1)
        motion(li, [{ transform: `translateX(${was - li.getBoundingClientRect().left}px)` }, { transform: "none" }], { duration: 280, easing: EASE_IN_OUT });
    }
  }
}

function moveSegment(from, to) {
  if (from === to || from < 0 || to < 0 || from >= timeline.length || to >= timeline.length) return renderTimeline();
  const [seg] = timeline.splice(from, 1);
  timeline.splice(to, 0, seg);
  sel = to;
  saveTimeline();
  renderTimeline();
  $("#timeline").children[to]?.focus();
}

// Edits that need the playhead inside the selected segment of the file on screen.
function playhead() {
  const seg = timeline[sel];
  if (!seg || edVideo.dataset.src !== convertFileSrc(seg.input)) return null;
  const t = edVideo.currentTime;
  return t > seg.start + 0.05 && t < seg.end - 0.05 ? t : null;
}
function split() {
  const t = playhead();
  if (t == null) return log("Move the playhead inside the selected segment to split it.");
  const seg = timeline[sel];
  timeline.splice(sel, 1, { ...seg, end: t }, { ...seg, key: crypto.randomUUID(), start: t });
  sel += 1;
  saveTimeline(); renderTimeline();
}
function setEdge(edge) {
  const t = playhead();
  if (t == null) return log("Move the playhead inside the selected segment first.");
  timeline[sel][edge] = t;
  saveTimeline(); renderTimeline();
}
function removeSegment() {
  if (!timeline.length) return;
  timeline.splice(sel, 1);
  sel = Math.max(0, sel - 1);
  saveTimeline(); renderTimeline();
  if (timeline.length) cue(sel);
}

$("#ed-split").onclick = split;
$("#ed-in").onclick = () => setEdge("start");
$("#ed-out").onclick = () => setEdge("end");
$("#ed-delete").onclick = removeSegment;
$("#ed-left").onclick = () => moveSegment(sel, sel - 1);
$("#ed-right").onclick = () => moveSegment(sel, sel + 1);
$("#ed-play").onclick = () => { if (!timeline.length) return; playing = 0; sel = 0; renderTimeline(); cue(0, true); };
$("#ed-clear").onclick = () => { timeline = []; saveTimeline(); renderTimeline(); };
$("#ed-add-btn").onclick = () => $("#ed-add").value && addToTimeline($("#ed-add").value).catch((e) => log("Error: " + e.message));
$("#to-edit-btn").onclick = () => {
  if (!current || !isVideo(current)) return log("Select a video in the Library first.");
  addToTimeline(current).then(() => show("edit")).catch((e) => log("Error: " + e.message));
};

$("#view-edit").addEventListener("keydown", (e) => {
  if (e.target.matches("input, select, textarea") || e.metaKey || e.ctrlKey) return;
  const actions = { s: split, i: () => setEdge("start"), o: () => setEdge("end"), Delete: removeSegment, Backspace: removeSegment,
    ArrowLeft: () => moveSegment(sel, sel - 1), ArrowRight: () => moveSegment(sel, sel + 1) };
  const act = actions[e.key] || actions[e.key.toLowerCase()];
  if (act && !(e.target === edVideo && e.key.startsWith("Arrow"))) { e.preventDefault(); act(); }
});

$("#ed-export").onclick = () => {
  if (!timeline.length) return log("Add something to the timeline first.");
  const vertical = $("input[name=ed-frame]:checked").value === "vertical";
  quiet(task("Exporting edit", async () => {
    const out = await invoke("render_timeline", { segments: timeline.map(({ input, start, end }) => ({ input, start, end })), vertical });
    log("Saved " + out.path);
    await refreshMedia();
  }, "Exporting your edit"));
};

// ---------- publish: export for a manual YouTube Studio upload ----------
async function loadMeta() {
  const path = $("#up-file").value;
  if (!path) return;
  const { meta, thumbnail } = await invoke("video_meta", { path });
  const m = meta || {};
  $("#up-title").value = m.title || "";
  $("#up-desc").value = m.description || "";
  $("#up-tags").value = (m.tags || []).join(", ");
  $("#up-privacy").value = m.privacy || "private";
  $("#up-kids").checked = !!m.made_for_kids;
  $("#up-synthetic").checked = !!m.synthetic;
  $("#up-source").textContent = meta ? "Filled in from what the agent wrote for this video. Edit anything before exporting." : "No metadata for this video yet. Fill it in, or generate a new video and the agent writes it.";
  $("#up-thumb").hidden = !thumbnail;
  $("#up-thumb-empty").hidden = !!thumbnail;
  if (thumbnail) $("#up-thumb").src = convertFileSrc(thumbnail) + "?t=" + Date.now();
  $("#up-done").hidden = true;
}
$("#up-file").onchange = loadMeta;

let exported = "";
const formMeta = () => ({
  title: $("#up-title").value,
  description: $("#up-desc").value,
  tags: $("#up-tags").value.split(",").map((t) => t.trim()).filter(Boolean),
  privacy: $("#up-privacy").value,
  made_for_kids: $("#up-kids").checked,
  synthetic: $("#up-synthetic").checked,
});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function showResult(text, link) {
  $("#up-result").replaceChildren(text, ...(link ? [" ", Object.assign(el("a", { href: "#", textContent: link }), { onclick: (e) => { e.preventDefault(); opener.openUrl(link); } })] : []));
  $("#up-reveal").hidden = !!link;
  $("#up-done").hidden = false;
}

async function uploadWithClipForge() {
  const id = await invoke("clipforge_send", { video: $("#up-file").value, meta: formMeta() });
  // ClipForge writes result.json when the upload finishes; big files can take a while.
  for (let i = 0; i < 2400; i++) {
    const r = await invoke("clipforge_result", { id });
    if (r?.status === "failed") throw new Error(r.message || "ClipForge could not upload it");
    if (r?.status === "uploaded") {
      showResult("Uploaded to YouTube:", r.url);
      if (r.message) log("ClipForge: " + r.message);
      if (r.message) $("#up-result").append(el("span", { className: "hint", textContent: " " + r.message }));
      return;
    }
    $("#busy").textContent = r?.status === "uploading" ? "ClipForge is uploading..." : "Waiting for ClipForge to pick it up...";
    await sleep(3000);
  }
  throw new Error("ClipForge has not answered in 2 hours; check it is open and connected");
}

$("#upload-form").onsubmit = async (e) => {
  e.preventDefault();
  $("#up-done").hidden = true;
  if (e.submitter?.dataset.action === "clipforge") {
    return quiet(task("Uploading with ClipForge", uploadWithClipForge, "Uploading " + ($("#up-title").value || "video")));
  }
  const folder = await dialog.open({ directory: true, title: "Choose where to export" });
  if (!folder) return;
  quiet(task("Exporting for YouTube", async () => {
    exported = await invoke("export_for_youtube", { video: $("#up-file").value, folder, meta: formMeta() });
    showResult("Exported to " + exported.replace(/^\/Users\/[^/]+/, "~"));
  }, "Exporting " + ($("#up-title").value || "video")));
};
$("#up-reveal").onclick = () => exported && opener.revealItemInDir(exported);
$("#open-studio").onclick = () => opener.openUrl("https://studio.youtube.com");

// ---------- in-app updates from GitHub Releases ----------
async function checkForUpdate() {
  const updater = window.__TAURI__?.updater;
  if (!updater) return;
  let update;
  try { update = await updater.check(); } catch { return; } // offline, or no release published yet
  if (!update) return;
  $("#update-title").textContent = `Version ${update.version} is ready`;
  $("#update-text").textContent = update.body ? update.body.split("\n").find((l) => l.trim() && !l.startsWith("#"))?.slice(0, 120) || "" : "";
  $("#update-card").hidden = false;
  $("#update-btn").onclick = () => quiet(task("Updating", async () => {
    let total = 0, done = 0;
    await update.downloadAndInstall((e) => {
      if (e.event === "Started") total = e.data.contentLength || 0;
      if (e.event === "Progressed") { done += e.data.chunkLength; if (total) $("#update-text").textContent = `Downloading ${Math.round((done / total) * 100)}%`; }
    });
    await window.__TAURI__.process.relaunch();
  }, `Updating to ${update.version}`));
}

// ---------- setup: install and sign in to agents ----------
let installersList = [];
async function renderAgents() {
  if (!installersList.length) installersList = await invoke("installers").catch(() => []);
  const mac = /Mac/i.test(navigator.platform), win = /Win/i.test(navigator.platform);
  $("#clis").replaceChildren(...installersList.map((it) => {
    const cli = info.clis.find((c) => c.id === it.id);
    const found = it.id === "ollama" ? info.ollama.length > 0 : !!cli?.path;
    const canInstall = win ? !!it.windows : mac && it.id === "ollama" ? false : !!it.unix;
    const buttons = [];
    if (!found && canInstall) {
      const b = el("button", { type: "button", textContent: "Install" });
      b.dataset.busy = "";
      b.onclick = () => quiet(task("Installing " + it.name, async () => {
        await invoke("install_agent", { id: it.id });
        info = await invoke("info");
        renderAgents();
        fillProviderSelect();
      }, "Installing " + it.name));
      buttons.push(b);
    } else if (!found) {
      const b = el("button", { type: "button", textContent: "Get It" });
      b.onclick = () => opener.openUrl(it.docs);
      buttons.push(b);
    }
    if (found && it.signin) {
      const b = el("button", { type: "button", textContent: "Sign In" });
      b.onclick = () => invoke("signin_agent", { id: it.id }).then(() => log(`A terminal opened for ${it.name}: finish signing in there.`)).catch((e) => log("Error: " + e));
      buttons.push(b);
    }
    const docs = el("button", { type: "button", className: "plain", textContent: "Docs" });
    docs.onclick = () => opener.openUrl(it.docs);
    buttons.push(docs);
    const status = found ? (it.id === "ollama" ? `${info.ollama.length} local models` : cli.path) : "not installed";
    return el("li", { className: found ? "on" : "" }, el("span", { className: "dot" }),
      el("span", { className: "agent-meta" }, el("b", { textContent: it.name }), el("span", { className: "path", textContent: status, title: status })),
      el("span", { className: "actions" }, ...buttons));
  }));
}

// ---------- setup ----------
function statusRow(name, path, missing = "not found") {
  return el("li", { className: path ? "on" : "" }, el("span", { className: "dot" }), el("b", { textContent: name }),
    el("span", { className: "path", textContent: path || missing }));
}

async function renderSkills() {
  const all = await invoke("skills_all").catch(() => []);
  $("#skills").replaceChildren(...(all.length ? all.map((k) => {
    const sw = el("input", { type: "checkbox", className: "switch", checked: k.on, ariaLabel: (k.on ? "Switch off " : "Switch on ") + k.name });
    sw.onchange = async () => { await invoke("skill_toggle", { name: k.name, on: sw.checked }).catch((e) => log("Error: " + e)); renderSkills(); };
    const row = el("li", { className: k.on ? "" : "off" }, sw,
      el("span", { className: "skill-name" }, el("b", { textContent: k.name, title: k.name }), ...(k.mine ? [el("small", { textContent: "yours · " + k.mine.split("/").slice(-2).join("/"), title: k.mine })] : [])));
    if (k.mine) {
      const rm = el("button", { type: "button", className: "res-remove", ariaLabel: "Remove " + k.name }, svgIcon("i-close"));
      rm.onclick = async () => { await invoke("skill_remove", { name: k.name }).catch((e) => log("Error: " + e)); renderSkills(); };
      row.append(rm);
    }
    return row;
  }) : [el("li", { textContent: "No skills yet. Press Install or Update All." })]));
}

async function installSkills() {
  await task("Installing video skills", async () => {
    info.skills = await invoke("install_skills");
    renderSkills();
  });
}
$("#skill-add-github").onclick = () => {
  const repo = $("#skill-repo").value.trim();
  if (!repo) return log("Enter a GitHub repo, like owner/name.");
  quiet(task("Adding skills", async () => { await invoke("skill_add_github", { repo }); $("#skill-repo").value = ""; renderSkills(); }, "Adding " + repo));
};
$("#skill-add-form").onsubmit = (e) => { e.preventDefault(); $("#skill-add-github").click(); };
$("#skill-add-folder").onclick = async () => {
  const path = await dialog.open({ directory: true, title: "Choose a skill folder (or a folder of skills)" });
  if (path) quiet(task("Adding skills", async () => { await invoke("skill_add_folder", { path }); renderSkills(); }, "Adding your skills"));
};
$("#prompts-btn").onclick = () => opener.revealItemInDir(info.promptsDir + "/long-form.md");
$("#skills-btn").onclick = () => quiet(installSkills());

async function boot() {
  info = await invoke("info");
  $("#workspace").textContent = info.workspace.replace(/^\/Users\/[^/]+/, "~");
  const found = info.clis.filter((c) => c.path);
  const chip = $("#agent-chip");
  chip.classList.toggle("is-ok", found.length > 0);
  chip.lastElementChild.textContent = found.length ? found.map((c) => c.name).join(", ") + " ready" : "No coding agent found";
  renderAgents();
  $("#tools").replaceChildren(...info.tools.map((t) => statusRow(t.name, t.path)),
    statusRow("ollama server", info.ollama.length ? `${info.ollama.length} models` : ""));
  renderSkills();
  if (info.clipforgeChannel) {
    $("#up-clipforge").hidden = false;
    $("#up-export").classList.remove("primary");
    $("#up-channel").hidden = false;
    $("#up-channel").textContent = `ClipForge uploads to ${info.clipforgeChannel} with the sign-in it already has.`;
  } else {
    $("#up-export").classList.add("primary");
  }
  $("#accounts").replaceChildren(...(info.claudeAccounts || []).map((a) => statusRow(a.name, a.email, "not signed in")));
  $("#ollama").replaceChildren(...(info.ollama.length
    ? info.ollama.map((m) => statusRow(m, "ollama"))
    : [statusRow("Ollama", "")]));
  fillProviderSelect();
  fillPlatforms();
  loadSeries();
  loadJobs();
  checkForUpdate();
  fillThumbnailAgents();
  if (!info.skills.length) {
    log("First run: fetching the free video skills into " + info.workspace);
    quiet(installSkills());
  }
}
boot().catch((e) => log("Startup error: " + e));
