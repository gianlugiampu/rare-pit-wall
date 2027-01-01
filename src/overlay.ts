// P8 · Pagina di un overlay (una per finestra). Riceve i dati da Rare Pit Wall 60 volte al secondo e li disegna.
// Aperta in un browser normale (anteprima per lo sviluppo) usa dati finti: overlay.html?id=delta&edit=1

import "flag-icons/css/flag-icons.min.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { DEFS, item, opt, type Config, type Item } from "./overlay-defs";
import { clock, FLAGS, followed, fuelPer, lapsToGo, type Spot } from "./overlay-calc";
import { buildClassifica, buildMappa, buildRelative, demoCars, demoDrivers, buildLinea, demoMap, driverOf, onMapDirection, setDrivers, setMap, setNicks, type Car, type CarView, type Drivers, type TrackMap } from "./overlay-cars";

type Fast = {
  connected: boolean; onTrack: boolean; throttle: number; brake: number; clutch: number; steer: number; steerMax: number;
  gear: number; speedKmh: number; rpm: number; lapPct: number; lapCur: number;
  deltaBest: number | null; deltaSession: number | null; deltaLast: number | null; carLr: number; yaw: number;
  deltaMate?: number | null; mateLap?: number | null; mateName?: string | null; deltaAlltime?: number | null; alltimeLap?: number | null;
  deltaClean?: number | null; cleanLap?: number | null;
  coach?: CoachView | null;
  night?: boolean;
  /** B1: ABS in azione, auto in garage */
  abs?: boolean; inGarage?: boolean;
  /** B2: forza G laterale e longitudinale */
  latG?: number; longG?: number;
  /** R4: giri del motore per le luci di cambiata */
  slFirst?: number; slShift?: number; slBlink?: number;
  /** B3: auto nella corsia box */
  onPitRoad?: boolean;
};
type PitPass = { entry: number; lane: number; stop: number; exit: number; brakeM: number | null };
type Slow = {
  session: string; lap: number; lapsRemain: number | null; timeRemain: number | null;
  lastLap: number | null; bestLap: number | null; sessionBest: number | null;
  fuel: number; fuelMax: number | null; fuelAvg: number | null; fuelLast: number | null;
  /** B1: consumo dei giri senza safety car (fino a 20) */
  fuelHist?: number[];
  incidents: number; incLimit: number | null; brakeBias?: number | null; trackTemp: number | null; airTemp: number | null; flags: number;
  wetness?: number; declaredWet?: boolean; precip?: number | null; skies?: number; windVel?: number | null; windDir?: number | null; humidity?: number | null; sectors: number[]; trackLenM?: number | null;
  trackUsage?: string;
  sessionState: number; lapsTotal: number | null; me: number; driversRev: number; mapRev: number; mapProgress: number | null;
  /** M4: secondi persi con una sosta */
  pitLoss?: number | null;
  /** C5: ultima sosta divisa in tre e il tuo meglio della sessione (secondi) */
  pitReport?: { pass: PitPass; best: PitPass | null; at: number } | null;
  /** B3: piazzola, limite in corsia box, gomme (LF, RF, LR, RR × esterno/centro/interno) */
  pitStallPct?: number | null; pitLimitKmh?: number | null; tyreTemp?: number[][]; tyreWear?: number[][];
  /** R5: valori di iRacing per «Dato a scelta» */
  data?: Record<string, number>;
  /** modalità spotter (22/12/2026) */
  spot?: Spot | null;
};
type Frame = { fast: Fast; slow?: Slow; cars?: Car[] };
type View = { el: HTMLElement; update: (f: Fast, s: Slow | null, cars?: Car[] | null) => void };

const IN_APP = "__TAURI_INTERNALS__" in window;
const $zoom = document.getElementById("zoom") as HTMLElement;

// ——— Formati ———
const dash = "–";
const n1 = (x: number) => x.toFixed(1);
function lapTime(s: number | null | undefined, dec = 2): string {
  if (s == null || !(s > 0)) return dash;
  const m = Math.floor(s / 60);
  const r = s - m * 60;
  const sec = r.toFixed(dec).padStart(dec ? 3 + dec : 2, "0");
  return m ? `${m}:${sec}` : sec;
}
const fmtDelta = (d: number) => `${d > 0 ? "+" : d < 0 ? "-" : ""}${Math.abs(d).toFixed(2)}`;
function span(html: string, cls = ""): HTMLSpanElement {
  const e = document.createElement("span");
  if (cls) e.className = cls;
  e.innerHTML = html;
  return e;
}
const tone = (d: number | null) => (d == null ? "muted" : d < 0 ? "pb" : d > 0 ? "bad" : "");

// Delta, tempo di riferimento e nota dallo stesso giro (usato dal Delta e dalla barra del delta)
function computeDelta(r: string, f: Fast, sl: Slow | null): { d: number | null; refT: number | null; note: string } {
  const hasClean = f.deltaClean != null && f.cleanLap != null;
  let d: number | null = null;
  let refT: number | null = null;
  let note = "";
  if (r === "best") {
    // il tuo giro pulito più veloce della sessione (senza uscite né box), come record e sito
    if (hasClean) {
      d = f.deltaClean!;
      refT = f.cleanLap!;
    } else {
      d = f.deltaSession;
      refT = sl?.bestLap ?? null;
      note = " · ancora nessun giro pulito (dato di iRacing)";
    }
  } else if (r === "session") {
    // il giro più veloce di tutte le auto: il tuo giro pulito più il distacco dal più veloce, distribuito lungo il giro
    const sb = sl?.sessionBest ?? null;
    if (hasClean && sb) {
      d = f.deltaClean! + (f.cleanLap! - sb) * Math.min(1, Math.max(0, f.lapPct));
      refT = sb;
    } else {
      d = f.deltaSession;
      refT = sl?.bestLap ?? null;
      note = " · ancora nessun tuo giro pulito: tuo migliore (iRacing)";
    }
  } else if (r === "last") {
    d = f.deltaLast;
    refT = sl?.lastLap ?? null;
  } else if (r === "mate") {
    d = f.deltaMate ?? null;
    refT = f.mateLap ?? null;
  } else {
    d = f.deltaAlltime ?? null;
    refT = f.alltimeLap ?? null;
  }
  return { d, refT, note };
}

// ——— Delta ———
/** B1 (8/12/2026): al traguardo il giro appena fatto resta 5 secondi (Delta e Tempi) */
class LapHold {
  private prev = -1;
  private until = 0;
  private lastAt: number | null = null;
  private frozen: number | null = null;
  /** `live`: valore del giro in corso (delta o stimato), congelato all'attraversamento del traguardo */
  step(f: Fast, s: Slow | null, live: number | null): { on: boolean; value: number | null; lap: number | null } {
    const now = Date.now();
    if (this.prev >= 0 && f.lapPct < this.prev - 0.5 && f.onTrack) {
      this.until = now + 5000;
      this.lastAt = s?.lastLap ?? null;
    } else if (now >= this.until) this.frozen = live;
    this.prev = f.lapPct;
    const on = now < this.until;
    // il tempo ufficiale del giro arriva da iRacing con un attimo di ritardo
    const lap = on && s?.lastLap != null && s.lastLap !== this.lastAt ? s.lastLap : null;
    return { on, value: this.frozen, lap };
  }
}

function buildDelta(it: Item): View {
  const o = (k: string) => opt(it, "delta", k);
  const el = document.createElement("div");
  // Delta leggero (2/12/2026): di base senza sfondo, solo barra e numero
  el.className = `panel delta tab${o("bg") ? "" : " bare"}`;
  const top = document.createElement("div");
  top.className = "top";
  const est = span(`Stimato <b>${dash}</b>`, "muted");
  const big = span(dash, "big d");
  const refName = { best: "Migliore", session: "Sessione", last: "Ultimo", mate: "Compagno", alltime: "Di sempre" }[String(o("reference"))] ?? "Migliore";
  // scritta in alto: quale delta stai guardando
  const TITLE: Record<string, string> = { best: "Tuo migliore pulito della sessione", session: "Migliore della sessione (tutti)", last: "Tuo ultimo giro", mate: "Compagno più veloce", alltime: "Tuo migliore di sempre" };
  const title = document.createElement("div");
  title.className = "dl-title";
  if (o("title")) el.append(title);
  const ref = span(`${refName} <b class="best">${dash}</b>`, "muted");
  if (o("estimate")) top.append(est); else top.append(span(""));
  top.append(big);
  if (o("ref")) top.append(ref); else top.append(span(""));
  el.append(top);
  const bar = document.createElement("div");
  bar.className = "bar";
  bar.innerHTML = "<i></i><em></em>";
  if (o("bar")) el.append(bar);
  const bottom = document.createElement("div");
  bottom.className = "bottom";
  const cur = span(`Giro <b>${dash}</b>`, "muted");
  const last = span(`Ultimo <b>${dash}</b>`, "muted");
  const sec = span(`S1 <b>${dash}</b>`, "muted");
  if (o("current")) bottom.append(cur);
  if (o("last")) bottom.append(last);
  if (o("sector")) bottom.append(sec);
  if (bottom.childElementCount) el.append(bottom);
  else el.classList.add("only-big");
  // settori del giro: verde = tuo miglior settore, giallo = più lento (con quanto)
  const secRow = document.createElement("div");
  secRow.className = "secs";
  if (o("sectors")) el.append(secRow);
  // curve del Coach, solo colori (bozza approvata il 26/11/2026): verde guadagni, rosso perdi, viola la migliore
  const cvRow = document.createElement("div");
  cvRow.className = "cvs";
  if (o("curves")) el.append(cvRow);
  const hold = new LapHold();
  let sector = -1, sectorStart = 0;
  let sIdx = -1, sT0 = 0, prevPct = 0, prevCur = 0, nSec = 0;
  let bestSec: (number | null)[] = [];
  let lastSec: (number | null)[] = [];
  const drawSecs = (cur: number) => {
    secRow.innerHTML = Array.from({ length: nSec }, (_, k) => {
      const t = lastSec[k], b = bestSec[k];
      const cls = `${t == null ? "" : b != null && t <= b + 0.0005 ? "s-pb" : "s-slow"}${k === cur ? " s-now" : ""}`;
      const txt = t == null ? `S${k + 1}` : b != null && t > b + 0.0005 ? `+${(t - b).toFixed(2).replace(".", ",")}` : t.toFixed(1).replace(".", ",");
      return `<span class="${cls}">${txt}</span>`;
    }).join("");
  };
  return {
    el,
    update(f, s) {
      // riserva: con «compagno» ma senza un suo tempo su questa pista e auto, il tuo giro migliore
      const r0 = String(o("reference"));
      // riserva: senza tempo del compagno o senza il tuo migliore di sempre sul sito, il tuo migliore della sessione
      const r = (r0 === "mate" && f.deltaMate == null) || (r0 === "alltime" && f.deltaAlltime == null) ? "best" : r0;
      // Delta, tempo di riferimento e stimato vengono sempre dallo stesso giro (problema segnalato da Gianluca
      // l'1/12/2026: il delta di iRacing usava un giro, lo stimato un altro, e i giri con uscite contavano)
      const { d, refT, note } = computeDelta(r, f, s ?? lastSlow);
      ref.firstChild!.textContent = r === "mate" && f.mateName ? `${f.mateName} ` : r !== r0 ? "Migliore " : `${refName} `;
      const tt = `DELTA · ${TITLE[r] ?? TITLE.best}${note}${r === "mate" && f.mateName ? ` (${f.mateName})` : ""}${r !== r0 ? ` · ${r0 === "mate" ? "nessun tempo del compagno" : "nessun tuo tempo sul sito"}` : ""}`;
      if (title.textContent !== tt) title.textContent = tt;
      const hd = hold.step(f, s ?? lastSlow, d);
      const dd = o("hold") && hd.on ? hd.value : d;
      big.textContent = dd == null ? dash : fmtDelta(dd);
      big.className = `big d ${tone(dd)}${o("hold") && hd.on ? " held" : ""}`;
      const fill = bar.firstElementChild as HTMLElement;
      const w = d == null ? 0 : Math.min(Math.abs(d) / 2, 1) * 50;
      fill.style.width = `${w}%`;
      fill.style.left = d != null && d < 0 ? `${50 - w}%` : "50%";
      fill.style.background = d != null && d < 0 ? "var(--lap-pb)" : "var(--lap-invalid)";
      if (s) {
        const refTime = refT;
        (ref.lastElementChild as HTMLElement).textContent = lapTime(refTime);
        const held = o("hold") && hd.on;
        est.firstChild!.textContent = held ? "Giro " : "Stimato ";
        (est.lastElementChild as HTMLElement).textContent = held ? lapTime(hd.lap ?? (refTime && hd.value != null ? refTime + hd.value : null)) : refTime && d != null ? lapTime(refTime + d) : dash;
        (last.lastElementChild as HTMLElement).textContent = lapTime(s.lastLap);
      }
      (cur.lastElementChild as HTMLElement).textContent = lapTime(f.lapCur, 1);
      // delta del settore: quanto hai guadagnato o perso dall'inizio del settore in cui sei
      const starts = s?.sectors?.length ? s.sectors : lastSlow?.sectors ?? [];
      if (starts.length && d != null) {
        let i = 0;
        for (let k = 0; k < starts.length; k++) if (f.lapPct >= starts[k]) i = k;
        if (i !== sector) {
          sector = i;
          sectorStart = d;
        }
        const sd = d - sectorStart;
        sec.firstChild!.textContent = `S${i + 1} `;
        const b = sec.lastElementChild as HTMLElement;
        b.textContent = fmtDelta(sd);
        b.className = tone(sd);
      }
      if (o("curves")) {
        const c = coachOf(f);
        cvRow.hidden = !c || !c.loss.length;
        if (c && c.loss.length) {
          const best = Math.min(...c.loss.filter((x): x is number => x != null));
          const html = c.loss.map((l, i) => `<span class="${l == null ? "n" : l === best && l < 0 ? "p" : l < 0 ? "g" : "r"}${i === c.cur ? " now" : ""}"></span>`).join("");
          if (html !== cvRow.dataset.html) {
            cvRow.dataset.html = html;
            cvRow.innerHTML = html;
          }
        }
      }
      // tempi dei settori: si chiude un settore quando si passa all'inizio del successivo (o al traguardo)
      if (o("sectors") && starts.length) {
        if (nSec !== starts.length) {
          nSec = starts.length;
          bestSec = Array(nSec).fill(null);
          lastSec = Array(nSec).fill(null);
        }
        const wrapped = f.lapPct < prevPct - 0.5;
        let k = 0;
        for (let j = 0; j < starts.length; j++) if (f.lapPct >= starts[j]) k = j;
        if (sIdx >= 0 && (k !== sIdx || wrapped)) {
          const end = wrapped ? prevCur : f.lapCur;
          const t = end - sT0;
          if (t > 1 && f.onTrack !== false) {
            lastSec[sIdx] = t;
            if (bestSec[sIdx] == null || t < bestSec[sIdx]!) bestSec[sIdx] = t;
          }
          sT0 = wrapped ? 0 : f.lapCur;
        }
        if (sIdx < 0) sT0 = f.lapCur;
        sIdx = k;
        prevPct = f.lapPct;
        prevCur = f.lapCur;
        drawSecs(k);
      }
    },
  };
}

// ——— Sessione ———
function buildSessione(it: Item): View {
  const o = (k: string) => opt(it, "sessione", k);
  const el = document.createElement("div");
  el.className = "panel sessione tab";
  const parts: Record<string, HTMLSpanElement> = {
    end: span(`<span class="muted">Fine</span> <b>${dash}</b>`),
    incidents: span(`<span class="muted">Inc</span> <b>${dash}</b>`),
    bias: span(`<span class="muted">Freni</span> <b>${dash}</b>`),
    track: span(`<span class="muted">Pista</span> <b>${dash}</b>`),
    air: span(`<span class="muted">Aria</span> <b>${dash}</b>`),
    clock: span(`<b>${dash}</b>`),
  };
  for (const k of ["end", "incidents", "bias", "track", "air", "clock"]) if (o(k)) el.append(parts[k]);
  const flag = span("", "flag");
  flag.style.marginLeft = "auto";
  flag.hidden = true;
  if (o("flag")) el.append(flag);
  const set = (k: string, v: string) => ((parts[k].lastElementChild as HTMLElement).textContent = v);
  return {
    el,
    update(f, s) {
      const now = new Date();
      set("clock", `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`);
      if (!s) return;
      set("end", s.lapsRemain != null ? (s.lapsRemain <= 1 ? "ultimo giro" : `${s.lapsRemain} giri`) : s.timeRemain != null ? clock(s.timeRemain) : dash);
      set("incidents", f.connected && (!followed(s) || followed(s)!.live) ? `${s.incidents}x${s.incLimit ? `/${s.incLimit}` : ""}` : dash);
      set("bias", s.brakeBias != null ? `${s.brakeBias.toFixed(1).replace(".", ",")}%` : dash);
      set("track", s.trackTemp != null ? `${Math.round(s.trackTemp)}°` : dash);
      set("air", s.airTemp != null ? `${Math.round(s.airTemp)}°` : dash);
      const fl = FLAGS.find(([bits]) => s.flags & bits);
      flag.hidden = !fl;
      if (fl) {
        flag.textContent = fl[1];
        flag.style.background = fl[2];
        flag.style.color = fl[3];
      }
    },
  };
}

// ——— Benzina ———
function buildBenzina(it: Item): View {
  const o = (k: string) => opt(it, "benzina", k);
  const el = document.createElement("div");
  el.className = "panel benzina tab";
  const rows: Record<string, HTMLElement> = {};
  // P10 · Benzina v2 (bozza v3 approvata il 25/11/2026): intestazione, soste, finestra box, risparmio, avanzo
  const head = document.createElement("div");
  head.className = "fz-hd";
  head.innerHTML = `<span class="d">BENZINA</span><span></span>`;
  if (o("head")) el.append(head);
  const labels: [string, string][] = [
    ["fuel", "Benzina"], ["laps", "Giri rimasti"], ["avg", "Media giro"], ["lastLap", "Ultimo giro"], ["add", "Da mettere"], ["target", "Per arrivare"], ["stops", "Soste"],
  ];
  for (const [k, l] of labels) {
    if (!o(k)) continue;
    const r = document.createElement("div");
    r.className = "kv";
    r.innerHTML = `<span>${l}</span><span>${dash}</span>`;
    rows[k] = r;
    el.append(r);
  }
  // finestra box: giri buoni per l'unica sosta, con la barra della gara
  const win = document.createElement("div");
  win.className = "fz-plan";
  win.innerHTML = `<span class="muted">Finestra box</span> <b class="fz-r"></b><div class="fz-win"><i></i><em></em></div>`;
  win.hidden = true;
  if (o("window")) el.append(win);
  const save = document.createElement("div");
  save.className = "fz-plan";
  save.hidden = true;
  if (o("save")) el.append(save);
  const left = document.createElement("div");
  left.className = "fz-plan";
  left.hidden = true;
  if (o("left")) el.append(left);
  const tank = document.createElement("div");
  tank.className = "tank";
  tank.innerHTML = "<i></i>";
  if (o("bar")) el.append(tank);
  // modalità spotter: benzina del compagno, se il suo PC la manda
  const none = document.createElement("div");
  none.className = "sp-none";
  none.hidden = true;
  el.append(none);
  const set = (k: string, v: string, cls = "") => {
    const e = rows[k]?.lastElementChild as HTMLElement | undefined;
    if (!e) return;
    e.textContent = v;
    e.className = cls;
  };
  return {
    el,
    update(f, s) {
      if (!s) return;
      const mate = followed(s);
      const missing = !!mate && !mate.live;
      none.hidden = !missing;
      el.classList.toggle("no-live", missing);
      if (missing) {
        none.textContent = `Benzina di ${mate!.name} non disponibile: serve Rare Pit Wall con il pit wall dal vivo acceso sul suo PC.`;
        (head.lastElementChild as HTMLElement).textContent = mate!.name;
        win.hidden = save.hidden = left.hidden = true;
        return;
      }
      const per = fuelPer(s, String(o("avgMode")));
      const laps = per ? s.fuel / per : null;
      const togo = lapsToGo(s, f);
      const short = laps != null && togo != null && laps < togo;
      const lapsTone = laps == null ? "" : laps < 2 ? "bad" : short ? "slow" : "pb";
      set("fuel", f.connected ? `${n1(s.fuel)} L` : dash);
      set("laps", laps != null ? n1(laps) : dash, lapsTone);
      set("avg", per ? `${per.toFixed(2)} L` : dash);
      set("lastLap", s.fuelLast ? `${s.fuelLast.toFixed(2)} L` : dash);
      if (per && togo != null) {
        const need = (togo + 0.3) * per - s.fuel;
        if (need > 0) set("add", `+${n1(Math.ceil(need * 10) / 10)} L`, "slow");
        else set("add", "basta", "pb");
        set("target", togo > 0.2 ? `${(s.fuel / togo).toFixed(2)} L` : dash, short ? "slow" : "");
      } else {
        set("add", dash);
        set("target", dash);
      }
      // intestazione: gara a giri o a tempo e giro in corso
      (head.lastElementChild as HTMLElement).textContent = s.session === "Race" ? `${s.lapsTotal ? `gara ${s.lapsTotal} giri` : "gara a tempo"} · giro ${s.lap}` : `giro ${s.lap}`;
      // soste, finestra box, risparmio, avanzo
      let stops: number | null = null;
      win.hidden = save.hidden = left.hidden = true;
      if (per && togo != null && togo > 0.2) {
        const need = (togo + 0.3) * per - s.fuel;
        const tankL = s.fuelMax ?? 0;
        stops = need <= 0 ? 0 : tankL > 0 ? Math.ceil(need / tankL) : null;
        const endLap = s.lap + togo;
        if (need <= 0) {
          left.hidden = false;
          left.innerHTML = `<span class="muted">All'arrivo restano</span> <b class="fz-r pb">${n1(s.fuel - togo * per)} L</b>`;
        } else {
          // per non fermarti: consumo a giro che basta, se il risparmio è possibile (fino al 25%)
          const target = s.fuel / (togo + 0.3);
          const pct = (target / per - 1) * 100;
          if (pct > -25) {
            save.hidden = false;
            save.innerHTML = `<span class="muted">Per non fermarti</span> <b class="fz-r"><span>${target.toFixed(2)} L</span> <span class="slow">(${Math.round(pct)}%)</span></b>`;
          }
          if (stops === 1 && tankL > 0) {
            const last = Math.floor(s.lap + s.fuel / per - 0.3); // ultimo giro prima di restare a secco
            const first = Math.max(s.lap, Math.ceil(endLap - (tankL / per - 0.3))); // da qui un pieno basta fino alla fine
            if (first <= last) {
              win.hidden = false;
              (win.querySelector(".fz-r") as HTMLElement).textContent = `giro ${first} – ${last}`;
              const pos = (x: number) => `${Math.max(0, Math.min(100, (x / endLap) * 100))}%`;
              const bar = win.querySelector(".fz-win i") as HTMLElement;
              bar.style.left = pos(first);
              bar.style.width = `calc(${pos(last + 1)} - ${pos(first)})`;
              (win.querySelector(".fz-win em") as HTMLElement).style.left = pos(s.lap + f.lapPct);
            }
          }
        }
      }
      set("stops", stops == null ? dash : String(stops), stops ? "slow" : "pb");
      const fill = tank.firstElementChild as HTMLElement;
      fill.style.width = s.fuelMax ? `${Math.min(100, (s.fuel / s.fuelMax) * 100)}%` : "0";
      fill.style.background = lapsTone === "bad" ? "var(--lap-invalid)" : lapsTone === "slow" ? "var(--lap-slow)" : "var(--lap-pb)";
    },
  };
}

// ——— Pedali ———
const N = 240; // 4 secondi a 60 Hz
function buildPedali(it: Item): View {
  const o = (k: string) => opt(it, "pedali", k);
  const el = document.createElement("div");
  el.className = "panel pedali tab";
  const NS = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(NS, "svg");
  svg.setAttribute("viewBox", `0 0 ${N} 60`);
  svg.setAttribute("preserveAspectRatio", "none");
  const line = (color: string, w: number) => {
    const p = document.createElementNS(NS, "polyline");
    p.setAttribute("fill", "none");
    p.setAttribute("stroke", color);
    p.setAttribute("stroke-width", String(w));
    p.setAttribute("vector-effect", "non-scaling-stroke");
    p.setAttribute("stroke-linejoin", "round");
    return p;
  };
  const steerL = line("var(--purple-300)", 1.4);
  const clutchL = line("var(--ink-400)", 1.4);
  const brakeL = line("var(--lap-invalid)", 2);
  const thrL = line("var(--lap-pb)", 2);
  const absL = document.createElementNS(NS, "path");
  absL.setAttribute("fill", "none");
  absL.setAttribute("stroke", "var(--lap-slow)");
  absL.setAttribute("stroke-width", "4");
  absL.setAttribute("vector-effect", "non-scaling-stroke");
  if (o("steer")) svg.append(steerL);
  if (o("clutch")) svg.append(clutchL);
  svg.append(brakeL, thrL);
  if (o("abs")) svg.append(absL);
  if (o("trace")) el.append(svg);
  const bars = document.createElement("div");
  bars.className = "bars";
  // ogni barra con, sotto, la sua percentuale (facoltativa)
  const bar = (c: string) => {
    const col = document.createElement("div");
    col.className = "pcol";
    col.innerHTML = `<span><i style="background:${c}"></i></span><small class="tab" style="color:${c}">0</small>`;
    return col;
  };
  const cB = bar("var(--ink-400)"), bB = bar("var(--lap-invalid)"), tB = bar("var(--lap-pb)");
  if (o("clutch")) bars.append(cB);
  bars.append(bB, tB);
  if (!o("pct")) bars.classList.add("nopct");
  if (o("bars") || o("pct")) el.append(bars);
  if (!o("bars")) bars.classList.add("nobar");
  const gear = document.createElement("div");
  gear.className = "gear";
  gear.innerHTML = `<b class="d">N</b><b>0</b>`;
  if (o("gear")) el.append(gear);
  const fullEl = document.createElement("div");
  fullEl.className = "fullp";
  if (o("full")) el.append(fullEl);
  const full = new FullThrottle();
  const hist = { t: [] as number[], b: [] as number[], c: [] as number[], s: [] as number[], a: [] as boolean[] };
  const pts = (a: number[], y: (v: number) => number) => a.map((v, i) => `${i + N - a.length},${y(v).toFixed(1)}`).join(" ");
  return {
    el,
    update(f) {
      const push = (a: number[], v: number) => {
        a.push(v);
        if (a.length > N) a.shift();
      };
      push(hist.t, f.throttle);
      push(hist.b, f.brake);
      push(hist.c, f.clutch);
      hist.a.push(!!f.abs);
      if (hist.a.length > N) hist.a.shift();
      push(hist.s, f.steerMax > 0 ? Math.max(-1, Math.min(1, f.steer / f.steerMax)) : 0);
      const pedal = (v: number) => 58 - v * 52;
      thrL.setAttribute("points", pts(hist.t, pedal));
      brakeL.setAttribute("points", pts(hist.b, pedal));
      if (o("abs")) absL.setAttribute("d", absPath(hist.a, hist.b, (i) => i + N - hist.a.length, pedal));
      if (o("full")) {
        const p = full.step(f);
        fullEl.innerHTML = `<span class="muted">Gas pieno</span> <b>${p == null ? dash : `${Math.round(p)}%`}</b>`;
      }
      if (o("clutch")) clutchL.setAttribute("points", pts(hist.c, pedal));
      if (o("steer")) steerL.setAttribute("points", pts(hist.s, (v) => 30 - v * 26));
      for (const [col, v] of [[tB, f.throttle], [bB, f.brake], [cB, f.clutch]] as [HTMLElement, number][]) {
        (col.querySelector("i") as HTMLElement).style.height = `${v * 100}%`;
        (col.querySelector("small") as HTMLElement).textContent = String(Math.round(v * 100));
      }
      (gear.firstElementChild as HTMLElement).textContent = !f.connected ? dash : f.gear === -1 ? "R" : f.gear === 0 ? "N" : String(f.gear);
      (gear.lastElementChild as HTMLElement).textContent = f.connected ? String(Math.round(f.speedKmh)) : dash;
    },
  };
}

// ——— B1 (8/12/2026): ABS sulla traccia del freno e % del giro a gas pieno (Pedali e Gas e freno) ———
/** Tratti della traccia del freno in cui l'ABS lavora, come percorso SVG */
function absPath(abs: boolean[], brk: number[], x: (i: number) => number, y: (v: number) => number): string {
  let d = "";
  for (let i = 0; i < abs.length; i++) {
    if (!abs[i]) continue;
    const xy = `${x(i).toFixed(1)},${y(brk[i]).toFixed(1)}`;
    d += i > 0 && abs[i - 1] ? ` L${xy}` : ` M${xy}`;
  }
  return d.trim();
}
/** Quota del giro a gas pieno (giro in corso; all'inizio del giro si vede quella del giro prima) */
class FullThrottle {
  private prev = -1;
  private n = 0;
  private full = 0;
  private last: number | null = null;
  step(f: Fast): number | null {
    if (this.prev >= 0 && f.lapPct < this.prev - 0.5) {
      if (this.n > 60) this.last = (this.full / this.n) * 100;
      this.n = this.full = 0;
    }
    this.prev = f.lapPct;
    if (f.onTrack) {
      this.n++;
      if (f.throttle >= 0.98) this.full++;
    }
    return this.n > 120 ? (this.full / this.n) * 100 : this.last;
  }
}

// ——— Radar a luci (P8.4) ———
let side = -1; // -1 = luce del bordo sinistro, 1 = destro, 0 = radar a barre
function buildRadar(it: Item): View {
  const el = document.createElement("div");
  el.className = "radar";
  const glow = Number(opt(it, "radar", "glow")) / 100;
  let shown = -1;
  return {
    el,
    update(f) {
      // CarLeftRight: 2 sinistra, 3 destra, 4 ai due lati, 5 due a sinistra, 6 due a destra
      const lr = f.carLr;
      let level = side < 0 ? (lr === 2 || lr === 4 ? 1 : lr === 5 ? 2 : 0) : lr === 3 || lr === 4 ? 1 : lr === 6 ? 2 : 0;
      if (cfg.edit && !live) level = 1; // in «sposta» si vede com'è
      if (level === shown) return;
      shown = level;
      const c = level === 2 ? "255 77 106" : "255 150 40";
      el.style.opacity = level ? "1" : "0";
      el.style.background = `linear-gradient(${side < 0 ? "90deg" : "270deg"}, rgb(${c} / ${glow}) 0%, rgb(${c} / ${(glow * 0.3).toFixed(2)}) 40%, transparent 100%)`;
    },
  };
}

// ——— Radar a barre: due barre ai lati della tua auto, il segmento è l'auto affiancata ———
const CAR_M = 4.7; // lunghezza di un'auto (circa)
const RANGE = 1.6; // la barra copre da 1,6 auto davanti a 1,6 dietro
function buildRadarBars(it: Item): View {
  const h = Number(opt(it, "radar", "barHeight")) || 240;
  const gap = Number(opt(it, "radar", "barGap")) || 200;
  const el = document.createElement("div");
  el.className = "rbars";
  el.style.width = `${gap + 24}px`;
  el.style.height = `${h + 8}px`;
  const mk = (side: string) => {
    const b = document.createElement("div");
    b.className = `rbar ${side}`;
    b.style.height = `${h}px`;
    b.innerHTML = `<em></em><i></i><i></i><b class="rm"></b>`;
    el.append(b);
    return b;
  };
  const L = mk("l"), R = mk("r");
  const showM = !!opt(it, "radar", "meters");
  const carH = h / (RANGE * 2);
  const place = (bar: HTMLElement, cars: number[]) => {
    const segs = bar.querySelectorAll("i");
    segs.forEach((s, k) => {
      const pos = cars[k];
      const seg = s as HTMLElement;
      if (pos == null) {
        seg.style.display = "none";
        return;
      }
      const overlap = 1 - Math.min(1, Math.abs(pos));
      const c = overlap > 0.5 ? "255 77 106" : "255 150 40";
      seg.style.display = "block";
      seg.style.height = `${carH}px`;
      seg.style.top = `${h / 2 - pos * carH - carH / 2}px`;
      seg.style.background = `rgb(${c})`;
      seg.style.boxShadow = `0 0 12px rgb(${c} / .7)`;
    });
    bar.classList.toggle("on", cars.length > 0 || cfg.edit);
    // B1 (8/12/2026): metri dell'auto più vicina, con il colore della barra
    const rm = bar.querySelector(".rm") as HTMLElement;
    const nearest = cars.length ? cars.reduce((a, x) => (Math.abs(x) < Math.abs(a) ? x : a)) : null;
    rm.hidden = !showM || nearest == null;
    if (nearest != null && showM) {
      const m = Math.abs(nearest) * CAR_M;
      rm.textContent = `${nearest > 0.05 ? "▲ " : nearest < -0.05 ? "▼ " : ""}${m < 10 ? m.toFixed(1).replace(".", ",") : Math.round(m)} m`;
      rm.style.color = 1 - Math.min(1, Math.abs(nearest)) > 0.5 ? "rgb(255 77 106)" : "rgb(255 150 40)";
    }
  };
  return {
    el,
    update(f, _s, cars) {
      // in «sposta» senza iRacing: un esempio, per vedere misura e posizione
      if (cfg.edit && !live) {
        place(L, [-0.5]);
        place(R, [0.1]);
        return;
      }
      const lr = f.carLr;
      const sides = lr === 2 ? ["l"] : lr === 3 ? ["r"] : lr === 4 ? ["l", "r"] : lr === 5 ? ["l", "l"] : lr === 6 ? ["r", "r"] : [];
      if (!sides.length || !cars) {
        if (!sides.length) { place(L, []); place(R, []); }
        return;
      }
      // auto vicine in pista (in lunghezze d'auto, + = davanti), le più vicine sono quelle affiancate
      const s = lastSlow;
      const me = s?.me ?? -1;
      const Lm = s?.trackLenM ?? 4000;
      const near = cars
        .filter((c) => c.i !== me && c.surf !== -1)
        .map((c) => {
          let d = (c.pct - f.lapPct) * Lm;
          if (d > Lm / 2) d -= Lm;
          if (d < -Lm / 2) d += Lm;
          return d / CAR_M;
        })
        .filter((d) => Math.abs(d) < RANGE)
        .sort((a, b) => Math.abs(a) - Math.abs(b))
        .slice(0, sides.length);
      const left: number[] = [], right: number[] = [];
      near.forEach((d, k) => (sides[k] === "l" ? left : right).push(d));
      // se un'auto c'è ma non risulta ancora vicina (dati in ritardo), si mostra ruota a ruota
      if (!near.length) sides.forEach((sd) => (sd === "l" ? left : right).push(0));
      place(L, left);
      place(R, right);
    },
  };
}

// ——— Coach in overlay (bozza v1 approvata): Curve, Frenata, Gas e freno ———
type CoachView = {
  rev: number; who: string; total: number | null; cur: number; loss: (number | null)[]; zones?: [number, number][];
  next: { n: number; distM: number; now: boolean; gear: number; minSpd: number; lastDiffM: number | null; dir?: string; how?: string; grade?: number; then?: string } | null;
};
const demoCoach = (t: number): CoachView => {
  const ph = (t / 6000) % 1;
  return {
    rev: 1, who: "", total: 0.21, cur: 5, loss: [-0.04, 0.12, -0.02, 0.18, -0.09, -0.01, null, null, null, null, null, null],
    zones: [[0.05, 0.1], [0.14, 0.2], [0.24, 0.3], [0.34, 0.4], [0.44, 0.5], [0.54, 0.6], [0.64, 0.7], [0.72, 0.76], [0.8, 0.84], [0.86, 0.9], [0.92, 0.95], [0.96, 0.99]],
    next: { n: 7, distM: ph < 0.7 ? Math.round(200 - ph * 280) : 0, now: ph >= 0.7, gear: 3, minSpd: 92, lastDiffM: -6, dir: "a destra", how: "frena forte", grade: 3, then: "5 a sinistra, in pieno" },
  };
};
function coachOf(f: Fast): CoachView | null {
  return f.coach ?? (cfg.edit || !IN_APP ? demoCoach(performance.now()) : null);
}
// ——— Meteo e pista (idea scelta il 26/11/2026) ———
const SKIES = ["Sereno", "Poco nuvoloso", "Nuvoloso", "Coperto"];
const WET = ["", "Asciutta", "Quasi asciutta", "Appena umida", "Umida", "Bagnata", "Molto bagnata", "Allagata"];
const SKY_ICON = [
  `<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="5" fill="#ffc93c"/></svg>`,
  `<svg viewBox="0 0 24 24"><circle cx="9" cy="9" r="4" fill="#ffc93c"/><path d="M7 19h10a4 4 0 0 0 0-8 5 5 0 0 0-9.6 1.5A3.3 3.3 0 0 0 7 19z" fill="#fff"/></svg>`,
  `<svg viewBox="0 0 24 24"><path d="M6 19h12a4 4 0 0 0 0-8 6 6 0 0 0-11.5 1.7A3.6 3.6 0 0 0 6 19z" fill="#fff"/></svg>`,
  `<svg viewBox="0 0 24 24"><path d="M6 18h12a4 4 0 0 0 0-8 6 6 0 0 0-11.5 1.7A3.6 3.6 0 0 0 6 18z" fill="#aaa"/></svg>`,
];
// icone minime del Meteo in colonna
const MI = (d: string) => `<svg viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const MICON: Record<string, string> = {
  Pista: MI(`<path d="M8 3 5 21M16 3l3 18M12 5v2M12 11v2M12 17v2"/>`),
  Aria: MI(`<path d="M14 14.8V5a2 2 0 0 0-4 0v9.8a4 4 0 1 0 4 0z"/>`),
  "Umidità": MI(`<path d="M12 3s6 7 6 11a6 6 0 0 1-12 0c0-4 6-11 6-11z"/>`),
  "Stato pista": MI(`<path d="M4 18h16M7 14c1.5 0 1.5-1 3-1s1.5 1 3 1 1.5-1 3-1"/>`),
  "Uso pista": MI(`<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/>`),
};
const USAGE: Record<string, string> = {
  clean: "Pulita", "low usage": "Poco gommata", "moderately low usage": "Poco gommata", "moderate usage": "Gommata",
  "moderately high usage": "Molto gommata", "high usage": "Molto gommata", "carry over": "Come prima", "marbles cleanup": "Pulita dai detriti",
};
function buildMeteo(it: Item): View {
  const o = (k: string) => opt(it, "meteo", k);
  const vert = o("layout") === "vert";
  const el = document.createElement("div");
  el.className = `panel meteo2 ${vert ? "vert" : "oriz"}`;
  // le celle stanno in un contenitore a parte: riscrivendole non si cancellano la scritta e l'angolo di «Sposta»
  const box = document.createElement("div");
  box.className = "mbox";
  el.append(box);
  // temperatura della pista negli ultimi 10 minuti, per la freccia
  const hist: [number, number][] = [];
  const arrow = (now: number | null) => {
    if (now == null || !o("trend")) return "";
    const t = Date.now();
    hist.push([t, now]);
    while (hist.length && t - hist[0][0] > 600000) hist.shift();
    const d = now - hist[0][1];
    return Math.abs(d) < 0.8 ? "" : d > 0 ? ` <i class="up">▲</i>` : ` <i class="dn">▼</i>`;
  };
  const one = (x: number) => x.toFixed(1).replace(".", ",");
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      if (!sl) return;
      // in colonna (2/12/2026): niente scritte, solo un'icona piccola e il valore
      const cell = (k: string, v: string, unit = "", cls = "", icon = "") =>
        vert
          ? `<div class="mc" title="${k}">${icon || (MICON[k] ? `<i class="mi">${MICON[k]}</i>` : "")}<b class="${cls}">${v}</b>${unit ? `<small>${unit}</small>` : ""}</div>`
          : `<div class="mc"><span class="ml">${k}</span><span class="mv">${icon}<b class="${cls}">${v}</b>${unit ? `<small>${unit}</small>` : ""}</span></div>`;
      const cells: string[] = [];
      if (o("wind") && sl.windVel != null) {
        // bussola: da dove soffia rispetto al muso della tua auto (in alto = vento contro)
        const rel = ((sl.windDir ?? 0) - (f.yaw ?? 0)) * (180 / Math.PI);
        const comp = `<i class="cmp"><svg viewBox="0 0 24 24" style="transform:rotate(${Math.round(rel + 180)}deg)"><path d="M12 2 20 20 12 15 4 20Z" fill="#fff"/></svg></i>`;
        cells.push(cell("Vento", `${Math.round(sl.windVel * 3.6)}`, "km/h", "", comp));
      }
      if (o("track")) cells.push(cell("Pista", sl.trackTemp != null ? `${one(sl.trackTemp)}${arrow(sl.trackTemp)}` : dash, "°C"));
      if (o("air")) cells.push(cell("Aria", sl.airTemp != null ? one(sl.airTemp) : dash, "°C"));
      if (o("humidity")) cells.push(cell("Umidità", sl.humidity != null ? `${Math.round(sl.humidity * 100)}` : dash, "%"));
      if (o("sky")) {
        const p = sl.precip ?? 0;
        const sky = SKIES[sl.skies ?? -1] ?? dash;
        // in colonna basta l'icona del cielo (e la pioggia in %)
        const skyTxt = p > 0.005 ? (vert ? `${Math.round(p * 100)}%` : `Pioggia ${Math.round(p * 100)}%`) : vert ? "" : sky;
        cells.push(cell("Meteo", skyTxt, "", p > 0.005 ? "rain" : "", SKY_ICON[sl.skies ?? -1] ?? ""));
      }
      if (o("wet")) {
        const w = sl.wetness ?? 0;
        cells.push(cell("Stato pista", sl.declaredWet ? "Bagnato dichiarato" : WET[w] || dash, "", w >= 4 || sl.declaredWet ? "rain" : ""));
      }
      if (o("usage")) cells.push(cell("Uso pista", USAGE[(sl.trackUsage ?? "").toLowerCase()] ?? (sl.trackUsage || dash)));
      const html = cells.join("");
      if (html !== box.dataset.html) {
        box.dataset.html = html;
        box.innerHTML = html;
      }
    },
  };
}
function buildFrenata(it: Item): View {
  const o = (k: string) => opt(it, "frenata", k);
  const el = document.createElement("div");
  el.className = `panel frenata tab${o("vert") === "verticale" ? " vert" : ""}`;
  // T5 (10/12/2026): cartelli 150-100-50 come a bordo pista, sulla barra
  const fromM = Number(o("from"));
  const boards = o("boards") ? [150, 100, 50].filter((b) => b < fromM) : [];
  const marks = boards.map((b) => `<s style="--p:${((1 - b / fromM) * 100).toFixed(1)}%"></s>`).join("");
  const labels = boards.length ? `<div class="fr-boards">${boards.map((b) => `<span style="--p:${((1 - b / fromM) * 100).toFixed(1)}%">${b}</span>`).join("")}<span style="--p:100%">frena</span></div>` : "";
  el.innerHTML = `<div class="fr-top"><span class="d"></span><span class="m"></span></div><div class="fr-bar"><i></i><em></em>${marks}</div>${labels}<div class="fr-sub"><span class="muted"></span><span></span></div>`;
  const [lbl, m] = el.querySelectorAll<HTMLElement>(".fr-top span");
  const bar = el.querySelector(".fr-bar i") as HTMLElement;
  const [info, diff] = el.querySelectorAll<HTMLElement>(".fr-sub span");
  if (!o("info")) (el.querySelector(".fr-sub") as HTMLElement).hidden = true;
  return {
    el,
    update(f) {
      const c = coachOf(f);
      const nx = c?.next;
      const from = Number(o("from"));
      el.hidden = !nx || (!nx.now && nx.distM > from);
      if (!nx || el.hidden) return;
      el.classList.toggle("now", nx.now);
      lbl.textContent = `C${nx.n} · ${nx.now ? "FRENA" : "FRENA TRA"}`;
      m.textContent = nx.now ? "ORA" : `${Math.round(nx.distM)} m`;
      bar.style.setProperty("--fill", nx.now ? "100%" : `${Math.max(0, Math.min(100, (1 - nx.distM / from) * 100))}%`);
      if (!o("meters")) m.textContent = nx.now ? "ORA" : "";
      info.textContent = `riferimento: ${nx.gear ? `${nx.gear}ª, ` : ""}minima ${Math.round(nx.minSpd)} km/h`;
      diff.textContent = nx.lastDiffM == null ? "" : `giro scorso ${nx.lastDiffM > 0 ? "+" : "−"}${Math.abs(Math.round(nx.lastDiffM))} m`;
      diff.className = nx.lastDiffM == null ? "" : Math.abs(nx.lastDiffM) < 5 ? "pb" : "slow";
    },
  };
}
// riferimento di gas e freno (si chiede al programma quando cambia)
let refTr: { rev: number; n: number; thr: number[]; brk: number[]; spd?: number[] } | null = null;
let refAsked = -1;
function buildTracce(it: Item): View {
  const o = (k: string) => opt(it, "tracce", k);
  const el = document.createElement("div");
  el.className = "panel tracce tab";
  el.innerHTML = `<svg viewBox="0 0 340 70" preserveAspectRatio="none"><polyline class="rt" fill="none" stroke="#3ddc84" stroke-width="1.5" stroke-dasharray="4 3" opacity=".6"/><polyline class="rb" fill="none" stroke="#ff4d6a" stroke-width="1.5" stroke-dasharray="4 3" opacity=".6"/><polyline class="mt" fill="none" stroke="#3ddc84" stroke-width="2.5"/><polyline class="mb" fill="none" stroke="#ff4d6a" stroke-width="2.5"/><path class="ma" fill="none" stroke="#ffc93c" stroke-width="4"/></svg>${o("legend") || o("full") ? `<div class="tr-leg">${o("legend") ? `<span><i style="background:#3ddc84"></i>gas</span><span><i style="background:#ff4d6a"></i>freno</span>${o("abs") ? `<span><i style="background:#ffc93c"></i>ABS</span>` : ""}<span><i class="dash"></i>riferimento</span>` : ""}${o("full") ? `<span class="fullp"></span>` : ""}</div>` : ""}`;
  const [rt, rb, mt, mb] = ["rt", "rb", "mt", "mb"].map((c) => el.querySelector(`.${c}`) as SVGPolylineElement);
  const ma = el.querySelector(".ma") as SVGPathElement;
  const fullEl = el.querySelector(".tr-leg .fullp") as HTMLElement | null;
  const full = new FullThrottle();
  const hist: { thr: number; brk: number; pct: number; abs: boolean }[] = [];
  const N = 240;
  const y = (v: number) => (64 - v * 58).toFixed(1);
  return {
    el,
    update(f) {
      const c = coachOf(f);
      el.hidden = !c;
      if (!c) return;
      if (IN_APP && c.rev !== refAsked) {
        refAsked = c.rev;
        invoke<typeof refTr>("overlay_coach_ref").then((r) => (refTr = r));
      }
      hist.push({ thr: f.throttle, brk: f.brake, pct: f.lapPct, abs: !!f.abs });
      if (hist.length > N) hist.shift();
      const xs = (i: number) => ((i / (N - 1)) * 340).toFixed(1);
      mt.setAttribute("points", hist.map((h, i) => `${xs(i)},${y(h.thr)}`).join(" "));
      mb.setAttribute("points", hist.map((h, i) => `${xs(i)},${y(h.brk)}`).join(" "));
      if (o("abs")) ma.setAttribute("d", absPath(hist.map((h) => h.abs), hist.map((h) => h.brk), (i) => (i / (N - 1)) * 340, (v) => 64 - v * 58));
      if (fullEl) {
        const p = full.step(f);
        fullEl.textContent = `gas pieno ${p == null ? dash : `${Math.round(p)}%`}`;
      }
      const r = refTr;
      if (r) {
        const at = (arr: number[], pct: number) => arr[Math.max(0, Math.min(r.n - 1, Math.round(pct * (r.n - 1))))] / 100;
        rt.setAttribute("points", hist.map((h, i) => `${xs(i)},${y(at(r.thr, h.pct))}`).join(" "));
        rb.setAttribute("points", hist.map((h, i) => `${xs(i)},${y(at(r.brk, h.pct))}`).join(" "));
      }
    },
  };
}

// ——— Bandiere (P10, bozza v3 approvata): solo la bandiera, la dice Serena a voce ———
const FLAG_KINDS: [string, number, string][] = [
  ["black", 0x10000 | 0x20000, "blk"],
  ["repair", 0x100000, "meat"],
  ["yellow", 0x8 | 0x100 | 0x4000 | 0x8000, "yel"],
  ["blue", 0x20, "blu"],
  ["checkered", 0x1, "chk"],
  ["white", 0x2, "white"],
  ["green", 0x4, "grn"],
];
function buildBandiere(it: Item): View {
  const o = (k: string) => opt(it, "bandiere", k);
  const el = document.createElement("div");
  el.className = "bandiere";
  el.innerHTML = `<span class="pole"><span class="flagbig"></span></span>`;
  const flag = el.querySelector(".flagbig") as HTMLElement;
  let cur = "";
  let since = 0;
  return {
    el,
    update(_f, s) {
      const ss = s ?? lastSlow;
      const bits = cfg.edit && !live ? 0x20 : ss?.flags ?? 0;
      const k = FLAG_KINDS.find(([key, b]) => bits & b && o(key));
      const now = k?.[2] ?? "";
      if (now !== cur) {
        cur = now;
        since = performance.now();
        flag.className = `flagbig ${now}`;
      }
      el.hidden = !now;
      el.classList.toggle("small", !!now && performance.now() - since > Number(o("big")) * 1000 && !cfg.edit);
    },
  };
}

// ——— 29 · Strategia dal vivo (22/12/2026): due piani di sosta, dentro lo Stratega (A) o in un overlay a parte (B) ———
type PlanRow = { total: number; done: number[]; stops: number[]; pos: number; diff: number | null; mine: boolean; go: boolean };
type Plans = { state: "ok" | "impara" | "fermi"; need: number; lap: number; end: number; key: string; rows: PlanRow[] };
const demoPlans: Plans = {
  state: "ok", need: 0, lap: 9, end: 34, key: "",
  rows: [
    { total: 1, done: [], stops: [17], pos: 6, diff: 0, mine: true, go: false },
    { total: 2, done: [], stops: [11, 22], pos: 5, diff: -3.8, mine: false, go: true },
  ],
};
const planName = (n: number) => (n === 0 ? "0 soste" : n === 1 ? "1 sosta" : `${n} soste`);
/** «giro 17», «giri 11 e 22»; con più di due solo la prossima */
const planLaps = (s: number[]) => (!s.length ? "fino in fondo" : s.length === 1 ? `giro ${s[0]}` : s.length === 2 ? `giri ${s[0]} e ${s[1]}` : `prossima al ${s[0]}`);
const planDiff = (p: PlanRow) => {
  if (p.mine) return `<span class="sv-mine">segui questo</span>`;
  const d = p.diff ?? 0;
  if (Math.abs(d) < 0.05) return `<span class="muted">uguale</span>`;
  return d < 0 ? `<span class="pb">${g1(-d)} s meglio</span>` : `<span class="muted">${g1(d)} s peggio</span>`;
};
const planCls = (p: PlanRow) => (p.mine ? " mine" : p.go ? " go" : "");
/** versione A: due righe in fondo allo Stratega */
function planRows(p: Plans): string {
  if (p.state !== "ok") return `<div class="pr1 muted">${p.state === "fermi" ? "Piani di sosta fermi" : "Piani di sosta: imparo il tuo passo"}</div>`;
  return p.rows.map((r) => `<div class="pr${planCls(r)}"><b>${planName(r.total)}</b><span>${planLaps(r.stops)}</span>${planDiff(r)}<strong>P${r.pos}</strong></div>`).join("");
}
/** versione B: ogni piano con la sua linea della gara */
function buildStrategia(it: Item): View {
  const o = (k: string) => opt(it, "strategia", k);
  const el = document.createElement("div");
  el.className = "panel sv tab";
  el.innerHTML = `${headHtml("Strategia")}<div class="sv-b"></div>`;
  const right = el.querySelector(".head .r") as HTMLElement, body = el.querySelector(".sv-b") as HTMLElement;
  let last = "";
  const line = (r: PlanRow, p: Plans) => {
    const all = [...r.done, ...r.stops];
    const pct = (x: number) => Math.max(0, Math.min(100, (x / Math.max(1, p.end)) * 100));
    let a = 0;
    const seg = [...all, p.end].map((x) => {
      const from = a, w = Math.max(0, x - from);
      a = x;
      return `<i style="flex:${w}"><u style="width:${w ? Math.max(0, Math.min(1, (p.lap - from) / w)) * 100 : 0}%"></u></i>`;
    });
    // tante soste (gare lunghe): i numeri non ci stanno, resta quello della prossima
    const nums = all.length > 4 ? r.stops.slice(0, 1) : all;
    return `<div class="tl"><div class="seg">${seg.join("")}</div><em style="left:${pct(p.lap)}%"></em>${nums.map((x) => `<span style="left:${Math.max(3, Math.min(97, pct(x)))}%">${x}</span>`).join("")}</div>`;
  };
  return {
    el,
    update(_f, s) {
      const st = strat ?? (demoMode() ? demoStrat : null);
      const p = st?.plans ?? (demoMode() ? demoPlans : undefined);
      el.hidden = !p || (!st?.race && !demoMode());
      if (!p || el.hidden) return;
      const sl = s ?? lastSlow;
      right.textContent = demoMode() ? `giro ${p.lap + 1}/${p.end}` : sl ? `giro ${sl.lap}${sl.lapsTotal ? `/${sl.lapsTotal}` : ""}` : "";
      let html = "";
      if (p.state === "impara") {
        html = `<div class="sv-w"><b>Imparo il tuo passo</b><span class="muted">${p.need > 0 ? `I due piani arrivano tra ${p.need === 1 ? "un giro pulito" : `${p.need} giri puliti`}` : "I due piani arrivano a fine giro"}</span></div>`;
      } else if (p.state === "fermi") {
        html = `<div class="sv-w"><b>Piani fermi</b><span class="muted">Ripartono dopo qualche giro regolare</span></div>`;
      } else {
        html = p.rows.map((r) => `<div class="pl${planCls(r)}"><div class="l1"><b>${planName(r.total)}</b><span class="muted">${planLaps(r.stops)}</span>${planDiff(r)}<strong>P${r.pos}</strong></div>${o("line") ? line(r, p) : ""}</div>`).join("");
        const go = p.rows.find((r) => r.go);
        if (go) {
          const n = go.stops.length ? go.stops[0] - p.lap - 1 : -1;
          const when = n < 0 ? "Resta fuori" : n === 0 ? "Box questo giro" : n === 1 ? "Box al prossimo giro" : `Box tra ${n} giri`;
          html += `<div class="sv-f"><b>${when}</b><span class="muted">«cambia piano»${p.key ? ` o ${esc(p.key)}` : ""}</span></div>`;
        }
      }
      if (html !== last) body.innerHTML = last = html;
    },
  };
}

// ——— Stratega (P13, bozza v1 approvata): dati dall'ingegnere una volta al secondo ———
type StratCar = { idx: number; gap: number | null; hist: number[]; rate: number | null; laps: number | null; stops?: number | null };
type Strat = { race: boolean; pos: number; lapsRemain: number | null; lastLap: number; ahead: StratCar; behind: StratCar; goal: number | null; slow: number | null; plans?: Plans };
let strat: Strat | null = null;
const demoStrat: Strat = {
  race: true, pos: 6, lapsRemain: 11, lastLap: 105.8,
  ahead: { idx: 4, gap: 2.4, hist: [3.6, 3.2, 2.8, 2.4], rate: 0.4, laps: 5 },
  behind: { idx: 6, gap: 1.8, hist: [3.3, 2.8, 2.3, 1.8], rate: 0.5, laps: 4 },
  goal: null, slow: null,
};
const g1 = (x: number) => x.toFixed(1).replace(".", ",");
function buildStratega(it: Item): View {
  const o = (k: string) => opt(it, "stratega", k);
  const el = document.createElement("div");
  el.className = "panel stratega tab";
  const body = document.createElement("div");
  el.append(body);
  const row = (c: StratCar, isAhead: boolean, cars: Car[] | null, lapsRemain: number | null) => {
    if (c.idx < 0 || c.gap == null) return "";
    const d = driverOf(c.idx);
    const who = `<b>#${esc(d?.number ?? "")}</b>${o("names") ? esc(d?.name ?? "") : ""}${c.stops ? ` <span class="muted">· ${c.stops} sost${c.stops === 1 ? "a" : "e"}</span>` : ""}`;
    let sub = `<span class="muted">distacco stabile</span><span></span>`;
    const r = c.rate;
    if (r != null && Math.abs(r) >= 0.05) {
      // recupero: buono per te davanti (lo prendi), cattivo dietro (ti prende)
      const good = isAhead ? r > 0 : r < 0;
      const toneR = good ? "pb" : isAhead ? "bad" : r < 0.25 ? "slow" : "bad";
      const what = isAhead ? (r > 0 ? `recuperi ${g1(r)} a giro` : `perdi ${g1(-r)} a giro`) : r > 0 ? `recupera ${g1(r)} a giro` : `perde ${g1(-r)} a giro`;
      let when = "";
      if (r > 0 && c.laps != null) {
        const late = lapsRemain != null && c.laps > lapsRemain;
        if (isAhead) when = late ? `<span class="muted">non lo prendi</span>` : `<span class="pb">${c.laps <= 1 ? "ce l'hai: attacca" : `lo prendi in ${c.laps} giri`}</span>`;
        else when = late ? `<span class="pb">non ti prende</span>` : `<span class="bad">${c.laps <= 1 ? "è sotto: difendi" : `ti prende in ${c.laps} giri`}</span>`;
      }
      const bars = o("bars") && c.hist.length > 1 ? trendBars(c.hist, isAhead) : "";
      sub = `<span class="${toneR}">${bars}${what}</span>${when || "<span></span>"}`;
    }
    void cars;
    return `<div class="st-row"><span class="lbl">${isAhead ? "Davanti" : "Dietro"}</span><span class="who">${who}</span><span class="gap">${g1(c.gap)}</span><span class="sub">${sub}</span></div>`;
  };
  return {
    el,
    update(_f, s, cars) {
      const st = strat ?? (cfg.edit || !IN_APP ? demoStrat : null);
      const ss = s ?? lastSlow;
      el.hidden = !st || (!st.race && !cfg.edit && IN_APP);
      if (!st || el.hidden) return;
      const lap = ss ? `giro ${ss.lap}${ss.lapsTotal ? `/${ss.lapsTotal}` : ""}` : "";
      let html = `<div class="hd"><span class="d">STRATEGA</span><span>${st.pos > 0 ? `P${st.pos}` : ""}${lap ? ` · ${lap}` : ""}</span></div>`;
      if (o("alert") && st.slow != null) html += `<div class="st-alert"><span class="d">AUTO FERMA</span><span>davanti a ${Math.max(50, Math.round(st.slow / 50) * 50)} m</span></div>`;
      html += row(st.ahead, true, cars ?? lastCars, st.lapsRemain) + row(st.behind, false, cars ?? lastCars, st.lapsRemain);
      // 29 · versione A: i due piani, se non c'è già l'overlay «Strategia»
      const plans = st.plans ?? (strat ? undefined : demoPlans);
      if (o("plans") && plans && !item(cfg, "strategia").on) html += planRows(plans);
      if (st.goal != null) {
        html += `<div class="st-goal"><span class="muted">Per tenere P${st.pos} basta</span><span class="t">${lapTime(st.goal, 1).replace(".", ",")}</span></div>`;
      } else if (o("mate")) {
        const list = cars ?? lastCars;
        const me = ss?.me ?? -1;
        const mine = list?.find((c) => c.i === me);
        const mate = list?.filter((c) => c.i !== me && c.pos > 0 && driverOf(c.i)?.rare).sort((a, b) => a.pos - b.pos)[0];
        if (mate && mine) {
          const d = driverOf(mate.i);
          const gap = mate.f2 - mine.f2;
          html += `<div class="st-goal"><span class="muted">Compagno <b>#${esc(d?.number ?? "")} ${esc(d?.name ?? "")}</b> P${mate.pos}</span><span>${gap > 0 ? "+" : "-"}${g1(Math.abs(gap))}</span></div>`;
        }
      }
      // si riscrive solo il contenuto: la maniglia per spostare l'overlay («sposta») deve restare
      if (html !== body.dataset.html) {
        body.dataset.html = html;
        body.innerHTML = html;
      }
    },
  };
}
/** 4 barrette: i distacchi degli ultimi giri (più alte = più vicini) */
function trendBars(hist: number[], _isAhead: boolean): string {
  const max = Math.max(...hist), min = Math.min(...hist);
  return `<span class="trend">${hist.map((h) => `<i style="height:${max === min ? 7 : 4 + Math.round((6 * (max - h)) / (max - min))}px"></i>`).join("")}</span>`;
}
const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

// ——— Modalità spotter (22/12/2026): chi stai seguendo ———
function buildSegui(it: Item): View {
  const el = document.createElement("div");
  el.className = "panel segui tab";
  el.innerHTML = `${headHtml("Stai seguendo")}<div class="sg-b"><span><b></b><span class="muted"></span></span><span class="sg-k"></span></div>`;
  const r = el.querySelector(".r") as HTMLElement, name = el.querySelector("b") as HTMLElement, sub = el.querySelector(".sg-b .muted") as HTMLElement, key = el.querySelector(".sg-k") as HTMLElement;
  return {
    el,
    update(_f, s) {
      if (!s) return;
      const spot = s.spot && s.spot.idx >= 0 ? s.spot : cfg.edit ? { idx: 1, key: "V", team: [{ idx: 1, number: "28", name: "G. Giampuzzo", pos: 3, live: null }] } : null;
      const me = spot?.team.find((x) => x.idx === spot.idx);
      if (!spot || !me) return;
      r.textContent = `${spot.team.indexOf(me) + 1} di ${spot.team.length}`;
      name.textContent = me.name;
      sub.textContent = `${me.pos > 0 ? `P${me.pos} · ` : ""}n. ${me.number}`;
      key.hidden = !opt(it, "segui", "key") || !spot.key;
      key.innerHTML = `<span class="kbd"></span> View`;
      (key.firstElementChild as HTMLElement).textContent = spot.key;
    },
  };
}

// ——— S1 (29/12/2026): commenti sull'assetto ai box, una domanda alla volta ———
type BoxQ = { show: boolean; q: string; step: string; opts: string[]; sel: number; many: boolean; keys: string[] };
let boxQ: BoxQ | null = null;
const demoBoxQ: BoxQ = { show: true, q: "Cosa fa?", step: "1 di 3", opts: ["Sottosterza", "Sovrasterza", "Instabile in frenata", "Poca trazione", "Tocca il fondo", "Salta sui cordoli"], sel: 0, many: false, keys: ["tasto 3", "tasto 4", "tasto 5"] };
function buildAssetto(it: Item): View {
  const el = document.createElement("div");
  el.className = "panel assetto";
  el.hidden = true;
  let last: BoxQ | null = null;
  return {
    el,
    update() {
      const b = cfg.edit || !IN_APP ? demoBoxQ : boxQ;
      if (b === last) return;
      last = b;
      el.hidden = !b?.show;
      if (!b?.show) return;
      const [su, giu, ok] = b.keys;
      const keys = su && giu && ok ? `Su: ${esc(su)} · Giù: ${esc(giu)} · Conferma: ${esc(ok)}` : "Assegna i tre tasti in Rare Pit Wall, scheda Voce → Comandi rapidi, oppure dillo a voce";
      el.innerHTML = `${headHtml("Com'è l'auto?")}<div class="as-in"><p class="as-q">${esc(b.q)}</p><div class="as-o${b.many ? " many" : ""}">${b.opts
        .map((t, i) => `<span class="${i === b.sel ? "on" : ""}">${esc(t)}</span>`)
        .join("")}</div>${opt(it, "assetto", "keys") ? `<p class="as-k">${keys}</p>` : ""}</div>`;
      (el.querySelector(".r") as HTMLElement).textContent = b.step;
    },
  };
}

// ——— 1/1/2027 (bozza B): una regolazione alla volta sopra il garage ———
type GarRow = { page: string; name: string; value: string; now: string | null };
type Gar = { show: boolean; trial: boolean; rev: number; read: boolean; tot: number; rows: GarRow[] };
let garage: Gar | null = null;
const demoGar: Gar = { show: true, trial: false, rev: 0, read: true, tot: 6, rows: [{ page: "Telaio", name: "Ala posteriore", value: "6°", now: "5°" }, { page: "Freni", name: "Ripartizione dei freni", value: "53,0%", now: "52,5%" }, { page: "", name: "", value: "", now: "" }, { page: "", name: "", value: "", now: "" }] };
function buildGarage(it: Item): View {
  const el = document.createElement("div");
  el.className = "panel garage tab";
  el.hidden = true;
  let prev: Gar | null = null, ok: { r: GarRow; until: number } | null = null, drawn = "";
  const same = (a: GarRow, b: GarRow) => a.page === b.page && a.name === b.name;
  return {
    el,
    update() {
      const g = garage?.show ? garage : cfg.edit || !IN_APP ? demoGar : garage;
      // la voce che si vedeva è uscita dall'elenco: il programma l'ha letta giusta
      const was = prev?.rows[0];
      if (g && prev && g !== prev && was && g.read && g.rev === prev.rev && !g.rows.some((r) => same(r, was))) ok = { r: was, until: Date.now() + 1400 };
      if (g && prev && g.rev !== prev.rev) ok = null;
      if (!g?.show) prev = null;
      else if (g.read) prev = g;
      if (ok && Date.now() > ok.until) ok = null;
      const key = JSON.stringify([g, ok?.r]);
      if (key === drawn) return;
      drawn = key;
      el.hidden = !g?.show;
      if (!g?.show) return;
      const cur = ok?.r ?? g.rows[0], next = ok ? g.rows[0] : g.rows[1], left = g.rows.length;
      const body = !g.read
        ? `<div class="ga-end"><b>Non leggo il setup</b>Nel garage premi Apply. Servono le unità metriche di iRacing e valori uguali a destra e a sinistra.</div>`
        : !cur
          ? `<div class="ga-end ok"><b>${g.trial ? "Valore letto" : "Setup a posto"}</b>Salva il setup nel garage, poi puoi uscire.</div>`
          : `<div class="ga-in"><span class="ga-p">${esc(cur.page)}</span><b class="ga-n">${esc(cur.name)}</b><b class="ga-v${ok ? " ok" : ""}${cur.value.length > 12 ? " long" : ""}">${esc(cur.value)}</b><span class="muted">${ok ? "Letto dal programma" : cur.now ? `adesso ${esc(cur.now)}` : ""}</span>${g.tot > 1 ? `<div class="ga-bar">${Array.from({ length: g.tot }, (_, i) => `<i class="${i < g.tot - left ? "on" : ""}"></i>`).join("")}</div>` : ""}</div>
             ${opt(it, "garage", "next") && (next || g.tot > 1) ? `<div class="ga-f">${next ? `Poi: ${esc(next.name)}, <b>${esc(next.value)}</b>` : "È l'ultima."}</div>` : ""}`;
      el.innerHTML = headHtml("Da cambiare") + body;
      (el.querySelector(".r") as HTMLElement).textContent = left && g.read ? (left === 1 ? "1 voce" : `${left} voci`) : "";
    },
  };
}

// ——— Box del pit wall (P8.4): compare solo quando arriva un messaggio ———
let boxMsg: { author: string; text: string; at: number } | null = null;
function buildBox(it: Item): View {
  const el = document.createElement("div");
  el.className = "panel box";
  el.innerHTML = `<span class="tag">Box</span><b></b>${opt(it, "box", "author") ? `<span class="who"></span>` : ""}`;
  const ms = Number(opt(it, "box", "duration")) * 1000;
  el.hidden = true; // si vede solo quando arriva un messaggio
  let last = "";
  return {
    el,
    update() {
      const m = cfg.edit ? { author: "Lupini", text: "Gestisci la benzina", at: Date.now() } : boxMsg;
      const on = !!m && Date.now() - m.at < ms;
      const key = on && m ? `${m.at}` : "";
      if (key === last) return;
      last = key;
      el.hidden = !on;
      if (on && m) {
        (el.querySelector("b") as HTMLElement).textContent = m.text;
        const who = el.querySelector(".who") as HTMLElement | null;
        if (who) who.textContent = m.author;
      }
    },
  };
}

/** Relative e Classifica: le righe si aggiornano con le auto (10 volte al secondo) */
// ——— B2 (idee RaceLab, bozze approvate da Gianluca l'8/12/2026) ———
const g1c = (x: number) => Math.abs(x).toFixed(1).replace(".", ",");
const NSV = "http://www.w3.org/2000/svg";
function svgEl(tag: string, attrs: Record<string, string | number>): SVGElement {
  const e = document.createElementNS(NSV, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  return e;
}
function headHtml(title: string): string {
  return `<div class="head"><div class="pattern"></div><div class="stripes"></div><span class="mark"></span><span class="d t">${title}</span><span class="r"></span></div>`;
}

// Forza G: pallino della forza di adesso, scia corta e picco in ogni direzione (36 spicchi da 10°)
let gPeakReset = 0;
function buildForzaG(it: Item): View {
  const o = (k: string) => opt(it, "forzag", k);
  const max = Number(o("max")) || 3;
  const el = document.createElement("div");
  el.className = "panel forzag tab";
  el.innerHTML = `${headHtml("Forza G")}<svg viewBox="0 0 190 170"></svg><div class="nums"><span class="muted">Laterale <b>0,0</b></span><span class="muted"><i>Frenata</i> <b>0,0</b></span></div>`;
  const svg = el.querySelector("svg") as SVGSVGElement;
  const right = el.querySelector(".head .r") as HTMLElement;
  const nums = el.querySelector(".nums") as HTMLElement;
  if (!o("nums")) nums.hidden = true;
  const C = 85, R = 78;
  const k = R / max;
  const grid = svgEl("g", { fill: "none", stroke: "rgb(255 255 255 / .12)" });
  for (let g = 1; g <= max; g++) {
    grid.append(svgEl("circle", { cx: 95, cy: C, r: g * k }));
    const t = svgEl("text", { x: 99, y: C - g * k + 9, "font-size": 8, fill: "#8e86a0", stroke: "none" });
    t.textContent = `${g}G`;
    grid.append(t);
  }
  grid.append(svgEl("line", { x1: 17, y1: C, x2: 173, y2: C }), svgEl("line", { x1: 95, y1: C - R, x2: 95, y2: C + R }));
  const peakP = svgEl("polygon", { fill: "rgb(150 0 255 / .12)", stroke: "#b55cff", "stroke-width": 1, "stroke-dasharray": "3 3" });
  const trailG = svgEl("g", { fill: "#cf94ff" });
  const dot = svgEl("circle", { r: 6, fill: "#9600ff", stroke: "#fff", "stroke-width": 1.5, cx: 95, cy: C });
  svg.append(grid, peakP, trailG, dot);
  const bins = new Array(36).fill(0);
  let resetSeen = gPeakReset;
  const trail: [number, number][] = [];
  let frame = 0;
  const xy = (lat: number, lon: number): [number, number] => {
    const m = Math.hypot(lat, lon);
    const s = m > max ? max / m : 1; // oltre la scala resta sul bordo
    return [95 + lat * s * k, C + lon * s * k];
  };
  return {
    el,
    update(f) {
      if (resetSeen !== gPeakReset) {
        resetSeen = gPeakReset;
        bins.fill(0);
      }
      // iRacing: laterale positivo a sinistra, longitudinale negativo in frenata → frenata in alto
      const lat = f.latG ?? 0, lon = f.longG ?? 0;
      const m = Math.hypot(lat, lon);
      if (f.onTrack && m > 0.05 && m < 8) {
        const b = Math.round(((Math.atan2(lon, lat) * 180) / Math.PI + 360) / 10) % 36;
        if (m > bins[b]) bins[b] = m;
      }
      const [x, y] = xy(lat, lon);
      dot.setAttribute("cx", x.toFixed(1));
      dot.setAttribute("cy", y.toFixed(1));
      if (o("trail") && ++frame % 3 === 0) {
        trail.push([x, y]);
        if (trail.length > 8) trail.shift();
        trailG.innerHTML = trail.map(([a, b], i) => `<circle cx="${a.toFixed(1)}" cy="${b.toFixed(1)}" r="${1.4 + i * 0.12}" opacity="${((i + 1) / trail.length) * 0.7}"/>`).join("");
      }
      const peak = Math.max(...bins);
      if (o("peak") && peak > 0) {
        peakP.setAttribute("points", bins.map((v, i) => {
          const a = (i * 10 * Math.PI) / 180;
          const [px, py] = xy(Math.cos(a) * v, Math.sin(a) * v);
          return `${px.toFixed(1)},${py.toFixed(1)}`;
        }).join(" "));
      } else peakP.setAttribute("points", "");
      right.textContent = peak > 0 ? `picco ${g1c(peak)}` : "";
      if (o("nums")) {
        const [a, b] = nums.querySelectorAll("b");
        a.textContent = g1c(lat);
        b.textContent = g1c(lon);
        (nums.querySelector("i") as HTMLElement).textContent = lon < -0.05 ? "Frenata" : lon > 0.05 ? "Accel." : "Frenata";
      }
    },
  };
}

// Grafico dei tempi: i tuoi giri della sessione (si ricordano anche se l'overlay si ridisegna)
type LapRec = { n: number; t: number; dirty: boolean; skip: boolean };
const lapRecs: LapRec[] = [];
let lapRecSess = "";
let lapRecC = -1;
let lapPit = false;
let lapPending: { n: number; at: number; skip: boolean; prevLast: number } | null = null;
/** Registra i giri dalla tua auto: escluso giro con il box (entrata e uscita) e primo giro della gara */
function recordLaps(s: Slow | null, cars: Car[] | null) {
  if (!s || !cars) return;
  const me = cars.find((c) => c.i === s.me);
  if (!me) return;
  if (s.session !== lapRecSess) {
    lapRecSess = s.session;
    lapRecs.length = 0;
    lapRecC = me.lapc;
    lapPit = me.pit;
    lapPending = null;
  }
  if (me.pit) lapPit = true;
  if (me.lapc > lapRecC && lapRecC >= 0) {
    const skip = lapPit || me.pit || (s.session === "Race" && me.lapc <= 1);
    lapPending = { n: me.lapc, at: Date.now(), skip, prevLast: me.last };
    lapPit = me.pit;
  }
  lapRecC = me.lapc;
  // il tempo ufficiale del giro arriva con un attimo di ritardo
  if (lapPending && (me.last !== lapPending.prevLast || Date.now() - lapPending.at > 3000)) {
    if (me.last > 0 && !lapRecs.some((r) => r.n === lapPending!.n)) lapRecs.push({ n: lapPending.n, t: me.last, dirty: !!me.dirty, skip: lapPending.skip });
    lapPending = null;
  }
}
function buildGrafico(it: Item): View {
  const o = (k: string) => opt(it, "grafico", k);
  const el = document.createElement("div");
  el.className = "panel grafico tab";
  el.innerHTML = `${headHtml("Tempi della sessione")}<svg viewBox="0 0 360 150"></svg>${o("legend") ? `<div class="leg muted"><span><i style="background:var(--lap-best)"></i>migliore</span><span><i style="background:var(--lap-pb)"></i>ti migliori</span>${o("dirty") ? `<span><i class="ring"></i>giro sporco</span>` : ""}${o("sbest") ? `<span>- - migliore della sessione</span>` : ""}</div>` : ""}`;
  const svg = el.querySelector("svg") as SVGSVGElement;
  const right = el.querySelector(".head .r") as HTMLElement;
  let drawn = "";
  return {
    el,
    update(_f, s) {
      const sl = s ?? lastSlow;
      // anteprima e «sposta» senza iRacing: giri di esempio
      if (!live && (!IN_APP || cfg.edit)) {
        if (!lapRecs.length) [106.4, 105.9, 106.6, 105.8, 105.7, 106.1, 105.55, 105.45, 105.62, 105.39, 105.5, 105.44].forEach((t, i) => lapRecs.push({ n: i + 2, t, dirty: i === 2, skip: false }));
      } else recordLaps(sl, lastCars);
      const n = o("n") === "all" ? 999 : Number(o("n")) || 20;
      const list = lapRecs.filter((r) => !r.skip && (o("dirty") || !r.dirty)).slice(-n);
      const clean = list.filter((r) => !r.dirty);
      right.textContent = `${clean.length} ${clean.length === 1 ? "giro" : "giri"}`;
      const key = `${list.map((r) => `${r.n}:${r.t}:${r.dirty}`).join(",")}|${sl?.sessionBest}`;
      if (key === drawn) return;
      drawn = key;
      if (!clean.length) {
        svg.innerHTML = `<text x="180" y="78" text-anchor="middle" font-size="11" fill="#8e86a0">I tempi compaiono dopo il primo giro buono</text>`;
        return;
      }
      const ts = clean.map((r) => r.t);
      let lo = Math.min(...ts), hi = Math.max(...ts);
      const sb = o("sbest") && sl?.sessionBest && sl.sessionBest > 0 ? sl.sessionBest : null;
      if (sb && sb < lo && lo - sb < 3) lo = sb;
      const pad = Math.max(0.3, (hi - lo) * 0.15);
      lo -= pad;
      hi += pad;
      const X0 = 50, X1 = 350, Y0 = 14, Y1 = 128;
      const x = (i: number) => (list.length === 1 ? (X0 + X1) / 2 : X0 + (i / (list.length - 1)) * (X1 - X0));
      const y = (t: number) => Y1 - ((Math.min(hi, Math.max(lo, t)) - lo) / (hi - lo)) * (Y1 - Y0); // più veloce = più in basso
      const best = Math.min(...ts);
      let parts = "";
      for (const v of [hi - pad, (hi + lo) / 2, lo + pad]) parts += `<line x1="${X0 - 6}" y1="${y(v).toFixed(1)}" x2="${X1}" y2="${y(v).toFixed(1)}" stroke="rgb(255 255 255 / .07)"/><text x="4" y="${(y(v) + 3).toFixed(1)}" font-size="9" fill="#8e86a0">${lapTime(v, 1)}</text>`;
      if (sb && sb >= lo) parts += `<line x1="${X0 - 6}" y1="${y(sb).toFixed(1)}" x2="${X1}" y2="${y(sb).toFixed(1)}" stroke="#b55cff" stroke-dasharray="4 3" opacity=".7"/>`;
      const pts = list.map((r, i) => (r.dirty ? null : `${x(i).toFixed(1)},${y(r.t).toFixed(1)}`)).filter(Boolean);
      parts += `<polyline fill="none" stroke="#c9c2d4" stroke-width="1.5" opacity=".6" points="${pts.join(" ")}"/>`;
      let run = Infinity;
      list.forEach((r, i) => {
        const cx = x(i).toFixed(1), cy = y(r.t).toFixed(1);
        if (r.dirty) parts += `<circle cx="${cx}" cy="${cy}" r="3.5" fill="none" stroke="#ff4d6a" stroke-width="1.5"/>`;
        else if (r.t === best) parts += `<circle cx="${cx}" cy="${cy}" r="4.5" fill="#b55cff" stroke="#fff" stroke-width="1"/>`;
        else parts += `<circle cx="${cx}" cy="${cy}" r="${r.t < run ? 3.5 : 3}" fill="${r.t < run ? "#3ddc84" : "#c9c2d4"}"/>`;
        if (!r.dirty && r.t < run) run = r.t;
      });
      const step = Math.max(1, Math.ceil(list.length / 8));
      list.forEach((r, i) => {
        if (i % step === 0 || i === list.length - 1) parts += `<text x="${x(i).toFixed(1)}" y="144" font-size="8.5" fill="#8e86a0" text-anchor="middle">${r.n}</text>`;
      });
      svg.innerHTML = parts;
    },
  };
}

// Avviso di chi arriva: classe più veloce o chi ti doppia, entro qualche secondo dietro di te
function buildArriva(it: Item): View {
  const o = (k: string) => opt(it, "arriva", k);
  const secs = Number(o("secs")) || 3;
  const el = document.createElement("div");
  el.className = "panel arriva tab";
  el.innerHTML = `<svg class="arr" viewBox="0 0 34 34"><path d="M17 31 L4 12 H12 V3 H22 V12 H30 Z"/></svg><div><div class="l1"></div><div class="l2"><b></b> <span></span></div></div>`;
  const path = el.querySelector("path") as SVGPathElement;
  const l1 = el.querySelector(".l1") as HTMLElement;
  const who = el.querySelector(".l2 b") as HTMLElement;
  const info = el.querySelector(".l2 span") as HTMLElement;
  let shownCar = -1;
  const said = new Map<number, number>();
  const beep = () => {
    try {
      const ac = new AudioContext();
      const os = ac.createOscillator(), g = ac.createGain();
      os.frequency.value = 880;
      g.gain.setValueAtTime(0.15, ac.currentTime);
      g.gain.exponentialRampToValueAtTime(0.001, ac.currentTime + 0.25);
      os.connect(g).connect(ac.destination);
      os.start();
      os.stop(ac.currentTime + 0.25);
      os.onended = () => ac.close();
    } catch {
      /* niente audio */
    }
  };
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      const cars = lastCars;
      let hit: { c: Car; dt: number; kind: "cls" | "lap" } | null = null;
      if (sl && cars) {
        const me = cars.find((c) => c.i === sl.me);
        const myD = driverOf(sl.me);
        if (me && myD && f.onTrack) {
          const L = myD.classLap || sl.bestLap || 90;
          for (const c of cars) {
            if (c.i === me.i || c.pit || c.surf === -1 || c.lap < 0) continue;
            const d = driverOf(c.i);
            if (!d) continue;
            // positivo: l'auto è dietro di te (R0, 10/12/2026: dal cronometro del programma, se c'è)
            let dt = c.rel != null ? -c.rel : me.est - c.est;
            while (dt > L / 2) dt -= L;
            while (dt < -L / 2) dt += L;
            const limit = c.i === shownCar ? secs + 0.5 : secs;
            if (dt <= 0 || dt > limit) continue;
            const faster = d.classId !== myD.classId && d.classLap > 0 && myD.classLap > 0 && d.classLap < myD.classLap * 0.98;
            const lapping = (c.prog != null && c.prog >= 0 ? c.prog : c.lap + c.pct) - (me.prog != null && me.prog >= 0 ? me.prog : me.lap + me.pct) > 0.5;
            if (!faster && !lapping) continue;
            if (!hit || dt < hit.dt) hit = { c, dt, kind: faster ? "cls" : "lap" };
          }
        }
      }
      if (!hit && cfg.edit && !live) hit = { c: { i: -2, pos: 1, cpos: 1 } as Car, dt: 1.2, kind: "cls" };
      el.hidden = !hit;
      if (!hit) {
        shownCar = -1;
        return;
      }
      const d = driverOf(hit.c.i);
      const isNew = hit.c.i !== shownCar;
      shownCar = hit.c.i;
      el.classList.toggle("lap", hit.kind === "lap");
      path.setAttribute("fill", hit.kind === "cls" ? "#ffc93c" : "#4da3ff");
      l1.textContent = hit.kind === "cls" ? "Classe più veloce in arrivo" : "Sta per doppiarti";
      const name = d ? (hit.kind === "cls" ? `${d.className} #${d.number}` : `P${hit.c.cpos || hit.c.pos} ${d.name}`) : "GT3 #44";
      who.textContent = `${name} · ${g1c(hit.dt)} s`;
      const lm = sl?.trackLenM;
      const side = f.carLr === 2 || f.carLr === 5 ? ", a sinistra" : f.carLr === 3 || f.carLr === 6 ? ", a destra" : "";
      info.textContent = hit.c.i === -2 ? "85 m dietro, a sinistra" : lm && L_pct(hit.c, sl) != null ? `${Math.round(L_pct(hit.c, sl)! * lm)} m dietro${side}` : `dietro${side}`;
      if (isNew && live) {
        if (o("sound")) beep();
        const last = said.get(hit.c.i) ?? 0;
        if (o("voice") && IN_APP && Date.now() - last > 30000) {
          said.set(hit.c.i, Date.now());
          invoke("overlay_say", { text: hit.kind === "cls" ? "Classe più veloce dietro" : "Ti stanno per doppiare" });
        }
      }
    },
  };
}
/** distanza in frazione di giro tra te e un'auto dietro */
function L_pct(c: Car, sl: Slow | null): number | null {
  const me = lastCars?.find((x) => x.i === sl?.me);
  if (!me) return null;
  let d = me.pct - c.pct;
  if (d < 0) d += 1;
  return d > 0.5 ? null : d;
}

// ——— B3 (idee RaceLab, bozze approvate da Gianluca l'8/12/2026) ———
function beepTone(freq = 880, dur = 0.25) {
  try {
    const ac = new AudioContext();
    const os = ac.createOscillator(), g = ac.createGain();
    os.frequency.value = freq;
    g.gain.setValueAtTime(0.15, ac.currentTime);
    g.gain.exponentialRampToValueAtTime(0.001, ac.currentTime + dur);
    os.connect(g).connect(ac.destination);
    os.start();
    os.stop(ac.currentTime + dur);
    os.onended = () => ac.close();
  } catch {
    /* niente audio */
  }
}
const demoMode = () => !live && (!IN_APP || cfg.edit);

// Aiuto ai box: metri alla piazzola, velocità e limite; all'uscita temperatura e usura delle gomme
const TYRE_NAMES = ["Ant. sx", "Ant. dx", "Post. sx", "Post. dx"];
const tyreColor = (t: number) => (t < 60 ? "#4da3ff" : t < 90 ? "#3ddc84" : t < 105 ? "#ffc93c" : "#ff4d6a");
function buildAiBox(it: Item): View {
  const o = (k: string) => opt(it, "aibox", k);
  const el = document.createElement("div");
  el.className = "panel aibox tab";
  el.innerHTML = `${headHtml("Ai box")}<div class="pad"><div class="dist"><span class="muted">Alla piazzola</span><b>${dash}</b></div><div class="bar"><i></i><em></em></div><div class="spd"><span class="muted">Velocità <b>${dash}</b></span><span class="st"></span></div><div class="tyres"></div></div>`;
  const right = el.querySelector(".head .r") as HTMLElement;
  const distL = el.querySelector(".dist span") as HTMLElement;
  const distB = el.querySelector(".dist b") as HTMLElement;
  const bar = el.querySelector(".bar") as HTMLElement;
  const fill = el.querySelector(".bar i") as HTMLElement;
  const spdB = el.querySelector(".spd b") as HTMLElement;
  const st = el.querySelector(".spd .st") as HTMLElement;
  const tyres = el.querySelector(".tyres") as HTMLElement;
  let wasPit = false, stopped = false, d0 = 0, tyresUntil = 0, over = false, lastBeep = 0;
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      const demo = demoMode();
      const onPit = demo || !!f.onPitRoad;
      const now = Date.now();
      if (onPit && !wasPit) {
        stopped = false;
        d0 = 0;
      }
      if (!onPit && wasPit && stopped) tyresUntil = now + 10000; // gomme ancora 10 secondi dopo la corsia box
      wasPit = onPit;
      if (onPit && f.speedKmh < 2) stopped = true;
      const showTyres = o("tyres") && (demo || (stopped && (f.speedKmh > 2 || !onPit)) || now < tyresUntil);
      el.hidden = !onPit && now >= tyresUntil;
      if (el.hidden) return;
      const lim = demo ? 60 : sl?.pitLimitKmh ?? null;
      right.textContent = lim ? `limite ${Math.round(lim)} km/h` : "";
      // metri alla piazzola (dopo la sosta: verso l'uscita)
      let dist: number | null = null;
      if (demo) dist = 86;
      else if (sl?.pitStallPct != null && sl.trackLenM) {
        let p = sl.pitStallPct - f.lapPct;
        if (p < 0) p += 1;
        dist = p > 0.5 ? 0 : p * sl.trackLenM; // oltre metà giro: la piazzola è già passata
      }
      if (stopped && !demo) {
        distL.textContent = "Verso l'uscita";
        distB.textContent = "";
        bar.hidden = true;
      } else {
        distL.textContent = "Alla piazzola";
        distB.textContent = dist == null ? dash : `${Math.round(dist)} m`;
        bar.hidden = dist == null;
        if (dist != null) {
          if (dist > d0) d0 = dist;
          fill.style.width = demo ? "72%" : `${d0 > 0 ? Math.max(0, Math.min(100, (1 - dist / d0) * 100)) : 100}%`;
        }
      }
      const v = demo ? 58 : f.speedKmh;
      const isOver = lim != null && v > lim + 0.5;
      spdB.textContent = `${Math.round(v)} km/h`;
      spdB.className = isOver ? "bad" : "pb";
      st.textContent = lim == null ? "" : isOver ? "sopra il limite!" : "ok, sotto il limite";
      st.className = isOver ? "bad" : "pb";
      el.classList.toggle("over", isOver);
      if (isOver && !over && o("sound") && live && now - lastBeep > 2000) {
        lastBeep = now;
        beepTone(660, 0.35);
      }
      over = isOver;
      tyres.hidden = !showTyres;
      if (showTyres) {
        const temp = demo ? [[82, 91, 95], [94, 90, 84], [80, 86, 88], [87, 85, 79]] : sl?.tyreTemp ?? [];
        const wear = demo ? [[0.93, 0.94, 0.95], [0.92, 0.91, 0.93], [0.95, 0.96, 0.95], [0.94, 0.95, 0.94]] : sl?.tyreWear ?? [];
        const html = temp.length === 4
          ? temp.map((t3, i) => `<div class="tyre"><span class="muted">${TYRE_NAMES[i]}</span><div class="t3">${t3.map((t) => `<span style="background:${tyreColor(t)}">${Math.round(t)}</span>`).join("")}</div><span class="muted">usura <b>${wear[i] ? `${Math.round(Math.min(...wear[i]) * 100)}%` : dash}</b></span></div>`).join("")
          : "";
        if (html !== tyres.dataset.html) {
          tyres.dataset.html = html;
          tyres.innerHTML = html;
        }
      }
    },
  };
}

// Andamento dei distacchi: a ogni giro il distacco da chi ti precede e da chi ti segue nella tua classe
type GapRec = { lap: number; ahead: number | null; aIdx: number; behind: number | null; bIdx: number; mate: number | null };
const gapRecs: GapRec[] = [];
let gapSess = "";
let gapLapc = -1;
function recordGaps(s: Slow | null, cars: Car[] | null) {
  if (!s || !cars) return;
  const me = cars.find((c) => c.i === s.me);
  const myD = driverOf(s.me);
  if (!me || !myD) return;
  if (s.session !== gapSess) {
    gapSess = s.session;
    gapRecs.length = 0;
    gapLapc = me.lapc;
  }
  if (me.lapc <= gapLapc) return;
  gapLapc = me.lapc;
  const same = cars.filter((c) => c.lap >= 0 && driverOf(c.i)?.classId === myD.classId);
  const ahead = same.find((c) => c.cpos === me.cpos - 1);
  const behind = same.find((c) => c.cpos === me.cpos + 1);
  const mate = same.find((c) => c.i !== me.i && driverOf(c.i)?.rare);
  gapRecs.push({
    lap: me.lapc,
    // R0 (10/12/2026): intervallo dal cronometro del programma, se c'è
    ahead: ahead ? me.int ?? (me.f2 >= ahead.f2 ? me.f2 - ahead.f2 : null) : null, aIdx: ahead?.i ?? -1,
    behind: behind ? behind.int ?? (behind.f2 >= me.f2 ? behind.f2 - me.f2 : null) : null, bIdx: behind?.i ?? -1,
    mate: mate ? mate.f2 - me.f2 : null,
  });
  if (gapRecs.length > 60) gapRecs.shift();
}
/** quanto cambia un distacco a giro (media degli ultimi 5 giri della stessa auto) */
function gapRate(list: GapRec[], k: "ahead" | "behind"): number | null {
  const idx = k === "ahead" ? "aIdx" : "bIdx";
  const last = list[list.length - 1];
  if (!last || last[k] == null) return null;
  const same = list.filter((r) => r[idx] === last[idx] && r[k] != null).slice(-5);
  if (same.length < 2) return null;
  return (same[same.length - 1][k]! - same[0][k]!) / (same[same.length - 1].lap - same[0].lap);
}
function buildDistacchi(it: Item): View {
  const o = (k: string) => opt(it, "distacchi", k);
  const n = Number(o("n")) || 10;
  const el = document.createElement("div");
  el.className = "panel distacchi tab";
  el.innerHTML = `${headHtml("Distacchi")}<svg viewBox="0 0 360 150"></svg><div class="foot muted"></div>`;
  (el.querySelector(".head .r") as HTMLElement).textContent = `ultimi ${n} giri`;
  const svg = el.querySelector("svg") as SVGSVGElement;
  const foot = el.querySelector(".foot") as HTMLElement;
  if (!o("trend")) foot.hidden = true;
  let drawn = "";
  return {
    el,
    update(_f, s) {
      const sl = s ?? lastSlow;
      if (demoMode()) {
        if (!gapRecs.length) for (let i = 0; i < 10; i++) gapRecs.push({ lap: 12 + i, ahead: 3.3 - i * 0.31, aIdx: 4, behind: 3.4 - i * 0.31, bIdx: 6, mate: 1.6 + i * 0.08 });
      } else recordGaps(sl, lastCars);
      const race = demoMode() || sl?.session === "Race";
      const list = gapRecs.slice(-n);
      const key = `${race}|${list.map((r) => `${r.lap}:${r.ahead}:${r.behind}:${r.mate}`).join(",")}`;
      if (key === drawn) return;
      drawn = key;
      if (!race || list.length < 1) {
        svg.innerHTML = `<text x="180" y="78" text-anchor="middle" font-size="11" fill="#8e86a0">${race ? "I distacchi compaiono dopo il primo giro" : "Solo in gara"}</text>`;
        foot.innerHTML = "";
        return;
      }
      const vals = list.flatMap((r) => [r.ahead, r.behind, o("mate") ? r.mate : null]).filter((v): v is number => v != null).map(Math.abs);
      const max = Math.max(1, Math.ceil(Math.max(0, ...vals)));
      const X0 = 38, X1 = 346, C = 75, H = 56;
      const x = (i: number) => (list.length === 1 ? X1 : X0 + 6 + (i / (list.length - 1)) * (X1 - X0 - 6));
      const y = (g: number) => C + Math.max(-1, Math.min(1, g / max)) * H; // davanti in alto (negativo), dietro in basso
      const line = (get: (r: GapRec) => number | null, idx: ((r: GapRec) => number) | null, color: string, extra = "") => {
        let out = "", pts: string[] = [], prev = -99;
        list.forEach((r, i) => {
          const v = get(r);
          const id2 = idx ? idx(r) : 0;
          if (v == null || (idx && id2 !== prev && pts.length)) {
            if (pts.length) out += `<polyline fill="none" stroke="${color}" stroke-width="2" ${extra} points="${pts.join(" ")}"/>`;
            pts = [];
          }
          if (v != null) pts.push(`${x(i).toFixed(1)},${y(v).toFixed(1)}`);
          prev = id2;
        });
        if (pts.length) out += `<polyline fill="none" stroke="${color}" stroke-width="2" ${extra} points="${pts.join(" ")}"/>`;
        return out;
      };
      const g1s = (v: number) => `${g1c(v)} s`;
      let p = `<g font-size="9" fill="#8e86a0"><text x="6" y="${C - H + 3}">+${max} s</text><text x="6" y="${C + 3}">0</text><text x="6" y="${C + H + 3}">-${max} s</text></g>`;
      p += `<g stroke="rgb(255 255 255 / .07)"><line x1="${X0}" y1="${C - H}" x2="350" y2="${C - H}"/><line x1="${X0}" y1="${C + H}" x2="350" y2="${C + H}"/></g>`;
      p += `<line x1="${X0}" y1="${C}" x2="350" y2="${C}" stroke="#9600ff" stroke-width="2"/><text x="346" y="${C - 5}" font-size="9" fill="#cf94ff" text-anchor="end">tu</text>`;
      p += line((r) => (r.ahead == null ? null : -r.ahead), (r) => r.aIdx, "#3ddc84");
      p += line((r) => r.behind, (r) => r.bIdx, "#ff4d6a");
      if (o("mate")) p += line((r) => r.mate, null, "#cf94ff", `stroke-dasharray="4 3" opacity=".8"`);
      const last = list[list.length - 1];
      const pos = (i: number) => (demoMode() ? null : lastCars?.find((c) => c.i === i)?.cpos ?? null);
      if (last.ahead != null) p += `<text x="346" y="${(y(-last.ahead) - 6).toFixed(1)}" font-size="9" fill="#3ddc84" text-anchor="end">${demoMode() ? "P5" : pos(last.aIdx) ? `P${pos(last.aIdx)}` : ""} · ${g1s(last.ahead)}</text>`;
      if (last.behind != null) p += `<text x="346" y="${(y(last.behind) + 13).toFixed(1)}" font-size="9" fill="#ff4d6a" text-anchor="end">${demoMode() ? "P7" : pos(last.bIdx) ? `P${pos(last.bIdx)}` : ""} · ${g1s(last.behind)}</text>`;
      const step = Math.max(1, Math.ceil(list.length / 6));
      list.forEach((r, i) => {
        if (i % step === 0 || i === list.length - 1) p += `<text x="${x(i).toFixed(1)}" y="146" font-size="8.5" fill="#8e86a0" text-anchor="middle">${r.lap}</text>`;
      });
      svg.innerHTML = p;
      if (o("trend")) {
        const ra = gapRate(list, "ahead"), rb = gapRate(list, "behind");
        const bits: string[] = [];
        if (ra != null) bits.push(ra <= 0 ? `Chi è davanti: ti avvicini di <b class="pb">${g1s(ra)}</b> a giro` : `Chi è davanti: si allontana di <b class="bad">${g1s(ra)}</b> a giro`);
        if (rb != null) bits.push(rb <= 0 ? `chi è dietro: ti prende <b class="bad">${g1s(rb)}</b> a giro` : `chi è dietro: perde <b class="pb">${g1s(rb)}</b> a giro`);
        foot.innerHTML = bits.join(" · ");
      }
    },
  };
}

// Direzione gara: bandiere e avvisi scritti in chiaro, l'ultimo in alto
type RcMsg = { at: number; color: string; title: string; sub: string };
const RC_FLAGS: [number, string, string, (s: Slow) => string][] = [
  [0x20000, "#000", "Squalificato", () => "Bandiera nera: sei fuori dalla gara"],
  [0x10000, "#000", "Bandiera nera · penalità", () => "Passa dai box a scontare la penalità"],
  [0x80000, "#000", "Avvertimento", () => "Guida scorretta o limiti della pista: alla prossima penalità"],
  [0x100000, "#ff8a00", "Auto da riparare", () => "Danni gravi: vai ai box a riparare"],
  [0x4000 | 0x8000, "#ffc93c", "Safety car", () => "Pista neutralizzata: rallenta e resta in fila"],
  [0x8 | 0x100, "#ffc93c", "Bandiera gialla", (s) => yellowWhere(s)],
  [0x4, "#3ddc84", "Pista libera", () => "Bandiera verde"],
  [0x2, "#fff", "Ultimo giro", () => "Bandiera bianca"],
  [0x1, "chk", "Bandiera a scacchi", () => "Fine della gara"],
];
function yellowWhere(s: Slow): string {
  const me = lastCars?.find((c) => c.i === s.me);
  const off = (lastCars ?? []).filter((c) => c.surf === 0 && c.lap >= 0 && c.i !== s.me);
  if (!off.length) return "Niente sorpassi";
  // l'auto fuori pista più vicina davanti a te
  const ahead = (c: Car) => (me ? (c.pct - me.pct + 1) % 1 : c.pct);
  const c = off.sort((a, b) => ahead(a) - ahead(b))[0];
  const sec = s.sectors?.length ? s.sectors.filter((p) => p <= c.pct).length : 0;
  const lm = s.trackLenM && me ? ` · ${Math.round(ahead(c) * s.trackLenM)} m davanti a te` : "";
  return `Auto fuori pista${sec ? ` nel settore ${sec}` : ""}${lm} · niente sorpassi`;
}
const INC_WHAT: Record<number, string> = { 1: "Fuori pista", 2: "Perdita di controllo", 4: "Contatto" };
function buildDirezione(it: Item): View {
  const o = (k: string) => opt(it, "direzione", k);
  const secs = (Number(o("secs")) || 10) * 1000;
  const max = Number(o("max")) || 3;
  const el = document.createElement("div");
  el.className = "panel direzione tab";
  el.innerHTML = `${headHtml("Direzione gara")}<div class="msgs"></div>`;
  const right = el.querySelector(".head .r") as HTMLElement;
  const box = el.querySelector(".msgs") as HTMLElement;
  const msgs: RcMsg[] = [];
  let prevFlags = -1, prevInc = -1, sess = "";
  const add = (m: Omit<RcMsg, "at">) => {
    msgs.unshift({ ...m, at: Date.now() });
    if (msgs.length > 6) msgs.pop();
    if (o("sound") && live) beepTone(990, 0.2);
  };
  return {
    el,
    update(_f, s) {
      const sl = s ?? lastSlow;
      const now = Date.now();
      if (demoMode()) {
        if (!msgs.length || now - msgs[msgs.length - 1].at > secs - 500) {
          msgs.length = 0;
          msgs.push(
            { at: now, color: "#ffc93c", title: "Bandiera gialla", sub: "Auto fuori pista nel settore 2 · 340 m davanti a te · niente sorpassi" },
            { at: now - 2000, color: "#000", title: "Avvertimento", sub: "Guida scorretta o limiti della pista: alla prossima penalità" },
            { at: now - 4000, color: "#3ddc84", title: "Pista libera", sub: "Bandiera verde" },
          );
        }
      } else if (sl) {
        if (sl.session !== sess) {
          sess = sl.session;
          prevFlags = sl.flags;
          prevInc = sl.incidents;
          msgs.length = 0;
        }
        const added = sl.flags & ~prevFlags;
        if (prevFlags >= 0 && added) {
          for (const [bits, color, title, sub] of RC_FLAGS) {
            if (added & bits) {
              add({ color, title, sub: sub(sl) });
              if (bits === 0x20000) break; // la squalifica comprende la nera
            }
          }
        }
        prevFlags = sl.flags;
        if (o("inc") && prevInc >= 0 && sl.incidents > prevInc) {
          const d = sl.incidents - prevInc;
          const lim = sl.incLimit;
          add({ color: "#ff4d6a", title: `${INC_WHAT[d] ?? "Incidente"} · +${d}x`, sub: lim ? `Incidenti ${sl.incidents} su ${lim} · ancora ${Math.max(0, lim - sl.incidents)} prima della squalifica` : `Incidenti in tutto: ${sl.incidents}` });
        }
        prevInc = sl.incidents;
      }
      right.textContent = sl ? `giro ${sl.lap}` : "";
      const vis = msgs.filter((m) => now - m.at < secs).slice(0, max);
      el.hidden = !vis.length;
      const html = vis.map((m, i) => `<div class="msg${i ? " old" : ""}" style="opacity:${i ? 0.5 : Math.min(1, (secs - (now - m.at)) / 1500 + 0.3).toFixed(2)}"><span class="fl ${m.color === "chk" ? "chk" : ""}" style="${m.color === "chk" ? "" : `background:${m.color}`}"></span><div><b>${esc(m.title)}</b><small>${esc(m.sub)}</small></div></div>`).join("");
      if (html !== box.dataset.html) {
        box.dataset.html = html;
        box.innerHTML = html;
      }
    },
  };
}

// Delta lungo il giro: il delta disegnato su tutto il giro, con le curve dove perdi di più
function buildDeltaGiro(it: Item): View {
  const o = (k: string) => opt(it, "deltagiro", k);
  const worst = Number(o("worst")) || 2;
  const el = document.createElement("div");
  el.className = "panel deltagiro tab";
  el.innerHTML = `${headHtml("Delta lungo il giro")}<svg viewBox="0 0 400 130"></svg>`;
  const right = el.querySelector(".head .r") as HTMLElement;
  const svg = el.querySelector("svg") as SVGSVGElement;
  let cur: [number, number][] = [];
  let prev: [number, number][] = [];
  let lastPct = -1, lastDraw = 0;
  const REF_NAME: Record<string, string> = { best: "sul tuo migliore", session: "sul migliore della sessione", last: "sul giro scorso", mate: "sul compagno", alltime: "sul tuo record" };
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      const r0 = String(opt(item(cfg, "delta"), "delta", "reference") || "best");
      const r = (r0 === "mate" && f.deltaMate == null) || (r0 === "alltime" && f.deltaAlltime == null) ? "best" : r0;
      right.textContent = REF_NAME[r] ?? "";
      const { d } = computeDelta(r, f, sl);
      if (lastPct >= 0 && f.lapPct < lastPct - 0.5) {
        if (cur.length > 20) prev = cur;
        cur = [];
      }
      if (demoMode() && !prev.length) prev = Array.from({ length: 120 }, (_, i) => [i / 119, Math.sin(i / 14) * 0.08 + i * 0.0021 - 0.03] as [number, number]);
      if (d != null && f.onTrack && (!cur.length || f.lapPct - cur[cur.length - 1][0] > 0.002)) cur.push([f.lapPct, d]);
      lastPct = f.lapPct;
      const now = performance.now();
      if (now - lastDraw < 100) return;
      lastDraw = now;
      const all = [...cur, ...(o("prev") ? prev : [])].map((p) => Math.abs(p[1]));
      const rng = Math.max(0.2, Math.ceil(Math.max(0, ...all) * 10) / 10);
      const X0 = 36, X1 = 392, C = 65, H = 48;
      const x = (p: number) => X0 + p * (X1 - X0);
      const y = (v: number) => C - Math.max(-1, Math.min(1, v / rng)) * H; // più lento = più in alto
      const path = (pts: [number, number][]) => pts.map((p, i) => `${i ? "L" : "M"}${x(p[0]).toFixed(1)} ${y(p[1]).toFixed(1)}`).join("");
      const lbl = (v: number) => v.toFixed(1).replace(".", ",");
      let p = `<g font-size="9" fill="#8e86a0"><text x="4" y="${C - H + 3}">+${lbl(rng)}</text><text x="4" y="${C + 3}">0</text><text x="4" y="${C + H + 3}">-${lbl(rng)}</text></g>`;
      const c = coachOf(f);
      if (c?.zones) {
        const loss = c.loss.map((l, i) => [l ?? 0, i] as [number, number]).filter(([l, i]) => l > 0.02 && c.zones![i]).sort((a, b) => b[0] - a[0]).slice(0, worst);
        const bad = new Set(loss.map(([, i]) => i));
        let lastX = -99;
        c.zones.forEach(([zs, ze], i) => {
          const mid = x((zs + ze) / 2);
          const room = mid - lastX > (bad.has(i) ? 0 : 24);
          if (bad.has(i) || room) lastX = mid;
          if (bad.has(i)) {
            p += `<rect x="${x(zs).toFixed(1)}" y="${C - H}" width="${Math.max(4, x(ze) - x(zs)).toFixed(1)}" height="${2 * H}" fill="rgb(255 77 106 / .14)"/>`;
            p += `<text x="${mid.toFixed(1)}" y="126" font-size="9" fill="#ff4d6a" text-anchor="middle">C${i + 1} +${(c.loss[i] ?? 0).toFixed(2).replace(".", ",")}</text>`;
          } else if (room) p += `<text x="${mid.toFixed(1)}" y="126" font-size="8.5" fill="#8e86a0" text-anchor="middle">C${i + 1}</text>`;
        });
      }
      p += `<line x1="${X0}" y1="${C}" x2="${X1}" y2="${C}" stroke="rgb(255 255 255 / .2)"/>`;
      if (o("prev") && prev.length) p += `<path d="${path(prev)}" fill="none" stroke="#8e86a0" stroke-width="1.5" opacity=".5"/>`;
      if (cur.length > 1) p += `<path d="${path(cur)}" fill="none" stroke="#fff" stroke-width="2"/>`;
      const last = cur[cur.length - 1];
      if (last) p += `<circle cx="${x(last[0]).toFixed(1)}" cy="${y(last[1]).toFixed(1)}" r="3.5" fill="${last[1] > 0 ? "#ff4d6a" : "#3ddc84"}"/>`;
      p += `<line x1="${x(f.lapPct).toFixed(1)}" y1="${C - H}" x2="${x(f.lapPct).toFixed(1)}" y2="${C + H}" stroke="#9600ff" stroke-dasharray="3 3"/>`;
      svg.innerHTML = p;
    },
  };
}

// Velocità in curva: minima di ogni curva del Coach contro il riferimento del Coach
type VcRow = { i: number; min: number; exit: number | null };
// ——— Novità del 10/12/2026 (bozze approvate da Gianluca) ———

// R1 · Testa a testa: i tuoi settori contro chi ti precede e chi ti segue (e il compagno), per sapere dove attaccare
function buildTesta(it: Item): View {
  const o = (k: string) => opt(it, "testa", k);
  const avg3 = o("laps") === "3";
  const el = document.createElement("div");
  el.className = "panel testa tab";
  el.innerHTML = `${headHtml("Testa a testa")}<table><thead></thead><tbody></tbody></table><div class="foot muted">verde = lì sei più veloce tu · rosso = lì è più veloce lui</div>`;
  (el.querySelector(".head .r") as HTMLElement).textContent = avg3 ? "media 3 giri" : "ultimo giro";
  const head = el.querySelector("thead") as HTMLElement, body = el.querySelector("tbody") as HTMLElement;
  if (!o("legend")) (el.querySelector(".foot") as HTMLElement).hidden = true;
  const fmt = (v: number) => (v >= 60 ? lapTime(v, 2) : v.toFixed(2).replace(".", ","));
  const diff = (d: number) => `<td class="${d < -0.005 ? "pb" : d > 0.005 ? "bad" : ""}">${d > 0 ? "+" : d < 0 ? "−" : ""}${Math.abs(d).toFixed(2).replace(".", ",")}</td>`;
  let last = "";
  return {
    el,
    update(_f, s, cars) {
      const sl = s ?? lastSlow;
      let list = cars ?? lastCars;
      const demo = demoMode();
      if (demo) list = demoCars(performance.now()).map((c, k) => ({ ...c, sec: [32.4 + ((k * 7) % 5) / 20, 41.1 - ((k * 3) % 4) / 15, 29.8 + ((k * 5) % 3) / 25] }));
      const me = demo ? list!.find((c) => c.i === (sl?.me ?? 5)) ?? list![5] : list?.find((c) => c.i === sl?.me);
      const race = (sl?.session ?? "").toLowerCase().includes("race") || demo;
      el.hidden = !me || (o("when") === "race" && !race && !cfg.edit);
      if (!me || !list) return;
      const secOf = (c: Car) => (avg3 ? c.sec3 : c.sec) ?? (demo ? c.sec : undefined);
      const mine = secOf(me);
      const myCls = driverOf(me.i)?.classId;
      const same = list.filter((c) => c.i !== me.i && (myCls == null || driverOf(c.i)?.classId === myCls) && c.cpos > 0);
      const ahead = same.find((c) => c.cpos === me.cpos - 1);
      const behind = same.find((c) => c.cpos === me.cpos + 1);
      const rows: [Car, string][] = [];
      if (ahead) rows.push([ahead, "davanti"]);
      rows.push([me, "me"]);
      if (behind) rows.push([behind, "dietro"]);
      if (o("mate")) {
        const mate = same.filter((c) => driverOf(c.i)?.rare && c !== ahead && c !== behind && c.best > 0).sort((a, b) => a.best - b.best)[0];
        if (mate) rows.push([mate, "mate"]);
      }
      const n = mine?.length ?? secOf(rows[0][0])?.length ?? 3;
      const th = `<tr><th>Pilota</th>${Array.from({ length: n }, (_, k) => `<th>S${k + 1}</th>`).join("")}<th>Giro</th></tr>`;
      const tot = (v?: number[]) => (v?.length ? v.reduce((a, b) => a + b, 0) : null);
      const html = rows
        .map(([c, kind]) => {
          const d = driverOf(c.i);
          const who = kind === "me" ? "tu" : (d?.name ?? `#${c.i}`);
          const name = `<td>P${c.cpos || c.pos} · ${who}${kind === "mate" ? ' <small class="muted">compagno</small>' : ""}</td>`;
          const v = secOf(c);
          if (kind === "me") return `<tr class="me">${name}${Array.from({ length: n }, (_, k) => `<td>${v?.[k] != null ? fmt(v[k]) : dash}</td>`).join("")}<td>${tot(v) != null ? fmt(tot(v)!) : dash}</td></tr>`;
          const cells = Array.from({ length: n }, (_, k) => (v?.[k] != null && mine?.[k] != null ? diff(mine[k] - v[k]) : `<td>${dash}</td>`)).join("");
          const tm = tot(mine), to = tot(v);
          return `<tr>${name}${cells}${tm != null && to != null ? diff(tm - to) : `<td>${dash}</td>`}</tr>`;
        })
        .join("");
      if (th + html !== last) {
        last = th + html;
        head.innerHTML = th;
        body.innerHTML = html;
      }
    },
  };
}

// R4 · Luci di cambiata: verde, giallo, rosso salendo di giri; tutte blu quando è il momento di cambiare
function buildLuci(it: Item): View {
  const o = (k: string) => opt(it, "luci", k);
  const N = 10;
  const el = document.createElement("div");
  const bar = o("style") === "barra";
  el.className = "panel luci tab";
  el.innerHTML = `<div class="leds${bar ? " bar" : ""}">${"<i></i>".repeat(N)}</div>${o("info") ? `<div class="gear"><span class="muted rpm"></span><b></b><span class="muted kmh"></span></div>` : ""}`;
  const leds = [...el.querySelectorAll(".leds i")] as HTMLElement[];
  const gear = el.querySelector(".gear b") as HTMLElement | null;
  const rpmEl = el.querySelector(".rpm") as HTMLElement | null;
  const kmh = el.querySelector(".kmh") as HTMLElement | null;
  return {
    el,
    update(f) {
      let { rpm } = f;
      let first = f.slFirst ?? 0, shift = f.slShift ?? 0, blink = f.slBlink ?? 0;
      if (demoMode()) {
        const ph = (performance.now() / 2600) % 1;
        first = 5800; shift = 7600; blink = 7800; rpm = 5200 + ph * 2700;
      }
      const ok = shift > first && first > 0;
      el.hidden = !ok && !cfg.edit;
      const frac = ok ? Math.max(0, Math.min(1, (rpm - first) / (shift - first))) : 0;
      const lit = Math.round(frac * N);
      const now = ok && rpm >= shift;
      const off = now && !!o("blink") && rpm >= (blink || shift) && Math.floor(performance.now() / 90) % 2 === 0;
      leds.forEach((l, k) => {
        l.className = now ? (off ? "" : "b") : k < lit ? (k < N * 0.4 ? "g" : k < N * 0.8 ? "y" : "r") : "";
      });
      if (gear) gear.textContent = f.gear < 0 ? "R" : f.gear === 0 ? "N" : String(f.gear);
      if (rpmEl) rpmEl.textContent = `${Math.round(rpm).toLocaleString("it-IT")} giri`;
      if (kmh) kmh.textContent = `${Math.round(f.speedKmh)} km/h`;
    },
  };
}

// R5 · Dato a scelta: un solo valore di iRacing, giallo e rosso oltre le soglie scelte
export const DATI: Record<string, { label: string; unit: string; get: (f: Fast, d: Record<string, number>) => number | undefined; dec: number }> = {
  water: { label: "Temp. acqua", unit: "°C", get: (_, d) => d.WaterTemp, dec: 0 },
  oil: { label: "Temp. olio", unit: "°C", get: (_, d) => d.OilTemp, dec: 0 },
  oilp: { label: "Pressione olio", unit: "bar", get: (_, d) => d.OilPress, dec: 1 },
  fuelp: { label: "Pressione benzina", unit: "bar", get: (_, d) => d.FuelPress, dec: 1 },
  volt: { label: "Batteria", unit: "V", get: (_, d) => d.Voltage, dec: 1 },
  boost: { label: "Pressione collettore", unit: "bar", get: (_, d) => d.ManifoldPress, dec: 2 },
  fuel: { label: "Benzina", unit: "l", get: (_, d) => d.FuelLevel, dec: 1 },
  fuelh: { label: "Consumo all'ora", unit: "kg/h", get: (_, d) => d.FuelUsePerHour, dec: 0 },
  bias: { label: "Ripartizione freni", unit: "%", get: (_, d) => d.dcBrakeBias, dec: 1 },
  tc: { label: "Controllo trazione", unit: "", get: (_, d) => d.dcTractionControl, dec: 0 },
  tc2: { label: "Controllo trazione 2", unit: "", get: (_, d) => d.dcTractionControl2, dec: 0 },
  abs: { label: "ABS", unit: "", get: (_, d) => d.dcABS, dec: 0 },
  arbf: { label: "Barra antirollio ant.", unit: "", get: (_, d) => d.dcAntiRollFront, dec: 0 },
  arbr: { label: "Barra antirollio post.", unit: "", get: (_, d) => d.dcAntiRollRear, dec: 0 },
  map: { label: "Mappa motore", unit: "", get: (_, d) => d.dcEnginePower ?? d.dcFuelMixture, dec: 0 },
  track: { label: "Temp. pista", unit: "°C", get: (_, d) => d.TrackTempCrew, dec: 1 },
  air: { label: "Temp. aria", unit: "°C", get: (_, d) => d.AirTemp, dec: 1 },
  hum: { label: "Umidità", unit: "%", get: (_, d) => (d.RelativeHumidity != null ? d.RelativeHumidity * 100 : undefined), dec: 0 },
  tlf: { label: "Gomma ant. sx (al box)", unit: "°C", get: (_, d) => d.LFtempCM, dec: 0 },
  trf: { label: "Gomma ant. dx (al box)", unit: "°C", get: (_, d) => d.RFtempCM, dec: 0 },
  tlr: { label: "Gomma post. sx (al box)", unit: "°C", get: (_, d) => d.LRtempCM, dec: 0 },
  trr: { label: "Gomma post. dx (al box)", unit: "°C", get: (_, d) => d.RRtempCM, dec: 0 },
  plf: { label: "Pressione ant. sx (a freddo)", unit: "bar", get: (_, d) => (d.LFcoldPressure != null ? d.LFcoldPressure / 100 : undefined), dec: 2 },
  prf: { label: "Pressione ant. dx (a freddo)", unit: "bar", get: (_, d) => (d.RFcoldPressure != null ? d.RFcoldPressure / 100 : undefined), dec: 2 },
  inc: { label: "Incidenti", unit: "x", get: (_, d) => d.PlayerCarMyIncidentCount, dec: 0 },
  rpm: { label: "Giri motore", unit: "", get: (f) => f.rpm, dec: 0 },
  speed: { label: "Velocità", unit: "km/h", get: (f) => f.speedKmh, dec: 0 },
  gear: { label: "Marcia", unit: "", get: (f) => f.gear, dec: 0 },
  brake: { label: "Freno", unit: "%", get: (f) => f.brake * 100, dec: 0 },
  thr: { label: "Gas", unit: "%", get: (f) => f.throttle * 100, dec: 0 },
  latg: { label: "Forza G laterale", unit: "g", get: (f) => (f.latG != null ? Math.abs(f.latG) : undefined), dec: 2 },
};
const DEMO_DATA: Record<string, number> = { WaterTemp: 104, OilTemp: 112, OilPress: 5.4, FuelPress: 6, Voltage: 13.4, ManifoldPress: 1.02, FuelLevel: 22.4, FuelUsePerHour: 118, dcBrakeBias: 54.2, dcTractionControl: 6, dcABS: 4, TrackTempCrew: 31.2, AirTemp: 22.4, RelativeHumidity: 0.62, LFtempCM: 86, RFtempCM: 88, LRtempCM: 84, RRtempCM: 85, LFcoldPressure: 165, RFcoldPressure: 165, PlayerCarMyIncidentCount: 4 };
function buildDato(kind: string) {
  return (it: Item): View => {
    const o = (k: string) => opt(it, kind, k);
    const what = DATI[String(o("what"))] ?? DATI.water;
    const el = document.createElement("div");
    el.className = "panel dato tab";
    el.innerHTML = `${o("name") ? `<div class="k">${what.label}</div>` : ""}<div class="v"><b></b><small>${what.unit}</small></div>`;
    const v = el.querySelector(".v b") as HTMLElement;
    const box = el.querySelector(".v") as HTMLElement;
    return {
      el,
      update(f, s) {
        const sl = s ?? lastSlow;
        const data = demoMode() && !sl?.data?.WaterTemp ? DEMO_DATA : sl?.data ?? {};
        const x = what.get(f, data);
        v.textContent = x == null || Number.isNaN(x) ? "–" : x.toLocaleString("it-IT", { minimumFractionDigits: what.dec, maximumFractionDigits: what.dec });
        const y = Number(o("warn")) || 0, r = Number(o("alarm")) || 0;
        box.className = `v${x != null && r > 0 && x >= r ? " bad" : x != null && y > 0 && x >= y ? " slow" : ""}`;
      },
    };
  };
}

// C6 · Dove ti raggiungono (11/12/2026): con i distacchi del cronometro e il passo di ognuno, in quale curva ti
// prende il primo di una classe più veloce (o chi ti doppia) e in quale prendi tu un'auto più lenta
type Meet = { c: Car; laps: number; pct: number; mine: boolean };
/** passo sul giro di un'auto: l'ultimo giro se è credibile, altrimenti il migliore */
function paceOf(c: Car): number {
  if (c.last > 0 && (!(c.best > 0) || c.last < c.best * 1.1)) return c.last;
  return c.best > 0 ? c.best : 0;
}
/** «curva 7», «prima della curva 7» o «dopo 1200 m» dalle curve del Coach */
function placeOf(pct: number, zones: [number, number][] | undefined, lenM: number | null | undefined): string {
  if (zones?.length) {
    const k = zones.findIndex(([s, e]) => pct >= s - 0.005 && pct <= e + 0.005);
    if (k >= 0) return `alla curva ${k + 1}`;
    let n = zones.findIndex(([s]) => s > pct);
    if (n < 0) n = 0;
    return `nel rettilineo prima della curva ${n + 1}`;
  }
  return lenM ? `a ${Math.round((pct * lenM) / 100) * 100} m dal traguardo` : `al ${Math.round(pct * 100)}% del giro`;
}
function buildIncontro(it: Item): View {
  const o = (k: string) => opt(it, "incontro", k);
  const el = document.createElement("div");
  el.className = "panel incontro tab";
  el.innerHTML = `<div class="line"><div class="rail"></div></div><div class="rows"></div>`;
  const rail = el.querySelector(".line") as HTMLElement;
  const rows = el.querySelector(".rows") as HTMLElement;
  const said = new Map<number, number>();
  return {
    el,
    update(f) {
      const sl = lastSlow;
      const cars = lastCars;
      const maxLaps = Number(o("laps")) || 2;
      const zones = coachOf(f)?.zones;
      let list: Meet[] = [];
      let myPct = 0;
      if (demoMode()) {
        myPct = 0.38;
        list = [
          { c: { i: 3, pct: 0.12 } as Car, laps: 1.8, pct: 0.71, mine: false },
          { c: { i: 7, pct: 0.55 } as Car, laps: 0.9, pct: 0.27, mine: true },
        ];
      } else if (sl && cars && f.onTrack && sl.session === "Race" || (sl && cars && f.onTrack && o("when") === "always")) {
        const me = cars!.find((c) => c.i === sl!.me);
        const myD = driverOf(sl!.me);
        const myPace = me ? paceOf(me) : 0;
        if (me && myD && myPace > 0) {
          myPct = me.pct;
          const L = myD.classLap || myPace;
          for (const c of cars!) {
            if (c.i === me.i || c.pit || c.surf === -1 || c.lap < 0 || c.rel == null) continue;
            const d = driverOf(c.i);
            const p = paceOf(c);
            if (!d || !(p > 0)) continue;
            let rel = c.rel; // positivo = davanti a te sulla pista
            while (rel > L / 2) rel -= L;
            while (rel < -L / 2) rel += L;
            const progC = c.prog != null && c.prog >= 0 ? c.prog : c.lap + c.pct;
            const progMe = me.prog != null && me.prog >= 0 ? me.prog : me.lap + me.pct;
            const otherClass = d.classId !== myD.classId;
            if (rel < 0) {
              // dietro: ti prende se è di una classe più veloce o se ti sta doppiando
              const gain = myPace - p;
              if (gain < 0.3 || !(otherClass || progC - progMe > 0.5)) continue;
              const laps = -rel / gain;
              if (laps <= maxLaps) list.push({ c, laps, pct: (me.pct + laps) % 1, mine: false });
            } else if (o("who") !== "them") {
              // davanti: lo prendi tu se è più lento ed è di un'altra classe o lo stai doppiando
              const gain = p - myPace;
              if (gain < 0.3 || !(otherClass || progMe - progC > 0.5)) continue;
              const laps = rel / gain;
              if (laps <= maxLaps) list.push({ c, laps, pct: (me.pct + laps) % 1, mine: true });
            }
          }
          list.sort((a, b) => a.laps - b.laps);
          // il primo che ti prende e il primo che prendi
          const them = list.find((m) => !m.mine), mine = list.find((m) => m.mine);
          list = [them, mine].filter((m): m is Meet => !!m);
        }
      }
      el.hidden = !list.length;
      if (!list.length) return;
      rail.innerHTML = `<div class="rail"></div><i class="dot me" style="left:${myPct * 100}%"></i>` + list.map((m) => `<i class="meet${m.mine ? " mine" : ""}" style="left:${m.pct * 100}%"></i>`).join("");
      rows.innerHTML = list
        .map((m) => {
          const d = driverOf(m.c.i);
          const tag = d ? `<span class="mcls" style="background:${d.classColor || "#4da3ff"}">${d.className || ""}</span>` : `<span class="mcls">${m.mine ? "GT4" : "LMP2"}</span>`;
          const num = d?.number ?? (m.mine ? "58" : "3");
          const where = placeOf(m.pct, zones, sl?.trackLenM);
          const when = m.laps < 1 ? "in questo giro" : m.laps < 1.5 ? "tra 1 giro" : `tra ${Math.round(m.laps)} giri`;
          return `<div class="row${m.mine ? " mine" : ""}">${tag}<span><b>${m.mine ? `Prendi il #${num} ${where}` : `#${num} ti prende ${where}`}</b> · ${when}</span></div>`;
        })
        .join("");
      // a voce una volta per auto, quando manca meno di un giro
      if (IN_APP && !demoMode() && o("voice") === "on") {
        for (const m of list) {
          if (m.laps > 1 || Date.now() - (said.get(m.c.i) ?? 0) < 120000) continue;
          said.set(m.c.i, Date.now());
          const where = placeOf(m.pct, zones, sl?.trackLenM);
          invoke("overlay_say", { text: m.mine ? `Prendi il ${driverOf(m.c.i)?.number ?? ""} ${where}` : `Ti prendono ${where}: lascia la linea` });
        }
      }
    },
  };
}

// C5 · Ingresso e uscita box: dopo ogni sosta, per qualche secondo, le tre parti confrontate con il tuo meglio
function buildSosta(it: Item): View {
  const o = (k: string) => opt(it, "sosta", k);
  const el = document.createElement("div");
  el.className = "panel sosta tab";
  el.innerHTML = `${headHtml("Sosta")}<table><thead><tr><th>TRATTO</th><th>TU</th><th>MEGLIO</th><th>DIFF.</th></tr></thead><tbody></tbody></table><div class="foot muted"></div>`;
  const body = el.querySelector("tbody") as HTMLElement;
  const foot = el.querySelector(".foot") as HTMLElement;
  let shownAt = -1, until = 0;
  const DEMO = { pass: { entry: 8.42, lane: 31.2, stop: 24.6, exit: 6.05, brakeM: 210 }, best: { entry: 7.91, lane: 31.18, stop: 24.1, exit: 6.19, brakeM: 170 }, at: 1 };
  return {
    el,
    update(_f, s) {
      const sl = s ?? lastSlow;
      const r = demoMode() ? DEMO : sl?.pitReport;
      if (!r) { el.hidden = true; return; }
      if (r.at !== shownAt) { shownAt = r.at; until = Date.now() + (Number(o("secs")) || 20) * 1000; }
      el.hidden = !demoMode() && Date.now() > until;
      if (el.hidden) return;
      const b = r.best;
      const rows: [string, number, number | undefined][] = [["Ingresso", r.pass.entry, b?.entry], ["Corsia", r.pass.lane, b?.lane], ["Fermo", r.pass.stop, b?.stop], ["Uscita", r.pass.exit, b?.exit]];
      body.innerHTML = rows
        .filter(([k]) => k !== "Fermo" || o("stop") !== "off")
        .map(([k, v, w]) => {
          const d = w == null ? null : v - w;
          const cls = d == null || Math.abs(d) < 0.05 ? "" : d > 0 ? "bad" : "pb";
          return `<tr><td>${k}</td><td>${v.toFixed(2)}</td><td>${w == null ? "–" : w.toFixed(2)}</td><td class="${cls}">${d == null ? "–" : (d > 0 ? "+" : "−") + Math.abs(d).toFixed(2)}</td></tr>`;
        })
        .join("");
      const bm = r.pass.brakeM, bb = b?.brakeM;
      foot.textContent = !b ? "Prima sosta della sessione: diventa il tuo meglio" : bm != null && bb != null && Math.abs(bm - bb) >= 15 ? `Ingresso: freni per il limitatore ${Math.round(Math.abs(bm - bb))} m ${bm > bb ? "prima" : "dopo"} del tuo meglio` : "";
      foot.hidden = !foot.textContent;
    },
  };
}

// A4 · Avviso giro più veloce: chi fa il giro più veloce della sessione, per qualche secondo
function buildGiroVeloce(it: Item): View {
  const o = (k: string) => opt(it, "giroveloce", k);
  const el = document.createElement("div");
  el.className = "panel giroveloce tab";
  el.innerHTML = `<span class="gv-k d">GIRO PIÙ VELOCE</span><span class="gv-n"></span><span class="gv-t"></span>`;
  const nEl = el.querySelector(".gv-n") as HTMLElement, tEl = el.querySelector(".gv-t") as HTMLElement;
  let best = Infinity, sess = "", until = 0, seeded = false;
  return {
    el,
    update(_f, s, cars) {
      const sl = s ?? lastSlow;
      const list = cars ?? lastCars;
      const secs = Number(o("secs")) || 6;
      if (demoMode()) {
        const d = driverOf(2);
        nEl.textContent = `#${d?.number ?? "41"} ${d?.name ?? "K. Müller"}`;
        tEl.textContent = lapTime(105.21, 3);
        el.hidden = false;
        return;
      }
      if (sl && sl.session !== sess) { sess = sl.session; best = Infinity; seeded = false; until = 0; }
      if (sl && list?.length) {
        const myCls = driverOf(sl.me)?.classId;
        let top: Car | null = null;
        for (const c of list) {
          if (!(c.best > 0)) continue;
          if (o("cls") === "mine" && myCls != null && driverOf(c.i)?.classId !== myCls) continue;
          if (!top || c.best < top.best) top = c;
        }
        if (top && top.best < best - 0.0005) {
          // al primo giro di lettura si prende il migliore com'è, senza avviso
          if (seeded && (o("who") !== "rare" || driverOf(top.i)?.rare || top.i === sl.me)) {
            const d = driverOf(top.i);
            nEl.textContent = top.i === sl.me ? "Il tuo" : `#${d?.number ?? ""} ${d?.name ?? ""}`;
            tEl.textContent = lapTime(top.best, 3);
            el.classList.toggle("mine", top.i === sl.me);
            until = Date.now() + secs * 1000;
          }
          best = top.best;
          seeded = true;
        } else if (!seeded && list.length) seeded = true;
      }
      el.hidden = Date.now() > until;
    },
  };
}

function buildVelCurve(it: Item): View {
  const o = (k: string) => opt(it, "velcurve", k);
  const rows = Number(o("rows")) || 3;
  const el = document.createElement("div");
  el.className = "panel velcurve tab";
  el.innerHTML = `${headHtml("Velocità in curva")}<table><thead><tr><th>CURVA</th><th>MINIMA</th><th>RIF.</th><th>DIFF.</th></tr></thead><tbody></tbody></table><div class="foot muted"></div>`;
  (el.querySelector(".head .r") as HTMLElement).textContent = "km/h";
  const body = el.querySelector("tbody") as HTMLElement;
  const foot = el.querySelector(".foot") as HTMLElement;
  if (!o("exit")) foot.hidden = true;
  const done: VcRow[] = [];
  let inZone = -1, zMin = Infinity, exitMax = 0, exitOf = -1, lastPct = -1;
  return {
    el,
    update(f) {
      const c = coachOf(f);
      el.hidden = !c?.zones?.length;
      if (!c?.zones?.length) return;
      if (IN_APP && c.rev !== refAsked) {
        refAsked = c.rev;
        invoke<typeof refTr>("overlay_coach_ref").then((r) => (refTr = r));
      }
      const zones = c.zones;
      const demo = demoMode();
      // riferimento: minima della curva e massima prima della frenata dopo (dal giro del Coach)
      const ref = refTr?.spd?.length ? refTr : null;
      const refMin = (i: number): number | null => {
        if (demo && !ref) return [150, 118, 144, 93, 175, 131, 87, 160, 101, 142, 99, 120][i % 12];
        if (!ref) return null;
        const a = Math.floor(zones[i][0] * (ref.n - 1)), b = Math.ceil(zones[i][1] * (ref.n - 1));
        return Math.min(...ref.spd!.slice(a, b + 1));
      };
      const refExit = (i: number): number | null => {
        if (demo && !ref) return 213;
        if (!ref) return null;
        const nx = zones[(i + 1) % zones.length];
        const a = Math.floor(zones[i][1] * (ref.n - 1));
        let b = Math.ceil(nx[0] * (ref.n - 1));
        if (b <= a) b = ref.n - 1;
        return Math.max(...ref.spd!.slice(a, b + 1));
      };
      if (demo && !done.length) done.push({ i: 2, min: 142, exit: 205 }, { i: 3, min: 88, exit: 214 });
      // in quale curva sei (zona del Coach)
      const z = zones.findIndex(([s, e]) => f.lapPct >= s && f.lapPct <= e);
      if (lastPct >= 0 && f.lapPct < lastPct - 0.5 && inZone >= 0) {
        done.push({ i: inZone, min: zMin, exit: null });
        inZone = -1;
      }
      lastPct = f.lapPct;
      if (z !== inZone) {
        if (inZone >= 0 && f.onTrack) {
          done.push({ i: inZone, min: zMin, exit: null });
          exitOf = done.length - 1;
          exitMax = 0;
        }
        if (z >= 0) exitOf = -1;
        inZone = z;
        zMin = Infinity;
      }
      if (z >= 0) zMin = Math.min(zMin, f.speedKmh);
      else if (exitOf >= 0) {
        exitMax = Math.max(exitMax, f.speedKmh);
        done[exitOf].exit = exitMax;
      }
      while (done.length > 12) {
        done.shift();
        exitOf--;
      }
      const shown: (VcRow & { now?: boolean })[] = done.slice(-(inZone >= 0 ? rows - 1 : rows));
      if (inZone >= 0) shown.push({ i: inZone, min: zMin, exit: null, now: true });
      const html = shown.map((r) => {
        const rm = refMin(r.i);
        const mine = Number.isFinite(r.min) ? Math.round(r.min) : null;
        const diff = mine != null && rm != null ? mine - Math.round(rm) : null;
        const cls = diff == null ? "" : diff <= -3 ? "bad" : diff < 0 ? "slow" : diff > 0 ? "pb" : "";
        return `<tr${r.now ? ` class="now"` : ""}><td>C${r.i + 1}</td><td>${mine ?? dash}</td><td class="muted">${rm != null ? Math.round(rm) : dash}</td><td class="${cls}">${diff == null ? "" : diff > 0 ? `+${diff}` : diff < 0 ? `−${-diff}` : "0"}</td></tr>`;
      }).join("");
      if (html !== body.dataset.html) {
        body.dataset.html = html;
        body.innerHTML = html;
      }
      if (o("exit")) {
        const lastEx = [...done].reverse().find((r) => r.exit);
        const re = lastEx ? refExit(lastEx.i) : null;
        foot.innerHTML = lastEx ? `In uscita da C${lastEx.i + 1}: <b>${Math.round(lastEx.exit!)} km/h</b> prima della frenata dopo${re != null ? ` (riferimento ${Math.round(re)})` : ""}` : "";
      }
    },
  };
}

function carView(b: (it: Item) => CarView): (it: Item) => View {
  return (it) => {
    const v = b(it);
    return { el: v.el, update: (_f, s, cars) => (cars ? v.update(cars, s ?? lastSlow) : undefined) };
  };
}

// ——— Cartello del box (idea 26, 3/12/2026): dopo il traguardo, posizione, distacchi e giri che mancano ———
function buildCartello(it: Item): View {
  const secs = Number(opt(it, "cartello", "secs")) || 4;
  const when = String(opt(it, "cartello", "when"));
  const el = document.createElement("div");
  el.className = "panel cartello";
  el.innerHTML = `<b class="cb-pos">P–</b><span class="cb-gap"><i>DAVANTI</i><b class="cb-a">–</b></span><span class="cb-gap"><i>DIETRO</i><b class="cb-b">–</b></span><span class="cb-gap"><i>GIRI</i><b class="cb-l">–</b></span>`;
  const q = (c: string) => el.querySelector(c) as HTMLElement;
  let prevPct = -1;
  let until = 0;
  const g1 = (x: number) => Math.abs(x).toFixed(1).replace(".", ",");
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      if (prevPct > 0.9 && f.lapPct < 0.1) until = Date.now() + secs * 1000;
      prevPct = f.lapPct;
      const okSession = when === "sempre" || (sl?.session ?? "") === "Race";
      const on = cfg.edit || (okSession && Date.now() < until);
      el.hidden = !on;
      if (!on || !sl) return;
      const cars = lastCars ?? [];
      const me = cars.find((c) => c.i === sl.me);
      const L = sl.bestLap ?? sl.lastLap ?? 90;
      const prog = (c: Car) => (c.prog != null && c.prog >= 0 ? c.prog : c.lap + c.pct);
      const pos = me ? me.pos : 0;
      const ahead = me ? cars.find((c) => c.pos === me.pos - 1) : undefined;
      const behind = me ? cars.find((c) => c.pos === me.pos + 1) : undefined;
      q(".cb-pos").textContent = pos > 0 ? `P${pos}` : cfg.edit ? "P6" : "P–";
      // R0 (10/12/2026): in gara il distacco vero dal cronometro del programma (differenza dal primo), se no la stima dai giri
      const gapOf = (a: Car, b: Car) => (sl.session === "Race" && sl.sessionState >= 4 && b.f2 >= a.f2 && prog(a) - prog(b) < 1 ? b.f2 - a.f2 : (prog(a) - prog(b)) * L);
      q(".cb-a").textContent = me && ahead ? g1(gapOf(ahead, me)) : cfg.edit ? "1,2" : "–";
      q(".cb-b").textContent = me && behind ? g1(gapOf(me, behind)) : cfg.edit ? "0,8" : "–";
      const toGo = lapsToGo(sl, f);
      q(".cb-l").textContent = toGo != null ? String(Math.max(0, Math.ceil(toGo - 1))) : "–";
    },
  };
}

// ——— Tempo che resta (2/12/2026): conto alla rovescia grande della sessione ———
function buildCountdown(it: Item): View {
  const when = String(opt(it, "countdown", "when"));
  const el = document.createElement("div");
  el.className = "panel cdown";
  el.innerHTML = `<span class="muted d">FINE SESSIONE</span><b>${dash}</b><div class="cd-bar"><i></i></div>`;
  const b = el.querySelector("b") as HTMLElement;
  // B1 (8/12/2026): barra di avanzamento e giri o tempo, a scelta
  const barEl = el.querySelector(".cd-bar") as HTMLElement;
  const fill = barEl.firstElementChild as HTMLElement;
  barEl.hidden = !opt(it, "countdown", "bar");
  const show = String(opt(it, "countdown", "show"));
  let sessKey = "", total = 0;
  return {
    el,
    update(_f, s) {
      const sl = s ?? lastSlow;
      const sess = sl?.session ?? "";
      const ok = when === "sempre" || (when === "prova" ? !sess.includes("Race") : sess.includes("Qualify"));
      const rem = sl?.timeRemain ?? null;
      const lapsTotal = sl?.lapsTotal ?? null;
      const lapsRem = sl?.lapsRemain ?? null;
      const byLaps = show === "laps" || (show === "auto" && lapsTotal != null && lapsTotal > 0 && lapsRem != null);
      el.hidden = !cfg.edit && (!ok || (byLaps ? lapsRem == null : rem == null));
      if (sess !== sessKey) {
        sessKey = sess;
        total = 0;
      }
      if (rem != null) total = Math.max(total, rem);
      if (byLaps && lapsRem != null) {
        b.textContent = `${Math.max(0, lapsRem)} ${lapsRem === 1 ? "giro" : "giri"}`;
        b.className = lapsRem <= 1 ? "bad" : lapsRem <= 3 ? "slow" : "";
        fill.style.width = lapsTotal ? `${Math.min(100, Math.max(0, (1 - lapsRem / lapsTotal) * 100))}%` : "0";
        return;
      }
      if (rem == null) {
        b.textContent = cfg.edit ? "4:32" : dash;
        fill.style.width = cfg.edit ? "60%" : "0";
        return;
      }
      b.textContent = clock(rem);
      const lap = sl?.bestLap ?? sl?.lastLap ?? null;
      b.className = lap != null && rem < lap ? "bad" : rem < 300 ? "slow" : "";
      fill.style.width = total > 0 ? `${Math.min(100, Math.max(0, (1 - rem / total) * 100))}%` : "0";
    },
  };
}

// ——— Benzina mini (2/12/2026): solo i giri che restano ———
function buildBenzinaMini(_it: Item): View {
  const el = document.createElement("div");
  el.className = "panel bmini";
  el.innerHTML = `<b>${dash}</b><span class="muted">giri di benzina</span>`;
  const b = el.querySelector("b") as HTMLElement;
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      if (!sl || !sl.fuelAvg) {
        b.textContent = dash;
        b.className = "";
        return;
      }
      const laps = sl.fuel / sl.fuelAvg;
      const toGo = lapsToGo(sl, f);
      b.textContent = laps.toFixed(1).replace(".", ",");
      b.className = laps < 2 ? "bad" : toGo != null && laps < toGo ? "slow" : "pb";
    },
  };
}

// ——— Tempi (2/12/2026): colonna come la blackbox di iRacing ———
/** tempi dei settori del giro: si chiude un settore quando si passa all'inizio del successivo (o al traguardo) */
class SectorClock {
  n = 0;
  idx = -1;
  t0 = 0;
  prevPct = 0;
  prevCur = 0;
  best: (number | null)[] = [];
  last: (number | null)[] = [];
  step(f: Fast, starts: number[]) {
    if (!starts.length) return;
    if (this.n !== starts.length) {
      this.n = starts.length;
      this.best = Array(this.n).fill(null);
      this.last = Array(this.n).fill(null);
    }
    const wrapped = f.lapPct < this.prevPct - 0.5;
    let k = 0;
    for (let j = 0; j < starts.length; j++) if (f.lapPct >= starts[j]) k = j;
    if (this.idx >= 0 && (k !== this.idx || wrapped)) {
      const end = wrapped ? this.prevCur : f.lapCur;
      const t = end - this.t0;
      if (t > 1 && f.onTrack !== false) {
        this.last[this.idx] = t;
        if (this.best[this.idx] == null || t < this.best[this.idx]!) this.best[this.idx] = t;
      }
      this.t0 = wrapped ? 0 : f.lapCur;
    }
    if (this.idx < 0) this.t0 = f.lapCur;
    this.idx = k;
    this.prevPct = f.lapPct;
    this.prevCur = f.lapCur;
  }
  /** giro ideale: somma dei settori migliori, se ci sono tutti */
  optimal(): number | null {
    return this.n && this.best.every((x) => x != null) ? this.best.reduce((a, b) => a! + b!, 0) : null;
  }
}

function buildTempi(it: Item): View {
  const o = (k: string) => opt(it, "tempi", k);
  const el = document.createElement("div");
  el.className = "panel tempi";
  el.innerHTML = `<div class="tp-hd d">TEMPI</div><div class="tp-rows"></div><div class="tp-secs"></div>`;
  const rows = el.querySelector(".tp-rows") as HTMLElement;
  const secs = el.querySelector(".tp-secs") as HTMLElement;
  const clock = new SectorClock();
  const hold = new LapHold();
  const t3 = (x: number | null | undefined) => lapTime(x ?? null, 3);
  const s1 = (x: number | null) => (x == null ? dash : x.toFixed(1).replace(".", ","));
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      const starts = sl?.sectors ?? [];
      clock.step(f, starts);
      const mine = f.cleanLap ?? sl?.bestLap ?? null;
      const opt3 = clock.optimal();
      // stimato sullo stesso riferimento scelto nel Delta (richiesta di Gianluca del 2/12/2026)
      const dref = String(opt(item(cfg, "delta"), "delta", "reference"));
      const dr = (dref === "mate" && f.deltaMate == null) || (dref === "alltime" && f.deltaAlltime == null) ? "best" : dref;
      const { d: de, refT: re } = computeDelta(dr, f, sl);
      const live = re != null && de != null && f.onTrack ? re + de : null;
      const hd = hold.step(f, sl, live);
      const held = !!o("hold") && hd.on;
      const shown = held ? hd.lap ?? hd.value : live;
      const list: [string, string, number | null | undefined, string][] = [
        ["estimate", held ? "Giro fatto" : "Stimato", shown, held ? (shown != null && mine != null && shown <= mine + 0.0005 ? "pb" : "") : de != null && de < 0 ? "pb" : ""],
        ["last", "Ultimo", sl?.lastLap, ""],
        ["best", "Migliore", mine, "pb"],
        ["optimal", "Ideale", opt3, ""],
        ["session", "Sessione", sl?.sessionBest, "best"],
        ["alltime", "Di sempre", f.alltimeLap, ""],
      ];
      const html = list.filter(([k]) => o(k)).map(([, l, v, cls]) => `<div><span class="muted">${l}</span><b class="${v != null ? cls : ""}">${t3(v)}</b></div>`).join("");
      if (html !== rows.dataset.html) {
        rows.dataset.html = html;
        rows.innerHTML = html;
      }
      secs.hidden = !o("sectors") || !clock.n;
      if (o("sectors") && clock.n) {
        const sh = Array.from({ length: clock.n }, (_, k) => {
          const t = clock.last[k], b = clock.best[k];
          const cls = t == null ? "" : b != null && t <= b + 0.0005 ? "pb" : "slow";
          return `<div class="${k === clock.idx ? "now" : ""}"><span class="muted">S${k + 1}</span><b class="${cls}">${s1(t)}</b><i>${s1(b)}</i></div>`;
        }).join("");
        if (sh !== secs.dataset.html) {
          secs.dataset.html = sh;
          secs.innerHTML = sh;
        }
      }
    },
  };
}

// ——— Giro lanciato (2/12/2026): tempo previsto grande e distacchi ———
function buildLanciato(it: Item): View {
  const o = (k: string) => opt(it, "lanciato", k);
  const el = document.createElement("div");
  el.className = "panel lanciato";
  el.innerHTML = `<div class="gl-hd"><span class="d">GIRO LANCIATO</span><span class="gl-ref"></span></div><div class="gl-big">${dash}</div><div class="gl-rows"></div>`;
  const big = el.querySelector(".gl-big") as HTMLElement;
  const rows = el.querySelector(".gl-rows") as HTMLElement;
  const refLbl = el.querySelector(".gl-ref") as HTMLElement;
  const gap = (x: number) => `${x > 0 ? "+" : x < 0 ? "-" : ""}${Math.abs(x).toFixed(3).replace(".", ",")}`;
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      const quali = (sl?.session ?? "").includes("Qualify");
      if (o("when") === "quali" && !quali && !cfg.edit) {
        el.hidden = true;
        return;
      }
      // previsione: il tuo giro pulito più veloce + il delta su quel giro (come il Delta); prima, il dato di iRacing
      const clean = f.deltaClean != null && f.cleanLap != null;
      const ref = clean ? f.cleanLap! : sl?.bestLap ?? null;
      const d = clean ? f.deltaClean! : f.deltaSession;
      if (ref == null || d == null || !f.onTrack) {
        el.hidden = !cfg.edit;
        big.textContent = dash;
        return;
      }
      el.hidden = false;
      const pred = ref + d;
      const sb = sl?.sessionBest ?? null;
      big.textContent = lapTime(pred, 3);
      big.className = `gl-big ${sb != null && pred < sb ? "best" : d < 0 ? "pb" : ""}`;
      refLbl.textContent = clean ? "" : "dato di iRacing";
      const r: string[] = [];
      if (o("mine")) r.push(`<div><span class="muted">Tuo migliore</span><b class="${tone(d)}">${gap(d)}</b></div>`);
      if (o("session") && sb != null) {
        const g = pred - sb;
        r.push(`<div><span class="muted">Migliore sessione</span><b class="${g < 0 ? "best" : tone(g)}">${gap(g)}</b></div>`);
      }
      const html = r.join("");
      if (html !== rows.dataset.html) {
        rows.dataset.html = html;
        rows.innerHTML = html;
      }
    },
  };
}

// ——— Ripartizione di frenata grande quando cambia (2/12/2026) ———
function buildBias(it: Item): View {
  const secs = Number(opt(it, "bias", "secs")) || 2;
  const el = document.createElement("div");
  el.className = "panel biasbig";
  el.innerHTML = `<span class="muted d">RIPARTIZIONE</span><b>${dash}</b>`;
  const b = el.querySelector("b") as HTMLElement;
  el.hidden = true;
  let prev: number | null = null;
  let until = 0;
  return {
    el,
    update(_f, s) {
      const v = s?.brakeBias ?? null;
      if (v != null && prev != null && Math.abs(v - prev) > 0.04) until = Date.now() + secs * 1000;
      if (v != null) prev = v;
      const on = cfg.edit || Date.now() < until;
      el.hidden = !on;
      if (on) b.textContent = prev != null ? `${prev.toFixed(1).replace(".", ",")}%` : "54,5%";
    },
  };
}

// ——— Barra del delta sottile (2/12/2026): verde a sinistra se guadagni, rossa a destra se perdi ———
function buildDeltaBar(it: Item): View {
  const o = (k: string) => opt(it, "deltabar", k);
  const el = document.createElement("div");
  el.className = "dbar";
  el.innerHTML = `<i></i><em></em>${o("number") ? `<span class="dbar-n">${dash}</span>` : ""}`;
  const fill = el.querySelector("i") as HTMLElement;
  const num = el.querySelector(".dbar-n") as HTMLElement | null;
  const full = Number(o("full")) || 1;
  return {
    el,
    update(f, s) {
      const r0 = String(o("reference"));
      const r = (r0 === "mate" && f.deltaMate == null) || (r0 === "alltime" && f.deltaAlltime == null) ? "best" : r0;
      const { d } = computeDelta(r, f, s ?? lastSlow);
      const w = d == null ? 0 : Math.min(Math.abs(d) / full, 1) * 50;
      fill.style.width = `${w}%`;
      fill.style.left = d != null && d < 0 ? `${50 - w}%` : "50%";
      fill.style.background = d != null && d < 0 ? "var(--lap-pb)" : "var(--lap-invalid)";
      if (num) num.textContent = d == null ? dash : `${d > 0 ? "+" : d < 0 ? "-" : ""}${Math.abs(d).toFixed(2)}`;
    },
  };
}

// ——— Prossima curva (2/12/2026): la modalità Scoperta da guardare ———
const GEARS = ["R", "N", "prima", "seconda", "terza", "quarta", "quinta", "sesta", "settima", "ottava"];
const GRADE_WORDS = ["", "tornante", "stretta", "media", "veloce", "molto veloce", "quasi dritta"];
/** T3: freccia della curva, più chiusa con la nota più bassa (side 1 = destra, -1 = sinistra) */
function curveIcon(g: number, side: number): string {
  const ang = [0, 170, 125, 90, 60, 38, 20][g] * (Math.PI / 180);
  const x0 = 32 - side * 10, len = 26;
  const ex = x0 + side * Math.sin(ang) * len, ey = 30 - Math.cos(ang) * len;
  const hx = (a: number) => (ex - Math.sin(ang + side * a) * side * 10).toFixed(1), hy = (a: number) => (ey + Math.cos(ang + side * a) * 10).toFixed(1);
  return `M${x0} 60 L${x0} 30 L${ex.toFixed(1)} ${ey.toFixed(1)} M${hx(0.6)} ${hy(0.6)} L${ex.toFixed(1)} ${ey.toFixed(1)} L${hx(-0.6)} ${hy(-0.6)}`;
}
function buildCurva(it: Item): View {
  const o = (k: string) => opt(it, "curva", k);
  const el = document.createElement("div");
  el.className = "panel curva";
  el.innerHTML = `<div class="cv-top"><svg class="cv-ic" viewBox="0 0 64 64"><path fill="none" stroke="#fff" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/></svg><div><div class="cv-n d"></div><div class="cv-dir"></div></div></div><div class="cv-row"></div><div class="cv-dist"></div><div class="cv-then"></div>`;
  const nEl = el.querySelector(".cv-n") as HTMLElement;
  const ic = el.querySelector(".cv-ic") as SVGSVGElement;
  const icPath = ic.querySelector("path") as SVGPathElement;
  const thenEl = el.querySelector(".cv-then") as HTMLElement;
  const words = o("gstyle") === "parole";
  const dirEl = el.querySelector(".cv-dir") as HTMLElement;
  const row = el.querySelector(".cv-row") as HTMLElement;
  const dist = el.querySelector(".cv-dist") as HTMLElement;
  el.hidden = true;
  return {
    el,
    update(f) {
      const nx = coachOf(f)?.next ?? null;
      el.hidden = !nx;
      if (!nx) return;
      nEl.textContent = `CURVA ${nx.n}`;
      // T3 · nota della curva da 1 (tornante) a 6 (quasi dritta), come un copilota di rally
      const g = o("grade") && nx.grade ? nx.grade : 0;
      const gTxt = g ? (words ? GRADE_WORDS[g] : String(g)) : "";
      dirEl.textContent = [gTxt, o("dir") ? nx.dir : ""].filter(Boolean).join(" ");
      dirEl.classList.toggle("grade", !!g);
      dirEl.hidden = !dirEl.textContent;
      const side = /destra/.test(nx.dir ?? "") && !/sinistra/.test(nx.dir ?? "") ? 1 : /sinistra/.test(nx.dir ?? "") && !/destra/.test(nx.dir ?? "") ? -1 : 0;
      const showIc = !!o("shape") && g > 0 && side !== 0;
      ic.style.display = showIc ? "" : "none";
      if (showIc) icPath.setAttribute("d", curveIcon(g, side));
      thenEl.hidden = !o("then") || !nx.then;
      thenEl.textContent = nx.then ? `poi: ${words ? nx.then.replace(/^(\d)/, (d) => GRADE_WORDS[+d]) : nx.then}` : "";
      const bits: string[] = [];
      if (o("gear")) bits.push(`<b>${GEARS[nx.gear + 1] ?? nx.gear}</b>`);
      if (o("speed")) bits.push(`<b>${Math.round(nx.minSpd)}</b> km/h`);
      if (o("how") && nx.how) bits.push(nx.how);
      const html = bits.join(" · ");
      if (html !== row.dataset.html) {
        row.dataset.html = html;
        row.innerHTML = html;
      }
      dist.textContent = nx.now ? "FRENA" : `tra ${Math.round(nx.distM)} m`;
      dist.className = `cv-dist ${nx.now ? "now" : ""}`;
    },
  };
}

// ——— Incidenti (2/12/2026): compare da solo vicino al limite della squalifica ———
function buildIncidenti(it: Item): View {
  const show = String(opt(it, "incidenti", "show"));
  const el = document.createElement("div");
  el.className = "panel incidenti";
  el.innerHTML = `<span class="muted d">INCIDENTI</span><b class="in-n">${dash}</b><span class="in-left muted"></span>`;
  const n = el.querySelector(".in-n") as HTMLElement;
  const left = el.querySelector(".in-left") as HTMLElement;
  el.hidden = true;
  return {
    el,
    update(f, s) {
      const sl = s ?? lastSlow;
      if (!sl || !f.connected) {
        el.hidden = !cfg.edit;
        return;
      }
      const lim = sl.incLimit;
      const rest = lim ? lim - sl.incidents : null;
      const visible = cfg.edit || (show === "sempre" ? true : rest != null && rest <= Number(show));
      el.hidden = !visible;
      if (!visible) return;
      n.textContent = lim ? `${sl.incidents} / ${lim}` : `${sl.incidents}x`;
      n.className = `in-n ${rest != null && rest <= 2 ? "bad" : rest != null && rest <= 5 ? "warn" : ""}`;
      left.textContent = rest != null ? (rest <= 0 ? "al limite" : `ancora ${rest}`) : "nessun limite";
    },
  };
}

const BUILDERS: Record<string, (it: Item) => View> = {
  segui: buildSegui, assetto: buildAssetto, garage: buildGarage, delta: buildDelta, sessione: buildSessione, benzina: buildBenzina, pedali: buildPedali,
  relative: carView(buildRelative), classifica: carView(buildClassifica),
  radar: buildRadar, box: buildBox, stratega: buildStratega, strategia: buildStrategia, bandiere: buildBandiere,
  frenata: buildFrenata, tracce: buildTracce, meteo: buildMeteo, lanciato: buildLanciato, incidenti: buildIncidenti, curva: buildCurva, bias: buildBias, deltabar: buildDeltaBar, tempi: buildTempi, benzinamini: buildBenzinaMini, countdown: buildCountdown, cartello: buildCartello,
  forzag: buildForzaG, grafico: buildGrafico, arriva: buildArriva, linea: carView(buildLinea),
  aibox: buildAiBox, distacchi: buildDistacchi, direzione: buildDirezione, deltagiro: buildDeltaGiro, velcurve: buildVelCurve,
  luci: buildLuci, dato: buildDato("dato"), dato2: buildDato("dato2"), dato3: buildDato("dato3"), giroveloce: buildGiroVeloce, testa: buildTesta, sosta: buildSosta, incontro: buildIncontro,
  mappa: (it) => {
    const v = buildMappa(it);
    return {
      el: v.el,
      update: (f, s, cars) => {
        const c = coachOf(f);
        const sl = s ?? lastSlow;
        v.update(cars ?? null, {
          me: sl?.me ?? -1, progress: sl?.mapProgress ?? null, pct: f.lapPct, yaw: f.yaw, onTrack: f.onTrack && live, zones: c?.zones, loss: c?.loss,
          lapCur: f.lapCur, trackLenM: sl?.trackLenM, sectors: sl?.sectors, race: sl?.session === "Race", pitLoss: sl?.pitLoss,
          refLap: sl?.bestLap || sl?.lastLap || f.cleanLap || null, windVel: sl?.windVel, windDir: sl?.windDir,
        });
      },
    };
  },
};

// ——— Dati finti (anteprima e modalità «sposta» senza iRacing) ———
function demo(t: number): Frame {
  const ph = (t / 4000) % 1;
  const thr = ph < 0.55 ? 1 : ph < 0.7 ? 0 : Math.min(1, (ph - 0.7) * 4);
  const brk = ph >= 0.55 && ph < 0.68 ? Math.max(0, 1 - (ph - 0.55) * 6) : 0;
  const d = -0.21 + Math.sin(t / 2500) * 0.15;
  return {
    fast: {
      connected: true, onTrack: true, throttle: thr, brake: brk, clutch: 0, steer: Math.sin(t / 900) * 1.2, steerMax: 4,
      gear: ph < 0.55 ? 5 : 3, speedKmh: ph < 0.55 ? 212 : 128, rpm: 7000, lapPct: (t / 90000) % 1, lapCur: (t / 1000) % 105,
      deltaBest: d, deltaSession: d + 0.4, deltaLast: d - 0.1, deltaClean: d, cleanLap: 105.39, deltaAlltime: d + 0.41, alltimeLap: 104.98, carLr: [1, 2, 1, 4, 1, 6][Math.floor(t / 1500) % 6], yaw: 0,
      abs: brk > 0.6, inGarage: false, latG: Math.sin(t / 900) * 1.6, longG: ph >= 0.55 && ph < 0.7 ? -1.1 * brk : thr * 0.4,
    },
    slow: {
      session: "Race", lap: 14, lapsRemain: 6, timeRemain: 640, lastLap: 105.6, bestLap: 105.39, sessionBest: 105.21,
      fuel: 22.4, fuelMax: 45, fuelAvg: 2.61, fuelLast: 2.58, fuelHist: [2.55, 2.7, 2.62, 2.58, 2.66, 2.61, 2.58], trackLenM: 5800, incidents: 4, incLimit: 17, trackTemp: 31.2, airTemp: 22.4, brakeBias: 54.5, flags: 0x20, wetness: 2, declaredWet: false, precip: 0.1, skies: 2, windVel: 4.2, windDir: 1.2, humidity: 0.62, trackUsage: "moderate usage",
      sectors: [0, 0.33, 0.66], sessionState: 4, lapsTotal: 20, me: 5, driversRev: -1, mapRev: -1, mapProgress: null, pitLoss: 24,
    },
    cars: demoCars(t),
  };
}

// ——— Avvio ———
const params = new URLSearchParams(location.search);
let id = params.get("id") ?? "delta";
side = Number(params.get("side") ?? (params.get("id") === "radar" ? 0 : -1));
let cfg: Config = { edit: params.has("edit"), items: {} };
// solo anteprima nel browser: ?scala=150&opts=pct,clutch per provare grandezza e caselle
if (params.has("scala") || params.has("opts")) {
  const o: Record<string, boolean | string> = {};
  // «opts=sectors,view:segue»: caselle accese e scelte (chiave:valore)
  for (const k of (params.get("opts") ?? "").split(",").filter(Boolean)) {
    const [key, val] = k.split(":");
    o[key] = val ?? true;
  }
  cfg.items[params.get("id") ?? "delta"] = { on: true, opacity: 86, scale: Number(params.get("scala") ?? 100), opts: o };
}
let view: View | null = null;
let lastSlow: Slow | null = null;
let lastFast: Fast | null = null;
let live = false; // dati veri da iRacing

function build() {
  const it = item(cfg, id);
  // F43 · modalità leggera: niente animazioni
  document.body.classList.toggle("light", !!(cfg as Config & { light?: boolean }).light);
  view = (BUILDERS[id] ?? buildDelta)(it);
  view.el.id = "root";
  view.el.style.setProperty("--bg-a", String(it.opacity / 100));
  if (id === "radar" && side === 0) {
    // radar a barre: si sposta e si ridimensiona come gli altri overlay
    view = buildRadarBars(it);
  }
  if (id === "radar" && side !== 0) {
    // il radar a luci riempie la sua striscia al bordo dello schermo e non si sposta
    $zoom.replaceChildren(view.el);
    $zoom.style.transform = "none";
    if (lastFast) view.update(lastFast, lastSlow, lastCars);
    return;
  }
  // in «Sposta» si muove solo l'overlay selezionato (3/12/2026): gli altri restano come in gara, un clic li seleziona
  const sel = (cfg as Config & { sel?: string }).sel ?? "";
  if (cfg.edit && IN_APP && sel !== id) {
    const pick = document.createElement("div");
    pick.id = "pick";
    pick.title = "Clic per spostare questo overlay";
    pick.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      invoke("overlay_select", { id });
    });
    view.el.append(pick);
  }
  // tasto destro: le impostazioni di questo overlay (3/12/2026)
  if (cfg.edit && IN_APP) {
    view.el.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      invoke("overlay_context", { id, win: snapId() });
    });
  }
  if (cfg.edit && (sel === id || !IN_APP)) {
    hookSnap();
    const drag = document.createElement("div");
    drag.id = "drag";
    drag.setAttribute("data-tauri-drag-region", "");
    drag.innerHTML = `<span>${DEFS[id]?.name ?? id}</span>`;
    view.el.append(drag);
    // angolo in basso a destra: trascinalo per ingrandire o rimpicciolire l'overlay
    const grip = document.createElement("div");
    grip.id = "grip";
    grip.title = "Trascina per cambiare la grandezza";
    grip.addEventListener("pointerdown", (e) => {
      e.preventDefault();
      e.stopPropagation();
      grip.setPointerCapture(e.pointerId);
      const s0 = item(cfg, id).scale, x0 = e.screenX, w0 = Math.max(view!.el.offsetWidth * (s0 / 100), 40);
      const move = (ev: PointerEvent) => {
        const s = Math.round(Math.min(300, Math.max(40, (s0 * (w0 + (ev.screenX - x0))) / w0)));
        if (s === item(cfg, id).scale) return;
        cfg.items[id] = { ...item(cfg, id), scale: s };
        $zoom.style.transform = `scale(${s / 100})`;
        fit();
      };
      const up = () => {
        grip.removeEventListener("pointermove", move);
        grip.removeEventListener("pointerup", up);
        if (IN_APP) invoke("overlay_set_scale", { id, scale: item(cfg, id).scale });
      };
      grip.addEventListener("pointermove", move);
      grip.addEventListener("pointerup", up);
    });
    view.el.append(grip);
  }
  $zoom.replaceChildren(view.el);
  $zoom.style.transform = `scale(${it.scale / 100})`;
  if (lastFast) view.update(lastFast, lastSlow, lastCars);
  fit();
}

/** Snap (3/12/2026): mentre sposti si vedono le linee; quando lasci l'overlay si aggancia ai bordi, al centro e agli altri */
let snapHooked = false;
// la finestra del radar a barre si chiama «ov-radar-barre», non «ov-radar»: lo snap usa il nome vero della finestra
const snapId = () => (IN_APP ? getCurrentWindow().label.replace(/^ov-/, "") : id);
function hookSnap() {
  if (snapHooked || !IN_APP) return;
  snapHooked = true;
  let timer = 0;
  let last = 0;
  getCurrentWindow().onMoved(() => {
    if (!cfg.edit) return;
    const now = Date.now();
    if (now - last > 60) {
      last = now;
      invoke("overlay_snap", { id: snapId(), apply: false });
    }
    clearTimeout(timer);
    timer = window.setTimeout(() => invoke("overlay_snap", { id: snapId(), apply: true }), 350);
  });
}

/** La finestra prende la misura dell'overlay (per la grandezza scelta) */
let lastSize = "";
function fit() {
  if (!IN_APP || !view) return;
  const s = item(cfg, id).scale / 100;
  const w = Math.ceil(view.el.offsetWidth * s), h = Math.ceil(view.el.offsetHeight * s);
  const key = `${w}x${h}`;
  if (w < 4 || h < 4 || key === lastSize) return;
  lastSize = key;
  getCurrentWindow().setSize(new LogicalSize(w, h));
}
new ResizeObserver(fit).observe($zoom);

let straightSince = 0;
let driversRev = -2;
let mapRev = -2;
let lastCars: Car[] | null = null;
function onFrame(fr: Frame) {
  if (fr.slow) {
    lastSlow = fr.slow;
    // l'elenco dei piloti si richiede solo quando cambia
    // P8.6: disegno della pista (si richiede quando cambia)
    if (id === "mappa" && fr.slow.mapRev !== mapRev) {
      mapRev = fr.slow.mapRev;
      if (mapRev === -1) setMap(demoMap());
      else if (IN_APP) invoke<TrackMap | null>("overlay_map").then(setMap);
    }
    if (fr.slow.driversRev !== driversRev && (id === "relative" || id === "classifica" || id === "mappa" || id === "stratega" || id === "linea" || id === "arriva" || id === "distacchi" || id === "direzione" || id === "giroveloce" || id === "testa" || id === "incontro")) {
      driversRev = fr.slow.driversRev;
      if (driversRev === -1) setDrivers(demoDrivers());
      else if (IN_APP) invoke<Drivers>("overlay_drivers").then(setDrivers);
    }
  }
  if (fr.cars) lastCars = fr.cars;
  lastFast = fr.fast;
  // F21 · modalità notte: overlay più scuri quando in iRacing è notte (o sempre, se scelto)
  const nightMode = String((cfg as Config & { night?: string }).night ?? "auto");
  document.body.classList.toggle("night", nightMode === "sempre" || (nightMode === "auto" && !!fr.fast.night));
  document.body.classList.toggle("neutro", (cfg as Config & { theme?: string }).theme === "neutro");
  // idea 35 (3/12/2026): l'overlay si nasconde in curva e torna in rettilineo (casella «Nascondi in curva»)
  if (opt(item(cfg, id), id, "hideCorner") && !cfg.edit) {
    const c = coachOf(fr.fast);
    const corner = (c?.cur ?? -1) >= 0 || Math.abs(fr.fast.steer) > 0.5 || fr.fast.brake > 0.2;
    if (corner) straightSince = 0;
    else if (!straightSince) straightSince = Date.now();
    document.body.classList.toggle("corner-hide", corner || Date.now() - straightSince < 600);
  } else document.body.classList.remove("corner-hide");
  // B1 (8/12/2026): «solo quando sei in macchina» / «solo in garage»
  const vis = String(item(cfg, id).opts.vis ?? "sempre");
  document.body.classList.toggle("vis-hide", !cfg.edit && ((vis === "pista" && !fr.fast.onTrack) || (vis === "garage" && !fr.fast.inGarage)));
  view?.update(fr.fast, fr.slow ?? null, fr.cars ?? null);
}

async function start() {
  if (IN_APP) {
    const hello = await invoke<{ id: string; side: number; config: Config }>("overlay_hello");
    id = hello.id;
    side = hello.side;
    await listen<{ author: string; text: string }>("ov-box", (e) => (boxMsg = { ...e.payload, at: Date.now() }));
    await listen<BoxQ>("ov-assetto", (e) => (boxQ = e.payload));
    await listen<Gar>("ov-garage", (e) => (garage = e.payload));
    await listen<Strat>("ov-stratega", (e) => (strat = e.payload));
    // B2: comando rapido «Azzera il picco della Forza G»
    await listen("ov-gpeak", () => gPeakReset++);
    // B4: etichette del team cambiate → si richiede di nuovo l'elenco dei piloti
    await listen("ov-tags", () => (driversRev = -2));
    // P8.6: verso del disegno di iRacing capito dalla tua auto → si salva per quella pista
    onMapDirection((reversed) => invoke("overlay_map_dir", { reversed }));
    cfg = hello.config;
    setNicks((cfg as Config & { nicks?: Record<string, string> }).nicks);
    await listen<Config>("ov-config", (e) => {
      cfg = e.payload;
      setNicks((cfg as Config & { nicks?: Record<string, string> }).nicks);
      build();
    });
    await listen<Frame>("ov-data", (e) => {
      live = e.payload.fast.connected;
      // senza iRacing, in modalità «sposta» si vedono dati di esempio per capire la misura
      if (!live && cfg.edit) return;
      onFrame(e.payload);
    });
  }
  build();
  // dati di esempio: nell'anteprima del browser, o in «sposta» senza iRacing
  const tick = (t: number) => {
    if (!IN_APP || (cfg.edit && !live)) onFrame(demo(t));
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
}
start();
