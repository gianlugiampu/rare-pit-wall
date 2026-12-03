// «Sposta» fuori da iRacing (bozza approvata da Gianluca il 3/12/2026): dietro gli overlay la foto di riferimento
// della categoria (GT o Formula, o una foto del pilota), la barra dei preset, le linee dello snap e lo specchietto virtuale.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import refGt from "./assets/ref-gt3.webp";
import refFormula from "./assets/ref-formula.webp";

type PresetInfo = { name: string; cat: string; fav: boolean; customBg: boolean };
type Presets = { presets: PresetInfo[]; active: string };

const IN_APP = "__TAURI_INTERNALS__" in window;
const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);

let state: Presets = { presets: [{ name: "GT3", cat: "gt", fav: true, customBg: false }, { name: "Formula", cat: "formula", fav: true, customBg: false }], active: "GT3" };
let renaming = false;

function say(text: string) {
  $("msg").textContent = text;
  if (text) setTimeout(() => ($("msg").textContent === text ? ($("msg").textContent = "") : null), 4000);
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!IN_APP) return null;
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    say(String(e));
    return null;
  }
}

const active = () => state.presets.find((p) => p.name === state.active) ?? state.presets[0];

async function showBg() {
  const p = active();
  const custom = p?.customBg ? await call<string | null>("preset_bg", { name: p.name }) : null;
  $<HTMLImageElement>("bg").src = custom || (p?.cat === "formula" ? refFormula : refGt);
}

function render() {
  const chip = (p: PresetInfo) => `<button type="button" class="chip${p.name === state.active ? " on" : ""}" data-name="${esc(p.name)}">${esc(p.name)}${p.fav ? " ★" : ""}</button>`;
  const group = (cat: string, title: string) => {
    const list = state.presets.filter((p) => p.cat === cat);
    return list.length ? `<span class="grp">${title}</span>${list.map(chip).join("")}` : "";
  };
  $("chips").innerHTML = group("gt", "GT") + group("formula", "Formula");
  $("chips").querySelectorAll<HTMLButtonElement>(".chip").forEach((b) =>
    b.addEventListener("click", async () => {
      await call("preset_use", { name: b.dataset.name });
      await load();
    }),
  );
  showBg();
}

async function load() {
  const r = await call<Presets>("presets_get");
  if (r) state = r;
  render();
}

// nuovo preset e rinomina: un piccolo modulo sopra la barra (niente finestre del browser)
function openForm(rename: boolean) {
  renaming = rename;
  $("form").hidden = false;
  $<HTMLInputElement>("f-name").value = rename ? active()?.name ?? "" : "";
  $<HTMLSelectElement>("f-cat").value = active()?.cat ?? "gt";
  $("f-cat").hidden = rename;
  $("f-ok").textContent = rename ? "Rinomina" : "Crea";
  $<HTMLInputElement>("f-name").focus();
}
$("b-new").addEventListener("click", () => openForm(false));
$("b-ren").addEventListener("click", () => openForm(true));
$("f-cancel").addEventListener("click", () => ($("form").hidden = true));
$("f-ok").addEventListener("click", async () => {
  const name = $<HTMLInputElement>("f-name").value.trim();
  if (!name) return say("Scrivi un nome");
  const ok = renaming
    ? await call("preset_rename", { name: active()?.name, to: name })
    : await call("preset_new", { name, cat: $<HTMLSelectElement>("f-cat").value });
  if (ok !== null || !IN_APP) {
    $("form").hidden = true;
    await load();
  }
});
$("b-fav").addEventListener("click", async () => {
  await call("preset_fav", { name: active()?.name });
  await load();
  say("");
});
// eliminare: secondo clic per confermare
let delArmed = 0;
$("b-del").addEventListener("click", async () => {
  if (Date.now() - delArmed > 3000) {
    delArmed = Date.now();
    return say(`Premi di nuovo «Elimina» per eliminare «${active()?.name}»`);
  }
  delArmed = 0;
  await call("preset_delete", { name: active()?.name });
  await load();
  say("");
});
$("b-save").addEventListener("click", async () => {
  await call("preset_save");
  $("msg").style.color = "#3ddc84";
  say(`✓ Salvato in «${active()?.name}»`);
  setTimeout(() => ($("msg").style.color = ""), 4000);
});
$("b-close").addEventListener("click", () => call("sposta_close"));

// «Usa una tua foto»: uno screenshot di iRacing come sfondo di questo preset
$<HTMLInputElement>("b-photo").addEventListener("change", (e) => {
  const file = (e.target as HTMLInputElement).files?.[0];
  if (!file) return;
  const r = new FileReader();
  r.onload = async () => {
    await call("preset_set_bg", { name: active()?.name, dataUrl: String(r.result) });
    await load();
  };
  r.readAsDataURL(file);
});

// specchietto virtuale di iRacing: area in alto al centro da non coprire (acceso e larghezza ricordati sul PC)
const mirrorOn = $<HTMLInputElement>("b-mirror");
const mirrorW = $<HTMLInputElement>("b-mirror-w");
const store = (k: string, v: string) => {
  try {
    localStorage.setItem(k, v);
  } catch {
    /* niente */
  }
};
const read = (k: string, d: string) => {
  try {
    return localStorage.getItem(k) ?? d;
  } catch {
    return d;
  }
};
mirrorOn.checked = read("mirror", "1") === "1";
mirrorW.value = read("mirrorW", "36");
const drawMirror = () => {
  $("mirror").hidden = !mirrorOn.checked;
  $("mirror").style.width = `${mirrorW.value}%`;
  $("mirror").style.height = `${Math.round(Number(mirrorW.value) / 4)}%`;
  store("mirror", mirrorOn.checked ? "1" : "0");
  store("mirrorW", mirrorW.value);
};
mirrorOn.addEventListener("change", drawMirror);
mirrorW.addEventListener("input", drawMirror);
drawMirror();

// linee dello snap mentre si sposta un overlay
if (IN_APP) {
  listen<number[][]>("snap-guides", (e) => {
    $("guides").innerHTML = e.payload.map(([x1, y1, x2, y2]) => `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"/>`).join("");
  });
  listen("presets-changed", () => load());
}
load();
