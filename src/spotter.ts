// Finestra da muretto (modalità spotter, 22/12/2026): tutto quello che serve a chi fa da spotter, sul secondo schermo.
// Aperta in un browser normale usa dati finti (spotter.html).

import "flag-icons/css/flag-icons.min.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { clock, FLAGS, followed, lapsToGo, type Spot } from "./overlay-calc";
import { buildClassifica, buildRelative, demoCars, demoDrivers, driverOf, setDrivers, setNicks, type Car, type Drivers, type SessionInfo } from "./overlay-cars";
import { item, type Config } from "./overlay-defs";

type Slow = SessionInfo & { lastLap: number | null; fuel: number; fuelAvg: number | null; fuelMax: number | null; incidents: number; incLimit: number | null; trackTemp: number | null; declaredWet?: boolean; flags: number; driversRev: number; spot?: Spot | null };
type Frame = { fast: { connected: boolean; onTrack: boolean; lapPct: number }; slow?: Slow; cars?: Car[] };
type Cfg = Config & { nicks?: Record<string, string> };

const IN_APP = "__TAURI_INTERNALS__" in window;
const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const n1 = (x: number) => x.toFixed(1).replace(".", ",");
const giri = (x: number) => `${n1(x)} giri`;
const head = (t: string) => `<div class="head"><div class="pattern"></div><span class="mark"></span><span class="d t">${t}</span><span class="r"></span></div>`;

/** Righe etichetta → valore, scritte come testo */
function rows(box: HTMLElement, list: [string, string, string?][]) {
  box.replaceChildren(
    ...list.map(([k, v, cls]) => {
      const r = document.createElement("div");
      r.className = "kv";
      const a = document.createElement("span"), b = document.createElement("span");
      a.textContent = k;
      b.textContent = v;
      if (cls) b.className = cls;
      r.append(a, b);
      return r;
    }),
  );
}

const info = document.createElement("div");
info.className = "panel tab";
info.innerHTML = `${head("Info gara")}<div class="b"></div>`;
$("fuel").classList.add("tab");
$("fuel").innerHTML = `${head("Benzina")}<div class="tank"><i></i></div><div class="b"></div>`;

let cls = buildClassifica(item(undefined, "classifica"));
let rel = buildRelative(item(undefined, "relative"));
/** Colonne scelte per gli overlay, senza quelle che in una finestra divisa in colonne taglierebbero i distacchi */
const without = (cfg: Config | undefined, id: string, off: string[]) => {
  const it = item(cfg, id);
  return { ...it, opts: { ...it.opts, ...Object.fromEntries(off.map((k) => [k, false])) } };
};
function build(cfg?: Config) {
  cls = buildClassifica(without(cfg, "classifica", ["tags", "offs", "lic"]));
  rel = buildRelative(without(cfg, "relative", ["tags", "tagNote", "offs", "lic", "l3", "last", "team", "irDelta", "meters", "compact"]));
  $("c1").replaceChildren(cls.el);
  $("c2").replaceChildren(rel.el, info);
}

let slow: Slow | null = null;
let rev = -2;
let target = -1;
let note: { idx: number; text: string } | null = null;

function drawTeam(s: Slow) {
  const team = s.spot?.team ?? [];
  const ul = $("team");
  // i pulsanti si rifanno solo se cambiano i compagni: così un clic non si perde
  const sig = team.map((r) => r.idx).join();
  if (ul.dataset.sig !== sig) {
    ul.dataset.sig = sig;
    ul.replaceChildren(
      ...team.map((r) => {
        const b = document.createElement("button");
        b.type = "button";
        b.append(document.createElement("b"), document.createElement("span"));
        b.addEventListener("click", () => view(r.idx));
        return b;
      }),
    );
  }
  team.forEach((r, k) => {
    const b = ul.children[k] as HTMLElement;
    b.classList.toggle("on", r.idx === s.spot!.idx);
    b.setAttribute("aria-pressed", String(r.idx === s.spot!.idx));
    b.firstElementChild!.textContent = `${r.pos > 0 ? `P${r.pos} · ` : ""}${r.name}`;
    const l = r.live;
    const sub = b.lastElementChild as HTMLElement;
    sub.textContent = l?.fuel != null && l.perLap ? `${giri(l.fuel / l.perLap)} di benzina` : l ? "consumo in arrivo" : "benzina non disponibile";
    sub.className = l ? "" : "slow";
  });
  $("view").textContent = s.spot?.key ? `View (${s.spot.key})` : "View";
}

function drawFuel(s: Slow, pct: number) {
  const mate = followed(s);
  const box = $("fuel").querySelector(".b") as HTMLElement;
  const bar = $("fuel").querySelector(".tank i") as HTMLElement;
  ($("fuel").querySelector(".r") as HTMLElement).textContent = mate?.name ?? "";
  bar.style.width = "0";
  if (mate && !mate.live) {
    const p = document.createElement("div");
    p.className = "sp-none";
    p.textContent = `Benzina di ${mate.name} non disponibile: serve Rare Pit Wall con il pit wall dal vivo acceso sul suo PC.`;
    box.replaceChildren(p);
    return;
  }
  const per = s.fuelAvg, laps = per ? s.fuel / per : null, togo = lapsToGo(s, { lapPct: pct });
  if (s.fuelMax) bar.style.width = `${Math.min(100, (s.fuel / s.fuelMax) * 100)}%`;
  const need = per && togo != null ? (togo + 0.3) * per - s.fuel : null;
  rows(box, [
    ["Nel serbatoio", `${n1(s.fuel)} L`],
    ["Consumo a giro", per ? `${per.toFixed(2).replace(".", ",")} L` : "–"],
    ["Basta per", laps != null ? giri(laps) : "–", laps == null ? "" : laps < 2 ? "bad" : need != null && need > 0 ? "slow" : "pb"],
    ["Box entro", need == null || laps == null ? "–" : need > 0 ? `${Math.floor(laps)} giri` : "non serve", need != null && need > 0 ? "slow" : ""],
    ["Da mettere", need == null ? "–" : need > 0 ? `+${n1(Math.ceil(need * 10) / 10)} L` : "basta", need != null && need <= 0 ? "pb" : ""],
  ]);
}

function drawInfo(s: Slow, cars: Car[] | null) {
  const mate = followed(s);
  const me = cars?.find((c) => c.i === s.me);
  const cid = driverOf(s.me)?.classId;
  const near = (d: number) => {
    const c = me && me.cpos > 0 ? cars!.find((x) => x.cpos === me.cpos + d && driverOf(x.i)?.classId === cid) : undefined;
    if (!c || !me) return "nessuno";
    const g = d < 0 ? me.int : c.int;
    return `${driverOf(c.i)?.name ?? ""}${g != null && g > 0 ? ` a ${n1(g)}` : ""}`;
  };
  const race = s.session === "Race";
  const flag = FLAGS.find(([bits]) => s.flags & bits)?.[1];
  (info.querySelector(".r") as HTMLElement).textContent = s.lap > 0 ? `giro ${s.lap}` : "";
  const end = s.lapsRemain != null ? (s.lapsRemain <= 1 ? "ultimo giro" : `${s.lapsRemain} giri`) : s.timeRemain != null ? clock(s.timeRemain) : "–";
  rows(info.querySelector(".b") as HTMLElement, [
    ["Mancano", end],
    ["Bandiera", flag ? flag[0] + flag.slice(1).toLowerCase() : "nessuna"],
    ["Pista", `${s.trackTemp != null ? `${Math.round(s.trackTemp)}°, ` : ""}${s.declaredWet ? "bagnata" : "asciutta"}`],
    ...(race ? ([["Davanti", near(-1)], ["Dietro", near(1)]] as [string, string][]) : []),
    ["Giri dall'ultima sosta", me?.stint != null ? String(me.stint) : "–"],
    ["Incidenti", mate && !mate.live ? "non disponibili" : `${s.incidents}${s.incLimit ? ` su ${s.incLimit}` : ""}`],
  ]);
}

const QUICK = ["Box questo giro", "Resta fuori", "Auto ferma davanti", "Risparmia benzina", "Spingi adesso"];
function drawMessages(s: Slow) {
  const mate = followed(s);
  target = mate?.live ? mate.idx : -1;
  for (const b of document.querySelectorAll<HTMLButtonElement>("#msgs button")) b.disabled = target < 0;
  const say = $("say");
  if (!mate) say.textContent = "Scegli un compagno da seguire.";
  else if (!mate.live) say.textContent = `${mate.name} non ha il pit wall dal vivo acceso: i messaggi non gli arrivano.`;
  else if (note && note.idx === mate.idx) say.textContent = note.text;
  else say.textContent = mate.live.msg ? `«${mate.live.msg}» ${mate.live.msgDone ? "è arrivato al pilota." : "in arrivo…"}` : "Serena legge il messaggio al pilota.";
}
async function send(text: string) {
  const idx = target;
  if (idx < 0 || !text.trim()) return;
  note = { idx, text: "Invio…" };
  try {
    if (IN_APP) await invoke("spotter_send", { idx, text: text.trim() });
    note = { idx, text: `«${text.trim()}» inviato.` };
  } catch (e) {
    note = { idx, text: String(e) };
  }
  if (slow) drawMessages(slow);
  // poi si legge dal sito se è arrivato
  const mine = note;
  setTimeout(() => {
    if (note === mine) note = null;
  }, 5000);
}
$("quick").append(
  ...QUICK.map((t) => {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = t;
    b.addEventListener("click", () => send(t));
    return b;
  }),
);
$("own").addEventListener("submit", (e) => {
  e.preventDefault();
  const i = $<HTMLInputElement>("text");
  send(i.value);
  i.value = "";
});

let demoPick = 0;
function view(idx: number | null) {
  if (IN_APP) invoke("spotter_view", { idx });
  else demoPick = idx == null ? (demoPick + 1) % DEMO.length : DEMO.indexOf(idx);
}
$("view").addEventListener("click", () => view(null));

function onFrame(f: Frame) {
  if (f.slow) {
    slow = f.slow;
    if (slow.driversRev !== rev) {
      rev = slow.driversRev;
      if (rev === -1) setDrivers(demoDrivers());
      else invoke<Drivers>("overlay_drivers").then(setDrivers);
    }
  }
  const s = f.fast.connected ? slow : null;
  const n = s?.spot?.team.length ?? 0;
  const empty = $("empty");
  empty.hidden = !!s && n > 0;
  empty.textContent = !s ? "In attesa di iRacing: entra in una sessione da spettatore." : "Nessun compagno in questa sessione: vedi i tuoi dati.";
  $("cols").hidden = $("bar").hidden = !s;
  $("view").hidden = !n;
  if (!s) return;
  if (f.cars) {
    cls.update(f.cars, s);
    rel.update(f.cars, s);
  }
  if (f.slow) {
    drawTeam(s);
    drawFuel(s, f.fast.lapPct);
    drawInfo(s, f.cars ?? lastCars);
    drawMessages(s);
  }
  if (f.cars) lastCars = f.cars;
}
let lastCars: Car[] | null = null;

// ——— Dati finti (anteprima nel browser) ———
const DEMO = [5, 2, 8];
function demo(t: number): Frame {
  const idx = DEMO[demoPick];
  const live = [
    { fuel: 22.4, perLap: 2.8, tank: 60, incidents: 4, lapsRemain: 14, msg: null, msgDone: false },
    { fuel: 31.2, perLap: 2.75, tank: 60, incidents: 7, lapsRemain: 14, msg: "Resta fuori", msgDone: true },
    null,
  ];
  const cars = demoCars(t), me = cars.find((c) => c.i === idx)!, l = live[demoPick];
  for (const c of cars) c.rel = c.est - me.est;
  return {
    fast: { connected: true, onTrack: false, lapPct: me.pct },
    slow: {
      session: "Race", sessionState: 4, lap: me.lap, lapsTotal: 28, lapsRemain: 14, timeRemain: null, lastLap: me.last, bestLap: me.best, me: idx, sectors: [0, 0.33, 0.66], trackLenM: 5800,
      fuel: l?.fuel ?? 0, fuelAvg: l?.perLap ?? null, fuelMax: l?.tank ?? null, incidents: l?.incidents ?? 0, incLimit: 17, trackTemp: 31.2, declaredWet: false, flags: 0, driversRev: -1,
      spot: { idx, key: "V", team: DEMO.map((i, k) => ({ idx: i, number: ["28", "41", "98"][k], name: ["G. Giampuzzo", "K. Müller", "N. Bouaouni"][k], pos: i + 1, live: live[k] })) },
    },
    cars,
  };
}

async function start() {
  build();
  if (!IN_APP) {
    setInterval(() => onFrame(demo(performance.now())), 200);
    return;
  }
  const { config } = await invoke<{ config: Cfg }>("overlay_hello");
  build(config);
  setNicks(config.nicks);
  await listen<Cfg>("ov-config", (e) => {
    build(e.payload);
    setNicks(e.payload.nicks);
  });
  await listen("ov-tags", () => (rev = -2));
  await listen<Frame>("ov-data", (e) => onFrame(e.payload));
}
start();
