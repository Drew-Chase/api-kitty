// Small HTML helpers shared by every mockup.
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const el = (html) => { const t = document.createElement("template"); t.innerHTML = html.trim(); return t.content.firstElementChild; };
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const query = new URLSearchParams(location.search);
const isStatic = query.has("static"); // used by the exporter: ignore saved layouts

const ic = (name) => `<span class="ic">${ART.icons[name]}</span>`;
const logo = () => `<span class="art">${ART.logo}</span>`;
const cat = (state) => `<span class="art" role="img" aria-label="Kitten: ${state}">${ART.mascot[state]}</span>`;
const btn = (label, { icon, kind = "", attrs = "" } = {}) => `<button class="btn ${kind}" ${attrs}>${icon ? ic(icon) : ""}${label}</button>`;
const ib = (icon, label, attrs = "") => `<button class="ib" aria-label="${label}" title="${label}" ${attrs}>${ic(icon)}</button>`;
const method = (m) => `<span class="method m-${m.toLowerCase()}">${m}</span>`;
const field = (value, { cls = "", ph = "", icon, label = "Value" } = {}) =>
  `<label class="field ${cls}">${icon ? ic(icon) : ""}<input value="${esc(value).replace(/"/g, "&quot;")}" placeholder="${ph}" aria-label="${label}" spellcheck="false"></label>`;
const select = (value, cls = "", label = "") => `<button class="field select ${cls}" aria-haspopup="listbox" ${label ? `aria-label="${label}"` : ""}><span class="cut">${value}</span>${ic("down")}</button>`;
const check = (on, label) => `<button class="check" role="checkbox" aria-checked="${on}" aria-label="${label}">${ART.icons.check.replace('width="16" height="16"', 'width="12" height="12"')}</button>`;
const toggle = (on, label) => `<button class="switch" role="switch" aria-checked="${on}" aria-label="${label}"></button>`;
const chip = (text, cls = "", icon) => `<span class="chip ${cls}">${icon ? ic(icon) : ""}${text}</span>`;
const localChip = () => chip("Local only", "local", "device");
const specChip = () => chip("In spec", "spec", "file");
const subtabs = (tabs, active = 0) => `<div class="vfill grow" data-subtabs><div class="subtabs" role="tablist">${
  tabs.map((t, i) => `<button class="subtab" role="tab" aria-selected="${i === active}">${t.label}${t.count ? ` <b>${t.count}</b>` : ""}</button>`).join("")
}</div>${tabs.map((t, i) => `<div class="pane" role="tabpanel" ${i === active ? "" : "hidden"}>${t.html}</div>`).join("")}</div>`;

// Tiny highlighters, good enough for the sample documents
const hiJson = (line) => esc(line).replace(/("(?:[^"\\]|\\.)*")(\s*:)?|\b(true|false|null)\b|(-?\b\d+(?:\.\d+)?\b)|([{}\[\],])/g,
  (m, str, colon, bool, num, punct) => str ? (colon ? `<span class="k">${str}</span>${colon}` : `<span class="s">${str}</span>`)
    : bool ? `<span class="b">${m}</span>` : num ? `<span class="d">${m}</span>` : `<span class="p">${m}</span>`);
const hiYaml = (line) => {
  if (/^\s*#/.test(line)) return `<span class="c">${esc(line)}</span>`;
  const m = line.match(/^(\s*(?:- )?)([^\s:][^:]*|\/[^:]*):(\s.*|)$/);
  const val = (v) => /^\s*(true|false|null)\s*$/.test(v) ? `<span class="b">${v}</span>` : /^\s*-?\d+(\.\d+)*\s*$/.test(v) ? `<span class="d">${v}</span>` : `<span class="s">${esc(v)}</span>`;
  return m ? `${m[1]}<span class="k">${esc(m[2])}</span><span class="p">:</span>${val(m[3])}` : val(line);
};
const code = (text, { lang = "json", start = 1, err = [], hot = [] } = {}) => `<div class="code" tabindex="0" role="region" aria-label="${lang} source">${
  text.replace(/^\n|\n\s*$/g, "").split("\n").map((l, i) => {
    const n = i + start;
    return `<div class="l ${err.includes(n) ? "err" : ""} ${hot.includes(n) ? "hot" : ""}"><span class="n">${n}</span><code>${(lang === "json" ? hiJson : hiYaml)(l) || " "}</code></div>`;
  }).join("")}</div>`;

// Behavior shared by all pages
document.addEventListener("click", (e) => {
  const sub = e.target.closest(".subtab");
  if (sub) {
    const box = sub.closest("[data-subtabs]");
    const all = $$(".subtab", box), i = all.indexOf(sub);
    all.forEach((t, n) => t.setAttribute("aria-selected", n === i));
    [...box.children].filter((c) => c.classList.contains("pane")).forEach((p, n) => (p.hidden = n !== i));
  }
  const box = e.target.closest('[role="checkbox"],[role="switch"]');
  if (box) box.setAttribute("aria-checked", box.getAttribute("aria-checked") !== "true");
  const font = e.target.closest("[data-set-font]");
  if (font) {
    document.documentElement.dataset.font = font.dataset.setFont;
    $$("[data-set-font]").forEach((b) => b.setAttribute("aria-checked", b === font));
    try { localStorage.setItem("kitten.font", font.dataset.setFont); } catch {}
  }
  if (e.target.closest("[data-theme-toggle]")) {
    const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = next;
    try { localStorage.setItem("kitten.theme", next); } catch {}
  }
});
