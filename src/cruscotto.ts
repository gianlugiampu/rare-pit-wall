// Scheda Cruscotto (3/12/2026): il cruscotto sul telefono, personalizzabile per GT e Formula.
// La configurazione si salva da sola (dash_config_set) e il telefono la rilegge entro 2 secondi.
import { invoke } from "@tauri-apps/api/core";
import { buildSimhubDash } from "./simhub-dash";

type Page = { name: string; slots: string[]; coach?: boolean };
type Cat = {
  style: "rare" | "realistic" | "simple";
  center: "speed" | "delta";
  lights: "barra" | "pallini" | "schermo";
  colors: "contrasto" | "rare";
  alerts: { flags: boolean; limiter: boolean; fuel: boolean };
  pages: Page[];
};
type Cfg = { gt: Cat; formula: Cat };

// le stesse voci della pagina del telefono (src-tauri/dash/index.html, ITEMS)
const ITEMS: [string, string][] = [
  ["delta", "Delta"], ["est", "Stimato"], ["last", "Ultimo giro"], ["best", "Migliore"], ["ideal", "Ideale (somma dei settori)"],
  ["lapcur", "Giro in corso"], ["s1", "Settore 1"], ["s2", "Settore 2"], ["s3", "Settore 3"],
  ["fuel", "Benzina (litri)"], ["flaps", "Giri di benzina"], ["togo", "Giri mancanti"], ["time", "Tempo che resta"],
  ["pos", "Posizione"], ["ahead", "Distacco da chi è davanti"], ["behind", "Distacco da chi è dietro"], ["inc", "Incidenti"],
  ["bias", "Ripartizione di frenata"], ["tc", "Controllo trazione"], ["abs", "ABS"], ["map", "Mappa motore"],
  ["track", "Temperatura pista"], ["air", "Temperatura aria"], ["lap", "Giro"],
  // Coach (12/12/2026): gli stessi dati del cruscotto SimHub
  ["cdelta", "Coach · delta sul riferimento"], ["cgear", "Coach · marcia e velocità minima in curva"], ["cnext", "Coach · curva dopo"],
  ["tip", "Coach · ultimo consiglio"], ["catch", "Chi ti raggiunge (numero e curva)"], ["catchl", "Chi ti raggiunge (tra quanti giri)"],
  ["fueladd", "Benzina da mettere"], ["aname", "Nome di chi è davanti"], ["bname", "Nome di chi è dietro"], ["cpos", "Posizione di classe"],
  ["vuota", "— Vuota —"],
];
const POS_REAL = ["Sinistra in alto", "Sinistra in basso", "Destra in alto", "Destra in basso", "Sotto 1", "Sotto 2", "Sotto 3", "Sotto 4", "Sopra 1", "Sopra 2", "Sopra 3", "Sopra 4", "Sopra 5"];
const POS_SIX = ["Sinistra 1", "Sinistra 2", "Sinistra 3", "Destra 1", "Destra 2", "Destra 3"];
const SLOTS = 13;

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;

let cfg: Cfg | null = null;
let cat: "gt" | "formula" = "gt";
let page = 0;
let pick = -1;
let base = "";
let saveT = 0;

const cur = () => cfg![cat];
const frame = () => $<HTMLIFrameElement>("cr-frame");
const tell = (m: object) => frame().contentWindow?.postMessage(m, "*");

function save() {
  clearTimeout(saveT);
  saveT = window.setTimeout(async () => {
    try {
      await invoke("dash_config_set", { cfg });
      $("cr-msg").textContent = "";
    } catch (e) {
      $("cr-msg").textContent = `Non salvato: ${e}`;
    }
  }, 250);
}

function loadFrame() {
  if (!base) return;
  frame().src = `${base}/?preview&edit&cat=${cat}&page=${page}`;
}

function drawPages() {
  const c = cur();
  const box = $("cr-pages");
  box.innerHTML = "";
  c.pages.forEach((p, i) => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = p.name;
    b.className = i === page ? "sel" : "";
    b.title = "Doppio clic per cambiare il nome";
    b.addEventListener("click", () => {
      page = i;
      pick = -1;
      tell({ page, pick });
      drawPages();
      drawSlots();
    });
    b.addEventListener("dblclick", () => {
      const n = prompt("Nome della pagina", p.name)?.trim();
      if (n) {
        p.name = n.slice(0, 20);
        save();
        drawPages();
        drawSlots();
      }
    });
    box.appendChild(b);
  });
  const add = document.createElement("button");
  add.type = "button";
  add.className = "act";
  add.textContent = "+ Pagina";
  add.disabled = c.pages.length >= 6;
  add.addEventListener("click", () => {
    c.pages.push({ name: `Pagina ${c.pages.length + 1}`, slots: [...c.pages[page].slots] });
    page = c.pages.length - 1;
    pick = -1;
    save();
    tell({ page, pick });
    drawPages();
    drawSlots();
  });
  box.appendChild(add);
  if (c.pages.length > 1) {
    const del = document.createElement("button");
    del.type = "button";
    del.className = "act";
    del.textContent = "Elimina questa pagina";
    del.addEventListener("click", () => {
      if (!confirm(`Eliminare la pagina «${c.pages[page].name}»?`)) return;
      c.pages.splice(page, 1);
      page = Math.max(0, page - 1);
      pick = -1;
      save();
      tell({ page, pick });
      drawPages();
      drawSlots();
    });
    box.appendChild(del);
  }
}

function drawSlots() {
  const c = cur();
  const p = c.pages[page];
  while (p.slots.length < SLOTS) p.slots.push("vuota");
  $("cr-pname").textContent = p.name;
  $<HTMLInputElement>("cr-coach").checked = !!p.coach;
  const n = c.style === "realistic" ? SLOTS : 6;
  const names = c.style === "realistic" ? POS_REAL : POS_SIX;
  const opts = ITEMS.map(([k, l]) => `<option value="${k}">${l}</option>`).join("");
  const box = $("cr-slots");
  box.classList.toggle("six", n === 6);
  box.innerHTML = "";
  for (let i = 0; i < n; i++) {
    const lab = document.createElement("label");
    lab.className = i === pick ? "pick" : "";
    lab.innerHTML = `${names[i]}<select>${opts}</select>`;
    const sel = lab.querySelector("select")!;
    sel.value = p.slots[i];
    sel.addEventListener("focus", () => {
      pick = i;
      tell({ pick });
      box.querySelectorAll("label").forEach((x, j) => x.classList.toggle("pick", j === i));
    });
    sel.addEventListener("change", () => {
      p.slots[i] = sel.value;
      save();
    });
    box.appendChild(lab);
  }
}

function drawSettings() {
  const c = cur();
  $<HTMLSelectElement>("cr-style").value = c.style;
  $<HTMLSelectElement>("cr-center").value = c.center;
  $<HTMLSelectElement>("cr-lights").value = c.lights;
  $<HTMLSelectElement>("cr-colors").value = c.colors;
  $<HTMLInputElement>("cr-al-flags").checked = c.alerts.flags;
  $<HTMLInputElement>("cr-al-limiter").checked = c.alerts.limiter;
  $<HTMLInputElement>("cr-al-fuel").checked = c.alerts.fuel;
  document.querySelectorAll<HTMLButtonElement>("#cr-cat button").forEach((b) => b.classList.toggle("sel", b.dataset.v === cat));
}

function drawAll() {
  page = Math.min(page, cur().pages.length - 1);
  drawSettings();
  drawPages();
  drawSlots();
}

export async function initCruscotto(dashUrl: string | null) {
  // anteprima dal PC stesso (127.0.0.1), con la porta del cruscotto
  const port = dashUrl?.match(/:(\d+)/)?.[1];
  base = port ? `http://127.0.0.1:${port}` : "";
  $("cr-frame").parentElement!.hidden = !base;
  cfg = await invoke<Cfg>("dash_config_get").catch(() => null);
  if (!cfg) return;
  drawAll();
  loadFrame();

  document.querySelectorAll<HTMLButtonElement>("#cr-cat button").forEach((b) =>
    b.addEventListener("click", () => {
      cat = b.dataset.v as "gt" | "formula";
      page = 0;
      pick = -1;
      drawAll();
      loadFrame();
    }),
  );
  const bindSel = (id: string, key: "style" | "center" | "lights" | "colors") =>
    $<HTMLSelectElement>(id).addEventListener("change", (e) => {
      (cur() as Record<string, unknown>)[key] = (e.target as HTMLSelectElement).value;
      if (key === "style") {
        pick = -1;
        drawSlots();
      }
      save();
    });
  bindSel("cr-style", "style");
  bindSel("cr-center", "center");
  bindSel("cr-lights", "lights");
  bindSel("cr-colors", "colors");
  for (const k of ["flags", "limiter", "fuel"] as const)
    $<HTMLInputElement>(`cr-al-${k}`).addEventListener("change", (e) => {
      cur().alerts[k] = (e.target as HTMLInputElement).checked;
      save();
    });
  $("cr-coach").addEventListener("change", (e) => {
    cur().pages[page].coach = (e.target as HTMLInputElement).checked;
    save();
  });
  // «Esporta su SimHub»: due cruscotti, GT e Formula, uguali a questi (si riscrivono ogni volta)
  $("cr-simhub").addEventListener("click", async () => {
    const out = $("cr-simhub-msg");
    out.textContent = "Esporto…";
    try {
      const dashes = (["gt", "formula"] as const).map((c) => {
        const title = `Rare Pit Wall - Il mio cruscotto ${c === "gt" ? "GT" : "Formula"}`;
        const { djson, meta } = buildSimhubDash(cfg![c], c, title, { description: "Fatto dalla scheda Cruscotto di Rare Pit Wall («Esporta su SimHub»): si riscrive a ogni esportazione." });
        return [title, djson, meta];
      });
      out.textContent = await invoke<string>("simhub_save_dashboards", { dashes });
    } catch (e) {
      out.textContent = String(e);
    }
  });
  $("cr-reset").addEventListener("click", async () => {
    if (!confirm(`Rimettere il cruscotto ${cat === "gt" ? "GT" : "Formula"} come all'inizio?`)) return;
    const def = await invoke<Cfg>("dash_config_default");
    cfg![cat] = def[cat];
    page = 0;
    pick = -1;
    save();
    drawAll();
    tell({ page, pick });
  });
  // clic su una casella nell'anteprima: si sceglie qui cosa mostra
  window.addEventListener("message", (e) => {
    if (typeof e.data?.slot !== "number") return;
    pick = e.data.slot;
    tell({ pick });
    drawSlots();
    $("cr-slots").querySelectorAll("select")[pick]?.focus();
  });
}
