// Assembles each screen from the kit, the panels and the dock.
const RAIL = [["workspace", "send", "Send requests", "02-workspace"], ["endpoint", "pencil", "Edit endpoints", "03-endpoint-editor"], ["schemas", "braces", "Schemas", "04-schema-editor"], ["source", "code", "Source", "05-source-view"], ["servers", "globe", "Servers and auth", "06-servers-auth"]];

const frame = (active, { mood = "success", message = "", problems = false } = {}) => `<div class="app">
  <header class="title">${logo()}<span class="pix name">kitten</span>${["File", "Edit", "View", "Help"].map((m) => `<button class="menu">${m}</button>`).join("")}
    <span class="grow"></span><span class="pix cut" style="font-size:16px">whisker-cafe.yaml</span><span class="dirty" style="margin:0 8px" title="Unsaved changes"></span><span class="grow"></span>
    <button class="field select" aria-label="Server">${ic("globe")}<span>Local</span>${ic("down")}</button><a class="btn" style="text-decoration:none" href="09a-command-palette.html">${ic("search")}Search <kbd>Ctrl+K</kbd></a>
    <button class="win" aria-label="Minimize"><svg width="10" height="10"><path d="M0 8h10v2H0z" fill="currentColor"/></svg></button><button class="win" aria-label="Maximize"><svg width="10" height="10"><path d="M0 0h10v10H0zM2 2v6h6V2z" fill-rule="evenodd" fill="currentColor"/></svg></button><button class="win" aria-label="Close">${ic("close")}</button></header>
  <nav class="rail" aria-label="Views">${RAIL.map(([id, icon, label, file]) => `<a href="${file}.html" title="${label}" aria-label="${label}" ${id === active ? 'aria-current="page"' : ""}>${ic(icon)}</a>`).join("")}
    <span class="grow"></span><button data-theme-toggle title="Switch theme" aria-label="Switch theme">${ic("sun")}</button><a href="09b-settings.html" title="Settings" aria-label="Settings">${ic("gear")}</a></nav>
  <main class="stage"><div class="dock"></div></main>
  <footer class="status">${cat(mood)}<span>${message}</span><span class="grow"></span>${problems ? `<span class="row s-server">${ic("error")}1 error</span><span class="row s-client">${ic("warn")}1 warning</span>` : `<span class="row s-ok">${ic("check")}Valid spec</span>`}<span class="muted">OpenAPI 3.0.3</span><span class="muted">YAML</span></footer></div>`;

let dock;
function app(layout, opts) {
  document.body.innerHTML = "";
  document.body.append(el(frame(layout, opts)));
  dock = new Dock($(".dock"), LAYOUTS[layout], PANELS, layout);
}
const overlay = (html) => document.body.append(el(`<div class="scrim">${html}</div>`));
const dialog = (title, width, body) => `<section class="dialog px lift" role="dialog" aria-modal="true" aria-label="${title}" style="width:${width}px"><header><h3>${title}</h3><span class="end"></span><a class="ib" aria-label="Close" href="02-workspace.html">${ic("close")}</a></header>${body}</section>`;

const booked = { message: "201 Created in 148 ms" };
const SCREEN = {
  workspace: () => app("workspace", booked),
  endpoint: () => app("endpoint", { mood: "idle", message: "Unsaved changes in 1 endpoint" }),
  schemas: () => app("schemas", { mood: "idle", message: "Visit is used in 3 places" }),
  source: () => app("source", { mood: "client", message: "1 problem stops this spec from validating", problems: true }),
  servers: () => app("servers", { mood: "idle", message: "Sending to Local" }),
  async docking() {
    app("workspace", { mood: "idle", message: "Drop to place the panel. Press Esc to cancel." });
    await document.fonts.ready;
    await new Promise((r) => setTimeout(r, 200));
    const target = $$(".group").find((g) => g.node.tabs.includes("book"));
    $('[data-panel="docs"]').classList.add("dragging");
    const show = () => { const r = target.getBoundingClientRect(); dock.paint("docs", { group: target.node, zone: "bottom", box: r }, r.left + r.width * 0.62, r.bottom - 60); };
    show();
    addEventListener("resize", show);
  },
  responses() {
    const titles = { empty: "Before sending", sending: "Sending", ok: "Success", client: "Error the spec describes", server: "Error the spec doesn't describe", offline: "No connection" };
    document.body.innerHTML = `<div class="page" style="padding:20px 28px"><div class="grid" style="grid-template-columns:repeat(3,1fr);grid-template-rows:repeat(2,1fr);height:100%;min-height:820px;gap:16px">${Object.entries(titles).map(([k, t]) => `<div class="vfill" style="gap:8px"><h3>${t}</h3><div class="group px" style="flex:1"><div class="body">${RESPONSE[k]()}</div></div></div>`).join("")}</div></div>`;
  },
  welcome() {
    const recent = [["whisker-cafe.yaml", "D:\\specs\\whisker-cafe.yaml", "11 endpoints", "today"], ["billing-api.json", "D:\\work\\billing\\openapi.json", "42 endpoints", "yesterday"], ["weather.yaml", "D:\\specs\\weather.yaml", "6 endpoints", "last week"]];
    document.body.innerHTML = frame("", { mood: "idle", message: "No spec open" });
    $(".title .cut").textContent = ""; $(".title .dirty").remove(); $('.title [aria-label="Server"]').remove(); $(".status .s-ok").remove(); $$(".status .muted").forEach((n) => n.remove());
    $$(".rail a").slice(0, 5).forEach((a) => { a.removeAttribute("href"); a.setAttribute("aria-disabled", "true"); a.style.opacity = 0.4; });
    $(".stage").innerHTML = `<div class="page" style="display:grid;place-items:center"><div class="grid" style="grid-template-columns:300px 520px;gap:72px;align-items:center">
      <div class="col" style="align-items:center"><span class="art" style="width:256px;height:208px">${ART.logo}</span><h1 style="margin-top:20px">API Kitten</h1><p class="muted">Build and test APIs from OpenAPI files</p></div>
      <div class="col" style="gap:20px"><div class="row wrap">${btn("Open a spec", { icon: "folder", kind: "primary" })}${btn("Create a spec", { icon: "plus" })}${btn("Open sample", { icon: "paw" })}</div>
        <div><h2 style="margin-bottom:8px">Recent files</h2><div class="card px">${recent.map(([n, p, c, w], i) => `<a href="02-workspace.html" class="row" style="padding:12px 14px;gap:14px;color:inherit;text-decoration:none;${i < 2 ? "border-bottom:2px solid var(--border)" : ""}"><span style="color:var(--primary)">${ic("file")}</span><span class="grow"><b>${n}</b><span class="muted small cut" style="display:block">${p}</span></span><span class="muted small" style="text-align:right">${c}<br>${w}</span></a>`).join("")}</div></div>
        <div class="px" style="--bc:var(--control);padding:20px;text-align:center"><p class="muted">Drop an OpenAPI v3 file here, JSON or YAML</p></div></div></div></div>`;
  },
  palette() {
    app("workspace", booked);
    const row = (icon, label, hint, on) => `<button class="${on ? "on" : ""}">${icon}<span class="grow cut">${label}</span><kbd>${hint}</kbd></button>`;
    overlay(`<section class="dialog px lift pal" role="dialog" aria-modal="true" aria-label="Search" style="width:640px"><div style="padding:12px">${field("visit", { icon: "search", cls: "is-focus", label: "Search endpoints, schemas and commands" })}</div>
      <div class="label" style="padding:4px 14px 0">Endpoints</div>${row(method("POST"), "/visits", "Book a visit", true)}${row(method("GET"), "/visits", "List visits")}${row(method("PUT"), "/visits/{visitId}", "Move a visit")}${row(method("DELETE"), "/visits/{visitId}", "Cancel a visit")}
      <div class="label" style="padding:10px 14px 0">Schemas</div>${row(ic("braces"), "Visit", "3 uses")}${row(ic("braces"), "VisitInput", "2 uses")}
      <div class="label" style="padding:10px 14px 0">Commands</div>${row(ic("plus"), "New endpoint in visits", "Ctrl+N")}${row(ic("layout"), "Reset panel layout", "")}
      <div class="tools" style="border-top:2px solid var(--border);gap:20px;margin-top:8px"><kbd>↑↓ move</kbd><kbd>Enter open</kbd><kbd>Ctrl+Enter send</kbd><kbd>Esc close</kbd></div></section>`);
  },
  settings() {
    app("workspace", booked);
    const line = (t, d, c) => `<div class="section row" style="gap:20px"><div class="grow"><b>${t}</b><div class="muted small">${d}</div></div>${c}</div>`;
    const sw = (theme) => `<button class="card px" data-theme="${theme}" style="--bc:var(--${document.documentElement.dataset.theme === theme ? "accent" : "control"});background:var(--bg);color:var(--text);padding:10px;width:150px"><span class="art" style="width:48px;height:39px;margin:auto">${ART.logo}</span><span class="pix" style="display:block;text-align:center;margin-top:6px;font-size:15px">${theme === "dark" ? "Night" : "Day"}</span></button>`;
    overlay(dialog("Settings", 760, `<div style="display:grid;grid-template-columns:180px 1fr"><nav class="tree" style="border-right:2px solid var(--border);padding-top:8px">${["Appearance", "Editor", "Requests", "Shortcuts", "Local data"].map((t, i) => `<button style="padding-left:14px;font:500 var(--ui-size) var(--ui-font)" ${i ? "" : 'aria-current="true"'}>${t}</button>`).join("")}</nav>
      <div>${line("Theme", "Pick one, or match Windows below", `<div class="row" style="gap:12px">${sw("dark")}${sw("light")}</div>`)}${line("Match Windows theme", "Switches when Windows does", toggle(false, "Match Windows theme"))}${line("Interface font", "For buttons, tabs and headings", `<div class="fonts" role="radiogroup" aria-label="Interface font">${[["pixel", "Pixel"], ["mono", "Clear mono"], ["system", "System"]].map(([id, name]) => `<span data-font="${id}"><button class="btn" role="radio" data-set-font="${id}" aria-checked="${document.documentElement.dataset.font === id}">${name}</button></span>`).join("")}</div>`)}${line("Code size", "JSON, YAML and tables", select("13 px", "", "Code size"))}${line("Show the kitten", "In empty panels and the status bar", toggle(true, "Show the kitten"))}${line("Reduce motion", "Stops the sending animation", toggle(false, "Reduce motion"))}${line("Panel layout", "Put every panel back where it started", btn("Reset layout", { icon: "reset" }))}</div></div>`));
  },
  unsaved() {
    app("workspace", { mood: "client", message: "Unsaved changes" });
    overlay(dialog("Save changes to whisker-cafe.yaml?", 560, `<div class="pad" style="padding:20px"><div class="row" style="gap:20px;align-items:flex-start"><span class="art" style="width:110px;height:80px">${ART.mascot.client}</span><div class="grow col"><p>You have 2 unsaved changes. Closing without saving loses them.</p><div class="row">${method("POST")}<span>/visits</span><span class="muted">example added</span></div><div class="row">${method("PUT")}<span>/visits/{visitId}</span><span class="muted">404 response added</span></div></div></div></div>
      <div class="tools" style="border-top:2px solid var(--border);padding:12px">${btn("Discard changes", { icon: "trash", kind: "danger" })}<span class="end"></span>${btn("Keep editing")}${btn("Save", { icon: "save", kind: "primary" })}</div>`));
  },
  components() {
    const block = (t, h, span = 1) => `<section class="card px pad" style="grid-column:span ${span}"><h3 style="margin-bottom:12px">${t}</h3>${h}</section>`;
    const colors = ["bg", "panel", "raised", "sunken", "selected", "border", "control", "text", "muted", "primary", "accent"];
    document.body.innerHTML = `<div class="page" style="padding:20px 28px"><div class="row" style="margin-bottom:16px;gap:16px"><span class="art" style="width:48px;height:39px">${ART.logo}</span><h2>Component sheet</h2><span class="end"></span><button class="btn" data-theme-toggle>${ic("sun")}Switch theme</button></div>
    <div class="grid" style="grid-template-columns:repeat(3,1fr);gap:16px">
    ${block("Color", `<div class="row wrap" style="gap:8px">${colors.map((c) => `<div style="width:68px"><div class="px" style="--bc:var(--control);height:28px;margin:2px;background:var(--${c})"></div><span class="small">${c}</span></div>`).join("")}</div>`, 2)}
    ${block("Type", `<h2>Pixelify Sans 22</h2><div class="pix" style="font-size:var(--ui-size)">Buttons and tabs, 16</div><div>JetBrains Mono 13 for data</div><div class="small muted">JetBrains Mono 12 for notes</div>`)}
    ${block("Buttons", `<div class="grid" style="grid-template-columns:repeat(5,auto);gap:10px;justify-content:start;align-items:center">${["Default", "Hover", "Pressed", "Focus"].map((s, i) => btn(s, { icon: "send", kind: "primary " + ["", "is-hover", "is-down", "is-focus"][i] })).join("")}<button class="btn" disabled>${ic("send")}Disabled</button>${["Default", "Hover", "Pressed", "Focus"].map((s, i) => btn(s, { kind: ["", "is-hover", "is-down", "is-focus"][i] })).join("")}${btn("Delete", { icon: "trash", kind: "danger" })}</div>`, 2)}
    ${block("Choices", `<div class="col"><div class="row">${check(true, "On")}Checked ${check(false, "Off")}Unchecked</div><div class="row">${toggle(true, "On")}On ${toggle(false, "Off")}Off</div><div>${select("application/json")}</div></div>`)}
    ${block("Fields", `<div class="grid" style="grid-template-columns:1fr 1fr;gap:12px"><div><span class="label">Default</span>${field("/visits")}</div><div><span class="label">Focus</span>${field("/visits", { cls: "is-focus" })}</div><div><span class="label">Placeholder</span>${field("", { ph: "Filter endpoints", icon: "search" })}</div><div><span class="label">Error</span>${field("visits", { cls: "bad" })}<span class="small s-server">Paths start with /</span></div></div>`, 2)}
    ${block("Methods and statuses", `<div class="col"><div class="row wrap" style="gap:14px">${["GET", "POST", "PUT", "PATCH", "DELETE"].map(method).join("")}</div><div class="row wrap" style="gap:14px"><b class="s-ok">201 Created</b><b class="s-redirect">304 Not Modified</b><b class="s-client">409 Conflict</b><b class="s-server">500 Server Error</b></div><div class="row wrap">${specChip()}${localChip()}</div></div>`)}
    ${block("Icons, 16 px", `<div class="row wrap" style="gap:14px">${Object.keys(ART.icons).map((n) => `<span title="${n}">${ic(n)}</span>`).join("")}</div>`, 1)}
    ${block("Kitten", `<div class="row wrap" style="gap:18px">${Object.keys(ART.mascot).map((s) => `<div style="text-align:center"><span class="art" style="width:88px;height:64px">${ART.mascot[s]}</span><span class="small">${s}</span></div>`).join("")}</div>`, 2)}
    ${block("Panel tabs and rows", `<div class="grid" style="grid-template-columns:1.5fr 1fr;gap:16px"><div class="px" style="margin:2px"><div class="tabs">${[["Selected", "folder", 'aria-selected="true"', ""], ["Unsaved", "code", "", '<span class="dirty"></span>'], ["Hover", "globe", 'style="background:var(--hover);color:var(--text)"', ""], ["Dragging", "file", 'style="opacity:.45"', ""]].map(([t, i, a, d]) => `<span class="tab" ${a}>${ic(i)}${t}${d}</span>`).join("")}</div></div><div class="tree" style="padding:0"><button aria-current="true">${method("GET")}Selected row</button><button style="background:var(--hover)">${method("PUT")}Hover row</button></div></div>`, 3)}
    </div></div>`;
  },
  index() {
    document.body.innerHTML = `<div class="page"><div class="row" style="gap:20px;margin-bottom:24px"><span class="art" style="width:80px;height:65px">${ART.logo}</span><div><h1>API Kitten designs</h1><p class="muted">Open the main workspace and drag its panel tabs to try the docking.</p></div><span class="end"></span><button class="btn" data-theme-toggle>${ic("sun")}Switch theme</button></div>
      <div class="grid" style="grid-template-columns:repeat(auto-fill,minmax(380px,1fr))">${SCREENS.map((s) => `<a class="card px" href="${s.file}.html" style="color:inherit;text-decoration:none"><picture><img data-shot="${s.file}" alt="" style="width:100%;display:block"></picture><div class="pad pix" style="font-size:16px">${s.title}</div></a>`).join("")}</div></div>`;
    const shots = () => $$("[data-shot]").forEach((i) => (i.src = `../exports/${document.documentElement.dataset.theme}/${i.dataset.shot}.png`));
    shots(); new MutationObserver(shots).observe(document.documentElement, { attributeFilter: ["data-theme"] });
  },
};

SCREEN[document.body.dataset.screen]();

// Send runs through the real states so the timing can be judged
document.addEventListener("click", (e) => {
  const box = $("[data-response]") ?? dock?.cache.response;
  if (!e.target.closest("[data-send]") || !box) return;
  box.innerHTML = RESPONSE.sending();
  setTimeout(() => (box.innerHTML = RESPONSE.ok()), 1400);
});
