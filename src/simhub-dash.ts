// Cruscotti SimHub fatti dalle scelte della scheda Cruscotto (12/12/2026, richiesta di Gianluca: «modificare da
// cruscotto e un tasto esporta su SimHub», con la pagina Coach uguale su telefono e SimHub).
// Stesse caselle, pagine, stile, centro, luci e avvisi del Cruscotto sul telefono (src-tauri/dash/index.html).
// Lo usano la scheda Cruscotto («Esporta su SimHub») e simhub/genera.mjs (i 6 cruscotti del team).
// Solo TypeScript «cancellabile» (niente enum): Node lo esegue così com'è.

export type DashPage = { name: string; slots: string[]; coach?: boolean };
export type DashCat = {
  style: "rare" | "realistic" | "simple";
  center: "speed" | "delta";
  lights: "barra" | "pallini" | "schermo";
  colors: "contrasto" | "rare";
  alerts: { flags: boolean; limiter: boolean; fuel: boolean };
  pages: DashPage[];
};
/** leds: quante luci di cambiata (il telefono ne ha 10; i cruscotti del team Formula 15 con le ultime blu) */
export type DashOptions = { leds?: number; description?: string };

const W = 1280, H = 720;
const GT = "Good Timing", LABEL = "Montserrat", MONO = "Cousine";
const N = "DataCorePlugin.GameData.NewData.", T = "DataCorePlugin.GameRawData.Telemetry.", X = "External.RarePitWall.";
const C = { white: "#FFFFFFFF", main: "#FF9600FF", p200: "#FFCF94FF", p300: "#FFB55CFF", ink: "#FF8E86A0", pb: "#FF3DDC84", slow: "#FFFFC93C", bad: "#FFFF4D6A", off: "#14FFFFFF" };

type Formula = { Expression: string; Interpreter?: number };
const nc = (e: string): Formula => ({ Expression: e });
const js = (e: string): Formula => ({ Interpreter: 1, Expression: e });
const JS_TIME = "function t(s){ if(!(s>0)) return '-:--.---'; var m=Math.floor(s/60); var r=(s-m*60).toFixed(3); return m+':'+(r<10?'0':'')+r; }";
const jsTime = (expr: string) => js(`${JS_TIME}\r\nreturn t(${expr});`);
const raw = (k: string) => `$prop('${T}${k}')`;
const ext = (k: string) => `$prop('${X}${k}')`;
const DASH = "'–'";
const extNum = (k: string, fmt: string, pre = "", post = "") => js(`var v=${ext(k)}; if(v===null||v===undefined) return ${DASH}; return '${pre}'+format(v,'${fmt}')+'${post}';`);
const extText = (k: string, n: number, short = false) =>
  js(`var v=${ext(k)}; if(!v) return ${DASH}; v=String(v)${short ? ".replace('sinistra','sx').replace('destra','dx')" : ""}; return v.substring(0,${n});`);
const signed = (v: string) => `(${v}>=0?'+':'-')+format(Math.abs(${v}),'0.00')`;
const sector = (n: number) => js(`var x=$prop('${N}Sector${n}LastLapTime'); if(x===null||x===undefined) return '--.---'; var v=timespantoseconds(x); return v>0 ? v.toFixed(3) : '--.---';`);
const fixed = (c: string) => nc(`'${c}'`);

/** le caselle: etichetta, etichetta corta (stile Realistic), testo, colore del testo */
type Item = [string, string, Formula, Formula?];
const ITEMS: Record<string, Item> = {
  delta: ["Delta", "DELTA", js(`var d=${raw("LapDeltaToBestLap")}; if(!${raw("LapDeltaToBestLap_OK")}) return ${DASH}; return ${signed("d")};`), js(`if(!${raw("LapDeltaToBestLap_OK")}) return '${C.white}'; return ${raw("LapDeltaToBestLap")}<0?'${C.pb}':'${C.bad}';`)],
  est: ["Stimato", "EST", jsTime(`${raw("LapBestLapTime")}+${raw("LapDeltaToBestLap")}`)],
  last: ["Ultimo", "LAST", jsTime(raw("LapLastLapTime"))],
  best: ["Migliore", "BEST", jsTime(raw("LapBestLapTime")), fixed(C.p300)],
  ideal: ["Ideale", "IDEAL", js(`${JS_TIME}\r\ntry { var s=0; for (var i=1;i<=3;i++){ var x=$prop('${N}Sector'+i+'BestLapTime'); if(x===null||x===undefined) return t(0); var v=timespantoseconds(x); if(!(v>0)) return t(0); s+=v; } return t(s); } catch(e) { return t(0); }`)],
  lapcur: ["Giro in corso", "LAP TIME", jsTime(raw("LapCurrentLapTime"))],
  s1: ["Settore 1", "S1", sector(1)],
  s2: ["Settore 2", "S2", sector(2)],
  s3: ["Settore 3", "S3", sector(3)],
  fuel: ["Benzina", "FUEL", nc(`format(isnull([${N}Fuel],0),'0.0')+' L'`)],
  flaps: ["Giri benzina", "LAPS", nc(`format(isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],0),'0.0')`), nc(`if(isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],0)>0 && isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],0)<2,'${C.bad}','${C.white}')`)],
  togo: ["Giri mancanti", "TO GO", nc(`if(isnull([${N}RemainingLaps],0)>0, format([${N}RemainingLaps],'0'), '–')`)],
  time: ["Tempo che resta", "TIME", nc(`format(isnull([${N}SessionTimeLeft],'00:00:00'),'h\\\\:mm\\\\:ss')`)],
  pos: ["Posizione", "POS", nc(`if(isnull([${N}Position],0)>0, 'P'+format([${N}Position],'0'), '–')`)],
  ahead: ["Davanti", "GAP ▲", extNum("Race.GapAhead", "0.0")],
  behind: ["Dietro", "GAP ▼", extNum("Race.GapBehind", "0.0")],
  inc: ["Incidenti", "INC", nc(`format(isnull([${T}PlayerCarMyIncidentCount],0),'0')+'x'`)],
  bias: ["Ripartizione", "BB", nc(`if(isnull([${N}BrakeBias],0)>0, format([${N}BrakeBias],'0.0'), '–')`)],
  tc: ["Controllo trazione", "TC", nc(`isnull([${N}TCLevel],'–')`)],
  abs: ["ABS", "ABS", nc(`isnull([${N}ABSLevel],'–')`)],
  map: ["Mappa motore", "MAP", nc(`isnull([${N}EngineMap],'–')`)],
  track: ["Pista", "TRACK", nc(`format(isnull([${N}RoadTemperature],0),'0')+'°'`)],
  air: ["Aria", "AIR", nc(`format(isnull([${N}AirTemperature],0),'0')+'°'`)],
  lap: ["Giro", "LAP", nc(`format(isnull([${N}CurrentLap],0),'0')+if(isnull([${N}TotalLaps],0)>0,'/'+format([${N}TotalLaps],'0'),'')`)],
  // Coach: i dati che manda Rare Pit Wall (gli stessi del telefono)
  cdelta: ["Delta Coach", "COACH Δ", js(`var d=${ext("Coach.Delta")}; if(d===null||d===undefined) return ${DASH}; return ${signed("d")};`), js(`var d=${ext("Coach.Delta")}; if(d===null||d===undefined) return '${C.white}'; return d<=0?'${C.pb}':'${C.bad}';`)],
  cgear: ["Marcia · minima", "GEAR·MIN", js(`var g=${ext("Coach.CornerGear")}, s=${ext("Coach.CornerMinSpeed")}; if(!g) return ${DASH}; return g+'ª'+(s?' · '+format(s,'0'):'');`)],
  cnext: ["Curva dopo", "NEXT", extText("Coach.NextCorner", 10, true)],
  catch: ["Ti prende", "CATCH", js(`var n=${ext("Race.CatchNumber")}, c=${ext("Race.CatchCorner")}; if(!n) return ${DASH}; return '#'+n+(c?' · c'+c:'');`), fixed(C.slow)],
  catchl: ["Tra", "IN", extNum("Race.CatchLaps", "0.0", "", " giri"), fixed(C.slow)],
  fueladd: ["Da mettere", "ADD", extNum("Fuel.ToAdd", "0.0", "+", " L")],
  aname: ["Davanti", "AHEAD", extText("Race.AheadName", 12)],
  bname: ["Dietro", "BEHIND", extText("Race.BehindName", 12)],
  cpos: ["Posizione di classe", "CLASS", js(`var v=${ext("Race.ClassPosition")}; return v>0 ? 'P'+v : ${DASH};`)],
  tip: ["Consiglio", "TIP", extText("Coach.Tip", 9), fixed(C.slow)],
};

// ——— elementi di SimHub ———
type El = Record<string, unknown>;
type Opt = {
  l: number; t: number; w: number; h: number; name?: string;
  bg?: string; bw?: number; bc?: string; r?: number; bcExpr?: Formula;
  font?: string; size?: number; text?: string; color?: string; bold?: boolean; align?: number;
  expr?: Formula; colorExpr?: Formula; show?: Formula;
};
const M = "SimHub.Plugins.OutputPlugins.GraphicalDash.Models.";
const uuid = () => crypto.randomUUID();
let sid = 0;
const bind = (target: string, f: Formula) => ({ Formula: f, Mode: 2, TargetPropertyName: target });
function bindings(o: Opt) {
  const b: Record<string, unknown> = {};
  if (o.expr) b.Text = bind("Text", o.expr);
  if (o.colorExpr) b.TextColor = bind("TextColor", o.colorExpr);
  if (o.show) b.Visible = bind("Visible", o.show);
  return Object.keys(b).length ? { Bindings: b } : {};
}
const geo = (o: Opt) => ({ Left: o.l, Top: o.t, Width: o.w, Height: o.h, Visible: true, Id: uuid(), Name: o.name ?? `Item${sid}`, Sid: sid++ });
function rect(o: Opt): El {
  const r = o.r ?? 0;
  const border: Record<string, unknown> = o.bw ? { BorderColor: o.bc, BorderTop: o.bw, BorderBottom: o.bw, BorderLeft: o.bw, BorderRight: o.bw } : {};
  if (o.bcExpr) border.Bindings = { BorderColor: bind("BorderColor", o.bcExpr) };
  return {
    $type: `${M}RectangleItem, SimHub.Plugins`, IsRectangleItem: true, BackgroundColor: o.bg ?? "#00FFFFFF",
    BorderStyle: { ...border, RadiusTopLeft: r, RadiusTopRight: r, RadiusBottomLeft: r, RadiusBottomRight: r },
    ...geo(o), ...bindings(o),
  };
}
function text(o: Opt): El {
  return {
    $type: `${M}TextItem, SimHub.Plugins`, IsTextItem: true, Font: o.font ?? GT, FontWeight: o.bold === false ? "Normal" : "Bold", FontStyle: "Normal",
    FontSize: o.size, Text: o.text ?? "–", TextColor: o.color ?? C.white, HorizontalAlignment: o.align ?? 1, VerticalAlignment: 1,
    BackgroundColor: "#00FFFFFF", BorderStyle: {}, ...geo(o), ...bindings(o),
  };
}
function gradient(o: Opt & { stops: [string, number][] }): El {
  return {
    $type: `${M}GradientItem, SimHub.Plugins`,
    Color: { LinearGradientBrush: { "@StartPoint": "0.5,0", "@EndPoint": "0.5,1", "@MappingMode": "RelativeToBoundingBox", "@SpreadMethod": "Pad", "@Opacity": "1", "@xmlns": "http://schemas.microsoft.com/winfx/2006/xaml/presentation", "LinearGradientBrush.GradientStops": { GradientStop: o.stops.map(([c, off]) => ({ "@Color": c, "@Offset": String(off) })) } } },
    BackgroundColor: "#00FFFFFF", BorderStyle: {}, ...geo(o),
  };
}

// ——— stili (gli stessi colori del telefono) ———
const LOOK = {
  rare: { bg: "#FF0C0015", slotBg: "#FF170027", slotBorder: "#FF3D006B", r: 14, label: { font: LABEL, size: 15, color: C.p200, caps: true }, value: { font: GT, size: 46 } },
  simple: { bg: "#FF0C0015", slotBg: "#FF17101F", slotBorder: "#FF2A2236", r: 12, label: { font: LABEL, size: 19, color: C.ink, caps: false }, value: { font: GT, size: 48 } },
  realistic: { bg: "#FF000000", slotBg: "#FF000000", slotBorder: "#FFE9E9E9", r: 3, label: { font: MONO, size: 16, color: "#FFBDBDBD", caps: false }, value: { font: MONO, size: 38 } },
};

function slot(style: DashCat["style"], formula: boolean, key: string, l: number, t: number, w: number, h: number, valueSize?: number): El[] {
  const it = ITEMS[key];
  const lk = LOOK[style];
  if (style === "realistic") {
    const bc = formula ? "#FF8A8A8A" : "#FFE9E9E9";
    const out = [rect({ l, t, w, h, bw: 2, bc, r: 3, name: `${key} box` })];
    if (it) {
      out.push(text({ l, t: t + 8, w, h: 22, text: it[1], font: MONO, size: lk.label.size, color: lk.label.color, bold: false, name: `${key} label` }));
      out.push(text({ l, t: t + 28, w, h: h - 34, font: MONO, size: valueSize ?? lk.value.size, bold: false, expr: it[2], colorExpr: it[3], name: key }));
    }
    return out;
  }
  const out = [rect({ l, t, w, h, bg: lk.slotBg, bw: 1, bc: lk.slotBorder, r: lk.r, name: `${key} box` })];
  if (it) {
    out.push(text({ l: l + 24, t: t + h / 2 - 46, w: w - 48, h: 26, text: lk.label.caps ? it[0].toUpperCase() : it[0], font: lk.label.font, size: lk.label.size, color: lk.label.color, align: 0, name: `${key} label` }));
    out.push(text({ l: l + 22, t: t + h / 2 - 18, w: w - 40, h: 62, size: lk.value.size, align: 0, expr: it[2], colorExpr: it[3], name: key }));
  }
  return out;
}

const GEAR = nc(`isnull([${N}Gear],'N')`);
const SPEED = nc(`format(isnull([${N}SpeedKmh],0),'0')`);
const DELTA_BIG = ITEMS.delta[2], DELTA_COLOR = ITEMS.delta[3];
const CORNER = js(`var n=${ext("Coach.Corner")}; return n ? String(n) : ${DASH};`);
const DIR = `var d=String(${ext("Coach.CornerDir")}||''); var s=d.indexOf('sinistra')>=0&&d.indexOf('destra')>=0?'esse':d.indexOf('sinistra')>=0?'sx':d.indexOf('destra')>=0?'dx':''; var g=${ext("Coach.CornerGrade")};`;
const BRAKE_SUB = js(`${DIR} var m=${ext("Coach.BrakeDistance")}; if(${ext("Coach.BrakeNow")}) return 'FRENA'; if(m===null||m===undefined) return ${DASH}; return format(m,'0')+' m'+(s?' · '+s+(g?' '+g:''):'');`);
const BRAKE_M = js(`var m=${ext("Coach.BrakeDistance")}; if(${ext("Coach.BrakeNow")}) return 'FRENA'; return (m===null||m===undefined) ? ${DASH} : format(m,'0')+' m';`);
const BRAKE_COLOR = js(`return ${ext("Coach.BrakeNow")} ? '${C.bad}' : '${C.white}';`);
const SERENA = (n: number) => js(`var v=${ext("Serena.Text")}; return v ? String(v).substring(0,${n}) : 'Il Coach parte quando sei in pista con Rare Pit Wall acceso';`);

/** barra della frenata a 10 pezzi: si riempie negli ultimi 200 m, rossa quando frenare */
function brakeBar(cx: number, t: number): El[] {
  const out: El[] = [], n = 10, w = 32, gap = 4, l0 = cx - (n * w + (n - 1) * gap) / 2;
  for (let i = 0; i < n; i++) {
    const l = l0 + i * (w + gap);
    out.push(rect({ l, t, w, h: 18, bg: C.off, r: 4, name: `frenata ${i + 1} spenta` }));
    out.push(rect({ l, t, w, h: 18, bg: C.slow, r: 4, name: `frenata ${i + 1}`, show: js(`var m=${ext("Coach.BrakeDistance")}; return !${ext("Coach.BrakeNow")} && m!==null && m!==undefined && m <= ${200 - i * 20};`) }));
    out.push(rect({ l, t, w, h: 18, bg: C.bad, r: 4, name: `frenata ${i + 1} ora`, show: js(`return !!${ext("Coach.BrakeNow")};`) }));
  }
  return out;
}

function banner(style: "rare" | "simple"): El[] {
  const lk = LOOK[style];
  return [
    rect({ l: 40, t: 630, w: 1200, h: 64, bg: lk.slotBg, bw: 1, bc: lk.slotBorder, r: 12, name: "Serena box" }),
    text({ l: 62, t: 630, w: 140, h: 64, text: "SERENA", font: LABEL, size: 18, color: style === "rare" ? C.p200 : C.ink, align: 0, name: "Serena label" }),
    text({ l: 200, t: 630, w: 1020, h: 64, font: LABEL, size: 24, bold: false, align: 0, name: "Serena", expr: SERENA(90) }),
  ];
}

function pageItems(cfg: DashCat, formula: boolean, page: DashPage): El[] {
  const style = cfg.style, coach = !!page.coach, items: El[] = [];
  const s = [...page.slots];
  while (s.length < 13) s.push("vuota");
  const name = text({ l: 980, t: 26, w: 280, h: 30, text: page.name.toUpperCase(), font: LABEL, size: 14, color: "#59FFFFFF", align: 2, name: "pagina" });
  const delta = cfg.center === "delta";
  if (style === "realistic") {
    // display del volante: 5 colonne, righe 112 / 360 / 112
    const x0 = 26, cw = 236, g = 12, col = (i: number) => x0 + i * (cw + g);
    s.slice(8, 13).forEach((k, i) => items.push(...slot(style, formula, k, col(i), 92, cw, 112)));
    ([[s[0], 0, 214], [s[1], 0, 399], [s[2], 4, 214], [s[3], 4, 399]] as [string, number, number][]).forEach(([k, c, t]) => items.push(...slot(style, formula, k, col(c), t, cw, 175, 34)));
    const bc = formula ? "#FF8A8A8A" : "#FFE9E9E9", gx = col(1), gw = 3 * cw + 2 * g;
    const small = (l: number, t: string) => text({ l, t: 330, w: 200, h: 24, text: t, font: MONO, size: 15, color: "#FFBDBDBD", bold: false });
    items.push(rect({ l: gx, t: 214, w: gw, h: 360, bw: 2, bc, name: "cambio" }));
    items.push(small(gx + 20, coach ? "FRENATA" : "RPM"));
    items.push(text({ l: gx + 20, t: 354, w: 200, h: 60, font: MONO, size: 40, bold: false, expr: coach ? BRAKE_M : nc(`format(isnull([${N}Rpms],0),'0')`), colorExpr: coach ? BRAKE_COLOR : undefined, name: coach ? "frenata" : "giri motore" }));
    items.push(text({ l: gx + 240, t: 214, w: 252, h: 360, font: MONO, size: 250, bold: false, expr: coach ? CORNER : GEAR, name: coach ? "curva" : "marcia" }));
    items.push(small(gx + gw - 220, coach ? "CURVA" : delta ? "DELTA" : "KM/H"));
    if (!coach && !delta) items.push(rect({ l: gx + gw - 190, t: 356, w: 140, h: 62, bg: "#FF12B84A", r: 3, name: "velocità sfondo" }));
    items.push(text({
      l: gx + gw - 220, t: 354, w: 200, h: 66, font: MONO, size: coach ? 44 : 54, bold: false,
      color: coach || delta ? C.white : "#FF000000",
      expr: coach ? js(`${DIR} return s ? s+(g?' '+g:'') : ${DASH};`) : delta ? DELTA_BIG : SPEED,
      colorExpr: !coach && delta ? DELTA_COLOR : undefined, name: coach ? "verso" : delta ? "delta" : "velocità",
    }));
    // riga in basso: 2fr 1fr 1fr 1fr
    const u = (1228 - 36) / 5;
    if (coach) {
      items.push(rect({ l: 26, t: 584, w: 2 * u, h: 112, bw: 2, bc, r: 3, name: "Serena box" }));
      items.push(text({ l: 26, t: 592, w: 2 * u, h: 22, text: "SERENA", font: MONO, size: 16, color: "#FFBDBDBD", bold: false }));
      items.push(text({ l: 36, t: 614, w: 2 * u - 20, h: 74, font: MONO, size: 22, bold: false, name: "Serena", expr: SERENA(34) }));
    } else items.push(...slot(style, formula, s[4], 26, 584, 2 * u, 112));
    s.slice(5, 8).forEach((k, i) => items.push(...slot(style, formula, k, 26 + 2 * u + 12 + i * (u + 12), 584, u, 112)));
    items.push(name);
    return items;
  }
  // Rare e Simple: 3 caselle a sinistra, il centro, 3 a destra
  const rare = style === "rare";
  const [left, right, top] = rare ? [38, 38, 100] : [26, 26, 96];
  const bottom = coach ? 112 : rare ? 50 : 30, gap = rare ? 38 : 26, rgap = rare ? 18 : 16, k = rare ? 1.15 : 1.25;
  const width = W - left - right, unit = (width - 2 * gap) / (2 + k), bh = H - top - bottom, rh = (bh - 2 * rgap) / 3;
  const cx = left + unit + gap, cw = unit * k, cy = top + bh / 2;
  s.slice(0, 3).forEach((key, i) => items.push(...slot(style, formula, key, left, top + i * (rh + rgap), unit, rh)));
  s.slice(3, 6).forEach((key, i) => items.push(...slot(style, formula, key, cx + cw + gap, top + i * (rh + rgap), unit, rh)));
  const bigSize = rare ? (coach ? 190 : 230) : coach ? 260 : 300;
  if (rare) {
    const d = coach ? 380 : 440;
    items.push(rect({ l: cx + cw / 2 - d / 2, t: cy - d / 2, w: d, h: d, bg: "#FF0E001A", bw: 16, bc: C.main, r: d / 2, name: "anello", bcExpr: nc(`if(isnull([${N}CarSettings_RPMRedLineReached],0)>0,'#FFFFFFFF',if(isnull([${N}CarSettings_CurrentDisplayedRPMPercent],0)>60,'#FFB55CFF','#FF9600FF'))`) }));
  }
  items.push(text({ l: cx, t: cy - bigSize * 0.62, w: cw, h: bigSize, size: bigSize, expr: coach ? CORNER : GEAR, name: coach ? "curva" : "marcia" }));
  const subSize = coach ? 34 : delta ? (rare ? 44 : 64) : rare ? 30 : 46;
  items.push(text({
    l: cx, t: cy + bigSize * 0.38, w: cw, h: subSize + 16, size: subSize, color: rare ? C.p200 : "#FFC9C2D4",
    expr: coach ? BRAKE_SUB : delta ? DELTA_BIG : nc(`format(isnull([${N}SpeedKmh],0),'0')+' ${rare ? "KM/H" : "km/h"}'`),
    colorExpr: coach ? BRAKE_COLOR : delta ? DELTA_COLOR : undefined, name: coach ? "frenata" : delta ? "delta" : "velocità",
  }));
  if (coach) items.push(...brakeBar(W / 2, 592), ...banner(style));
  items.push(name);
  return items;
}

/** luci di cambiata e avvisi (sopra a tutte le pagine), come sul telefono */
function foreground(cfg: DashCat, opt: DashOptions): El[] {
  const items: El[] = [];
  const pct = `isnull([${N}CarSettings_CurrentDisplayedRPMPercent],0)`, red = `isnull([${N}CarSettings_RPMRedLineReached],0)>0`;
  if (cfg.lights === "schermo") {
    // tutto lo schermo si colora vicino alla cambiata
    items.push(rect({ l: 0, t: 0, w: W, h: H, bg: "#8CFFD21A", name: "schermo giallo", show: nc(`!(${red}) && ${pct} >= 70 && ${pct} < 90`) }));
    items.push(rect({ l: 0, t: 0, w: W, h: H, bg: "#8CFF2A2A", name: "schermo rosso", show: nc(`!(${red}) && ${pct} >= 90`) }));
    items.push(rect({ l: 0, t: 0, w: W, h: H, bg: "#8C2A7BFF", name: "schermo blu", show: nc(red) }));
  } else {
    const n = opt.leds ?? 10;
    const round = cfg.lights === "pallini";
    const d = n > 10 ? 36 : 46, w = round ? d : n > 10 ? 52 : 70, gap = 14;
    const l0 = W / 2 - (n * w + (n - 1) * gap) / 2, t = n > 10 ? 27 : 22;
    for (let i = 0; i < n; i++) {
      const f = i / n;
      const color = cfg.colors === "rare" ? (f < 0.8 ? C.p300 : C.white)
        : n > 10 ? (i >= 12 ? "#FF2A7BFF" : f < 0.45 ? "#FF19E05A" : f < 0.75 ? "#FFFFD21A" : "#FFFF2A2A")
        : ["#FF19E05A", "#FF19E05A", "#FF19E05A", "#FF19E05A", "#FFFFD21A", "#FFFFD21A", "#FFFFD21A", "#FFFF2A2A", "#FFFF2A2A", "#FF2A7BFF"][i] ?? "#FFFF2A2A";
      const l = l0 + i * (w + gap), r = round ? d / 2 : 3;
      items.push(rect({ l, t, w, h: d, bg: C.off, r, name: `luce ${i + 1} spenta` }));
      items.push(rect({ l, t, w, h: d, bg: color, r, name: `luce ${i + 1}`, show: nc(`${red} || ${pct} >= ${Math.round(((i + 1) / (n + 1)) * 100)}`) }));
    }
  }
  // avvisi: una fascia al centro, sopra a tutto (scelti nella scheda Cruscotto)
  const alerts: [string, string, string, Formula][] = [];
  if (cfg.alerts.flags) {
    alerts.push(["BANDIERA NERA", "#FF000000", C.white, nc(`isnull([${N}Flag_Black],0)>0`)]);
    alerts.push(["BLU", "#FF2A7BFF", C.white, nc(`isnull([${N}Flag_Blue],0)>0`)]);
    alerts.push(["GIALLA", "#FFFFD21A", "#FF000000", nc(`isnull([${N}Flag_Yellow],0)>0`)]);
    alerts.push(["ULTIMO GIRO", "#FFFFFFFF", "#FF000000", nc(`isnull([${N}Flag_White],0)>0`)]);
  }
  if (cfg.alerts.limiter) alerts.push(["LIMITATORE!", "#FFFF2A2A", C.white, nc(`isnull([${N}IsInPitLane],0)>0 && isnull([${N}PitLimiterOn],0)=0 && isnull([${N}SpeedKmh],0)>30`)]);
  if (cfg.alerts.fuel) alerts.push(["BENZINA!", "#FFFF2A2A", C.white, nc(`isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],99)>0 && isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],99)<1.5 && isnull([${N}IsInPitLane],0)=0`)]);
  for (const [label, bg, fg, show] of alerts) {
    items.push(rect({ l: 0, t: 300, w: W, h: 120, bg, name: `avviso ${label}`, show }));
    items.push(text({ l: 0, t: 300, w: W, h: 120, text: label, size: 70, color: fg, name: `avviso ${label} testo`, show }));
  }
  return items;
}

function background(style: DashCat["style"]): El[] {
  if (style === "rare") return [gradient({ l: 0, t: 0, w: W, h: H, stops: [["#FF120020", 0], ["#FF0C0015", 0.55]], name: "sfondo" })];
  return [rect({ l: 0, t: 0, w: W, h: H, bg: LOOK[style].bg, name: "sfondo" })];
}

function screen(o: { id: string; name: string; inGame?: boolean; fg?: string; bgId?: string; isFg?: boolean; isBg?: boolean; bgColor: string; selected?: boolean; items: El[] }) {
  return {
    InGameScreen: !!o.inGame, IdleScreen: !!o.inGame, PitScreen: false, ScreenId: o.id,
    ForegroundLayerScreenId: o.fg ?? null, BackgroundLayerScreenId: o.bgId ?? null,
    IsForegroundLayer: !!o.isFg, IsBackgroundLayer: !!o.isBg, BackgroundColor: o.bgColor, IsSelected: !!o.selected,
    Items: o.items, Id: uuid(), Name: o.name, Sid: 0,
  };
}

/** Il cruscotto SimHub (.djson e .djson.metadata) per una categoria del Cruscotto */
export function buildSimhubDash(cfg: DashCat, cat: "gt" | "formula", title: string, opt: DashOptions = {}): { djson: string; meta: string } {
  sid = 0;
  const formula = cat === "formula";
  const fgId = uuid(), bgId = uuid();
  const pages = cfg.pages.length ? cfg.pages : [{ name: "Guida", slots: [] }];
  const bg = LOOK[cfg.style].bg;
  const screens = pages.map((p, i) => screen({ id: uuid(), name: p.name, inGame: true, fg: fgId, bgId, bgColor: bg, selected: i === 0, items: pageItems(cfg, formula, p) }));
  screens.push(screen({ id: fgId, name: "Luci e avvisi", isFg: true, bgColor: "#00000000", items: foreground(cfg, opt) }));
  screens.push(screen({ id: bgId, name: "Sfondo", isBg: true, bgColor: bg, items: background(cfg.style) }));
  const idx = pages.map((_, i) => i);
  const meta = {
    ScreenCount: screens.length, InGameScreensIndexs: idx, IdleScreensIndexs: idx, MainPreviewIndex: 0, IsOverlay: false, ShowInTaskBar: true,
    Width: W, Height: H, OverlaySizeWarning: true, MetadataVersion: 2, EnableOnDashboardMessaging: true, PitScreensIndexs: [],
  };
  const djson = {
    Version: 2, Id: uuid(), BaseHeight: H, BaseWidth: W, BackgroundColor: bg, Screens: screens,
    SnapToGrid: true, HideLabels: false, ShowForeground: true, ForegroundOpacity: 100, ShowBackground: true, BackgroundOpacity: 100, ShowBoundingRectangles: false,
    GridSize: 10, Images: [], Metadata: meta, ShowOnScreenControls: true, ShowInTaskBar: true, IsOverlay: false, EnableClickThroughOverlay: true, EnableOnDashboardMessaging: true,
  };
  const description = opt.description ?? "Cruscotto di Rare Pit Wall. Per la pagina Coach serve Rare Pit Wall aperto con «Manda i dati a SimHub» acceso.";
  return {
    djson: JSON.stringify(djson, null, 1),
    meta: JSON.stringify({ Category: "Rare Project Motorsport", Title: title, Description: description, Author: "Rare Project Motorsport", ...meta }, null, 1),
  };
}
