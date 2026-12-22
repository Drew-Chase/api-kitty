// Generates tokens.css, the SVG art and the mockup pages, then checks contrast.
// Usage: node .design/tools/build.mjs
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { face, mascot, states, catColors, icons } from "./art.mjs";
import { screens } from "./screens.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const tokens = JSON.parse(readFileSync(join(root, "tokens.json"), "utf8"));
const out = (path, text) => {
  const file = join(root, path);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, text);
};
const kebab = (s) => s.replace(/[A-Z]/g, (c) => "-" + c.toLowerCase());

// Tokens
const block = (theme) => Object.entries(tokens.color[theme]).map(([k, v]) => `  --${kebab(k)}: ${v};`).join("\n");
out("mockups/generated/tokens.css",
  `/* Generated from tokens.json. Do not edit. */\n:root, [data-theme="dark"] {\n  color-scheme: dark;\n${block("dark")}\n}\n[data-theme="light"] {\n  color-scheme: light;\n${block("light")}\n}\n`);

// Art: horizontal runs of one color become one rect
function rects(rows, paint) {
  const width = rows[0].length;
  let body = "";
  rows.forEach((row, y) => {
    if (row.length !== width) throw new Error(`Row ${y} is ${row.length} wide, expected ${width}: ${row}`);
    for (let x = 0; x < width; ) {
      const c = row[x];
      let end = x + 1;
      while (end < width && row[end] === c) end++;
      if (c !== ".") body += `<rect x="${x}" y="${y}" width="${end - x}" height="1" fill="${paint(c)}"/>`;
      x = end;
    }
  });
  return { body, width, height: rows.length };
}
const svg = ({ body, width, height }, scale, attrs = "") =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}" width="${width * scale}" height="${height * scale}" shape-rendering="crispEdges"${attrs}>${body}</svg>`;

for (const theme of ["dark", "light"]) {
  const paint = (c) => tokens.color[theme][catColors[c]];
  out(`assets/logo/logo-${theme}.svg`, svg(rects(face(), paint), 16));
  for (const s of states) out(`assets/mascot/${s}-${theme}.svg`, svg(rects(mascot(s), paint), 8));
}
// One-color logo: line, eyes, nose and stripes only
out("assets/logo/logo-mono.svg", svg(rects(face().map((r) => r.replace(/[FWIP]/g, ".")), () => "currentColor"), 16));
// App icon: the face on a notched teal tile
const d = tokens.color.dark;
const tile = Array.from({ length: 24 }, (_, y) => {
  const inset = y === 0 || y === 23 ? 2 : y === 1 || y === 22 ? 1 : 0;
  return `<rect x="${inset}" y="${y}" width="${24 - inset * 2}" height="1" fill="${y > 20 ? d.primaryShade : d.primary}"/>`;
}).join("");
out("assets/logo/app-icon.svg", svg({ width: 24, height: 24,
  body: `${tile}<g transform="translate(4 3)">${rects(face(), (c) => d[catColors[c]]).body}</g>` }, 16));

const iconSvg = {};
for (const [name, art] of Object.entries(icons)) {
  const rows = art.split(" ").map((r) => r.padEnd(8, "."));
  if (rows.length !== 8) throw new Error(`Icon ${name} has ${rows.length} rows`);
  iconSvg[name] = svg(rects(rows, () => "currentColor"), 2, ' aria-hidden="true"');
  out(`assets/icons/${name}.svg`, iconSvg[name]);
}
const live = (rows) => svg(rects(rows, (c) => `var(--${kebab(catColors[c])})`), 1, ' aria-hidden="true"');
out("mockups/generated/art.js",
  `// Generated from tools/art.mjs. Do not edit.\nwindow.ART = ${JSON.stringify({
    icons: iconSvg, logo: live(face()), mascot: Object.fromEntries(states.map((s) => [s, live(mascot(s))])) }, null, 1)};\n`);

// Pages
const page = (id, title, font) => `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} | API Kitten</title>
<link rel="icon" href="../assets/logo/app-icon.svg">
<link rel="stylesheet" href="generated/tokens.css">
<link rel="stylesheet" href="kit.css">
<script>document.documentElement.dataset.theme = new URLSearchParams(location.search).get("theme") || (() => { try { return localStorage.getItem("kitten.theme"); } catch { return null; } })() || "dark";
document.documentElement.dataset.font = new URLSearchParams(location.search).get("font") || ${JSON.stringify(font ?? null)} || (() => { try { return localStorage.getItem("kitten.font"); } catch { return null; } })() || "pixel";</script>
</head>
<body data-screen="${id}">
<script src="generated/art.js"></script>
<script>window.SCREENS = ${JSON.stringify(screens)};</script>
<script src="kit.js"></script>
<script src="dock.js"></script>
<script src="panels.js"></script>
<script src="screens.js"></script>
</body>
</html>
`;
for (const s of screens) out(`mockups/${s.file}.html`, page(s.id, s.title, s.font));
out("mockups/index.html", page("index", "Design index"));

// Contrast
const lum = (hex) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
const surfaces = ["bg", "panel", "raised", "sunken", "hover", "selected"];
const colored = ["primary", "accent", "get", "post", "put", "patch", "delete", "ok", "redirect", "client", "server"];
const syntax = ["synKey", "synString", "synNumber", "synBool", "synComment"];
const pairs = [
  ...["text", "muted"].flatMap((f) => surfaces.map((b) => [f, b, 4.5])),
  ...colored.flatMap((f) => ["bg", "panel", "raised", "sunken", "selected"].map((b) => [f, b, 4.5])),
  ...syntax.map((f) => [f, "sunken", 4.5]),
  ["onPrimary", "primary", 4.5], ["onAccent", "accent", 4.5], ["text", "accentSoft", 4.5], ["accent", "accentSoft", 4.5],
  ...["bg", "panel", "raised", "sunken"].flatMap((b) => [["control", b, 3], ["accent", b, 3]]),
];
let failed = 0;
for (const theme of ["dark", "light"]) {
  const c = tokens.color[theme];
  let lowest = [99];
  for (const [f, b, min] of pairs) {
    const r = ratio(c[f], c[b]);
    if (min === 4.5 && r < lowest[0]) lowest = [r, f, b];
    if (r < min) { failed++; console.log(`FAIL ${theme} ${f} on ${b}: ${r.toFixed(2)} (needs ${min})`); }
  }
  console.log(`${theme}: ${pairs.length} pairs checked, lowest text pair ${lowest[0].toFixed(2)} (${lowest[1]} on ${lowest[2]})`);
}
if (failed) process.exitCode = 1;
