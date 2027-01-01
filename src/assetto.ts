// S1 (29/12/2026, bozza approvata da Gianluca) · Scheda «Assetto»: il diario di cosa fa l'auto.
// Dove (mappa con le curve del Coach), quando, cosa e quanto. I dati e il salvataggio sono in src-tauri/src/assetto.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type Said = { problem: string; phase: string; place: string; corner: number; strength: number };
type Note = { id: string; said: Said; pct: number | null; lap: number; sent: boolean; seen?: [string, string] | null };
type Tyre = { out: number; mid: number; inn: number; press: number };
type Run = { at: number; laps: number; best: number; temp: number; wet: boolean; tyres: Tyre[]; items: { level: string; title: string; text: string }[] };
type Diag = { auto: boolean; clean: boolean; job: [number, number] | null; jobEnd: string; recording: boolean; msg: string; run: Run | null };
/** S3 (bozza A approvata il 30/12/2026): regole e prova in corso sono in src-tauri/src/consiglio.rs */
/** S6 (bozza approvata il 31/12/2026): cosa ne sa il team, src-tauri/src/condivisi.rs */
type Know = { votes: ("better" | "same" | "worse")[]; text: string };
type Share = { state: "ask" | "update" | "shared" | "other" | "mine" | "bought"; track: string; laps: number; changes: string[]; sent: boolean };
type Mate = { id: string; name: string; laps: number; temp: number | null; wet: boolean; kept: number; at: number; same: number; rows: [string, string, string][] };
type Opt = { id: string; name: string; path: string; from: string; to: string; why: string; lose: string; team: Know | null };
type Case = { key: string; title: string; watch: string; seen: [string, string]; msg: string | null; opts: Opt[] };
/** Confronto tra i giri prima e dopo la modifica (src-tauri/src/confronto.rs) */
type Side = { laps: number; temp: number; fuel: number };
type Cmp = {
  kind: "yes" | "no" | "mix" | "unk" | "bad" | "a" | "b"; title: string; text: string; a: Side; b: Side;
  rows: { name: string; value: string; level: string; word: string }[];
  turns: { n: number; d: number; lim: number; a: number; b: number; focus: boolean }[];
};
type Trial = { feel: string; cmp: Cmp | null;  title: string; watch: string; name: string; path: string; from: string; to: string; set: boolean; laps: number; need: number; back: boolean; others: boolean };
type Advice = { car: boolean; cases: Case[]; trial: Trial | null; log: [string, string][] };
/** S5 (bozza approvata il 30/12/2026): setup di partenza, src-tauri/src/partenza.rs */
type Two = { names: string[]; from: string[]; made: boolean; same: number; rows: [string, string, string][] };
type Row = { name: string; value: string; state: "" | "ok" | "no" | "try" | "free"; now: string | null; note: string };
type Start = { hint: string; others: [number, string][]; read: boolean; mates: [string, string][]; mate: Mate | null } & (
  | { state: "pick"; car: string; two: Two | null }
  | { state: "sheet"; safe: string; variant: string; laps: number; title: string; why: string; ok: number; tot: number; chosen: boolean; pages: { name: string; rows: Row[] }[]; duel: { pick: number; names: string[]; laps: [number, number]; need: number; cmp: Cmp | null } | null }
);
type Corner = { s: number; a: number; e: number };
type State = {
  session: string; track: string; car: string; runLaps: number; temp: number | null; fixed: boolean | null; bias: number | null;
  corners: Corner[]; points: [number, number][]; notes: Note[]; setup: [string, string][]; box: boolean; paired: boolean; keys: string[]; live: boolean; garage: "" | "sheet" | "trial"; diag: Diag; advice: Advice; start: Start | null; share: Share | null;
};

const PROBLEMS: [string, string][] = [["under", "Sottosterza"], ["over", "Sovrasterza"], ["brake", "Instabile in frenata"], ["traction", "Poca trazione"], ["bottom", "Tocca il fondo"], ["kerb", "Salta sui cordoli"]];
const PHASES: [string, string][] = [["entry", "In ingresso"], ["mid", "A centro curva"], ["exit", "In uscita"]];
const STRENGTH: [string, string][] = [["1", "Poco"], ["2", "Abbastanza"], ["3", "Tanto"]];
const PLACES: Record<string, string> = { all: "Dappertutto", slow: "Curve lente", fast: "Curve veloci", one: "Una curva" };

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);
const low = (list: [string, string][], k: string) => (list.find(([x]) => x === k)?.[1] ?? "").toLowerCase();

let st: State | null = null;
let drawn = "";
const pick: Said = { problem: "under", phase: "exit", place: "all", corner: 0, strength: 2 };

/** «Curva 5: sottosterza in uscita, abbastanza» */
const text = (x: Said) =>
  `${x.place === "corner" ? `Curva ${x.corner}` : PLACES[x.place] ?? ""}: ${low(PROBLEMS, x.problem)}${x.phase && x.problem !== "brake" ? ` ${low(PHASES, x.phase)}` : ""}${x.strength ? `, ${low(STRENGTH, String(x.strength))}` : ""}`;

/** Mappa: pista, tratto della curva scelta e numeri fuori dalla linea */
function map(s: State): string {
  const n = s.points.length;
  const num = (k: number) => `data-c="${k}" class="${pick.place === "corner" && pick.corner === k ? "on" : ""} ${s.notes.some((x) => x.said.place === "corner" && x.said.corner === k) ? "has" : ""}"`;
  if (!s.corners.length) return `<p class="small">Le curve compaiono dopo il primo giro pulito.</p>`;
  if (n < 50) return `<div class="as-nums">${s.corners.map((_, i) => `<button type="button" ${num(i + 1)}>${i + 1}</button>`).join("")}</div>`;
  const xs = s.points.map((p) => p[0]), ys = s.points.map((p) => -p[1]);
  const x0 = Math.min(...xs), y0 = Math.min(...ys), w = Math.max(...xs) - x0, h = Math.max(...ys) - y0;
  const k = Math.min(1000 / w, 620 / h);
  const P = xs.map((x, i): [number, number] => [(x - x0) * k, (ys[i] - y0) * k]);
  const line = (a: number, b: number) => {
    const out: string[] = [];
    for (let i = a; i <= b; i++) out.push(P[((i % n) + n) % n].map((v) => v.toFixed(1)).join(","));
    return out.join(" ");
  };
  // numeri dalla parte esterna della curva; quelli troppo vicini si allontanano
  const R = 27, d = Math.max(3, Math.round(n * 0.012));
  const at = s.corners.map((c) => {
    const i = Math.round(c.a * (n - 1)), p = P[i], a = P[(i - d + n) % n], b = P[(i + d) % n];
    let mx = (a[0] + b[0]) / 2 - p[0], my = (a[1] + b[1]) / 2 - p[1];
    let l = Math.hypot(mx, my);
    if (l < 0.5) [mx, my, l] = [a[1] - b[1], b[0] - a[0], Math.hypot(a[1] - b[1], b[0] - a[0]) || 1];
    return [p[0] - (mx / l) * 46, p[1] - (my / l) * 46];
  });
  for (let r = 0; r < 30; r++)
    for (let i = 0; i < at.length; i++)
      for (let j = i + 1; j < at.length; j++) {
        const dx = at[j][0] - at[i][0], dy = at[j][1] - at[i][1], l = Math.hypot(dx, dy) || 1, push = (2 * R + 4 - l) / 2;
        if (push > 0) {
          at[i][0] -= (dx / l) * push; at[i][1] -= (dy / l) * push;
          at[j][0] += (dx / l) * push; at[j][1] += (dy / l) * push;
        }
      }
  const bx = [...P, ...at], pad = R + 6;
  const vx = Math.min(...bx.map((p) => p[0])) - pad, vy = Math.min(...bx.map((p) => p[1])) - pad;
  const vw = Math.max(...bx.map((p) => p[0])) + pad - vx, vh = Math.max(...bx.map((p) => p[1])) + pad - vy;
  const c = pick.place === "corner" ? s.corners[pick.corner - 1] : null;
  const hot = c ? line(Math.round(c.s * (n - 1)), Math.round(c.e * (n - 1))) : pick.place === "all" ? line(0, n) : "";
  return `<svg class="as-map" viewBox="${[vx, vy, vw, vh].map((v) => v.toFixed(0)).join(" ")}" role="group" aria-label="Mappa della pista, scegli una curva">
    <polyline class="t" points="${line(0, n)}"/>${hot ? `<polyline class="hot" points="${hot}"/>` : ""}
    ${at.map(([x, y], i) => `<g ${num(i + 1)} tabindex="0" role="button" aria-label="Curva ${i + 1}"><circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="${R}"/><text x="${x.toFixed(1)}" y="${y.toFixed(1)}">${i + 1}</text></g>`).join("")}</svg>`;
}

/** Cosa si vede nella telemetria dell'ultima uscita (src-tauri/src/diagnosi.rs) */
function diag(d: Diag): string {
  const msg = d.msg ? `<p class="as-dmsg">${esc(d.msg)}</p>` : "";
  const r = d.run;
  if (!r)
    return msg || `<p class="small">${d.recording ? "iRacing sta registrando: la diagnosi arriva quando esci dall'auto, dopo almeno 3 giri puliti." : "Con la telemetria di iRacing accesa, quando esci dall'auto qui trovi gomme, altezze, bloccaggi ed equilibrio. Servono almeno 3 giri puliti."}</p>`;
  const m = Math.floor(r.best / 60), sec = (r.best - m * 60).toFixed(1).padStart(4, "0").replace(".", ",");
  const when = new Date(r.at * 1000).toLocaleString("it-IT", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
  const wheel = ["Ant. sinistra", "Ant. destra", "Post. sinistra", "Post. destra"];
  return `${msg}<div class="as-info"><span>Uscita del ${when}</span><span><b>${r.laps}</b> giri puliti</span><span>Migliore <b>${m}:${sec}</b></span><span>Pista <b>${Math.round(r.temp)}°</b>${r.wet ? " bagnata" : ""}</span></div>
    <ul class="as-find">${r.items.map((i) => `<li class="${i.level}"><b>${esc(i.title)}</b><span>${esc(i.text)}</span></li>`).join("")}</ul>
    ${r.tyres.some((t) => t.mid > 0) ? `<table class="as-ty"><caption>Gomme quando lavorano: temperatura in superficie e pressione a caldo</caption><thead><tr><th></th><th>Esterno</th><th>Centro</th><th>Interno</th><th>Pressione</th></tr></thead><tbody>${r.tyres.map((t, i) => `<tr><th>${wheel[i]}</th><td>${Math.round(t.out)}°</td><td>${Math.round(t.mid)}°</td><td>${Math.round(t.inn)}°</td><td>${Math.round(t.press)} kPa</td></tr>`).join("")}</tbody></table>` : ""}`;
}

/** Consiglio: problema scelto, strada scelta, elenco delle altre strade aperto */
const tip = { key: "", id: "", open: false, turns: false };
const val = (from: string, to: string) => `<div class="as-val">${esc(from)} <em>diventa</em> ${esc(to)}</div>`;

const FEEL: Record<string, string> = { yes: "meglio", eq: "uguale", no: "peggio" };
const ans = (k: string, text: string, main = false) => `<button type="button" class="${main ? "" : "ghost"}" data-ans="${k}">${text}</button>`;

/** Curve chiuse: quanto si guadagna o si perde in ognuna */
function turnList(c: Cmp, mine: string): string {
  const max = Math.max(0.25, ...c.turns.map((x) => Math.max(Math.abs(x.d), x.lim))), pct = (x: number) => ((Math.abs(x) / max) * 50).toFixed(1);
  if (!c.turns.some((x) => x.lim > 0)) return "";
  return `<details class="as-turns" ${tip.turns ? "open" : ""}><summary>Curva per curva</summary>${c.turns
    .map((x) => {
      const lv = Math.abs(x.d) < x.lim ? "" : x.d < 0 ? "g" : "b";
      return `<div class="${x.focus ? "me" : ""}"><b>Curva ${x.n}</b><span class="as-bar"><u style="width:${2 * Number(pct(x.lim))}%"></u><i class="${lv}" style="width:${pct(x.d)}%;${x.d < 0 ? "right" : "left"}:50%"></i></span><span>${x.d > 0.004 ? "+" : x.d < -0.004 ? "−" : ""}${Math.abs(x.d).toFixed(2).replace(".", ",")} s</span></div>`;
    })
    .join("")}<p class="small">A sinistra più veloce, a destra più lenta. Dentro la fascia grigia è la variazione normale tra i tuoi giri: non conta. ${mine}</p></details>`;
}

const sideBox = (name: string, v: string, s: Side) =>
  `<div><b>${esc(name)}</b>${v ? ` · ${esc(v)}` : ""}<small>${s.laps} gir${s.laps === 1 ? "o pulito" : "i puliti"} · pista ${Math.round(s.temp)}° · ${s.fuel.toFixed(1).replace(".", ",")} litri</small></div>`;

/** Setup di partenza: scheda nell'ordine del garage, oppure due basi se la pista è nuova */
const VARIANTS: [string, string][] = [["race", "Gara"], ["qual", "Qualifica"], ["safe", "Sicura"]];
const go = (k: string, v: string | number, text: string, main = false) => `<button type="button" class="${main ? "" : "ghost"}" data-start="${k}" data-v="${v}">${text}</button>`;

const team = (k: string, v: string, text: string, main = false) => `<button type="button" class="${main ? "" : "ghost"}" data-team="${k}" data-v="${esc(v)}">${text}</button>`;
const giri = (n: number) => `${n} gir${n === 1 ? "o" : "i"}`;

/** S6 · Setup di un compagno sulla stessa pista */
function mate(m: Mate): string {
  const day = new Date(m.at * 1000).toLocaleDateString("it-IT", { day: "numeric", month: "long" });
  return `<div class="as-src as-mate"><small>Del team</small><b>Il setup di ${esc(m.name)}</b><span>${giri(m.laps)}${m.temp != null ? ` con la pista a ${Math.round(m.temp)}°` : ""}${m.wet ? ", anche sul bagnato" : ""}, condiviso il ${day}.${m.kept ? ` Tiene ${m.kept === 1 ? "una modifica" : `${m.kept} modifiche`} di assetto.` : ""}</span>
    ${m.rows.length ? `<table class="as-sig as-two"><thead><tr><th></th><th><b>Il tuo</b></th><th><b>${esc(m.name)}</b></th></tr></thead><tbody>${m.rows.map(([n, x, y]) => `<tr><th>${esc(n)}</th><td>${esc(x)}</td><td>${esc(y)}</td></tr>`).join("")}</tbody></table><p class="small">${m.same ? `Gli altri ${m.same} valori sono uguali. ` : ""}La benzina la scegli tu.</p>` : ""}
    <div class="as-act">${team("from", m.id, `Parto da ${esc(m.name)}`, true)}${team("skip", m.id, "Tengo il mio")}</div></div>`;
}

/** S6 · Il setup con cui hai girato: del team, comprato o solo tuo */
function share(s: Share): string {
  const wait = s.sent ? "" : " Parte appena il sito risponde.";
  const buy = team("bought", "", "È comprato"), off = team("remove", "", "Togli dal team");
  const [title, text, act] = {
    ask: ["Lo condividi con il team?", `Gli altri piloti lo trovano come base su ${s.track}, con il tuo nome. Passano i valori, i giri e la temperatura della pista. La benzina no.`, team("share", "", "È del team, condividi", true) + buy + team("mine", "", "Solo per me")],
    update: ["Aggiorni quello del team?", "Su questa pista hai già condiviso un setup. Questo è diverso: se lo aggiorni prende il posto dell'altro.", team("share", "", "Aggiorna", true) + team("mine", "", "Lascia quello di prima") + buy + off],
    shared: ["Condiviso con il team", `I piloti lo trovano nel Setup di partenza di ${s.track}. Se fai altre modifiche ti chiedo se aggiornarlo.${wait}`, off + buy],
    other: ["Al team resta quello di prima", "Questo setup non lo propongo ai compagni. Puoi sempre metterlo al posto dell'altro.", team("share", "", "Aggiorna quello del team") + off],
    mine: ["Non lo propongo ai compagni", "Puoi condividerlo quando vuoi. Sulla pagina Setup del sito il team vede comunque il setup del tuo giro migliore, come sempre.", team("share", "", "Condividi con il team") + buy],
    bought: ["Resta sul tuo PC", "I setup comprati non si condividono: da adesso al sito non vanno né i valori né le prove fatte con questo setup. Vale anche se lo ritocchi.", team("free", "", "Non è comprato")],
  }[s.state];
  return `<div class="as-lab">Il tuo setup</div><p><b>${giri(s.laps)} puliti</b>${s.changes.length ? `. Modifiche tenute: ${s.changes.map(esc).join(", ")}.` : ` su ${esc(s.track)}.`}</p>
    <div class="as-tip"><b>${title}</b><p>${esc(text)}</p><div class="as-act">${act}</div></div>`;
}

/** S6 · un segno per ogni pilota che ha provato la modifica */
const know = (k: Know | null) =>
  k ? `<div class="as-know"><b>Nel team</b>${k.votes.length ? `<span class="as-votes" aria-hidden="true">${k.votes.map((v) => `<i class="${v}"></i>`).join("")}</span>` : ""}<span>${esc(k.text)}</span></div>` : "";

function startHead(b: Start): string {
  if (b.state === "pick") return "Setup di partenza: scegli la base";
  if (!b.read) return "Setup di partenza: la scheda dei valori";
  return b.ok === b.tot ? `Setup di partenza: tutti i ${b.tot} valori sono giusti` : `Setup di partenza: ${b.ok} valori giusti su ${b.tot}`;
}

function start(b: Start): string {
  const from = b.mate ? mate(b.mate) : "";
  const list = b.others.length + b.mates.length
    ? `<label class="field as-from">${b.state === "pick" ? "Oppure parti da una pista a tua scelta" : "Parti da un altro setup"} <select id="as-base"><option value="">Scegli la pista (${b.hint})</option>${b.mates.length ? `<optgroup label="Del team, su questa pista">${b.mates.map(([i, n]) => `<option value="team:${esc(i)}">Il setup di ${esc(n)}</option>`).join("")}</optgroup><optgroup label="Tuoi">` : ""}${b.others.map(([i, t]) => `<option value="${i}">${esc(t)}</option>`).join("")}${b.mates.length ? "</optgroup>" : ""}</select></label>`
    : "";
  if (b.state === "pick") {
    const t = b.two;
    return `${from}<p>Qui non hai ancora un setup. <b>Prima guarda nel garage</b>, in «iRacing Setups», se c'è quello di questa pista: è il punto di partenza migliore.</p>
      ${b.read ? `<div class="as-act">${go("now", "", "Ho caricato quello di iRacing", true)}</div>` : ""}
      ${t ? `<p class="as-gap">Se non c'è, prova queste due basi. Le confronta il programma.</p>
      <table class="as-sig as-two"><thead><tr><th></th>${t.names.map((n, i) => `<th><b>${esc(n)}</b>${esc(t.from[i])}</th>`).join("")}</tr></thead><tbody>${t.rows.map(([n, x, y]) => `<tr><th>${esc(n)}</th><td>${esc(x)}</td><td>${esc(y)}</td></tr>`).join("")}</tbody></table>
      <p class="small">Gli altri ${t.same} valori sono uguali.${t.made ? " La seconda l'ha calcolata il programma seguendo il manuale: su questo PC non ha ancora girato. Se l'auto ti sembra troppo leggera, torna alla prima." : ""}</p>
      <div class="as-act">${go("two", 0, "Parto da Più carico", !b.read)}${go("two", 1, "Parto da Più scarico")}</div>` : `<p class="small">Due basi da proporti non le ho ancora: servono setup della ${b.car} usati su altre piste, su questo PC.</p>`}${list}`;
  }
  const d = b.duel;
  let duel = "";
  if (d) {
    const c = d.cmp, on = d.pick, other = 1 - on, win = c?.kind === "a" ? 0 : c?.kind === "b" ? 1 : -1;
    const keep = (i: number) => go("win", i, `Tengo ${d.names[i]}`, i === win);
    duel = c
      ? `<div class="as-ab">${sideBox(d.names[0], "", c.a)}${sideBox(d.names[1], "", c.b)}</div><div class="as-tip"><div class="as-verd">${esc(c.title)}</div><p>${esc(c.text)}</p><div class="as-act">${win === 1 ? keep(1) + keep(0) : keep(0) + keep(1)}</div></div>${turnList(c, `Il confronto è di ${d.names[1]} rispetto a ${d.names[0]}.`)}`
      : `<div class="as-tip"><b>Prova delle due basi</b><ol class="as-steps">${d.names.map((n, i) => `<li class="${d.laps[i] >= d.need ? "ok" : ""}"><span>${esc(n)}: <b>${d.laps[i]}</b> giri puliti con la telemetria. Fanne 8, almeno ${d.need}.</span></li>`).join("")}</ol>
        <p>I giri si contano quando esci dall'auto. Usa la stessa benzina con tutte e due.</p><div class="as-act">${go("swap", "", `Passa a ${d.names[other]}`, d.laps[on] >= d.need)}</div></div>`;
  }
  return `${from}<div class="as-src"><b>${esc(b.title)}</b><span>${esc(b.why)}</span></div>
    <div class="as-pick" role="group" aria-label="Versione">${VARIANTS.map(([k, t]) => `<button type="button" data-start="variant" data-v="${k}" class="${k === b.variant ? "on" : ""}" aria-pressed="${k === b.variant}">${t}</button>`).join("")}</div>
    ${b.variant === "qual" ? `<div class="as-laps"><span>Giri lanciati: <b>${b.laps}</b></span>${go("laps", b.laps - 1, "Uno in meno")}${go("laps", b.laps + 1, "Uno in più")}</div>` : ""}
    ${b.variant === "safe" ? `<p class="small">Posteriore più fermo: ${b.safe ? `${b.safe} e ` : ""}più freno davanti. In curva perdi un po' di velocità.</p>` : ""}
    ${duel}
    <p>${!b.read ? "Il programma non riesce a leggere il setup montato: il controllo funziona con le unità metriche di iRacing e con destra e sinistra uguali." : b.ok === b.tot ? "I valori del garage sono quelli della scheda: puoi uscire." : "Metti questi valori nel garage e premi Apply: il programma li controlla da solo."}</p>
    ${b.read && b.ok < b.tot ? `<div class="as-act">${overGarage("sheet")}</div>${st?.live ? "" : `<p class="small">Per vederli sopra il garage apri iRacing.</p>`}` : ""}
    ${b.pages.map((p) => `<div class="as-pg"><h3>${esc(p.name)}</h3>${p.rows.map((r) => `<div><i class="${r.state}" role="img" aria-label="${{ ok: "Giusto", no: "Da correggere", try: "In prova", free: "A tua scelta", "": "Non letto" }[r.state]}"></i><span>${esc(r.name)}</span><b>${esc(r.value)}</b>${r.state === "no" && r.now ? `<small class="no">Nel garage c'è ${esc(r.now)}.</small>` : ""}${r.note ? `<small>${esc(r.note)}</small>` : ""}</div>`).join("")}</div>`).join("")}
    ${list}${b.chosen ? `<div class="as-act">${go("reset", "", "Ricomincia dalla scelta")}</div>` : ""}`;
}

/** Overlay «Da cambiare» nel garage: apre, salta una voce, chiude */
function overGarage(mode: "sheet" | "trial"): string {
  if (!st || st.fixed) return "";
  const b = (k: string, text: string, main = false, off = false) => `<button type="button" class="${main ? "" : "ghost"}" data-gar="${k}" ${off ? "disabled" : ""}>${text}</button>`;
  if (st.garage === mode) return (mode === "sheet" ? b("next", "Salta questa voce") : "") + b("off", "Nascondi dal garage");
  return b(mode, "Mostra sopra il garage", mode === "sheet", !st.live);
}

/** Verdetto in evidenza, segnali sotto, curve chiuse (bozza A scelta da Gianluca il 30/12/2026) */
function verdict(t: Trial, c: Cmp): string {
  const act = c.kind === "yes" ? ans("keep", "Tengo la nuova", true) + ans("back", "Torno a prima")
    : c.kind === "no" ? ans("back", "Torno a prima", true) + ans("keep", "Tengo la nuova")
    : c.kind === "mix" ? ans("keep", "Tengo la nuova") + ans("back", "Torno a prima")
    : ans("more", c.kind === "bad" && c.rows.length === 0 && c.title.startsWith("Confronto") ? "Rifaccio la prova" : "Faccio altri giri", true) + ans("back", "Torno a prima") + ans("keep", "La tengo lo stesso");
  return `<div class="as-head"><b>${esc(t.title)}</b><small class="as-seen">${esc(t.name)}: ${esc(t.from)} diventa ${esc(t.to)}</small></div>
    <div class="as-ab">${sideBox("Prima", t.from, c.a)}${sideBox("Dopo", t.to, c.b)}</div>
    <div class="as-tip"><div class="as-verd">${esc(c.title)}</div><p>${esc(c.text)}</p>
      ${c.rows.length ? `<table class="as-sig"><thead><tr><th></th><th>Prima e dopo</th><th>Segnale</th></tr></thead><tbody>${c.rows.map((r) => `<tr><th>${esc(r.name)}</th><td>${esc(r.value)}</td><td class="${r.level}">${r.word}</td></tr>`).join("")}</tbody></table>` : ""}
      ${t.others ? `<p class="as-dmsg">Nel setup è cambiato anche altro: così non si capisce quale modifica ha funzionato.</p>` : ""}
      <div class="as-act">${act}</div></div>${turnList(c, "In viola le curve del tuo commento.")}`;
}

function advice(a: Advice): string {
  const log = a.log.length ? `<div class="as-lab">Prove fatte</div><ul class="as-log">${a.log.map(([t, r]) => `<li><b>${esc(t)}</b> · ${esc(r)}</li>`).join("")}</ul>` : "";
  if (!a.car) return `<p class="small">Per ora il consiglio c'è solo per FIA F4, Ligier JS P320, Super Formula Lights, tre GTP (Porsche 963, BMW M Hybrid V8 e Ferrari 499P) e otto GT3: Ferrari 296, Porsche 911 (992), Lamborghini Temerario, BMW M4 EVO, Mercedes-AMG 2020, Ford Mustang, McLaren 720S EVO e Acura NSX EVO 22.</p>`;
  const t = a.trial;
  if (t?.back)
    return `<div class="as-tip"><b>${esc(t.name)}: rimetti il valore di prima</b><div class="as-val">${esc(t.from)}</div><p>Nel garage: <b>${esc(t.path)}</b>. Quando il programma lo legge ti propone la strada dopo.</p><div class="as-act">${overGarage("trial")}<button type="button" class="ghost" data-ans="stop">L'ho rimesso</button></div></div>${log}`;
  if (t?.cmp) return verdict(t, t.cmp) + log;
  if (t) {
    const go = t.set && t.laps > 0 && !t.feel;
    const li = (ok: boolean, h: string) => `<li class="${ok ? "ok" : ""}"><span>${h}</span></li>`;
    return `<div class="as-head"><b>${esc(t.title)}</b></div><div class="as-tip"><b>Prova in corso: ${esc(t.name)}</b>${val(t.from, t.to)}
      <ol class="as-steps">${li(t.set, `${esc(t.path)}: metti <b>${esc(t.to)}</b>. ${t.set ? "Il programma l'ha letto." : "Non toccare altro, così si capisce cosa fa."}`)}${li(t.laps >= t.need, `Fai almeno <b>${t.need} giri</b> puliti. Fatti: ${t.laps}.`)}${li(!!t.feel, t.feel ? `Per te va <b>${FEEL[t.feel]}</b>. Il confronto arriva quando esci dall'auto, con la telemetria accesa.` : `Di' com'è andata. Guarda qui: ${esc(t.watch)}. Poi il programma confronta i giri prima e dopo.`)}</ol>
      ${t.others ? `<p class="as-dmsg">Nel setup è cambiato anche altro: così non si capisce quale modifica ha funzionato.</p>` : ""}
      <div class="as-act">${go ? `${ans("yes", "Meglio") + ans("eq", "Uguale") + ans("no", "Peggio")}` : t.set && t.feel ? ans("keep", "Tengo la nuova") + ans("back", "Torno a prima") + ans("more", "Faccio altri giri") : ""}${t.set ? "" : overGarage("trial")}<button type="button" class="ghost" data-ans="stop">Lascia stare</button></div></div>${log}`;
  }
  const c = a.cases.find((x) => x.key === tip.key) ?? a.cases[0];
  if (!c) return `<p class="small">Salva un commento nel diario: il consiglio parte da lì e dalla telemetria.</p>${log}`;
  const more = a.cases.length > 1 ? `<div class="as-pick" role="group" aria-label="Problema">${a.cases.map((x) => `<button type="button" data-case="${x.key}" class="${x === c ? "on" : ""}" aria-pressed="${x === c}">${esc(x.title)}</button>`).join("")}</div>` : "";
  const head = `${more}<div class="as-head">${more ? "" : `<b>${esc(c.title)}</b>`}<small class="as-seen ${c.seen[0]}">Telemetria: ${esc(c.seen[1])}</small></div>`;
  if (c.msg) return `${head}<div class="as-warn">${esc(c.msg)}</div>${log}`;
  const o = c.opts.find((x) => x.id === tip.id) ?? c.opts[0];
  const rest = c.opts.filter((x) => x !== o);
  return `${head}<div class="as-tip"><b>${esc(o.name)}</b>${val(o.from, o.to)}${know(o.team)}
    <dl><dt>Perché</dt><dd>${esc(o.why)}</dd><dt>Cosa puoi perdere</dt><dd>${esc(o.lose)}</dd><dt>Cosa guardare</dt><dd>${esc(c.watch)}: è lì che deve migliorare.</dd></dl>
    <div class="as-act"><button type="button" data-try="${o.id}" data-key="${c.key}">Provo questa</button><button type="button" class="ghost" data-lim="${o.id}" data-key="${c.key}">Non posso, è al limite</button></div></div>
    ${rest.length ? `<details class="as-oth" ${tip.open ? "open" : ""}><summary>Altre strade (${rest.length})</summary>${rest.map((x) => `<div class="as-row"><b>${esc(x.name)}: ${esc(x.from)} diventa ${esc(x.to)}</b><span>${esc(x.why)}</span>${know(x.team)}<button type="button" class="ghost" data-opt="${x.id}">Scegli questa</button></div>`).join("")}</details>` : ""}${log}`;
}

/** File di telemetria sul PC: quanti sono, quanto pesano, a che punto è la pulizia */
let filesAt = "";
async function files(d: Diag) {
  $<HTMLInputElement>("as-clean").checked = d.clean;
  const btn = $<HTMLButtonElement>("as-sweep");
  $("as-job").textContent = d.job ? `Leggo i file: ${d.job[0]} di ${d.job[1]}. Puoi continuare a usare il programma.` : d.jobEnd;
  btn.disabled = !!d.job;
  // si ricontano solo quando può essere cambiato qualcosa
  const key = `${d.run?.at}|${d.clean}|${d.jobEnd}|${!!d.job}`;
  if (d.job || key === filesAt) return;
  filesAt = key;
  const f = await invoke<{ count: number; size: string }>("diagnosi_files");
  $("as-files").innerHTML = f.count ? `Adesso sul PC: <b>${f.count} file, ${f.size}</b>` : "Nessun file di telemetria da cancellare.";
  btn.hidden = !f.count;
  btn.dataset.what = f.count === 1 ? `1 file (${f.size})` : `${f.count} file (${f.size})`;
}

const buttons = (list: [string, string][], attr: string, sel: string, off = false) =>
  list.map(([k, t]) => `<button type="button" data-${attr}="${k}" class="${k === sel ? "on" : ""}" aria-pressed="${k === sel}" ${off ? "disabled" : ""}>${t}</button>`).join("");

function draw() {
  if (!st) return;
  const s = st;
  const key = JSON.stringify([s, pick, tip.key, tip.id]);
  if (key === drawn) return; // niente di nuovo: non si tocca la pagina (resta il punto scelto con la tastiera)
  drawn = key;
  const none = !s.track;
  $("as-none").hidden = !none;
  $("as-body").hidden = none;
  $<HTMLInputElement>("as-box").checked = s.box;
  $<HTMLInputElement>("as-auto").checked = s.diag.auto;
  files(s.diag).catch(() => {});
  const free = s.keys.filter(Boolean).length;
  $("as-keys").textContent = free === 3 ? `Tasti: su ${s.keys[0]}, giù ${s.keys[1]}, conferma ${s.keys[2]}.` : "Per rispondere dal volante assegna i tre tasti «Assetto ai box» in Voce → Comandi rapidi.";
  if (none) return;
  $("as-info").innerHTML =
    `<span><b>${esc(s.car)}</b> · ${esc(s.track)}</span><span>Ultima uscita: <b>${s.runLaps} gir${s.runLaps === 1 ? "o" : "i"}</b></span>` +
    (s.temp ? `<span>Pista <b>${Math.round(s.temp)}°</b></span>` : "") +
    (s.fixed == null ? "" : s.fixed ? `<span class="as-fix">Setup fisso</span>` : `<span class="as-free">Setup libero</span>`);
  $("as-warn").hidden = !s.fixed;
  $("as-warn").innerHTML = `<b>Qui l'assetto è bloccato.</b> Il commento si salva lo stesso e serve a conoscere l'auto.${s.bias ? ` In macchina puoi cambiare solo la ripartizione dei freni, adesso al ${s.bias.toFixed(1).replace(".", ",")}%.` : ""}`;
  if (pick.place === "corner" && !s.corners[pick.corner - 1]) pick.place = "all";
  // il punto scelto con la tastiera resta dov'era
  const f = document.activeElement as HTMLElement | null, had = f?.closest("#as-body") ? Object.entries(f.dataset)[0] : null;
  $("as-mapbox").innerHTML = map(s);
  $("as-places").innerHTML = buttons([["all", "Dappertutto"], ["slow", "Curve lente"], ["fast", "Curve veloci"]], "place", pick.place);
  $("as-phase").innerHTML = buttons(PHASES, "phase", pick.problem === "brake" ? "" : pick.phase, pick.problem === "brake");
  $("as-prob").innerHTML = buttons(PROBLEMS, "prob", pick.problem);
  $("as-force").innerHTML = buttons(STRENGTH, "force", String(pick.strength));
  $("as-sum").textContent = text(pick);
  $("as-list").innerHTML =
    s.notes
      .map((x) => `<div class="as-it"><b>${esc(text(x.said))}</b><small>Dopo il giro ${x.lap}${x.said.strength ? ` · <span class="as-dots">${"●".repeat(x.said.strength)}</span>` : ""}${x.sent ? "" : " · da mandare al sito"}</small>${x.seen ? `<small class="as-seen ${x.seen[0]}">Telemetria: ${esc(x.seen[1])}</small>` : ""}<button type="button" class="ghost" data-del="${x.id}">Togli</button></div>`)
      .join("") || `<p class="small">Ancora nessun commento.</p>`;
  $("as-setup").innerHTML = s.setup.length ? `Setup di questi giri: ${s.setup.map(([k, v]) => `${k} <b>${esc(v)}</b>`).join(", ")}. Il programma lo legge da solo.` : "";
  $("as-diag").innerHTML = diag(s.diag);
  $("as-tip").innerHTML = advice(s.advice);
  $("as-start").hidden = !s.start;
  if (s.start) {
    $("as-start-t").textContent = startHead(s.start);
    $("as-start-b").innerHTML = start(s.start);
  }
  $("as-share").hidden = !s.share;
  $("as-share").innerHTML = s.share ? share(s.share) : "";
  if (had) $("as-body").querySelector<HTMLElement>(`[data-${had[0]}="${had[1]}"]`)?.focus();
}

async function refresh() {
  st = await invoke<State>("assetto_state").catch(() => st);
  draw();
}

export function initAssetto() {
  const pane = $("pane-assetto");
  const act = (t: HTMLElement) => {
    const b = t.closest<HTMLElement>("[data-c],[data-place],[data-phase],[data-prob],[data-force],[data-del],[data-case],[data-opt],[data-try],[data-lim],[data-ans],[data-start],[data-team],[data-gar]");
    if (!b) return;
    const d = b.dataset;
    if (d.gar) invoke("assetto_garage", { key: d.gar }).then(refresh);
    else if (d.start) invoke("assetto_start", { key: d.start, value: d.v ?? "" }).then(refresh);
    else if (d.team) invoke("assetto_team", { key: d.team, value: d.v ?? "" }).then(refresh);
    else if (d.c) [pick.place, pick.corner] = ["corner", Number(d.c)];
    else if (d.place) [pick.place, pick.corner] = [d.place, 0];
    else if (d.phase) pick.phase = d.phase;
    else if (d.prob) pick.problem = d.prob;
    else if (d.force) pick.strength = Number(d.force);
    else if (d.del) invoke("assetto_remove", { id: d.del }).then(refresh);
    else if (d.case) [tip.key, tip.id] = [d.case, ""];
    else if (d.opt) [tip.id, tip.open] = [d.opt, false];
    else if (d.try || d.lim) {
      tip.id = "";
      invoke("assetto_try", { problem: d.key, id: d.try ?? d.lim, limit: !!d.lim }).then(refresh);
    } else if (d.ans) invoke("assetto_answer", { result: d.ans }).then(refresh);
    draw();
  };
  pane.addEventListener("click", (e) => act(e.target as HTMLElement));
  pane.addEventListener("keydown", (e) => {
    if ((e.key === "Enter" || e.key === " ") && (e.target as Element).closest("g[data-c]")) {
      e.preventDefault();
      act(e.target as HTMLElement);
    }
  });
  pane.addEventListener("change", (e) => {
    const s = e.target as HTMLSelectElement;
    if (s.id !== "as-base" || !s.value) return;
    const id = s.value.split("team:")[1];
    (id ? invoke("assetto_team", { key: "from", value: id }) : invoke("assetto_start", { key: "base", value: s.value })).then(refresh);
  });
  pane.addEventListener("toggle", (e) => {
    const d = e.target as HTMLDetailsElement;
    if (d.classList.contains("as-oth")) tip.open = d.open;
    if (d.classList.contains("as-turns")) tip.turns = d.open;
  }, true);
  $("as-save").addEventListener("click", async () => {
    const msg = $("as-msg");
    try {
      await invoke("assetto_add", { said: { ...pick, phase: pick.problem === "brake" ? "" : pick.phase } });
      msg.className = "msg ok";
      msg.textContent = "Salvato nel diario.";
    } catch (e) {
      msg.className = "msg err";
      msg.textContent = String(e);
    }
    setTimeout(() => (msg.textContent = ""), 4000);
    refresh();
  });
  $<HTMLInputElement>("as-box").addEventListener("change", async (e) => {
    const on = (e.target as HTMLInputElement).checked;
    await invoke("overlay_toggle", { id: "assetto", on });
    await refresh();
    // acceso, ma l'interruttore generale degli overlay è spento: qui si dice dove accenderlo
    $("as-off").hidden = !on || !!st?.box;
  });
  $<HTMLInputElement>("as-auto").addEventListener("change", async (e) => {
    await invoke("diagnosi_auto", { on: (e.target as HTMLInputElement).checked });
    refresh();
  });
  $<HTMLInputElement>("as-clean").addEventListener("change", async (e) => {
    const box = e.target as HTMLInputElement;
    if (box.checked && !confirm("Da adesso il programma cancella per sempre i file di telemetria che ha già letto, un minuto dopo la fine dell'uscita. Con altri programmi non potrai più aprirli. Va bene?")) box.checked = false;
    await invoke("diagnosi_clean", { on: box.checked });
    refresh();
  });
  $("as-sweep").addEventListener("click", async () => {
    if (!confirm(`Il programma legge ${$("as-sweep").dataset.what}, tiene il riassunto di ogni uscita e poi cancella i file per sempre (non vanno nel cestino). Delle uscite con meno di 3 giri puliti non resta niente. Continuare?`)) return;
    try {
      await invoke("diagnosi_sweep");
      refresh();
    } catch (err) {
      $("as-job").textContent = String(err);
    }
  });
  listen("assetto-changed", refresh).catch(() => {});
  document.querySelector('.tab[data-tab="assetto"]')?.addEventListener("click", refresh);
  // con la scheda aperta i dati si aggiornano da soli
  setInterval(() => pane.classList.contains("sel") && !document.hidden && refresh(), 2000);
  refresh();
}
