// Popup del tasto destro su un overlay in «Sposta» (richiesta di Gianluca del 3/12/2026): le impostazioni di
// quell'overlay, sempre in primo piano accanto all'overlay, sia con la foto di riferimento sia in iRacing.
// La finestra prende da sola l'altezza giusta.

import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { DEFS, item, opt, VIS_OPTIONS, type Item } from "./overlay-defs";

const IN_APP = "__TAURI_INTERNALS__" in window;
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const id = new URLSearchParams(location.search).get("id") ?? "delta";
const panel = document.getElementById("panel")!;

type OvState = { settings: { items: Record<string, Item> } };

async function render() {
  const d = DEFS[id];
  if (!d) return;
  const st = IN_APP ? await invoke<OvState>("overlay_state").catch(() => null) : null;
  const base = item({ edit: false, items: st?.settings.items ?? {} }, id);
  const it: Item = { ...base, opts: { ...(base.opts ?? {}) } };
  const save = () => (IN_APP ? invoke("overlay_set_item", { id, item: it }) : null);
  panel.innerHTML = "";
  const h = document.createElement("h3");
  h.setAttribute("data-tauri-drag-region", "");
  h.innerHTML = `<span data-tauri-drag-region>${esc(d.name)}</span><span class="pn-btns"><button type="button" class="pn-q" title="Apri la Guida su questo overlay">?</button><button type="button" class="pn-x" title="Chiudi">×</button></span>`;
  h.querySelector(".pn-x")!.addEventListener("click", () => (IN_APP ? invoke("popup_close") : null));
  // Guida (4/12/2026): «?» apre la finestra del programma sulla pagina di questo overlay
  h.querySelector(".pn-q")!.addEventListener("click", () => (IN_APP ? invoke("guide_open", { page: `ov-${id}` }) : null));
  panel.append(h);
  const row = (html: string, cls = "") => {
    const l = document.createElement("label");
    if (cls) l.className = cls;
    l.innerHTML = html;
    panel.append(l);
    return l;
  };
  const k = (t: string) => {
    const p = document.createElement("p");
    p.className = "k";
    p.textContent = t;
    panel.append(p);
  };
  const on = row(`<input type="checkbox" /> Acceso`).querySelector("input")!;
  on.checked = it.on;
  on.addEventListener("change", () => {
    it.on = on.checked;
    save();
  });
  const slider = (label: string, min: number, max: number, step: number, val: number, unit: string, set: (v: number) => void) => {
    const l = row(`<span>${esc(label)}</span><input type="range" min="${min}" max="${max}" step="${step}" /><span class="v"></span>`, "f");
    const r = l.querySelector("input")!;
    const v = l.querySelector(".v")!;
    r.value = String(val);
    v.textContent = `${val}${unit}`;
    r.addEventListener("input", () => (v.textContent = `${r.value}${unit}`));
    r.addEventListener("change", () => {
      set(Number(r.value));
      save();
    });
  };
  k("Aspetto");
  if (!d.noLook) {
    slider("Sfondo", 0, 100, 5, it.opacity, "%", (v) => (it.opacity = v));
    slider("Grandezza", 40, 300, 5, it.scale, "%", (v) => (it.scale = v));
  }
  for (const r of d.ranges ?? []) slider(r.label, r.min, r.max, r.step, Number(opt(it, id, r.key)), r.unit, (v) => (it.opts[r.key] = v));
  if (!d.noLook) {
    const hc = row(`<input type="checkbox" /> Nascondi in curva`).querySelector("input")!;
    hc.checked = !!it.opts.hideCorner;
    hc.addEventListener("change", () => {
      it.opts.hideCorner = hc.checked;
      save();
    });
  }
  {
    const l = row(`<span>Quando si vede</span><select></select>`, "f");
    const s = l.querySelector("select")!;
    for (const [v, t] of VIS_OPTIONS) s.add(new Option(t, v));
    s.value = String(it.opts.vis ?? "sempre");
    s.addEventListener("change", () => {
      it.opts.vis = s.value;
      save();
    });
  }
  if (d.choices?.length) k("Scelte");
  for (const c of d.choices ?? []) {
    const l = row(`<span>${esc(c.label)}</span><select></select>`, "f");
    const s = l.querySelector("select")!;
    for (const [v, t] of c.options) s.add(new Option(t, v));
    s.value = String(opt(it, id, c.key));
    s.addEventListener("change", () => {
      it.opts[c.key] = s.value;
      save();
    });
  }
  if (d.fields.length) k("Cosa mostrare");
  for (const f of d.fields) {
    const cb = row(`<input type="checkbox" /> ${esc(f.label)}`).querySelector("input")!;
    cb.checked = !!opt(it, id, f.key);
    cb.addEventListener("change", () => {
      it.opts[f.key] = cb.checked;
      save();
    });
  }
  // la finestra prende l'altezza del pannello (al massimo 85% dello schermo)
  if (IN_APP) {
    const hgt = Math.min(Math.ceil(panel.offsetHeight) + 2, Math.round(screen.availHeight * 0.85));
    getCurrentWindow().setSize(new LogicalSize(290, hgt));
    if (panel.offsetHeight > hgt) panel.style.cssText = `max-height:${hgt - 2}px;overflow:auto`;
  }
}

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && IN_APP) invoke("popup_close");
});
render();
