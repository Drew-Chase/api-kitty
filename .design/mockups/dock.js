// Docking prototype. The tree has two node kinds, like gpui-kit: splits and tab groups.
//   split: { dir: "h" | "v", sizes: [..], kids: [..] }     group: { tabs: [panelId], active: panelId }
const LABEL = { left: "Split left", right: "Split right", top: "Split up", bottom: "Split down", center: "Add as tab" };

class Dock {
  constructor(host, layout, panels, key) {
    Object.assign(this, { host, panels, key: "kitten.layout." + key, initial: JSON.stringify(layout), cache: {}, zoomed: null });
    this.root = this.load() ?? JSON.parse(this.initial);
    this.render();
  }
  load() {
    if (isStatic) return null;
    try {
      const saved = JSON.parse(localStorage.getItem(this.key));
      const ids = (n) => (n.kids ? n.kids.flatMap(ids) : n.tabs);
      // A layout that names other panels than this version has is dropped, never half-restored
      return saved && ids(saved).sort().join() === ids(JSON.parse(this.initial)).sort().join() ? saved : null;
    } catch { return null; }
  }
  save() { if (!isStatic) try { localStorage.setItem(this.key, JSON.stringify(this.root)); } catch {} }
  reset() { this.root = JSON.parse(this.initial); this.zoomed = null; this.save(); this.render(); }

  groups(n = this.root) { return n.kids ? n.kids.flatMap((k) => this.groups(k)) : [n]; }
  parentOf(node, n = this.root) {
    if (!n.kids) return null;
    return n.kids.includes(node) ? n : n.kids.map((k) => this.parentOf(node, k)).find(Boolean) ?? null;
  }
  tidy(n) {
    if (!n.kids) return n.tabs.length ? n : null;
    const kids = [], sizes = [];
    n.kids.forEach((k, i) => {
      const t = this.tidy(k);
      if (!t) return;
      if (t.kids && t.dir === n.dir) {
        const sum = t.sizes.reduce((a, b) => a + b, 0);
        t.kids.forEach((g, j) => { kids.push(g); sizes.push((n.sizes[i] * t.sizes[j]) / sum); });
      } else { kids.push(t); sizes.push(n.sizes[i]); }
    });
    if (kids.length < 2) return kids[0] ?? null;
    return Object.assign(n, { kids, sizes });
  }
  // target null means the outer edge of the whole dock
  move(id, target, zone, index) {
    const from = this.groups().find((g) => g.tabs.includes(id));
    if (from === target && zone !== "center" && from.tabs.length === 1) return;
    const at = from.tabs.indexOf(id);
    from.tabs.splice(at, 1);
    if (from.active === id) from.active = from.tabs[Math.min(at, from.tabs.length - 1)];
    if (zone === "center") {
      let i = index ?? target.tabs.length;
      if (from === target && index != null && at < index) i--;
      target.tabs.splice(i, 0, id);
      target.active = id;
    } else {
      const group = { tabs: [id], active: id };
      const old = target ?? this.root, first = zone === "left" || zone === "top", part = target ? 0.5 : 0.25;
      const split = { dir: zone === "left" || zone === "right" ? "h" : "v", kids: first ? [group, old] : [old, group], sizes: first ? [part, 1 - part] : [1 - part, part] };
      const parent = target && this.parentOf(target);
      if (parent) parent.kids[parent.kids.indexOf(target)] = split; else this.root = split;
    }
    this.root = this.tidy(this.root);
    this.save();
    this.render();
  }

  render() {
    this.closeMenu();
    this.host.replaceChildren(this.zoomed && this.groups().includes(this.zoomed) ? this.groupEl(this.zoomed) : this.nodeEl(this.root));
  }
  nodeEl(n) {
    if (!n.kids) return this.groupEl(n);
    const box = el(`<div class="split ${n.dir}"></div>`);
    n.kids.forEach((k, i) => {
      if (i) box.append(this.barEl(n, i, box));
      const child = this.nodeEl(k);
      child.style.flexGrow = n.sizes[i] * 100;
      box.append(child);
    });
    return box;
  }
  barEl(n, i, box) {
    const bar = el(`<div class="bar" role="separator" tabindex="0" aria-label="Resize panels" aria-orientation="${n.dir === "h" ? "vertical" : "horizontal"}"></div>`);
    const shift = (px) => {
      const [a, b] = [box.children[(i - 1) * 2], box.children[i * 2]];
      const size = (e) => (n.dir === "h" ? e.offsetWidth : e.offsetHeight);
      const total = size(a) + size(b), min = n.dir === "h" ? 200 : 90, sum = n.sizes[i - 1] + n.sizes[i];
      const next = Math.max(min, Math.min(total - min, size(a) + px));
      if (total < min * 2) return;
      n.sizes[i - 1] = (sum * next) / total; n.sizes[i] = sum - n.sizes[i - 1];
      a.style.flexGrow = n.sizes[i - 1] * 100; b.style.flexGrow = n.sizes[i] * 100;
    };
    bar.onpointerdown = (e) => {
      bar.setPointerCapture(e.pointerId);
      let last = n.dir === "h" ? e.clientX : e.clientY;
      bar.onpointermove = (m) => { const now = n.dir === "h" ? m.clientX : m.clientY; shift(now - last); last = now; };
      bar.onpointerup = bar.onpointercancel = () => { bar.onpointermove = null; this.save(); };
    };
    bar.onkeydown = (e) => {
      const d = { ArrowLeft: -16, ArrowUp: -16, ArrowRight: 16, ArrowDown: 16 }[e.key];
      if (d) { e.preventDefault(); shift(d); this.save(); }
    };
    return bar;
  }
  groupEl(g) {
    const box = el(`<section class="group px"><div class="tabs"><div class="tablist" role="tablist"></div></div><div class="body"></div></section>`);
    box.node = g;
    for (const id of g.tabs) {
      const p = this.panels[id];
      const tab = el(`<button class="tab" role="tab" aria-selected="${id === g.active}" data-panel="${id}">${p.method ? method(p.method) : ic(p.icon)}<span class="t">${p.title}</span>${p.dirty ? '<span class="dirty" title="Unsaved changes"></span>' : ""}</button>`);
      tab.onclick = () => { if (g.active !== id) { g.active = id; this.save(); this.render(); } };
      tab.ondblclick = () => this.zoom(g);
      tab.onpointerdown = (e) => this.startDrag(e, tab, id);
      $(".tablist", box).append(tab);
    }
    const more = el(ib("more", "Panel menu", 'aria-haspopup="menu"'));
    more.onclick = () => this.openMenu(g, box);
    $(".tabs", box).append(more);
    // Keep panel elements alive so moving a panel never loses what was typed in it
    $(".body", box).append((this.cache[g.active] ??= el(this.panels[g.active].html())));
    return box;
  }
  zoom(g) { this.zoomed = this.zoomed === g ? null : g; this.render(); }

  // The menu gives keyboard users everything dragging does
  openMenu(g, box) {
    if (this.menu) return this.closeMenu();
    this.menu = el(`<div class="pop px lift" role="menu"></div>`);
    const add = (label, run) => { const b = el(`<button role="menuitem">${label}</button>`); b.onclick = () => { this.closeMenu(); run(); }; this.menu.append(b); };
    add(this.zoomed ? "Restore panel" : "Zoom panel", () => this.zoom(g));
    if (!this.zoomed) {
      if (g.tabs.length > 1) for (const z of ["left", "right", "top", "bottom"]) add(LABEL[z], () => this.move(g.active, g, z));
      this.groups().filter((o) => o !== g).forEach((o) => add(`Move beside ${this.panels[o.active].title}`, () => this.move(g.active, o, "center")));
      add("Reset layout", () => this.reset());
    }
    const a = box.getBoundingClientRect(), h = this.host.getBoundingClientRect();
    this.host.append(this.menu);
    this.menu.style.left = Math.max(4, a.right - h.left - this.menu.offsetWidth - 6) + "px";
    this.menu.style.top = Math.min(a.top - h.top + 38, h.height - this.menu.offsetHeight - 6) + "px";
    $("button", this.menu).focus();
    this.menu.onkeydown = (e) => {
      const all = $$("button", this.menu), i = all.indexOf(document.activeElement);
      if (e.key === "Escape") this.closeMenu();
      if (e.key === "ArrowDown") all[(i + 1) % all.length].focus();
      if (e.key === "ArrowUp") all[(i - 1 + all.length) % all.length].focus();
    };
    this.away = (e) => { if (!this.menu?.contains(e.target) && !e.target.closest('[aria-haspopup="menu"]')) this.closeMenu(); };
    document.addEventListener("pointerdown", this.away);
  }
  closeMenu() { this.menu?.remove(); this.menu = null; document.removeEventListener("pointerdown", this.away); }

  // Dragging
  startDrag(e, tab, id) {
    if (e.button || this.zoomed) return;
    const x0 = e.clientX, y0 = e.clientY;
    let hit = null, live = false;
    const move = (m) => {
      if (!live && Math.hypot(m.clientX - x0, m.clientY - y0) < 6) return;
      if (!live) { live = true; tab.classList.add("dragging"); }
      hit = this.hit(m.clientX, m.clientY);
      this.paint(id, hit, m.clientX, m.clientY);
    };
    const stop = (drop) => () => {
      removeEventListener("pointermove", move); removeEventListener("pointerup", up); removeEventListener("pointercancel", cancel); removeEventListener("keydown", key);
      this.clearPaint(); tab.classList.remove("dragging");
      if (drop && live && hit) this.move(id, hit.group, hit.zone, hit.index);
    };
    const up = stop(true), cancel = stop(false), key = (k) => { if (k.key === "Escape") cancel(); };
    addEventListener("pointermove", move); addEventListener("pointerup", up); addEventListener("pointercancel", cancel); addEventListener("keydown", key);
  }
  hit(x, y) {
    const h = this.host.getBoundingClientRect();
    if (x < h.left - 10 || x > h.right + 10 || y < h.top - 10 || y > h.bottom + 10) return null;
    const edge = x < h.left + 14 ? "left" : x > h.right - 14 ? "right" : y > h.bottom - 14 ? "bottom" : null;
    if (edge) return { group: null, zone: edge, box: h };
    const box = $$(".group", this.host).find((g) => { const r = g.getBoundingClientRect(); return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom; });
    if (!box) return null;
    const r = box.getBoundingClientRect();
    if (y < r.top + 34) {
      const tabs = $$(".tab", box);
      const i = tabs.findIndex((t) => { const q = t.getBoundingClientRect(); return x < q.left + q.width / 2; });
      const index = i < 0 ? tabs.length : i;
      const at = index < tabs.length ? tabs[index].getBoundingClientRect().left : tabs.at(-1).getBoundingClientRect().right;
      return { group: box.node, zone: "center", index, line: { left: at - 2, top: r.top, width: 4, height: 34 }, box: r };
    }
    const fx = (x - r.left) / r.width, fy = (y - r.top) / r.height;
    const near = [["left", fx], ["right", 1 - fx], ["top", fy], ["bottom", 1 - fy]].sort((a, b) => a[1] - b[1])[0];
    return { group: box.node, zone: near[1] < 0.25 ? near[0] : "center", box: r };
  }
  paint(id, hit, x, y) {
    this.clearPaint();
    const p = this.panels[id];
    this.ghost = el(`<div class="ghost px lift">${p.method ? method(p.method) : ic(p.icon)}${p.title}</div>`);
    this.ghost.style.left = x + 12 + "px"; this.ghost.style.top = y + 12 + "px";
    document.body.append(this.ghost);
    if (!hit) return;
    const h = this.host.getBoundingClientRect(), r = hit.box, part = hit.group ? 0.5 : 0.25;
    let a = { left: r.left, top: r.top, width: r.width, height: r.height };
    if (hit.line) a = hit.line;
    else if (hit.zone === "left" || hit.zone === "right") { a.width *= part; if (hit.zone === "right") a.left = r.right - a.width; }
    else if (hit.zone !== "center") { a.height *= part; if (hit.zone === "bottom") a.top = r.bottom - a.height; }
    this.drop = el(`<div class="drop px">${hit.line ? "" : `<span class="chip">${hit.group ? LABEL[hit.zone] : "Dock to " + hit.zone + " edge"}</span>`}</div>`);
    Object.assign(this.drop.style, { left: a.left - h.left + "px", top: a.top - h.top + "px", width: a.width + "px", height: a.height + "px" });
    this.host.append(this.drop);
    if (hit.group && !hit.line) {
      this.zones = el(`<div class="zones">${["top", "left", "center", "right", "bottom"].map((z) => `<i class="px ${z} ${z === hit.zone ? "on" : ""}"></i>`).join("")}</div>`);
      Object.assign(this.zones.style, { left: r.left - h.left + r.width / 2 - 54 + "px", top: r.top - h.top + r.height / 2 - 54 + "px" });
      if (hit.zone === "center") $(".chip", this.drop).remove();
      this.host.append(this.zones);
    }
  }
  clearPaint() { this.ghost?.remove(); this.drop?.remove(); this.zones?.remove(); }
}
