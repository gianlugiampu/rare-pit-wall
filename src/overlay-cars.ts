// P8.3 · Relative e Classifica: calcoli sulle auto in pista e disegno delle righe (bozza v6 approvata).

import { opt, type Item } from "./overlay-defs";

export type Car = {
  i: number; pos: number; cpos: number; lap: number; lapc: number; pct: number; est: number; f2: number;
  last: number; best: number; pit: boolean; surf: number;
  /** R1 · Testa a testa: settori dell'ultimo giro e media degli ultimi 3, dal cronometro del programma */
  sec?: number[]; sec3?: number[];
  /** ultimo giro sporco (uscita di pista), cronometrato dal programma */
  dirty?: boolean;
  /** R0 (10/12/2026), dal cronometro del programma: avanzamento nella gara (giri + % del giro, -1 = non visto),
   *  distacco dal primo della classe e da chi precede (assente = doppiato), distacco sulla pista da te
   *  (positivo = davanti), uscite di pista, giri dall'ultima sosta, mescola delle gomme (-1 = non si sa) */
  prog?: number; gap?: number; int?: number; rel?: number; offs?: number; stint?: number; tyre?: number;
};
export type Driver = {
  idx: number; name: string; full: string; number: string; classId: number; className: string; classColor: string; classLap: number;
  lic: string; sr: string; irating: number; team: string; flair: string; rare: boolean;
  /** B4: etichetta del team sul pilota (pulito, pericoloso, veloce, attento), nota e chi l'ha scritta */
  cust?: number; tag?: string; note?: string; noteBy?: string;
};
export type Drivers = { rev: number; list: Driver[]; start: Record<string, [number, number]>; tyres?: string[] };
/** Solo i dati della sessione che servono qui */
export type SessionInfo = { session: string; sessionState: number; lap: number; lapsTotal: number | null; lapsRemain: number | null; timeRemain: number | null; bestLap: number | null; me: number; trackLenM?: number | null; sectors?: number[] };

const dash = "–";
const LIC: Record<string, string> = { R: "#d9302b", D: "#f08a24", C: "#e8c21c", B: "#2fae3d", A: "#2f6fd6", P: "#1b1b1b" };

// ——— Stato condiviso: piloti, griglia e soste ———
let drivers = new Map<number, Driver>();
let startPos = new Map<number, number>(); // auto → posizione di classe al via
let recordedStart = false;
const pits = new Map<number, number>();
const wasInPit = new Map<number, boolean>();
/** B1: giro in cui l'auto è uscita dai box (giro di uscita = «OUT») */
const outLap = new Map<number, number>();
/** B1: ultimo giro appena chiuso, per colorarlo qualche secondo nella Classifica */
const lastSeen = new Map<number, [number, number]>();
/** R0: ultimi 3 giri di ogni auto (tempo, sporco) e quando ha guadagnato/perso l'ultima posizione */
const last3 = new Map<number, [number, boolean][]>();
const posMove = new Map<number, [number, number, number]>(); // auto → (posizione, di quante, quando)
let tyreNames: string[] = [];
let pitSession = "";

/** P13: pilota di un'auto (per lo Stratega) */
export function driverOf(idx: number): Driver | undefined {
  return drivers.get(idx);
}

// B1 (8/12/2026, idea 16): soprannomi scelti dal pilota (nome iRacing → soprannome)
let nicks = new Map<string, string>();
let lastDrivers: Drivers | null = null;
export function setNicks(m: Record<string, string> | undefined) {
  nicks = new Map(Object.entries(m ?? {}).map(([k, v]) => [k.trim().toLowerCase(), v]));
  if (lastDrivers) setDrivers(lastDrivers);
}

export function setDrivers(d: Drivers) {
  lastDrivers = d;
  tyreNames = d.tyres ?? [];
  drivers = new Map(d.list.map((x) => {
    const nick = nicks.get(x.full.trim().toLowerCase()) ?? nicks.get(x.name.trim().toLowerCase());
    return [x.idx, nick ? { ...x, name: nick } : x];
  }));
  const fromQuali = Object.entries(d.start ?? {});
  if (fromQuali.length) {
    startPos = new Map(fromQuali.map(([k, v]) => [Number(k), v[1]]));
    recordedStart = true;
  }
}

/** Griglia (se non c'è la qualifica nei dati) e soste ai box: si contano mentre l'overlay è aperto */
function track(cars: Car[], s: SessionInfo) {
  const key = `${s.session}`;
  if (key !== pitSession) {
    pitSession = key;
    pits.clear();
    wasInPit.clear();
    outLap.clear();
    lastSeen.clear();
    last3.clear();
    posMove.clear();
    if (!drivers.size || !recordedStart) startPos.clear();
  }
  const racing = s.session === "Race" && s.sessionState >= 4;
  if (racing && !recordedStart && !startPos.size) {
    for (const c of cars) if (c.cpos > 0) startPos.set(c.i, c.cpos);
    recordedStart = true;
  }
  for (const c of cars) {
    if (racing && c.pit && !wasInPit.get(c.i)) pits.set(c.i, (pits.get(c.i) ?? 0) + 1);
    if (wasInPit.get(c.i) && !c.pit) outLap.set(c.i, c.lap);
    wasInPit.set(c.i, c.pit);
    const ls = lastSeen.get(c.i);
    if (!ls || ls[0] !== c.last) {
      lastSeen.set(c.i, [c.last, ls ? Date.now() : 0]);
      if (c.last > 0) last3.set(c.i, [...(last3.get(c.i) ?? []), [c.last, !!c.dirty] as [number, boolean]].slice(-3));
    }
    // R0: freccia del sorpasso, accesa per 4 secondi quando un'auto cambia posizione di classe (solo in gara)
    const pm = posMove.get(c.i);
    if (c.cpos > 0) {
      if (!pm) posMove.set(c.i, [c.cpos, 0, 0]);
      else if (pm[0] !== c.cpos) posMove.set(c.i, [c.cpos, racing ? pm[0] - c.cpos : 0, Date.now()]);
    }
  }
}

// ——— R0 (10/12/2026, bozze approvate): colonne nuove ———
const TYRE_COL: Record<string, string> = { s: "#ff4d6a", m: "#ffc93c", h: "#f2f2f2", w: "#4ea3ff", i: "#3ddc84" };
/** mescola: lettera colorata (S rossa, M gialla, H bianca, W blu); solo se l'auto ha più mescole */
function tyreHtml(c: Car): string {
  if (c.tyre == null || c.tyre < 0 || tyreNames.length < 2) return `<span class="tyre"></span>`;
  const name = tyreNames[c.tyre] ?? "";
  const l = (name.trim()[0] ?? String(c.tyre)).toUpperCase();
  const col = TYRE_COL[l.toLowerCase()] ?? "#b9b2c7";
  return `<span class="tyre" title="${esc(name)}"><b style="background:${col}">${esc(l)}</b></span>`;
}
const offsHtml = (c: Car) => `<span class="off${c.offs ? "" : " zero"}">${c.offs ?? 0}</span>`;
/** ultimi 3 giri come quadratini: viola il più veloce della classe, verde il suo migliore, giallo più lento, rosso sporco */
function l3Html(c: Car, fastest: number): string {
  const l = last3.get(c.i) ?? [];
  return `<span class="l3">${l.map(([t, dirty]) => `<i class="${dirty ? "bad" : t <= fastest + 0.0005 ? "best" : c.best > 0 && t <= c.best + 0.0005 ? "pb" : "slow"}" title="${lapTime(t)}"></i>`).join("")}</span>`;
}
/** giri dalla sosta (prima della prima sosta: i giri fatti) */
const stintHtml = (c: Car) => `<span class="stint">${c.stint ?? Math.max(c.lapc, 0)}</span>`;
/** freccia del sorpasso appena fatto/subito (4 secondi) */
function moveHtml(c: Car): string {
  const pm = posMove.get(c.i);
  if (!pm || !pm[1] || Date.now() - pm[2] > 4000) return "";
  return ` <span class="move ${pm[1] > 0 ? "up" : "dn"}">${pm[1] > 0 ? "▲" : "▼"}</span>`;
}
/** avanzamento nella gara: quello del cronometro, se no giri + % */
const progOf = (c: Car) => (c.prog != null && c.prog >= 0 ? c.prog : c.lap + c.pct);
/** rinfresco del testo al massimo 12 volte al secondo (le auto arrivano 30-60 volte) */
function throttle(ms: number) {
  let t = 0;
  return () => {
    const n = performance.now();
    if (n - t < ms) return false;
    t = n;
    return true;
  };
}

// ——— Pezzi grafici ———
const ir = (x: number) => (x >= 1000 ? `${(x / 1000).toFixed(1)}k` : String(x || dash));
function lapTime(s: number | null | undefined, fmt = "auto"): string {
  if (s == null || !(s > 0)) return dash;
  // B1 (idea 13): decimali a scelta e tempi in soli secondi
  if (fmt === "sec") return s.toFixed(3);
  if (fmt === "1" || fmt === "3") {
    const mm = Math.floor(s / 60), d = Number(fmt);
    const sc = (s - mm * 60).toFixed(d).padStart(3 + d, "0");
    return mm ? `${mm}:${sc}` : sc;
  }
  const m = Math.floor(s / 60);
  const sec = (s - m * 60).toFixed(m ? 2 : 3).padStart(m ? 5 : 6, "0");
  return m ? `${m}:${sec}` : sec;
}
// ——— Bandierine della nazionalità (richiesta di Gianluca del 27/11/2026, libreria flag-icons, MIT) ———
// iRacing dà il paese come nome inglese (FlairName, es. «Italy»): si trova la sigla ISO con i nomi dei paesi del browser.
const norm = (x: string) => x.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z]/g, "");
const FLAG_ALIAS: Record<string, string> = {
  usa: "us", unitedstatesofamerica: "us", uk: "gb", greatbritain: "gb", england: "gb-eng", scotland: "gb-sct", wales: "gb-wls",
  northernireland: "gb-nir", korea: "kr", southkorea: "kr", russia: "ru", czechrepublic: "cz", czechia: "cz", turkey: "tr", turkiye: "tr",
  holland: "nl", bosnia: "ba", macedonia: "mk", taiwan: "tw", hongkong: "hk", vietnam: "vn", iran: "ir", ivorycoast: "ci",
};
const OLD_CODES = new Set(["DD", "FX", "UK", "SU", "YU", "CS", "ZR", "TP", "BU", "NT", "AN", "QO", "EA", "EZ", "UN", "IC", "DG", "CP", "TA", "AC"]);
let flagMap: Map<string, string> | null = null;
export function flagCode(name: string): string | null {
  if (!name) return null;
  if (!flagMap) {
    flagMap = new Map();
    try {
      const dn = new Intl.DisplayNames(["en"], { type: "region" });
      for (let a = 65; a <= 90; a++)
        for (let b = 65; b <= 90; b++) {
          const code = String.fromCharCode(a, b);
          const n = dn.of(code);
          // le sigle vecchie (Germania Est, URSS, «UK»…) non hanno la bandiera: si saltano
          if (n && n !== code && !OLD_CODES.has(code) && !flagMap.has(norm(n))) flagMap.set(norm(n), code.toLowerCase());
        }
    } catch {
      /* senza nomi dei paesi: niente bandiere */
    }
  }
  const k = norm(name);
  return FLAG_ALIAS[k] ?? flagMap.get(k) ?? null;
}
const flagHtml = (d: { flair?: string } | undefined) => {
  const c = d?.flair ? flagCode(d.flair) : null;
  return c ? `<span class="fi fi-${c} flag" title="${esc(d!.flair!)}"></span>` : `<span class="flag none"></span>`;
};

// distacco sempre con un decimale, anche sopra i 10 secondi (richiesta di Gianluca del 26/11/2026)
const gapText = (g: number) => Math.abs(g).toFixed(1);

function head(title: string): { el: HTMLElement; right: HTMLElement; title: HTMLElement } {
  const el = document.createElement("div");
  el.className = "head";
  el.innerHTML = `<div class="pattern"></div><div class="stripes"></div><span class="mark"></span><span class="d t"></span><span class="kicker r"></span>`;
  const t = el.querySelector(".t") as HTMLElement;
  t.textContent = title;
  return { el, right: el.querySelector(".r") as HTMLElement, title: t };
}

/** B4: etichetta del team accanto al nome (con la nota se c'è) */
function tagChip(d: Driver | undefined): string {
  if (!d?.tag) return "";
  return `<span class="dtag t-${esc(d.tag)}"${d.note ? ` title="${esc(d.note)}"` : ""}>${esc(d.tag)}</span>${d.note ? `<span class="dnote">✎</span>` : ""}`;
}
function licChip(d: Driver | undefined): string {
  if (!d?.lic) return "";
  const dark = d.lic === "C" ? " dark" : "";
  return `<span class="lic"><span class="chip${dark}" style="background:${LIC[d.lic] ?? "#555"}">${d.lic} ${d.sr}</span><span class="ir">${ir(d.irating)}</span></span>`;
}

function esc(t: string) {
  return t.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] as string);
}

/** Posizione di classe. In gara, prima del via, la telemetria dà 0 per tutti: si usa la griglia
 *  (5/12/2026: al via Gianluca era P13 e la Classifica diceva P18, cioè l ordine interno delle auto) */
function clsPos(c: Car, race: boolean): number {
  return c.cpos > 0 ? c.cpos : race ? startPos.get(c.i) ?? 0 : 0;
}

/** 12/12/2026 (Gianluca primo in prova, con P7 sopra e P5 sotto): fuori dalla gara la Classifica è in ordine di
 *  giro migliore, ma la posizione mostrata era quella di iRacing, che in prova segue altre regole. Ora la posizione
 *  è il posto nell'ordine dei giri migliori della propria classe (senza giro: dopo, nell'ordine di iRacing). */
function bestRank(cars: Car[], c: Car): number {
  const cls = drivers.get(c.i)?.classId;
  const t = (x: Car) => (x.best > 0 ? x.best : 1e9);
  const same = cars.filter((x) => drivers.has(x.i) && drivers.get(x.i)!.classId === cls);
  return 1 + same.filter((x) => t(x) < t(c) || (t(x) === t(c) && (x.cpos > 0 ? x.cpos : 999) < (c.cpos > 0 ? c.cpos : 999))).length;
}

/** Posizione da mostrare: in gara quella della gara, fuori dalla gara il posto per giro migliore */
function shownPos(cars: Car[], c: Car, race: boolean): number {
  return race ? clsPos(c, true) || c.pos : bestRank(cars, c);
}

function posPill(p: number): string {
  return p > 0 ? `<span class="pill${p === 1 ? " p1" : ""}">P${p}</span>` : `<span class="pill">${dash}</span>`;
}

/** Strength of field come lo calcola iRacing */
function sof(list: Driver[]): number {
  const irs = list.map((d) => d.irating).filter((x) => x > 0);
  if (!irs.length) return 0;
  const k = 1600 / Math.LN2;
  return Math.round(k * Math.log(irs.length / irs.reduce((a, x) => a + Math.exp(-x / k), 0)));
}

/**
 * Stima di quanto iRating si guadagna o si perde con le posizioni attuali (gara), dentro la classe.
 * Formula usata dai calcolatori della community (iRacing la comunica davvero solo a fine gara): probabilità di stare
 * davanti a ogni avversario dagli iRating, confronto con la posizione, correzione «fudge», ×200 / numero di auto.
 */
export function irChanges(list: { i: number; ir: number; pos: number }[]): Map<number, number> {
  const out = new Map<number, number>();
  const n = list.length;
  if (n < 2) return out;
  const k = 1600 / Math.LN2;
  const chance = (a: number, b: number) => {
    const ea = Math.exp(-a / k), eb = Math.exp(-b / k);
    return ((1 - ea) * eb) / ((1 - eb) * ea + (1 - ea) * eb);
  };
  for (const me of list) {
    if (!(me.ir > 0) || !(me.pos > 0)) continue;
    let expected = -0.5;
    for (const o of list) expected += chance(me.ir, o.ir > 0 ? o.ir : 1350);
    const fudge = (n / 2 - me.pos) / 100;
    out.set(me.i, Math.round(((n - me.pos - expected - fudge) * 200) / n));
  }
  return out;
}
const irText = (v: number | undefined) => (v == null ? "" : v > 0 ? `+${v}` : v < 0 ? `−${Math.abs(v)}` : "0");
const irCls = (v: number | undefined) => (v == null || v === 0 ? "muted" : v > 0 ? "pb" : "bad");
/** stima per tutte le auto della classe di `ref`, solo in gara.
 *  R0 (10/12/2026, «il calcolo dell'iRating non funziona»): prima usava la posizione ufficiale di iRacing, che vale 0
 *  prima del via e cambia solo al traguardo, quindi la stima restava vuota o in ritardo di un giro. Ora la posizione è
 *  quella dal vivo del programma (prima del via la griglia). */
function irFor(cars: Car[], s: SessionInfo, ref: number): Map<number, number> {
  if (s.session !== "Race") return new Map();
  const cls = drivers.get(ref)?.classId;
  const list = cars
    .filter((c) => drivers.has(c.i) && (cls == null || drivers.get(c.i)!.classId === cls))
    .map((c) => ({ i: c.i, ir: drivers.get(c.i)!.irating, pos: clsPos(c, true) }));
  return irChanges(list);
}

export type CarView = { el: HTMLElement; update: (cars: Car[] | null, s: SessionInfo | null) => void };

// ——— Relative ———
export function buildRelative(it: Item): CarView {
  const o = (k: string) => opt(it, "relative", k);
  const el = document.createElement("div");
  // compatto (2/12/2026): solo posizione, numero e distacco
  const compact = !!o("compact");
  el.className = `panel rows-panel relative tab${compact ? " compact" : ""}`;
  const h = head("Relative");
  if (o("header")) el.append(h.el);
  const body = document.createElement("div");
  el.append(body);
  const n = Number(o("rows")) || 3;
  // frecce (2/12/2026): distacco di ogni auto negli ultimi 3 secondi; verde = guadagni tu, rossa = perdi tu
  const hist = new Map<number, [number, number][]>();
  const trendOf = (i: number, dt: number): string => {
    const now = Date.now();
    const h = hist.get(i) ?? [];
    h.push([now, dt]);
    while (h.length && now - h[0][0] > 4000) h.shift();
    hist.set(i, h);
    if (!o("trend") || now - h[0][0] < 2500) return "";
    const gain = h[0][1] - dt; // positivo: ti avvicini a chi è davanti o ti allontani da chi è dietro
    return gain > 0.05 ? `<span class="trend up">▲</span>` : gain < -0.05 ? `<span class="trend dn">▼</span>` : `<span class="trend"></span>`;
  };
  const ready = throttle(80);
  return {
    el,
    update(cars, s) {
      if (!cars || !s) return;
      track(cars, s);
      if (!ready()) return;
      const me = cars.find((c) => c.i === s.me);
      const meD = drivers.get(s.me);
      h.right.textContent = drivers.size ? `SOF ${ir(sof([...drivers.values()]))} · ${drivers.size} auto` : "";
      if (!me) {
        body.innerHTML = `<div class="row empty">In attesa della tua auto in pista</div>`;
        return;
      }
      const L = meD?.classLap || s.bestLap || 90;
      const myProg = progOf(me);
      const others = cars
        .filter((c) => c.i !== me.i && c.surf !== -1 && c.lap >= 0)
        .map((c) => {
          // R0: distacco dal cronometro del programma; se non c'è ancora (appena entrati) la stima di iRacing
          let dt = c.rel;
          if (dt == null) {
            dt = c.est - me.est;
            while (dt > L / 2) dt -= L;
            while (dt < -L / 2) dt += L;
          }
          const lapDiff = progOf(c) - myProg;
          return { c, dt, tone: lapDiff > 0.5 ? "up" : lapDiff < -0.5 ? "down" : "", laps: Math.round(lapDiff) };
        });
      const ahead = others.filter((x) => x.dt > 0).sort((a, b) => a.dt - b.dt).slice(0, n).reverse();
      const behind = others.filter((x) => x.dt <= 0).sort((a, b) => b.dt - a.dt).slice(0, n);
      const rows = [...ahead, { c: me, dt: 0, tone: "me", laps: 0 }, ...behind];
      const fastestCls = Math.min(...cars.filter((c) => !meD || drivers.get(c.i)?.classId === meD.classId).map((c) => (c.best > 0 ? c.best : Infinity)));
      const ird = o("irDelta") ? irFor(cars, s, s.me) : new Map<number, number>();
      // B4: in fondo la nota del team sul pilota più vicino che ne ha una
      const noteRow = (list: { c: Car; dt: number }[]) => {
        if (!o("tagNote")) return "";
        const near = list.filter((x) => drivers.get(x.c.i)?.note).sort((a, b) => Math.abs(a.dt) - Math.abs(b.dt))[0];
        const d = near && drivers.get(near.c.i);
        return d ? `<div class="row tag-note"><span class="dnote">✎ #${esc(d.number)}</span> «${esc(d.note!)}»${d.noteBy ? ` · <i>${esc(d.noteBy)}</i>` : ""}</div>` : "";
      };
      body.innerHTML = rows
        .map(({ c, dt, tone, laps }) => {
          const d = drivers.get(c.i);
          const isMe = tone === "me";
          const nameCls = isMe ? "me" : d?.rare ? "rare" : tone;
          const extra = o("team") && d?.team && d.team !== d.full ? `<span class="team">${esc(d.team)}</span>` : "";
          // multiclasse: le auto di un'altra classe hanno l'etichetta della classe e sono un po' più chiare
          const other = !!(o("otherClass") && meD && d && d.classId !== meD.classId);
          // B1: auto ai box sbiadite, «OUT» sul giro di uscita, distanza in metri
          const faded = !isMe && c.pit && o("pitFade");
          const out = !c.pit && o("out") && outLap.get(c.i) === c.lap;
          let dp = c.pct - me.pct;
          if (dp > 0.5) dp -= 1;
          if (dp < -0.5) dp += 1;
          const meters = o("meters") && s.trackLenM ? (isMe ? `<span class="m"></span>` : `<span class="m">${Math.round(Math.abs(dp) * s.trackLenM)} m</span>`) : "";
          return `<div class="row${isMe ? " mine" : d?.rare ? " mate" : ""}${other ? " other-cls" : ""}${faded ? " in-pit" : ""}">
            ${o("classColor") ? `<span class="cls" style="background:${d?.classColor || "transparent"}"></span>` : ""}
            ${posPill(s.session === "Race" ? clsPos(c, true) || c.pos : bestRank(cars, c))}
            <span class="num d">${esc(d?.number ?? "")}</span>
            ${compact ? "" : `${o("flag") ? flagHtml(d) : ""}<span class="name ${nameCls}">${esc(d?.name ?? "")}</span>${extra}${o("tags") && !isMe ? tagChip(d) : ""}${other && d ? `<span class="cls-tag" style="border-color:${d.classColor || "#888"}">${esc(d.className)}</span>` : ""}`}
            <span class="pit-slot">${c.pit ? `<span class="pit">PIT</span>` : out ? `<span class="pit out">OUT</span>` : ""}</span>
            ${!compact && o("tyre") ? tyreHtml(c) : ""}${!compact && o("offs") ? offsHtml(c) : ""}${!compact && o("l3") ? l3Html(c, fastestCls) : ""}
            ${!compact && o("lic") ? licChip(d) : ""}
            ${!compact && o("last") ? `<span class="t-last${c.dirty ? " bad" : ""}">${lapTime(c.last)}</span>` : ""}
            ${o("lapdn") ? `<span class="lapdn">${s.session === "Race" && laps ? `${laps > 0 ? "+" : "−"}${Math.abs(laps)} G` : ""}</span>` : ""}
            ${!compact && o("irDelta") ? `<span class="ird ${irCls(ird.get(c.i))}">${irText(ird.get(c.i))}</span>` : ""}
            ${o("trend") ? (isMe ? `<span class="trend"></span>` : trendOf(c.i, dt)) : ""}<span class="gap${isMe ? " mine" : ""}">${isMe ? "0.0" : `${dt > 0 ? "-" : "+"}${gapText(dt)}`}</span>${meters}
          </div>`;
        })
        .join("") + noteRow(rows.filter((r) => r.tone !== "me"));
    },
  };
}

// ——— Classifica ———
export function buildClassifica(it: Item): CarView {
  const o = (k: string) => opt(it, "classifica", k);
  const el = document.createElement("div");
  el.className = "panel rows-panel classifica tab";
  const h = head("Classifica");
  if (o("header")) el.append(h.el);
  const cols = document.createElement("div");
  cols.className = "row cols";
  const body = document.createElement("div");
  el.append(cols, body);
  const top = 3;
  const around = Number(o("around")) || 3;
  const all = o("rows") === "all";
  // B1 (8/12/2026): righe minime, ordine delle colonne dei tempi e formato dei tempi
  const minRows = Number(o("minRows")) || 0;
  const fmt = String(o("fmt"));
  const order = String(o("order")) === "times" ? ["last", "best", "gap", "interval"] : ["gap", "interval", "last", "best"];
  const cells = (m: Record<string, string>) => order.map((k) => m[k] ?? "").join("");
  cols.innerHTML = `${o("classColor") ? `<span class="cls"></span>` : ""}<span class="pill-w"></span>${o("chg") ? `<span class="chg"></span>` : ""}<span class="num"></span>
    <span class="name">Pilota</span>${o("lic") ? `<span class="lic-h">Patente</span>` : ""}<span class="pit-slot"></span>${o("tyre") ? `<span class="tyre">Gom.</span>` : ""}${o("stint") ? `<span class="stint">Stint</span>` : ""}${o("offs") ? `<span class="off">Usc.</span>` : ""}${o("pits") ? `<span class="pits">Box</span>` : ""}
    ${cells({ gap: `<span class="gap">Distacco</span>`, interval: o("interval") ? `<span class="gap">Interv.</span>` : "", last: o("last") ? `<span class="t-last">Ultimo</span>` : "", best: o("best") ? `<span class="t-best">Migliore</span>` : "" })}${o("irDelta") ? `<span class="ird">iR</span>` : ""}`;
  const ready = throttle(80);
  return {
    el,
    update(cars, s) {
      if (!cars || !s) return;
      track(cars, s);
      if (!ready()) return;
      const meD = drivers.get(s.me);
      const race = s.session === "Race";
      const multi = o("classes") === "all" && new Set([...drivers.values()].map((d) => d.classId)).size > 1;
      h.title.textContent = multi ? "Classifica · tutte le classi" : meD?.className ? `Classifica · ${meD.className}` : "Classifica";
      const now = new Date();
      const hhmm = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
      h.right.textContent = s.lapsTotal ? `giro ${Math.max(s.lap, 0)} / ${s.lapsTotal} · ${hhmm}` : hhmm;
      const ird = o("irDelta") ? irFor(cars, s, s.me) : new Map<number, number>();
      // in gara conta la posizione; in prova e qualifica il giro migliore (4/12/2026: entrando in una sessione già
      // iniziata la telemetria non ha ancora le posizioni degli altri, i tempi ufficiali sì)
      const byBest = (x: Car, y: Car) => (x.best > 0 ? x.best : 1e9) - (y.best > 0 ? y.best : 1e9);
      const sortCls = (l: Car[]) => l.sort((x, y) => (race ? (clsPos(x, true) || 999) - (clsPos(y, true) || 999) || byBest(x, y) : byBest(x, y) || (x.cpos > 0 ? x.cpos : 999) - (y.cpos > 0 ? y.cpos : 999)));
      // una classe: tutta, oppure primi 3 + intorno a te (per le altre classi solo i primi 3)
      const renderClass = (list: Car[], withMe: boolean) => {
        const leader = list[0];
        const fastest = Math.min(...list.map((c) => (c.best > 0 ? c.best : Infinity)));
        const gapTo = (c: Car, ref: Car | undefined): string => {
          if (!ref || c === ref) return c === leader ? (race ? "Leader" : lapTime(c.best)) : dash;
          if (race) {
            const laps = Math.floor(progOf(ref) - progOf(c));
            if (laps >= 1) return `+${laps} G`;
            // R0: distacchi dal cronometro del programma (dal primo e da chi precede), se no quelli di iRacing
            const own = ref === leader ? c.gap : ref === list[list.indexOf(c) - 1] ? c.int : undefined;
            const g = own ?? c.f2 - ref.f2;
            return g > 0 ? `+${g.toFixed(1)}` : dash;
          }
          return c.best > 0 && ref.best > 0 ? `+${(c.best - ref.best).toFixed(3)}` : dash;
        };
        // B1: ultimo giro appena chiuso colorato per 5 secondi (viola il più veloce della classe, verde il suo migliore)
        const lastCls = (c: Car): string => {
          if (c.dirty) return " bad";
          const ls = lastSeen.get(c.i);
          if (!o("lastFlash") || !ls || !ls[1] || Date.now() - ls[1] > 5000 || !(c.last > 0)) return "";
          return c.last <= fastest ? " best flash" : c.last <= c.best ? " pb flash" : "";
        };
        let shown: (Car | null)[] = list;
        if (!all || !withMe) {
          const meI = withMe ? list.findIndex((c) => c.i === s.me) : -1;
          const keep = new Set<number>();
          for (let k = 0; k < Math.min(top, list.length); k++) keep.add(k);
          if (withMe) {
            if (meI >= 0) for (let k = Math.max(0, meI - around); k <= Math.min(list.length - 1, meI + around); k++) keep.add(k);
            else for (let k = top; k < Math.min(list.length, top + around * 2 + 1); k++) keep.add(k);
            // B1: almeno N righe sempre visibili (si allarga intorno a te)
            const c0 = meI >= 0 ? meI : top;
            for (let r = 1; keep.size < Math.min(minRows, list.length) && r < list.length; r++) {
              if (c0 + r < list.length) keep.add(c0 + r);
              if (keep.size < minRows && c0 - r >= 0) keep.add(c0 - r);
            }
          }
          shown = [];
          let prev = -1;
          for (const k of [...keep].sort((x, y) => x - y)) {
            if (prev >= 0 && k > prev + 1) shown.push(null);
            shown.push(list[k]);
            prev = k;
          }
        }
        return shown
          .map((c) => {
            if (!c) return `<div class="sep"></div>`;
            const d = drivers.get(c.i);
            const isMe = c.i === s.me;
            const k = list.indexOf(c);
            const st = startPos.get(c.i);
            const chg = race && st && c.cpos > 0 && s.sessionState >= 4 ? st - c.cpos : 0;
            const bestCls = c.best > 0 && c.best === fastest ? "best" : isMe ? "pb" : "muted";
            return `<div class="row${isMe ? " mine" : d?.rare ? " mate" : ""}">
            ${o("classColor") ? `<span class="cls" style="background:${d?.classColor || "transparent"}"></span>` : ""}
            ${posPill(race ? clsPos(c, true) || k + 1 : k + 1)}
            ${o("chg") ? `<span class="chg ${chg > 0 ? "pb" : "bad"}">${chg ? `${chg > 0 ? "▲" : "▼"}${Math.abs(chg)}` : ""}</span>` : ""}
            <span class="num d">${esc(d?.number ?? "")}</span>
            ${o("flag") ? flagHtml(d) : ""}<span class="name ${isMe ? "me" : d?.rare ? "rare" : ""}">${esc(d?.name ?? "")}${race && o("move") ? moveHtml(c) : ""}</span>${o("tags") && !isMe ? tagChip(d) : ""}
            <span class="pit-slot">${c.pit ? `<span class="pit">PIT</span>` : ""}</span>
            ${o("lic") ? licChip(d) : ""}
            ${o("tyre") ? tyreHtml(c) : ""}${o("stint") ? stintHtml(c) : ""}${o("offs") ? offsHtml(c) : ""}
            ${o("pits") ? `<span class="pits">${pits.get(c.i) ?? 0}</span>` : ""}
            ${cells({
              gap: `<span class="gap">${gapTo(c, leader)}</span>`,
              interval: o("interval") ? `<span class="gap">${k > 0 ? gapTo(c, list[k - 1]) : dash}</span>` : "",
              last: o("last") ? `<span class="t-last${lastCls(c)}">${lapTime(c.last, fmt)}</span>` : "",
              best: o("best") ? `<span class="t-best ${bestCls}">${lapTime(c.best, fmt)}</span>` : "",
            })}
            ${o("irDelta") ? `<span class="ird ${irCls(ird.get(c.i))}">${irText(ird.get(c.i))}</span>` : ""}
          </div>`;
          })
          .join("");
      };
      // B1: intestazione di classe con SOF e numero di auto
      const clsHead = (l: Car[]) => {
        const d = l[0] ? drivers.get(l[0].i) : undefined;
        const sofCls = sof(l.map((c) => drivers.get(c.i)).filter((x): x is Driver => !!x));
        return `<div class="row clsh"><span class="cls" style="background:${d?.classColor || "transparent"}"></span><span class="d">${esc(d?.className || "Classe")}</span><span class="muted">SOF ${ir(sofCls)} · ${l.length} auto</span></div>`;
      };
      if (!multi) {
        const cls = meD?.classId;
        const l = cars.filter((c) => drivers.has(c.i) && (cls == null || drivers.get(c.i)!.classId === cls));
        if (o("clsHead") && l.length) {
          body.innerHTML = clsHead(l) + renderClass(sortCls(l), true);
          return;
        }
        body.innerHTML = renderClass(sortCls(cars.filter((c) => drivers.has(c.i) && (cls == null || drivers.get(c.i)!.classId === cls))), true);
        return;
      }
      // multiclasse: un blocco per classe, dalla più veloce, con nome e colore della classe
      const groups = new Map<number, Car[]>();
      for (const c of cars) {
        const d = drivers.get(c.i);
        if (!d) continue;
        groups.set(d.classId, [...(groups.get(d.classId) ?? []), c]);
      }
      const pace = (l: Car[]) => Math.min(...l.map((c) => (c.best > 0 ? c.best : drivers.get(c.i)?.classLap || 1e9)));
      body.innerHTML = [...groups.entries()]
        .sort((x, y) => pace(x[1]) - pace(y[1]))
        .map(([id, l]) => {
          const d = drivers.get(l[0].i);
          return `${o("clsHead") ? clsHead(l) : `<div class="row clsh"><span class="cls" style="background:${d?.classColor || "transparent"}"></span><span class="d">${esc(d?.className || "Classe")}</span><span class="muted">${l.length} auto</span></div>`}${renderClass(sortCls(l), id === meD?.classId)}`;
        })
        .join("");
    },
  };
}

// ——— Pista in linea (B2, bozza approvata l'8/12/2026): la pista srotolata, le auto come pallini ———
export function buildLinea(it: Item): CarView {
  const o = (k: string) => opt(it, "linea", k);
  const el = document.createElement("div");
  el.className = "panel linea tab";
  const NS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", "0 0 560 58");
  el.append(svg);
  const X0 = 20, X1 = 540, Y = 30;
  const x = (p: number) => X0 + Math.max(0, Math.min(1, p)) * (X1 - X0);
  return {
    el,
    update(cars, s) {
      if (!cars || !s) return;
      track(cars, s);
      const meD = drivers.get(s.me);
      const race = s.session === "Race";
      let html = `<line x1="${X0}" y1="${Y}" x2="${X1}" y2="${Y}" stroke="rgb(255 255 255 / .25)" stroke-width="3" stroke-linecap="round"/>`;
      html += `<text x="${X0 - 6}" y="52" font-size="8.5" fill="#8e86a0">traguardo</text>`;
      const secs = s.sectors ?? [];
      if (o("sectors"))
        secs.forEach((p, k) => {
          if (k === 0 || p <= 0) return;
          html += `<line x1="${x(p)}" y1="${Y - 6}" x2="${x(p)}" y2="${Y + 6}" stroke="rgb(255 255 255 / .35)"/><text x="${x(p)}" y="52" font-size="8.5" fill="#8e86a0" text-anchor="middle">S${k + 1}</text>`;
        });
      const mine = (c: Car) => !meD || drivers.get(c.i)?.classId === meD.classId;
      const shown = cars.filter((c) => c.surf !== -1 && c.lap >= 0 && drivers.has(c.i) && (o("cars") !== "mine" || mine(c)));
      const myPos = (() => {
        const me = cars.find((c) => c.i === s.me);
        return me ? shownPos(cars, me, race) : 0;
      })();
      // prima le altre auto, poi la tua sopra a tutte
      shown.sort((a, b) => (a.i === s.me ? 1 : b.i === s.me ? -1 : 0));
      for (const c of shown) {
        const d = drivers.get(c.i)!;
        const isMe = c.i === s.me;
        const p = shownPos(cars, c, race);
        const same = mine(c);
        let stroke = d.rare ? "#cf94ff" : "#8e86a0";
        if (o("classColor") && !same && d.classColor) stroke = d.classColor;
        if (race && o("near") && same && myPos > 0 && !isMe) {
          if (p === 1) stroke = "#ffc93c";
          if (p === myPos - 1) stroke = "#3ddc84";
          if (p === myPos + 1) stroke = "#ff4d6a";
        }
        const cx = x(c.pct).toFixed(1);
        const cy = c.pit ? 12 : Y;
        const r = isMe ? 9 : 7;
        const label = o("label") === "num" ? d.number : p ? String(p) : "";
        const fill = isMe ? "#9600ff" : "#26003f";
        const txt = isMe ? "#fff" : stroke;
        html += `<g${c.pit ? ` opacity=".4"` : ""}><circle cx="${cx}" cy="${cy}" r="${r}" fill="${fill}" stroke="${isMe ? "#fff" : stroke}" stroke-width="${isMe || stroke !== "#8e86a0" ? 1.5 : 1}"/><text x="${cx}" y="${cy + 3}" font-size="${label.length > 2 ? 6.5 : 8}" font-weight="700" fill="${txt}" text-anchor="middle">${esc(label)}</text></g>`;
      }
      svg.innerHTML = html;
    },
  };
}

// ——— Dati di esempio (anteprima e «sposta» senza iRacing) ———
const DEMO_NAMES = [
  "Luca Bianchi", "Pierre Dubois", "Klaus Müller", "Sam Lee", "Marco Rossi", "Gianluca Giampuzzo", "John Smith", "Rui Costa",
  "Nassim Bouaouni", "Tom Berg", "Adam Kowal", "Erik Lind", "Paul Novak", "Ivan Petrov",
];
const DEMO_LIC: [string, string, number][] = [
  ["A", "4.2", 4100], ["A", "3.8", 3400], ["B", "2.4", 2400], ["B", "2.9", 2900], ["A", "3.1", 3100], ["C", "2.3", 1600], ["B", "3.5", 2200],
  ["C", "2.6", 1900], ["C", "3.0", 2000], ["D", "1.8", 1200], ["D", "1.2", 1100], ["C", "2.0", 1500], ["B", "3.3", 2600], ["D", "2.1", 1300],
];
export function demoDrivers(): Drivers {
  return {
    rev: -1,
    tyres: ["Medium", "Soft"],
    start: Object.fromEntries(DEMO_NAMES.map((_, i) => [String(i), [[3, 1, 4, 7, 5, 11, 7, 8, 11, 10, 12, 13, 9, 14][i], [3, 1, 4, 7, 5, 11, 7, 8, 11, 10, 12, 13, 9, 14][i]]])),
    list: DEMO_NAMES.map((full, i) => ({
      idx: i, full, name: `${full[0]}. ${full.split(" ").slice(1).join(" ")}`, number: String([7, 12, 41, 22, 14, 28, 3, 31, 98, 55, 77, 19, 64, 8][i]),
      classId: 1, className: "F4", classColor: "#f5c242", classLap: 105, lic: DEMO_LIC[i][0], sr: DEMO_LIC[i][1], irating: DEMO_LIC[i][2],
      ...([1, 4, 9].includes(i) ? { tag: ["pericoloso", "pulito", "veloce"][[1, 4, 9].indexOf(i)], note: i === 1 ? "Frena tardi alla prima curva, lascia spazio" : i === 4 ? "Corretto nei duelli, si può stare affiancati" : "", noteBy: "Luca" } : {}),
      team: "", flair: ["Italy", "France", "Germany", "United States", "Italy", "Italy", "United Kingdom", "Portugal", "Morocco", "Sweden", "Poland", "Norway", "Czechia", "Russia"][i % 14], rare: i === 8,
    })),
  };
}
export function demoCars(t: number): Car[] {
  return DEMO_NAMES.map((_, i) => {
    const prog = 14 - i * 0.055 - (i > 8 ? 0.6 : 0) + Math.sin(t / 3000 + i) * 0.002;
    const lap = Math.floor(prog);
    return {
      i, pos: i + 1, cpos: i + 1, lap, lapc: lap - 1, pct: prog - lap, est: (prog - lap) * 105, f2: i * 1.35 + (i > 8 ? 60 : 0),
      last: 105.6 + i * 0.13, best: i === 0 ? 105.21 : 105.39 + i * 0.07, pit: i === 8, surf: 3,
      prog, gap: i > 8 ? undefined : i * 1.35, int: i === 0 || i > 8 ? undefined : 1.35,
      offs: [0, 1, 0, 2, 0, 0, 1, 0, 3, 0, 0, 1, 0, 0][i], stint: 6 + (i % 4), tyre: i % 3 === 1 ? 1 : 0,
    };
  });
}

// ——— Mappa della pista (P8.6) ———
export type TrackMap = {
  key: string;
  points: [number, number][];
  /** disegno ufficiale di iRacing (prima scelta) */
  svg?: { active: string; finish: string; reversed: boolean | null } | null;
  /** M1 · giro pulito del pilota (dalla velocità e dalla direzione dell'auto) per tarare il disegno di iRacing */
  lap?: [number, number][];
};
let trackMap: TrackMap | null = null;
/** con il disegno di iRacing: i punti nei due versi di percorrenza (dal traguardo) */
let svgDirs: SvgDirs | null = null;
let mapVersion = 0;

/** Senso di marcia vero delle piste (cercato online il 26/11/2026), per numero iRacing della pista: true = orario.
 *  Suzuka (a otto) non c'è: lì il verso si capisce guidando. */
const KNOWN_CW: Record<number, boolean> = {
  498: true, // Mugello
  266: false, // Imola
  239: true, // Monza
  489: false, // Lédenon
  523: true, // Spa
  229: false, // Circuit of the Americas
  515: true, 516: true, // Navarra
  445: true, // Fuji
  413: true, // Hungaroring
  179: true, // Long Beach
  195: true, // Motegi
  449: true, // Oschersleben
  219: false, // Mount Panorama (Bathurst)
  249: true, // Nordschleife
  166: true, // Okayama
  341: true, // Silverstone
  324: true, // Tsukuba
  435: true, // Watkins Glen
};

/** Punti del disegno di iRacing, partenza dal traguardo, y verso l'alto.
 *  Molti disegni sono una «striscia» piena: due bordi (esterno e interno), nello stesso tracciato o in due tracciati.
 *  0.35: si prendeva un bordo solo (il più lungo, cioè l'esterno), ma nelle curve il bordo esterno è più lungo del
 *  centro e le auto sembravano più avanti o più indietro. M1 (4/12/2026): se c'è anche l'altro bordo si usa la linea
 *  al centro tra i due. `fineF`/`fineR`: lo stesso giro con 2000 punti, per la taratura sul giro del pilota. */
type SvgDirs = {
  fwd: [number, number][]; rev: [number, number][]; cw: boolean;
  fineF: [number, number][]; fineR: [number, number][];
  /** disegno tarato sul giro del pilota, per il verso che è risultato giusto */
  cal?: { rev: boolean; points: [number, number][] } | null;
};
function svgToDirs(active: string, finish: string): SvgDirs | null {
  const mount = (text: string) => {
    const host = document.createElement("div");
    host.style.cssText = "position:absolute;left:-99999px;top:0;width:1920px;height:1080px;visibility:hidden;pointer-events:none";
    host.innerHTML = text.replace(/<\?xml[^>]*>/, "");
    document.body.append(host);
    return host;
  };
  const shapes = (host: HTMLElement) =>
    [...host.querySelectorAll("path,polyline,polygon,line,rect,circle,ellipse")].filter((e) => !e.closest("defs")) as SVGGeometryElement[];
  const a = mount(active), f = mount(finish || "<svg></svg>");
  try {
    const dist = (p: [number, number], q: [number, number]) => Math.hypot(p[0] - q[0], p[1] - q[1]);
    const lenOf = (c: [number, number][]) => c.reduce((acc, p, i) => acc + (i ? dist(c[i - 1], p) : 0), 0);
    // pezzi continui dei 3 tracciati più lunghi: un salto grande tra due punti vicini = inizio di un altro bordo
    const geo = shapes(a).map((e) => ({ e, l: e.getTotalLength?.() ?? 0 })).filter((x) => x.l >= 50).sort((x, y) => y.l - x.l).slice(0, 3);
    if (!geo.length) return null;
    const chunks: [number, number][][] = [];
    for (const { e, l } of geo) {
      const ctm = e.getCTM();
      const K = Math.max(1000, Math.round((4000 * l) / geo[0].l)), step = l / K;
      const raw: [number, number][] = Array.from({ length: K }, (_, k) => {
        let p = e.getPointAtLength(k * step);
        if (ctm) p = p.matrixTransform(ctm);
        return [p.x, p.y];
      });
      const jump = step * 6 * Math.abs(ctm?.a || 1) + 1;
      let cur: [number, number][] = [raw[0]];
      for (let k = 1; k < K; k++) {
        if (dist(raw[k - 1], raw[k]) > jump) { chunks.push(cur); cur = []; }
        cur.push(raw[k]);
      }
      chunks.push(cur);
    }
    const byLen = chunks.map((c) => ({ c, l: lenOf(c) })).sort((x, y) => y.l - x.l);
    let loop = byLen[0].c;
    if (loop.length < 20) return null;
    // M1 · l'altro bordo: lungo almeno il 60% e vicino (entro il 5% della grandezza del disegno) → linea al centro
    const other = byLen.slice(1).find((x) => x.l > byLen[0].l * 0.6 && x.c.length >= 20)?.c;
    if (other) {
      const every = Math.max(1, Math.floor(other.length / 1500));
      const sub = other.filter((_, i) => i % every === 0);
      const near = loop.map((p) => {
        let best = sub[0], bd = Infinity;
        for (const q of sub) { const d = (p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2; if (d < bd) { bd = d; best = q; } }
        return best;
      });
      const xs = loop.map((p) => p[0]), ys = loop.map((p) => p[1]);
      const size = Math.hypot(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys));
      const ds = loop.map((p, i) => dist(p, near[i])).sort((x, y) => x - y);
      if (ds[Math.floor(ds.length / 2)] < size * 0.05) {
        const mid = loop.map((p, i): [number, number] => [(p[0] + near[i][0]) / 2, (p[1] + near[i][1]) / 2]);
        // un po' di levigatura: nelle curve strette il punto più vicino può saltare da un lato all'altro
        const W = 4, n = mid.length;
        loop = mid.map((_, i) => {
          let sx = 0, sy = 0;
          for (let k = -W; k <= W; k++) { const q = mid[(i + k + n) % n]; sx += q[0]; sy += q[1]; }
          return [sx / (2 * W + 1), sy / (2 * W + 1)];
        });
      }
    }
    // traguardo: punto della linea più vicino al centro del disegno della linea del traguardo
    let s0 = 0;
    const fin = shapes(f)[0];
    if (fin) {
      const bb = fin.getBBox(), m = fin.getCTM();
      let c = new DOMPoint(bb.x + bb.width / 2, bb.y + bb.height / 2);
      if (m) c = c.matrixTransform(m);
      let best = Infinity;
      loop.forEach((p, i) => { const d = (p[0] - c.x) ** 2 + (p[1] - c.y) ** 2; if (d < best) { best = d; s0 = i; } });
    }
    // giro chiuso, ricampionato a passi uguali partendo dal traguardo
    const cum = [0];
    for (let i = 1; i <= loop.length; i++) cum.push(cum[i - 1] + dist(loop[i - 1], loop[i % loop.length]));
    const T = cum[loop.length];
    const pointAt = (d: number): [number, number] => {
      d = ((d % T) + T) % T;
      let lo = 0, hi = loop.length;
      while (hi - lo > 1) { const mid = (lo + hi) >> 1; if (cum[mid] <= d) lo = mid; else hi = mid; }
      const p = loop[lo], q = loop[(lo + 1) % loop.length], t = (d - cum[lo]) / Math.max(cum[lo + 1] - cum[lo], 1e-9);
      return [p[0] + (q[0] - p[0]) * t, -(p[1] + (q[1] - p[1]) * t)];
    };
    const pts = (dir: number, N: number) => Array.from({ length: N }, (_, k) => pointAt(cum[s0] + dir * (k / N) * T));
    const fwd = pts(1, 400);
    // verso del disegno: area con segno (y verso l'alto) negativa = orario
    let area = 0;
    for (let i = 0; i < 400; i++) { const p = fwd[i], q = fwd[(i + 1) % 400]; area += p[0] * q[1] - q[0] * p[1]; }
    return { fwd, rev: pts(-1, 400), cw: area < 0, fineF: pts(1, 2000), fineR: pts(-1, 2000) };
  } finally {
    a.remove();
    f.remove();
  }
}

/** Similitudine (scala, rotazione, spostamento) che porta i punti `P` il più vicino possibile ai punti `Q` (stesso ordine) */
function similarity(P: [number, number][], Q: [number, number][]): (p: [number, number]) => [number, number] {
  const n = P.length;
  let px = 0, py = 0, qx = 0, qy = 0;
  for (let i = 0; i < n; i++) { px += P[i][0]; py += P[i][1]; qx += Q[i][0]; qy += Q[i][1]; }
  px /= n; py /= n; qx /= n; qy /= n;
  let a = 0, b = 0, nn = 0;
  for (let i = 0; i < n; i++) {
    const x = P[i][0] - px, y = P[i][1] - py, u = Q[i][0] - qx, v = Q[i][1] - qy;
    a += x * u + y * v;
    b += x * v - y * u;
    nn += x * x + y * y;
  }
  const s = Math.hypot(a, b) / Math.max(nn, 1e-9), c = (a / Math.hypot(a, b || 1e-9)) * s, sn = (b / Math.hypot(a, b || 1e-9)) * s;
  return (p) => { const x = p[0] - px, y = p[1] - py; return [c * x - sn * y + qx, sn * x + c * y + qy]; };
}

/** M1 · taratura (4/12/2026): il giro pulito del pilota (400 punti, uno per ogni 1/400 di giro, dalla velocità e
 *  dalla direzione dell'auto) si sovrappone al disegno di iRacing (2000 punti dal traguardo, in un verso).
 *  Per ogni punto del giro si cerca il punto del disegno più vicino andando sempre avanti: così ogni % del giro ha il
 *  suo posto vero sul disegno, anche dove il disegno non è proporzionale alla pista. Errore = distanza media in
 *  rapporto alla grandezza del disegno (sotto il 4% la taratura è buona). Si prova anche il giro specchiato, perché
 *  il segno della direzione di iRacing può essere opposto a quello del disegno. */
export function calibrate(lap: [number, number][], fine: [number, number][]): { points: [number, number][]; err: number } | null {
  const n = lap.length, M = fine.length;
  if (n < 50 || M < 200) return null;
  const xs = fine.map((p) => p[0]), ys = fine.map((p) => p[1]);
  const size = Math.hypot(Math.max(...xs) - Math.min(...xs), Math.max(...ys) - Math.min(...ys)) || 1;
  const at = (j: number) => fine[((j % M) + M) % M];
  let best: { points: [number, number][]; err: number } | null = null;
  for (const mirror of [1, -1]) {
    const src = lap.map((p): [number, number] => [p[0] * mirror, p[1]]);
    let j = src.map((_, k) => Math.round((k * M) / n));
    let T = similarity(src, j.map(at));
    for (let it = 0; it < 6; it++) {
      T = similarity(src, j.map(at));
      const nj: number[] = [];
      const step = Math.ceil(M / n);
      for (let k = 0; k < n; k++) {
        const q = T(src[k]);
        const [lo, hi] = k === 0 ? [-Math.round(M / 20), Math.round(M / 20)] : [nj[k - 1], nj[k - 1] + step * 5];
        let bj = lo, bd = Infinity;
        for (let x = lo; x <= hi; x++) { const p = at(x); const d = (p[0] - q[0]) ** 2 + (p[1] - q[1]) ** 2; if (d < bd) { bd = d; bj = x; } }
        nj.push(bj);
      }
      j = nj;
    }
    const span = j[n - 1] - j[0];
    if (span < M * 0.85 || span > M * 1.05) continue; // non ha fatto il giro intero: taratura sbagliata
    const err = src.reduce((acc, p, k) => { const q = T(p), t = at(j[k]); return acc + Math.hypot(q[0] - t[0], q[1] - t[1]); }, 0) / n / size;
    // levigatura dei passi (sempre in avanti)
    const W = 3;
    const js = j.map((_, k) => { let s = 0, c = 0; for (let d = -W; d <= W; d++) if (k + d >= 0 && k + d < n) { s += j[k + d]; c++; } return s / c; });
    const points = js.map((x): [number, number] => {
      const i = Math.floor(x), t = x - i, p = at(i), q = at(i + 1);
      return [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
    });
    if (!best || err < best.err) best = { points, err };
  }
  return best;
}

export function setMap(m: TrackMap | null) {
  svgDirs = null;
  dirTrack = null;
  if (m?.svg?.active) {
    svgDirs = svgToDirs(m.svg.active, m.svg.finish);
    if (svgDirs) {
      const known = KNOWN_CW[parseInt(m.key, 10)];
      let reversed: boolean | null | undefined = known != null ? svgDirs.cw !== known : m.svg.reversed;
      // M1/M2 · con il giro del pilota: taratura nei due versi; vince il verso che combacia meglio (se netto)
      if (m.lap && m.lap.length >= 50) {
        const cf = calibrate(m.lap, svgDirs.fineF), cr = calibrate(m.lap, svgDirs.fineR);
        const ok = (c: typeof cf) => !!c && c.err < 0.04;
        let rev: boolean | null = null;
        if (known != null) rev = svgDirs.cw !== known;
        else if (ok(cf) && (!cr || cf!.err * 1.5 < cr.err)) rev = false;
        else if (ok(cr) && (!cf || cr!.err * 1.5 < cf.err)) rev = true;
        const c = rev == null ? null : rev ? cr : cf;
        if (rev != null && ok(c)) {
          svgDirs.cal = { rev, points: c!.points };
          reversed = rev;
        }
      }
      const pts = svgDirs.cal && svgDirs.cal.rev === reversed ? svgDirs.cal.points : reversed ? svgDirs.rev : svgDirs.fwd;
      m = { ...m, points: pts, svg: { ...m.svg, reversed: reversed ?? null } };
    }
  }
  trackMap = m && m.points?.length > 10 ? m : null;
  mapVersion++;
}

/** Punti del disegno per un verso: tarati sul giro del pilota se la taratura è di quel verso */
const dirPoints = (rev: boolean) => (svgDirs?.cal && svgDirs.cal.rev === rev ? svgDirs.cal.points : rev ? svgDirs!.rev : svgDirs!.fwd);

// ——— Verso di percorrenza del disegno di iRacing: si capisce dalla tua auto ———
// Mentre guidi si segna quanto ha girato l'auto (Yaw) lungo un terzo di giro. Lo stesso andamento si calcola sul
// disegno nei due versi: vince il verso le cui curve somigliano di più, punto per punto e con la direzione
// (destra/sinistra). Il segno di iRacing si prova in tutti e due i modi, ma uguale per i due versi.
// Se la differenza non è netta si riprova nel tratto dopo. Si decide una volta e si salva per quella pista (0.35).
let dirTrack: { p0: number; last: number; lastPct: number; turn: number; samples: [number, number][] } | null = null;
const turning = (pts: [number, number][], from: number, span: number) => {
  const n = pts.length, i0 = Math.floor(from * n), steps = Math.max(2, Math.floor(span * n));
  let t = 0, prev: number | null = null;
  for (let k = 0; k < steps; k++) {
    const a = pts[(i0 + k) % n], b = pts[(i0 + k + 1) % n];
    const ang = Math.atan2(b[1] - a[1], b[0] - a[0]);
    if (prev != null) { let d = ang - prev; while (d > Math.PI) d -= 2 * Math.PI; while (d < -Math.PI) d += 2 * Math.PI; t += d; }
    prev = ang;
  }
  return t;
};
/** Sceglie il verso: andamento delle curve dell'auto (span, giro cumulato) contro il disegno. null = non è chiaro */
export function pickDirection(fwd: [number, number][], rev: [number, number][], p0: number, samples: [number, number][]): boolean | null {
  const span = samples[samples.length - 1][0];
  const carAt = (x: number) => {
    let k = 0;
    while (k < samples.length - 1 && samples[k + 1][0] < x) k++;
    const [s0, t0] = samples[k], [s1, t1] = samples[Math.min(k + 1, samples.length - 1)];
    return s1 > s0 ? t0 + ((x - s0) / (s1 - s0)) * (t1 - t0) : t0;
  };
  const J = 12;
  const car = Array.from({ length: J }, (_, j) => carAt((span * (j + 1)) / J));
  const prof = (pts: [number, number][]) => Array.from({ length: J }, (_, j) => turning(pts, p0, (span * (j + 1)) / J));
  const pf = prof(fwd), pr = prof(rev);
  const err = (p: number[], sign: number) => p.reduce((acc, v, j) => acc + (v - sign * car[j]) ** 2, 0);
  // il segno dello Yaw è uno solo per i due versi: si prende quello che spiega meglio la guida
  const sign = Math.min(err(pf, 1), err(pr, 1)) <= Math.min(err(pf, -1), err(pr, -1)) ? 1 : -1;
  const ef = err(pf, sign), er = err(pr, sign);
  if (ef < er * 0.4) return false;
  if (er < ef * 0.4) return true;
  return null;
}
function learnDirection(pct: number, yaw: number, onTrack: boolean, setting: string) {
  if (!trackMap?.svg || !svgDirs) return;
  // scelta a mano nelle impostazioni
  if (setting === "normale" || setting === "invertito") {
    const want = dirPoints(setting === "invertito");
    if (trackMap.points !== want) { trackMap = { ...trackMap, points: want }; mapVersion++; }
    return;
  }
  if (trackMap.svg.reversed != null) return;
  if (!onTrack) { dirTrack = null; return; }
  if (!dirTrack) { dirTrack = { p0: pct, last: yaw, lastPct: pct, turn: 0, samples: [[0, 0]] }; return; }
  let span = pct - dirTrack.p0;
  if (span < 0) span += 1;
  const back = pct < dirTrack.lastPct - 0.01 && !(dirTrack.lastPct > 0.9 && pct < 0.1);
  if (back || span > 0.6) { dirTrack = null; return; }
  let dy = yaw - dirTrack.last;
  while (dy > Math.PI) dy -= 2 * Math.PI;
  while (dy < -Math.PI) dy += 2 * Math.PI;
  dirTrack.turn += dy;
  dirTrack.last = yaw;
  dirTrack.lastPct = pct;
  if (span > dirTrack.samples[dirTrack.samples.length - 1][0]) dirTrack.samples.push([span, dirTrack.turn]);
  if (span < 0.33) return;
  const rev = pickDirection(svgDirs.fwd, svgDirs.rev, dirTrack.p0, dirTrack.samples);
  dirTrack = null;
  if (rev == null) return; // non è chiaro: si riprova dal punto in cui sei
  trackMap = { ...trackMap, points: dirPoints(rev), svg: { ...trackMap.svg, reversed: rev } };
  mapVersion++;
  onDirection?.(rev);
}
let onDirection: ((rev: boolean) => void) | null = null;
export function onMapDirection(cb: (rev: boolean) => void) {
  onDirection = cb;
}

/** Disegno di esempio (anteprima e «sposta» senza mappa) */
export function demoMap(): TrackMap {
  const points: [number, number][] = [];
  for (let k = 0; k < 400; k++) {
    const a = (k / 400) * Math.PI * 2;
    points.push([Math.cos(a) * 300 + Math.cos(a * 2) * 70, Math.sin(a) * 160 + Math.sin(a * 3) * 45]);
  }
  return { key: "demo", points };
}

export type MapInfo = {
  me: number; progress: number | null; pct: number; yaw: number; onTrack: boolean; zones?: [number, number][]; loss?: (number | null)[];
  /** M4–M6 (4/12/2026): tempo del giro in corso, lunghezza della pista, settori, gara, secondi persi con una sosta, tempo di riferimento del giro */
  lapCur?: number; trackLenM?: number | null; sectors?: number[]; race?: boolean; pitLoss?: number | null; refLap?: number | null;
  /** A8 (R0, 10/12/2026): vento, velocità in m/s e direzione come la dà iRacing (rad) */
  windVel?: number | null; windDir?: number | null;
};

/** Mappa. 4/12/2026 (richiesta di Gianluca, spunti da RaceLab): colori di classe, leader, chi ti precede e ti segue,
 *  auto ai box sbiadite, auto ferma o fuori pista in giallo (M3); dove rientri dopo il box (M4); settori (M5);
 *  pallini più piccoli sulle piste lunghe (M6); mini mappa che ti segue con lo zoom (M7). */
export function buildMappa(it: Item): { el: HTMLElement; update: (cars: Car[] | null, info: MapInfo) => void } {
  const o = (k: string) => opt(it, "mappa", k);
  const el = document.createElement("div");
  el.className = "panel mappa";
  const NS = "http://www.w3.org/2000/svg";
  const mk = <K extends keyof SVGElementTagNameMap>(tag: K, cls = "") => {
    const e = document.createElementNS(NS, tag);
    if (cls) e.setAttribute("class", cls);
    return e;
  };
  const svg = mk("svg");
  const edge = mk("path", "edge"); // R0: bordo della pista nello stile «nastro»
  const track = mk("path", "track");
  const finish = mk("line", "finish");
  const secG = mk("g", "secg"); // M5: tratti dei settori colorati
  const secLines = mk("g", "seclines");
  const lossG = mk("g", "lossg"); // D5: dove guadagni e perdi sul riferimento del Coach
  const numG = mk("g", "nums"); // numeri delle curve (gli stessi del Coach, del Delta e della modalità Scoperta)
  const rejoin = mk("g", "rejoin"); // M4: dove rientri dopo il box
  rejoin.innerHTML = `<circle r="7"></circle><text text-anchor="middle" dy="-10">BOX</text>`;
  const dotsG = mk("g");
  for (const e of [edge, track, secG, lossG]) e.setAttribute("vector-effect", "non-scaling-stroke");
  svg.append(edge, track, secG, lossG, secLines, finish, numG, rejoin, dotsG);
  const msg = document.createElement("div");
  msg.className = "msg";
  // A8 (R0): freccia del vento (dove soffia) e velocità, in basso a sinistra
  const wind = document.createElement("div");
  wind.className = "wind";
  wind.innerHTML = `<svg viewBox="0 0 24 24"><path d="M12 2 20 20 12 15 4 20Z"/></svg><b></b><small>km/h</small>`;
  const windArrow = wind.firstElementChild as SVGSVGElement;
  el.append(svg, msg, wind);
  // R0 (bozze approvate il 10/12/2026): stile «nastro» (pista larga) o «linea» sottile; mini mappa che gira con te
  const ribbon = o("style") === "nastro";
  const spin = o("view") === "ruota";
  if (ribbon) el.classList.add("nastro");
  if (spin) el.classList.add("ruota");
  let heading = NaN; // direzione della tua auto sullo schermo (gradi), levigata
  let drawnKey = "", lossKey = "", numKey = "", secKey = "";
  let tf: (p: [number, number]) => [number, number] = (p) => p;
  const W = 230;
  let H = 170;
  // M6: grandezza di pallini e pista (sulle piste lunghe più piccoli, se scelto «da soli»)
  let sz = 1;
  // M7: zoom della mini mappa (1 = pista intera)
  let zoom = 1;

  /** Il disegno: ruotato/specchiato come scelto, adattato alla larghezza dell'overlay */
  function draw(m: TrackMap) {
    const rot = (Number(o("rotate")) || 0) * (Math.PI / 180);
    const mirror = o("mirror") === "si" ? -1 : 1;
    const raw = (p: [number, number]): [number, number] => {
      const x = p[0] * mirror, y = -p[1]; // y verso l'alto nei dati, verso il basso sullo schermo
      return [x * Math.cos(rot) - y * Math.sin(rot), x * Math.sin(rot) + y * Math.cos(rot)];
    };
    const pts = m.points.map(raw);
    const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    const pad = 12;
    const k = (W - pad * 2) / Math.max(x1 - x0, 1);
    H = spin ? W : zoom > 1 ? 170 : Math.min(320, Math.max(90, (y1 - y0) * k + pad * 2));
    const ky = Math.min(k, (H - pad * 2) / Math.max(y1 - y0, 1));
    const ox = pad + ((W - pad * 2) - (x1 - x0) * ky) / 2, oy = pad + ((H - pad * 2) - (y1 - y0) * ky) / 2;
    tf = (p) => { const r = raw(p); return [ox + (r[0] - x0) * ky, oy + (r[1] - y0) * ky]; };
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
    svg.setAttribute("width", String(W));
    svg.setAttribute("height", String(Math.round(H)));
    track.setAttribute("d", pathOf(m, 0, m.points.length) + "Z");
    track.style.strokeWidth = String((ribbon ? 8 : 3) * sz);
    edge.setAttribute("d", ribbon ? pathOf(m, 0, m.points.length) + "Z" : "");
    edge.style.strokeWidth = String(10.5 * sz);
    secG.style.strokeWidth = String((ribbon ? 7 : 3) * sz);
    // linea del traguardo: perpendicolare alla pista nel punto 0
    const [ax, ay] = tf(m.points[0]), [bx, by] = tf(m.points[2]);
    const len = Math.hypot(bx - ax, by - ay) || 1, nx = (-(by - ay) / len) * 6 * sz / zoom, ny = ((bx - ax) / len) * 6 * sz / zoom;
    finish.setAttribute("x1", String(ax - nx)); finish.setAttribute("y1", String(ay - ny));
    finish.setAttribute("x2", String(ax + nx)); finish.setAttribute("y2", String(ay + ny));
    finish.style.display = o("finish") ? "" : "none";
    dotsG.innerHTML = "";
    lossKey = numKey = secKey = "";
  }
  const pathOf = (m: TrackMap, a: number, b: number) =>
    m.points.slice(a, b + 1).map((p, k) => { const [x, y] = tf(p); return `${k ? "L" : "M"}${x.toFixed(1)},${y.toFixed(1)}`; }).join("");

  const at = (m: TrackMap, pct: number): [number, number] => {
    const n = m.points.length, f = (((pct % 1) + 1) % 1) * n, i = Math.floor(f) % n, j = (i + 1) % n, t = f - Math.floor(f);
    return tf([m.points[i][0] + (m.points[j][0] - m.points[i][0]) * t, m.points[i][1] + (m.points[j][1] - m.points[i][1]) * t]);
  };
  const dots = new Map<number, SVGGElement>();
  // movimento fluido: per ogni auto ultima posizione nota (% del giro), quando, e velocità stimata (% al ms)
  const motion = new Map<number, { pct: number; t: number; v: number }>();
  // M3: da quando un'auto è ferma in pista
  const stopped = new Map<number, number>();
  let myId = -1, myPct = -1, myT = 0;
  let rejoinLaps: number | null = null; // M4: quanto indietro (in giri) rientreresti
  let windRel: number | null = null; // A8: da dove soffia il vento rispetto al muso (gradi)
  let curMap: TrackMap | null = null;
  const frame = () => {
    const m = curMap;
    if (m && el.isConnected) {
      const now = performance.now();
      // la tua posizione: dati a 60 Hz se sei in pista, altrimenti quella stimata dall'elenco delle auto
      const ms = motion.get(myId);
      const mine = myPct >= 0 && now - myT < 500 ? myPct : ms ? ms.pct + ms.v * Math.min(now - ms.t, 400) : -1;
      // R0: direzione della pista dove sei (per la mini mappa che gira e per la freccia del vento)
      if (mine >= 0) {
        const [ax, ay] = at(m, mine - 0.002), [bx, by] = at(m, mine + 0.004);
        const a = (Math.atan2(by - ay, bx - ax) * 180) / Math.PI;
        if (Number.isNaN(heading)) heading = a;
        else {
          let d = a - heading;
          while (d > 180) d -= 360;
          while (d < -180) d += 360;
          heading += d * 0.12;
        }
      }
      const turn = spin && zoom > 1 && !Number.isNaN(heading) ? -90 - heading : 0;
      svg.style.transform = turn ? `rotate(${turn.toFixed(1)}deg)` : "";
      const inv = (zoom > 1 ? ` scale(${(1 / zoom).toFixed(3)})` : "") + (turn ? ` rotate(${(-turn).toFixed(1)}deg)` : "");
      // A8: il vento rispetto al muso della tua auto (come nell'overlay Meteo), girato come la tua auto sulla mappa
      if (windRel != null && !Number.isNaN(heading)) {
        windArrow.style.transform = `rotate(${(heading + turn + windRel + 180).toFixed(0)}deg)`;
        windArrow.style.visibility = "";
      } else windArrow.style.visibility = "hidden";
      for (const [i, g] of dots) {
        let pct: number;
        if (i === myId && myPct >= 0 && now - myT < 500) pct = myPct; // la tua auto: dati a 60 Hz
        else {
          const s = motion.get(i);
          if (!s) continue;
          pct = s.pct + s.v * Math.min(now - s.t, 400); // stima fino a 0,4 s avanti
        }
        const [x, y] = at(m, pct);
        g.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)${inv}`;
      }
      // M4: segno del rientro dal box
      if (rejoinLaps != null && mine >= 0) {
        const [x, y] = at(m, mine - rejoinLaps);
        rejoin.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)${inv}`;
        rejoin.style.display = "";
      } else rejoin.style.display = "none";
      // M7: mini mappa centrata sulla tua auto
      if (zoom > 1 && mine >= 0) {
        const [x, y] = at(m, mine);
        const w = W / zoom, h = H / zoom;
        svg.setAttribute("viewBox", `${(x - w / 2).toFixed(1)} ${(y - h / 2).toFixed(1)} ${w.toFixed(1)} ${h.toFixed(1)}`);
      }
    }
    if (el.isConnected) requestAnimationFrame(frame); // si ferma quando l'overlay viene ridisegnato
  };
  requestAnimationFrame(frame);

  // M5: tempi dei settori del tuo giro (verde = tuo migliore, giallo = più lento)
  let sIdx = -1, sT0 = 0, prevPct = 0, prevCur = 0;
  let bestSec: (number | null)[] = [];
  let secState: ("g" | "y" | null)[] = [];
  const sectorStep = (info: MapInfo) => {
    const starts = info.sectors ?? [];
    if (starts.length < 2 || info.lapCur == null) return;
    if (secState.length !== starts.length) { secState = Array(starts.length).fill(null); bestSec = Array(starts.length).fill(null); sIdx = -1; }
    const wrapped = info.pct < prevPct - 0.5;
    let k = 0;
    for (let j = 0; j < starts.length; j++) if (info.pct >= starts[j]) k = j;
    if (sIdx >= 0 && (k !== sIdx || wrapped)) {
      const t = (wrapped ? prevCur : info.lapCur) - sT0;
      if (t > 1 && info.onTrack) {
        const pb = bestSec[sIdx] == null || t < bestSec[sIdx]! - 0.0005;
        if (pb) bestSec[sIdx] = t;
        secState[sIdx] = pb ? "g" : "y";
      }
    }
    if (sIdx < 0 || k !== sIdx || wrapped) { sIdx = k; sT0 = info.lapCur; }
    prevPct = info.pct;
    prevCur = info.lapCur;
  };

  return {
    el,
    update(cars, info) {
      learnDirection(info.pct, info.yaw, info.onTrack, String(o("direction")));
      const m = trackMap;
      svg.style.display = m ? "" : "none";
      msg.style.display = m ? "none" : "";
      if (!m) {
        msg.textContent = info.progress != null
          ? `Sto disegnando la pista: ${Math.round(info.progress * 100)}% del giro. Resta in pista fino al traguardo.`
          : "La mappa si disegna da sola al tuo primo giro pulito (anche in prova): esci dai box e fai un giro completo.";
        return;
      }
      // M6/M7: grandezza e zoom; se cambiano si ridisegna
      const sizeOpt = String(o("size"));
      const L = info.trackLenM ?? 0;
      sz = sizeOpt === "small" ? 0.7 : sizeOpt === "big" ? 1.3 : sizeOpt === "normal" ? 1 : L > 10000 ? 0.65 : L > 6500 ? 0.85 : 1;
      zoom = o("view") === "segue" || spin ? Number(o("zoom")) || 3 : 1;
      const dk = `${m.key}#${mapVersion}#${sz}#${zoom}`;
      if (dk !== drawnKey) {
        drawnKey = dk;
        dots.clear();
        motion.clear();
        draw(m);
      }
      const n = m.points.length;
      // D5: tratti colorati (si ridisegnano solo quando cambiano)
      const lk = o("loss") && info.zones && info.loss ? JSON.stringify([drawnKey, info.zones, info.loss]) : "";
      if (lk !== lossKey) {
        lossKey = lk;
        lossG.innerHTML = "";
        if (lk && info.zones && info.loss) {
          info.zones.forEach(([s, e], i) => {
            const l = info.loss![i];
            if (l == null) return;
            const path = mk("path", l < 0 ? "gain" : "lose");
            path.setAttribute("d", pathOf(m, Math.floor(s * n), Math.min(n - 1, Math.ceil(e * n))));
            path.setAttribute("vector-effect", "non-scaling-stroke");
            lossG.append(path);
          });
        }
      }
      // M5: settori (linee e colori del tuo ultimo giro)
      sectorStep(info);
      const starts = info.sectors ?? [];
      const sk = o("sectors") && starts.length > 1 ? JSON.stringify([drawnKey, starts, secState]) : "";
      if (sk !== secKey) {
        secKey = sk;
        secG.innerHTML = "";
        secLines.innerHTML = "";
        if (sk) {
          starts.forEach((s, i) => {
            const e = i + 1 < starts.length ? starts[i + 1] : 1;
            const st = secState[i];
            if (st) {
              const path = mk("path", st === "g" ? "sec-g" : "sec-y");
              path.setAttribute("d", pathOf(m, Math.floor(s * n), Math.min(n - 1, Math.ceil(e * n))));
              path.setAttribute("vector-effect", "non-scaling-stroke");
              secG.append(path);
            }
            if (i === 0) return; // il primo settore parte dal traguardo
            const k = Math.floor(s * n) % n;
            const [x, y] = tf(m.points[k]), [x2, y2] = tf(m.points[(k + 2) % n]);
            const len = Math.hypot(x2 - x, y2 - y) || 1, nx = (-(y2 - y) / len) * 5 * sz / zoom, ny = ((x2 - x) / len) * 5 * sz / zoom;
            const line = mk("line");
            line.setAttribute("x1", String(x - nx)); line.setAttribute("y1", String(y - ny));
            line.setAttribute("x2", String(x + nx)); line.setAttribute("y2", String(y + ny));
            secLines.append(line);
          });
        }
      }
      // numeri delle curve, accanto alla pista dal lato interno
      const nk = o("corners") && info.zones?.length ? JSON.stringify([drawnKey, info.zones]) : "";
      if (nk !== numKey) {
        numKey = nk;
        numG.innerHTML = "";
        if (nk && info.zones) {
          const all = m.points.map((p) => tf(p));
          const cx = all.reduce((a, p) => a + p[0], 0) / n, cy = all.reduce((a, p) => a + p[1], 0) / n;
          const off = (11 * sz) / zoom;
          info.zones.forEach(([s, e], i) => {
            const k = Math.min(n - 1, Math.floor(((s + e) / 2) * n));
            const [x, y] = all[k], [x2, y2] = all[(k + 2) % n];
            let nx = -(y2 - y), ny = x2 - x;
            const len = Math.hypot(nx, ny) || 1;
            nx /= len;
            ny /= len;
            // verso l'interno del disegno: così i numeri non escono dal riquadro
            if ((x + nx - cx) ** 2 + (y + ny - cy) ** 2 > (x - cx) ** 2 + (y - cy) ** 2) { nx = -nx; ny = -ny; }
            const t = mk("text");
            t.setAttribute("x", (x + nx * off).toFixed(1));
            t.setAttribute("y", (y + ny * off + (3 * sz) / zoom).toFixed(1));
            t.textContent = String(i + 1);
            t.style.fontSize = `${(9 * sz) / zoom}px`;
            numG.append(t);
          });
        }
      }
      curMap = m;
      myId = info.me;
      if (info.onTrack) {
        myPct = info.pct;
        myT = performance.now();
      }
      // M4: rientro dal box, in giri dietro di te (solo in gara, con il tempo di riferimento del giro)
      rejoinLaps = o("rejoin") && info.race && info.pitLoss && info.refLap && info.refLap > 20 ? info.pitLoss / info.refLap : null;
      // A8: vento
      const showWind = !!o("wind") && info.windVel != null;
      wind.style.display = showWind ? "" : "none";
      if (showWind) {
        (wind.querySelector("b") as HTMLElement).textContent = String(Math.round(info.windVel! * 3.6));
        windRel = info.onTrack && info.windDir != null ? ((info.windDir - info.yaw) * 180) / Math.PI * (o("mirror") === "si" ? -1 : 1) : null;
      } else windRel = null;
      if (!cars) return;
      // nuove posizioni: velocità stimata dalla differenza con la precedente (gestendo il passaggio sul traguardo)
      const now = performance.now();
      for (const c of cars) {
        const prev = motion.get(c.i);
        if (!prev) {
          motion.set(c.i, { pct: c.pct, t: now, v: 0 });
          continue;
        }
        let d = c.pct - prev.pct;
        if (d < -0.5) d += 1;
        const dt = now - prev.t;
        const v = d >= 0 && d < 0.05 && dt > 0 ? prev.v * 0.5 + (d / dt) * 0.5 : 0;
        motion.set(c.i, { pct: c.pct, t: now, v });
        // M3: ferma in pista (sotto un decimo del passo di un giro da 2 minuti) da più di un secondo e mezzo
        const still = c.surf === 3 && !c.pit && v < 1 / 120000 / 10;
        if (!still) stopped.delete(c.i);
        else if (!stopped.has(c.i)) stopped.set(c.i, now);
      }
      const me = cars.find((c) => c.i === info.me);
      const myProg = me ? progOf(me) : 0;
      const myClass = drivers.get(info.me)?.classId;
      const multi = new Set([...drivers.values()].map((d) => d.classId)).size > 1;
      const seen = new Set<number>();
      // la tua auto per ultima, così resta sopra le altre
      const list = cars
        .filter((c) => c.surf !== -1 && c.lap >= 0 && (o("cars") !== "mine" || drivers.get(c.i)?.classId === myClass))
        .sort((a, b) => (a.i === info.me ? 1 : 0) - (b.i === info.me ? 1 : 0));
      const r = 7 * sz;
      for (const c of list) {
        seen.add(c.i);
        const d = drivers.get(c.i);
        let g = dots.get(c.i);
        if (!g) {
          g = mk("g") as SVGGElement;
          g.innerHTML = `<circle></circle><text text-anchor="middle"></text>`;
          dots.set(c.i, g);
        }
        dotsG.append(g); // l'ordine decide chi sta sopra
        const isMe = c.i === info.me;
        const sameClass = d?.classId === myClass;
        const lapped = me && !isMe && myProg - progOf(c) > 0.5;
        const cls = ["car"];
        if (isMe) cls.push("me");
        else if (d?.rare) cls.push("rare");
        else if (lapped && !(multi && o("classColor"))) cls.push("lapped");
        if (!isMe && o("leader") && c.cpos === 1 && (sameClass || multi)) cls.push("leader");
        if (!isMe && o("near") && info.race && me && me.cpos > 0 && sameClass) {
          if (c.cpos === me.cpos - 1) cls.push("ahead");
          else if (c.cpos === me.cpos + 1) cls.push("behind");
        }
        if (!isMe && o("pitFade") && (c.pit || c.surf === 1 || c.surf === 2)) cls.push("inpit");
        if (!isMe && o("warn") && !c.pit && (c.surf === 0 || now - (stopped.get(c.i) ?? now) > 1500)) cls.push("warn");
        g.setAttribute("class", cls.join(" "));
        const circle = g.firstElementChild as SVGCircleElement;
        circle.setAttribute("r", String(isMe ? r * 1.3 : r));
        circle.style.fill = !isMe && !d?.rare && multi && o("classColor") && d?.classColor ? d.classColor : "";
        const text = g.lastElementChild as SVGTextElement;
        text.setAttribute("dy", String(3 * sz));
        text.style.fontSize = `${(isMe ? 9 : 8) * sz}px`;
        text.textContent = o("label") === "num" ? d?.number ?? "" : String(shownPos(cars, c, !!info.race) || "");
      }
      for (const [i, g] of dots) if (!seen.has(i)) { g.remove(); dots.delete(i); stopped.delete(i); }
    },
  };
}
