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
// «Copia da…»: la disposizione di un altro preset in quello in uso (3/12/2026)
// C2 (11/12/2026): anche le disposizioni condivise dal team
type TeamLayout = { id: string; name: string; cat: string; author: string; overlays: number; mine: boolean };
$("b-copy").addEventListener("click", async () => {
  const others = state.presets.filter((p) => p.name !== state.active);
  const team = ((IN_APP ? await invoke<TeamLayout[]>("layouts_team").catch(() => []) : DEMO_TEAM) ?? []).filter((l) => !l.mine);
  if (!others.length && !team.length) return say("Non ci sono altri preset da copiare");
  const mine = others.map((p) => `<option value="${esc(p.name)}">${esc(p.name)}</option>`).join("");
  const theirs = team.map((l) => `<option value="team:${esc(l.id)}">${esc(l.name)} · ${esc(l.author)} (${l.cat === "formula" ? "Formula" : "GT"}, ${l.overlays} overlay)</option>`).join("");
  $<HTMLSelectElement>("c-from").innerHTML = (mine ? `<optgroup label="I tuoi preset">${mine}</optgroup>` : "") + (theirs ? `<optgroup label="Dal team">${theirs}</optgroup>` : "");
  $("form").hidden = true;
  $("copy").hidden = false;
});
const DEMO_TEAM: TeamLayout[] = [{ id: "demo", name: "GT3 gara", cat: "gt", author: "M. Rossi", overlays: 9, mine: false }];
$("b-share").addEventListener("click", async () => {
  const n = await call<string>("layout_share");
  if (n !== null) {
    $("msg").style.color = "#3ddc84";
    say(`✓ «${n}» condiviso col team: i compagni lo trovano in «Copia da…» e sul sito`);
    setTimeout(() => ($("msg").style.color = ""), 4000);
  }
});
$("c-cancel").addEventListener("click", () => ($("copy").hidden = true));
$("c-ok").addEventListener("click", async () => {
  const sel = $<HTMLSelectElement>("c-from");
  const from = sel.value.startsWith("team:") ? sel.selectedOptions[0]?.textContent ?? "" : sel.value;
  const ok = sel.value.startsWith("team:") ? await call("layout_take", { id: sel.value.slice(5) }) : await call("preset_copy_from", { from });
  if (ok !== null || !IN_APP) {
    $("copy").hidden = true;
    $("msg").style.color = "#3ddc84";
    say(`✓ Copiato «${from}» in «${active()?.name}»`);
    setTimeout(() => ($("msg").style.color = ""), 4000);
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

// specchietto virtuale di iRacing (3/12/2026): area da non coprire, da mettere dove e grande come ce l'hai in iRacing
// (Alt+K nel simulatore); si trascina e si ridimensiona, e il programma lo ricorda (in percentuale dello schermo)
const mirrorOn = $<HTMLInputElement>("b-mirror");
const mirror = $("mirror");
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
type Box = { x: number; y: number; w: number; h: number };
// misura di base presa dalla foto di Gianluca del 3/12/2026 (specchietto di iRacing di serie, schermo 16:9)
const MIRROR_DEFAULT: Box = { x: 37.25, y: 3.4, w: 25.5, h: 7.9 };
let box: Box = (() => {
  try {
    return { ...MIRROR_DEFAULT, ...JSON.parse(read("mirrorBox", "{}")) } as Box;
  } catch {
    return { ...MIRROR_DEFAULT };
  }
})();
mirrorOn.checked = read("mirror", "1") === "1";
const drawMirror = () => {
  mirror.hidden = !mirrorOn.checked;
  Object.assign(mirror.style, { left: `${box.x}%`, top: `${box.y}%`, width: `${box.w}%`, height: `${box.h}%` });
  store("mirror", mirrorOn.checked ? "1" : "0");
  store("mirrorBox", JSON.stringify(box));
};
mirrorOn.addEventListener("change", drawMirror);
// trascina (sul riquadro) o ridimensiona (sull'angolo)
mirror.addEventListener("pointerdown", (e) => {
  e.preventDefault();
  const resize = (e.target as HTMLElement).id === "mirror-grip";
  const W = window.innerWidth, H = window.innerHeight;
  const start = { ...box }, x0 = e.clientX, y0 = e.clientY;
  mirror.setPointerCapture(e.pointerId);
  const move = (ev: PointerEvent) => {
    const dx = ((ev.clientX - x0) / W) * 100, dy = ((ev.clientY - y0) / H) * 100;
    if (resize) {
      box.w = Math.min(100 - start.x, Math.max(8, start.w + dx));
      box.h = Math.min(100 - start.y, Math.max(3, start.h + dy));
    } else {
      box.x = Math.min(100 - start.w, Math.max(0, start.x + dx));
      box.y = Math.min(100 - start.h, Math.max(0, start.y + dy));
    }
    drawMirror();
  };
  const up = () => {
    mirror.removeEventListener("pointermove", move);
    mirror.removeEventListener("pointerup", up);
  };
  mirror.addEventListener("pointermove", move);
  mirror.addEventListener("pointerup", up);
});
drawMirror();

// linee dello snap mentre si sposta un overlay
if (IN_APP) {
  listen<number[][]>("snap-guides", (e) => {
    $("guides").innerHTML = e.payload.map(([x1, y1, x2, y2]) => `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"/>`).join("");
  });
  listen("presets-changed", () => load());
}
load();

// «+ Aggiungi overlay» (0.56, richiesta di Gianluca del 4/12/2026): la lista dei nomi con l'interruttore,
// per accendere qui anche gli overlay spenti
type OvItem = { id: string; name: string; on: boolean };
const DEMO_OV: OvItem[] = [
  { id: "relative", name: "Relative", on: true }, { id: "classifica", name: "Classifica", on: false }, { id: "delta", name: "Delta", on: true },
];
async function drawOvs() {
  const list = (await call<OvItem[]>("overlay_list")) ?? DEMO_OV;
  const box = $("ovs-list");
  box.innerHTML = "";
  for (const o of list) {
    const row = document.createElement("label");
    row.className = "ovs-row";
    row.innerHTML = `<span>${esc(o.name)}</span><input type="checkbox" class="sw"${o.on ? " checked" : ""} />`;
    const cb = row.querySelector("input")!;
    cb.addEventListener("change", async () => {
      await call("overlay_toggle", { id: o.id, on: cb.checked });
      if (!IN_APP) o.on = cb.checked;
    });
    box.appendChild(row);
  }
}
$("b-add").addEventListener("click", async () => {
  const ovs = $("ovs");
  ovs.hidden = !ovs.hidden;
  if (!ovs.hidden) {
    // sopra la barra, anche quando la barra va su due righe
    ovs.style.bottom = `${$("bar").offsetHeight + 24}px`;
    $("form").hidden = true;
    $("copy").hidden = true;
    await drawOvs();
  }
});
$("ovs-x").addEventListener("click", () => ($("ovs").hidden = true));
