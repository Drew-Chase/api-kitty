// Panel contents, all based on one sample spec: whisker-cafe.yaml
const OPS = [
  ["cats", [["GET", "/cats"], ["POST", "/cats"], ["GET", "/cats/{catId}"], ["PATCH", "/cats/{catId}"], ["DELETE", "/cats/{catId}"]]],
  ["visits", [["GET", "/visits"], ["POST", "/visits"], ["PUT", "/visits/{visitId}"], ["DELETE", "/visits/{visitId}"]]],
  ["treats", [["GET", "/treats"], ["POST", "/treats/orders"]]],
];
const BODY = `
{
  "catId": "cat_mochi",
  "guestName": "Robin",
  "startsAt": "2027-01-09T14:00:00Z",
  "durationMinutes": 45,
  "treats": ["salmon-bites"],
  "firstVisit": true
}`;
const CREATED = `
{
  "id": "visit_8f21",
  "status": "confirmed",
  "cat": {
    "id": "cat_mochi",
    "name": "Mochi",
    "mood": "playful"
  },
  "guestName": "Robin",
  "startsAt": "2027-01-09T14:00:00Z",
  "durationMinutes": 45,
  "treats": ["salmon-bites"],
  "firstVisit": true,
  "totalCents": 1800
}`;
const YAML = `
  /visits:
    post:
      tags: [visits]
      operationId: bookVisit
      summary: Book a visit
      requestBody:
        required: true
        content:
          application/json:
            schema:
              $ref: '#/components/schemas/VisitInput'
      responses:
        '201':
          description: Visit booked
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Visit'
        '409':
          description: That cat is napping
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/Problm'
      security:
        - cafeToken: []
  # Moving a visit keeps the same id
  /visits/{visitId}:
    put:
      tags: [visits]
      operationId: moveVisit`;

const kvRow = (on, name, type, value, desc, required) => `<tr><td style="width:36px">${check(on, "Send " + name)}</td>
  <td><div>${name}${required ? ' <span class="req">required</span>' : ""}</div><div class="muted small">${type}</div></td>
  <td><input value="${value}" aria-label="${name} value" placeholder="not set"></td><td class="muted small narrow-hide">${desc}</td></tr>`;
const kv = (rows) => `<table class="kv"><thead><tr><th></th><th>Name</th><th>Value</th><th class="narrow-hide">From the spec</th></tr></thead><tbody>${rows.map((r) => kvRow(...r)).join("")}</tbody></table>`;

const urlBar = (m, path, sending) => `<div class="tools url">
  <button class="field select" aria-label="Method">${method(m)}${ic("down")}</button>
  <label class="field grow"><span class="muted narrow-hide">{{server}}</span><input value="${path}" aria-label="Request path" spellcheck="false"></label>
  ${sending ? btn("Cancel", { icon: "close" }) : btn("Send", { icon: "send", kind: "primary", attrs: "data-send" })}</div>`;
const authPane = `<div class="pad col"><div class="row wrap">${chip("cafeToken", "spec", "lock")}<span class="muted">HTTP bearer, required by this operation</span></div>
  <div><span class="label">Token</span><div class="row">${field("••••••••••••••••••••", { cls: "grow", label: "Token" })}${localChip()}</div></div>
  <p class="muted small">The spec stores only the scheme. The token never leaves this device's app data.</p></div>`;

function requestPanel(kind) {
  const book = kind === "book";
  return `<div class="vfill">${urlBar(book ? "POST" : "GET", book ? "/visits" : "/cats/{catId}")}
    ${subtabs(book ? [
      { label: "Params", html: `<div class="empty"><p>This operation has no parameters in the spec.</p>${btn("Add parameter", { icon: "plus" })}</div>` },
      { label: "Headers", count: 2, html: kv([[true, "Idempotency-Key", "string, uuid", "7d1f0c52-1a7e", "Repeat safely"], [false, "Accept-Language", "string", "en", "Default en"]]) },
      { label: "Body", html: `<div class="vfill" style="height:100%"><div class="tools line">${select("application/json", "", "Content type")}<span class="narrow-hide">${select("Weekend visit", "", "Example")}</span><span class="end"></span>${btn("Fill from schema", { icon: "braces" })}</div><div class="grow scroll">${code(BODY)}</div>
        <div class="tools small" style="border-top:2px solid var(--border)"><span class="s-ok">${ic("check")}</span><span>Matches VisitInput</span></div></div>` },
      { label: "Auth", html: authPane },
    ] : [
      { label: "Params", count: 3, html: kv([[true, "catId", "string, path", "cat_mochi", "Pattern ^cat_", true], [true, "include", "array, query", "visits", "visits, treats"], [false, "locale", "string, query", "", "Default en"]]) },
      { label: "Headers", html: kv([[false, "Accept-Language", "string", "en", "Default en"]]) },
      { label: "Auth", html: authPane },
    ], book ? 2 : 0)}</div>`;
}

const respHead = (cls, status, time, size) => `<div class="tools line wrap"><b class="${cls}" style="font-size:16px">${status}</b><span class="muted">${time}</span><span class="muted narrow-hide">${size}</span><span class="end"></span>${cls === "s-ok" ? btn("Save as example", { icon: "save" }) : ""}${ib("copy", "Copy response body")}</div>`;
const respBody = (text, checks = [[true, "Status 201 is described in the spec"], [true, "Body matches the Visit schema"], [true, "Content type matches"]], created = true) => subtabs([
  { label: "Body", html: code(text) },
  { label: "Headers", count: created ? 4 : 3, html: `<table><tbody>${[["content-type", "application/json"], ["x-request-id", "b81c04"], ["server", "whisker/2.4"], ...(created ? [["location", "/visits/visit_8f21"]] : [])].map(([a, b]) => `<tr><td class="k">${a}</td><td>${b}</td></tr>`).join("")}</tbody></table>` },
  { label: "Checks", count: checks.length, html: `<div class="pad col">${checks.map(([ok, t]) => `<div class="row"><span class="${ok ? "s-ok" : "s-server"}">${ic(ok ? "check" : "error")}</span>${t}</div>`).join("")}</div>` },
]);
const RESPONSE = {
  empty: () => `<div class="empty">${cat("idle")}<h2>Ready when you are</h2><p>Send the request to see the response here.</p><kbd>Ctrl+Enter</kbd></div>`,
  sending: () => `<div class="empty">${cat("sending")}<h2>Chasing a response</h2><div class="walk px"></div><p>POST /visits, 0.4 s</p>${btn("Cancel", { icon: "close" })}</div>`,
  ok: () => `<div class="vfill">${respHead("s-ok", "201 Created", "148 ms", "312 B")}${respBody(CREATED)}</div>`,
  client: () => `<div class="vfill">${respHead("s-client", "409 Conflict", "61 ms", "118 B")}<div class="tools line">${`<span style="width:44px;height:32px" class="art">${ART.mascot.client}</span>`}<span>Described in the spec: “That cat is napping”</span></div>${respBody(`
{
  "code": "cat_unavailable",
  "message": "Mochi is napping until 15:00",
  "retryAfter": "2027-01-09T15:00:00Z"
}`, [[true, "Status 409 is described in the spec"], [true, "Body matches the Problem schema"]], false)}</div>`,
  server: () => `<div class="vfill">${respHead("s-server", "500 Server Error", "2.1 s", "47 B")}<div class="tools line">${`<span style="width:44px;height:32px" class="art">${ART.mascot.server}</span>`}<span>The spec doesn't describe a 500 response for this operation.</span></div>${respBody(`
{
  "message": "Unexpected error"
}`, [[false, "Status 500 is not in the spec"]], false)}</div>`,
  offline: () => `<div class="empty">${cat("offline")}<h2>Couldn't connect</h2><p>Nothing answered at localhost:8080. Check that the server is running, or choose another server.</p><div class="row">${btn("Try again", { icon: "reset" })}${btn("Change server", { icon: "globe" })}</div></div>`,
};

const typeRow = (name, type, req, desc) => `<div class="section"><div class="row wrap"><b>${name}</b><span class="k">${type}</span>${req ? '<span class="req small">required</span>' : '<span class="muted small">optional</span>'}</div><div class="muted">${desc}</div></div>`;
const docsHtml = () => `<div class="scroll"><div class="section"><h2>Book a visit</h2><div class="row" style="margin:4px 0 8px">${method("POST")}<span>/visits</span></div><p class="muted">Reserves time with one cat. Fails if the cat is napping.</p></div>
  <div class="tools line"><h3>VisitInput</h3><span class="end"></span><a href="04-schema-editor.html">Open schema</a></div>
  ${typeRow("catId", "string", true, "Pattern ^cat_[a-z]+$")}${typeRow("guestName", "string", true, "1 to 80 characters")}${typeRow("startsAt", "date-time", true, "Must be during opening hours")}${typeRow("durationMinutes", "integer", false, "15 to 120, default 30")}${typeRow("treats", "array of string", false, "Up to 5 items")}${typeRow("firstVisit", "boolean", false, "Default false")}</div>`;

const explorerHtml = (current = "POST /visits") => `<div class="vfill"><div class="tools">${field("", { cls: "grow", ph: "Filter endpoints", icon: "search", label: "Filter endpoints" })}${ib("plus", "New endpoint")}</div>
  <div class="tree grow">${OPS.map(([tag, ops]) => `<button class="tagrow" aria-expanded="true">${ic("down")}${tag}<span class="muted small end">${ops.length}</span></button>${ops.map(([m, p]) => `<button ${`${m} ${p}` === current ? 'aria-current="true"' : ""} title="${m} ${p}">${method(m)}<span class="cut">${p}</span></button>`).join("")}`).join("")}
  <button class="tagrow" aria-expanded="false">${ic("right")}Schemas<span class="muted small end">7</span></button><button class="tagrow" aria-expanded="false">${ic("right")}Security<span class="muted small end">2</span></button></div></div>`;

const historyHtml = () => `<div class="scroll"><table><thead><tr><th>Status</th><th>Request</th><th class="narrow-hide">Server</th><th>Time</th><th>Sent</th></tr></thead><tbody>${[
  ["s-ok", "201", "POST", "/visits", "Local", "148 ms", "just now"], ["s-client", "409", "POST", "/visits", "Local", "61 ms", "2 min ago"], ["s-ok", "200", "GET", "/cats/cat_mochi", "Local", "34 ms", "5 min ago"], ["s-server", "500", "GET", "/treats", "Staging", "2.1 s", "18 min ago"], ["s-ok", "204", "DELETE", "/visits/visit_71aa", "Staging", "90 ms", "yesterday"],
].map(([c, s, m, p, sv, t, w]) => `<tr><td class="${c}"><b>${s}</b></td><td>${method(m)} ${p}</td><td class="muted narrow-hide">${sv}</td><td>${t}</td><td class="muted">${w}</td></tr>`).join("")}</tbody></table></div>`;
const problemsHtml = () => `<div class="scroll"><table><tbody>
  <tr><td style="width:36px" class="s-server">${ic("error")}</td><td>Can't find schema <b>Problm</b>. Did you mean <b>Problem</b>?</td><td class="muted narrow-hide">line 165</td><td style="width:140px">${btn("Fix", { icon: "pencil" })}</td></tr>
  <tr><td class="s-client">${ic("warn")}</td><td>moveVisit has no 404 response, but its path has a parameter.</td><td class="muted narrow-hide">line 170</td><td>${btn("Add 404", { icon: "plus" })}</td></tr></tbody></table></div>`;

const respRow = (cls, s, desc, schema) => `<tr><td class="${cls}"><b>${s}</b></td><td><input value="${desc}" aria-label="${s} description"></td><td>${chip(schema, "", "link")}</td><td style="width:48px">${ib("trash", "Remove " + s)}</td></tr>`;
const endpointHtml = () => `<div class="scroll"><div class="tools url line"><button class="field select" aria-label="Method">${method("PUT")}${ic("down")}</button>${field("/visits/{visitId}", { cls: "grow", label: "Path" })}${btn("Try it", { icon: "send", kind: "primary" })}</div>
  <div class="section"><div class="grid" style="grid-template-columns:1fr 1fr;gap:12px"><div><span class="label">Summary</span>${field("Move a visit", { label: "Summary" })}</div><div><span class="label">Operation ID</span>${field("moveVisit", { label: "Operation ID" })}</div>
    <div style="grid-column:1/-1"><span class="label">Description</span>${field("Changes the time of a visit and keeps the same id.", { label: "Description" })}</div>
    <div><span class="label">Tags</span><div class="row">${chip("visits", "", "tag")}${ib("plus", "Add tag")}</div></div><div><span class="label">Deprecated</span>${toggle(false, "Deprecated")}</div></div></div>
  <div class="tools"><h3>Parameters</h3><span class="end"></span>${btn("Add parameter", { icon: "plus" })}</div>
  <table class="kv" style="border-top:2px solid var(--border)"><thead><tr><th>Name</th><th>In</th><th>Type</th><th>Required</th><th class="narrow-hide">Example</th></tr></thead><tbody>
    <tr><td><input value="visitId" aria-label="Parameter name"></td><td>path</td><td class="k">string</td><td><span class="row">${ic("lock")}<span class="muted small">always</span></span></td><td class="muted narrow-hide">visit_8f21</td></tr>
    <tr><td><input value="notifyGuest" aria-label="Parameter name"></td><td>query</td><td class="k">boolean</td><td>${check(false, "Required")}</td><td class="muted narrow-hide">true</td></tr></tbody></table>
  <div class="tools"><h3>Request body</h3>${check(true, "Body required")}<span class="muted">required</span></div>
  <div class="tools line wrap" style="padding-top:0">${select("application/json", "", "Content type")}${chip("VisitInput", "", "link")}<span class="end"></span>${btn("Change schema", { icon: "braces" })}</div>
  <div class="tools"><h3>Responses</h3><span class="end"></span>${btn("Add response", { icon: "plus" })}</div>
  <table class="kv" style="border-top:2px solid var(--border)"><tbody>${respRow("s-ok", "200", "Visit moved", "Visit")}${respRow("s-client", "404", "No visit with that id", "Problem")}${respRow("s-client", "409", "That cat is napping", "Problem")}</tbody></table></div>`;
const previewHtml = () => `<div class="vfill"><div class="tools line"><span class="muted">What this form writes to the file</span><span class="end"></span>${select("YAML", "", "Format")}</div><div class="grow scroll">${code(`
/visits/{visitId}:
  put:
    tags: [visits]
    operationId: moveVisit
    summary: Move a visit
    description: Changes the time of a visit and keeps the same id.
    parameters:
      - name: visitId
        in: path
        required: true
        schema:
          type: string
        example: visit_8f21
      - name: notifyGuest
        in: query
        schema:
          type: boolean
    requestBody:
      required: true
      content:
        application/json:
          schema:
            $ref: '#/components/schemas/VisitInput'
    responses:
      '200':
        description: Visit moved`, { lang: "yaml", start: 169, hot: [173] })}</div></div>`;

const schemaListHtml = () => `<div class="vfill"><div class="tools">${field("", { cls: "grow", ph: "Filter schemas", icon: "search", label: "Filter schemas" })}${ib("plus", "New schema")}</div><div class="tree grow">${[["Cat", 5], ["CatInput", 2], ["Mood", 1], ["Problem", 8], ["Treat", 2], ["Visit", 3], ["VisitInput", 2]].map(([n, c]) => `<button style="padding-left:12px" ${n === "Visit" ? 'aria-current="true"' : ""}>${ic("braces")}${n}<span class="end muted small">${c} uses</span></button>`).join("")}</div></div>`;
const prop = (name, type, req, desc, { ref, on } = {}) => `<div class="prop ${on ? "on" : ""}"><span class="muted">${ic(ref ? "link" : type.startsWith("array") ? "copy" : "tag")}</span><b class="cut">${name}</b>${ref ? `<a href="#" class="cut">${type}</a>` : `<span class="k cut">${type}</span>`}<span class="row">${check(req, name + " required")}<span class="small muted">req</span></span><span class="muted cut">${desc}</span>${ib("more", "Options for " + name)}</div>`;
const schemaHtml = () => `<div class="scroll"><div class="section"><div class="row"><h2>Visit</h2>${chip("object")}<span class="end"></span>${btn("Add property", { icon: "plus" })}</div><p class="muted">A confirmed or pending booking with one cat.</p></div>
  ${prop("id", "string", true, "Read only, ^visit_")}${prop("status", "enum", true, "pending, confirmed, cancelled", { on: true })}${prop("cat", "Cat", true, "Uses the shared Cat schema", { ref: true })}${prop("guestName", "string", true, "1 to 80 characters")}${prop("startsAt", "date-time", true, "During opening hours")}${prop("durationMinutes", "integer", false, "15 to 120, default 30")}${prop("treats", "array of string", false, "Up to 5 items")}${prop("firstVisit", "boolean", false, "Default false")}${prop("totalCents", "integer", true, "Read only")}
  <div class="section"><h3>status</h3><div class="grid" style="grid-template-columns:1fr 1fr;gap:12px"><div><span class="label">Type</span>${select("string", "", "Type")}</div><div><span class="label">Default</span>${select("pending", "", "Default")}</div><div style="grid-column:1/-1"><span class="label">Allowed values</span><div class="row wrap">${["pending", "confirmed", "cancelled"].map((v) => chip(v, "", "close")).join("")}${ib("plus", "Add value")}</div></div></div></div>
  <div class="section"><h3>Used by</h3><div class="col"><div>${method("GET")} /visits <span class="muted">200 response</span></div><div>${method("POST")} /visits <span class="muted">201 response</span></div><div>${method("PUT")} /visits/{visitId} <span class="muted">200 response</span></div></div></div></div>`;
const exampleHtml = () => `<div class="vfill"><div class="tools line"><span>${select("Confirmed visit", "", "Example")}</span><span class="end"></span>${specChip()}</div><div class="grow scroll">${code(CREATED)}</div><div class="tools small" style="border-top:2px solid var(--border)"><span class="s-ok">${ic("check")}</span>Example matches the schema</div></div>`;

const sourceHtml = () => `<div class="vfill"><div class="tools line">${select("YAML", "", "Format")}<span class="muted cut">paths › /visits › post</span><span class="end"></span>${btn("Format", { icon: "code" })}</div><div class="grow scroll">${code(YAML, { lang: "yaml", start: 142, err: [165], hot: [146] })}</div></div>`;
const formHtml = () => `<div class="scroll"><div class="section"><div class="row">${method("POST")}<b>/visits</b></div></div><div class="section"><span class="label">Summary</span>${field("Book a visit", { label: "Summary" })}<span class="label" style="margin-top:12px">Operation ID</span>${field("bookVisit", { label: "Operation ID" })}</div>
  <div class="section"><h3>Request body</h3><div class="row">${chip("VisitInput", "", "link")}<span class="muted">application/json</span></div></div>
  <div class="section"><h3>Responses</h3><div class="col"><div class="row"><b class="s-ok">201</b><span class="grow">Visit booked</span>${chip("Visit", "", "link")}</div><div class="row"><b class="s-client">409</b><span class="grow">That cat is napping</span><span class="s-server row">${ic("error")}Problm</span></div></div></div>
  <div class="section"><h3>Security</h3>${chip("cafeToken", "", "lock")}</div></div>`;

const serversHtml = () => `<div class="scroll"><div class="tools line"><h3>Servers</h3>${specChip()}<span class="end"></span>${btn("Add server", { icon: "plus" })}</div>
  ${[["Local", "http://localhost:8080", "Used now"], ["Staging", "https://{region}.staging.whisker.example", ""], ["Production", "https://api.whisker.example/v2", ""]].map(([n, u, a]) => `<div class="section"><div class="row"><h3>${n}</h3>${a ? chip(a, "spec", "check") : ""}<span class="end"></span>${ib("pencil", "Edit " + n)}${ib("trash", "Remove " + n)}</div><div style="margin-top:6px">${field(u, { label: n + " URL" })}</div>${n === "Staging" ? `<div class="row" style="margin-top:12px"><span class="muted">region</span>${select("eu", "", "region")}<span class="muted small">Values: eu, us</span></div>` : ""}</div>`).join("")}
  <div class="pad"><div class="note px">${ic("file")}<span>Servers and their variables are part of OpenAPI, so everyone who opens this file sees them.</span></div></div></div>`;
const authHtml = () => `<div class="scroll"><div class="tools line"><h3>Security schemes</h3>${specChip()}<span class="end"></span>${btn("Add scheme", { icon: "plus" })}</div>
  <div class="section"><div class="row">${ic("lock")}<h3>cafeToken</h3><span class="muted">HTTP bearer</span><span class="end muted small">9 endpoints</span></div></div>
  <div class="section"><div class="row">${ic("lock")}<h3>partnerKey</h3><span class="muted">API key in header</span><span class="end muted small">2 endpoints</span></div></div>
  <div class="tools line"><h3>Your values</h3>${localChip()}</div>
  <table class="kv"><thead><tr><th>Scheme</th><th>Server</th><th>Value</th></tr></thead><tbody><tr><td>cafeToken</td><td>Local</td><td><input type="password" value="sample-value" aria-label="cafeToken for Local"></td></tr><tr><td>cafeToken</td><td>Staging</td><td><input type="password" value="sample-value" aria-label="cafeToken for Staging"></td></tr><tr><td>partnerKey</td><td>Staging</td><td><input value="" placeholder="not set" aria-label="partnerKey for Staging"></td></tr></tbody></table>
  <div class="pad"><div class="note px local">${ic("device")}<span>These values stay on this device. They are never written to whisker-cafe.yaml, even when you save an example.</span></div></div></div>`;

const PANELS = {
  explorer: { title: "Endpoints", icon: "folder", html: () => explorerHtml() },
  explorerPut: { title: "Endpoints", icon: "folder", html: () => explorerHtml("PUT /visits/{visitId}") },
  book: { title: "Book a visit", method: "POST", dirty: true, html: () => requestPanel("book") },
  cat: { title: "Get a cat", method: "GET", html: () => requestPanel("cat") },
  response: { title: "Response", icon: "inbox", html: () => `<div class="vfill" data-response>${RESPONSE.ok()}</div>` },
  docs: { title: "Docs", icon: "file", html: docsHtml },
  history: { title: "History", icon: "history", html: historyHtml },
  problems: { title: "Problems", icon: "warn", html: problemsHtml },
  endpoint: { title: "Move a visit", method: "PUT", dirty: true, html: endpointHtml },
  preview: { title: "Spec preview", icon: "code", html: previewHtml },
  schemaList: { title: "Schemas", icon: "folder", html: schemaListHtml },
  schema: { title: "Visit", icon: "braces", html: schemaHtml },
  example: { title: "Example", icon: "code", html: exampleHtml },
  source: { title: "whisker-cafe.yaml", icon: "code", dirty: true, html: sourceHtml },
  form: { title: "Form", icon: "pencil", html: formHtml },
  servers: { title: "Servers", icon: "globe", html: serversHtml },
  auth: { title: "Auth", icon: "lock", html: authHtml },
};
const G = (...tabs) => ({ tabs, active: tabs[0] });
const H = (sizes, ...kids) => ({ dir: "h", sizes, kids }), V = (sizes, ...kids) => ({ dir: "v", sizes, kids });
const LAYOUTS = {
  workspace: H([0.19, 0.81], G("explorer"), V([0.72, 0.28], H([0.52, 0.48], G("book", "cat"), G("response", "docs")), G("history", "problems"))),
  endpoint: H([0.19, 0.47, 0.34], G("explorerPut"), G("endpoint"), G("preview")),
  schemas: H([0.18, 0.5, 0.32], G("schemaList"), G("schema"), G("example")),
  source: H([0.19, 0.81], G("explorer"), V([0.78, 0.22], H([0.62, 0.38], G("source"), G("form")), G("problems", "history"))),
  servers: H([0.19, 0.42, 0.39], G("explorer"), G("servers"), G("auth")),
};
