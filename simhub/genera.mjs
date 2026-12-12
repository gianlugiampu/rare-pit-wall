// Cruscotti SimHub di Rare Pit Wall (C1, 12/12/2026, bozze approvate da Gianluca: «Sì, costruiscili»).
// Gli stessi 3 stili del Cruscotto sul telefono (Rare, Realistic, Simple) in versione GT e Formula, con 4 pagine:
// Guida, Tempi, Strategia (le caselle del Cruscotto, src/dash-default.json) e Coach (i dati External.RarePitWall).
// Uso: node simhub/genera.mjs  → cartelle in simhub/cruscotti/, una per cruscotto, da copiare in SimHub\DashTemplates.
import { randomUUID } from "node:crypto";
import { copyFileSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url)), OUT = join(HERE, "cruscotti");
const W = 1280, H = 720;
const GT = "Good Timing", LABEL = "Montserrat", MONO = "Cousine";
const N = "DataCorePlugin.GameData.NewData.", T = "DataCorePlugin.GameRawData.Telemetry.", X = "External.RarePitWall.";
const C = { white: "#FFFFFFFF", main: "#FF9600FF", p200: "#FFCF94FF", p300: "#FFB55CFF", ink: "#FF8E86A0", pb: "#FF3DDC84", slow: "#FFFFC93C", bad: "#FFFF4D6A", off: "#14FFFFFF" };

// ——— formule ———
const nc = (e) => ({ Expression: e });
const js = (e) => ({ Interpreter: 1, Expression: e });
// tempi dai secondi di iRacing (sempre numeri, anche quando mancano)
const JS_TIME = `function t(s){ if(!(s>0)) return '-:--.---'; var m=Math.floor(s/60); var r=(s-m*60).toFixed(3); return m+':'+(r<10?'0':'')+r; }`;
const jsTime = (expr) => js(`${JS_TIME}\r\nreturn t(${expr});`);
const raw = (k) => `$prop('${T}${k}')`;
const ext = (k) => `$prop('${X}${k}')`;
const dash = "'–'";
// numero esterno con formato, trattino se manca
const extNum = (k, fmt, pre = "", post = "") => js(`var v=${ext(k)}; if(v===null||v===undefined) return ${dash}; return '${pre}'+format(v,'${fmt}')+'${post}';`);
const signed = (v) => `(${v}>=0?'+':'-')+format(Math.abs(${v}),'0.00')`;
const sector = (n) => js(`var x=$prop('${N}Sector${n}LastLapTime'); if(x===null||x===undefined) return '--.---'; var v=timespantoseconds(x); return v>0 ? v.toFixed(3) : '--.---';`);

/** Le caselle: etichetta, testo, colore del testo (facoltativo) */
const ITEMS = {
  delta: ["Delta", js(`var d=${raw("LapDeltaToBestLap")}; if(!${raw("LapDeltaToBestLap_OK")}) return ${dash}; return ${signed("d")};`), js(`if(!${raw("LapDeltaToBestLap_OK")}) return '${C.white}'; return ${raw("LapDeltaToBestLap")}<0?'${C.pb}':'${C.bad}';`)],
  est: ["Stimato", jsTime(`${raw("LapBestLapTime")}+${raw("LapDeltaToBestLap")}`)],
  last: ["Ultimo giro", jsTime(raw("LapLastLapTime")), js(`var l=${raw("LapLastLapTime")}, b=${raw("LapBestLapTime")}; return (l>0&&b>0&&l<=b)?'${C.p300}':'${C.slow}';`)],
  best: ["Migliore", jsTime(raw("LapBestLapTime")), nc(`'${C.p300}'`)],
  ideal: ["Ideale", js(`${JS_TIME}\r\ntry { var s=0; for (var i=1;i<=3;i++){ var x=$prop('${N}Sector'+i+'BestLapTime'); if(x===null||x===undefined) return t(0); var v=timespantoseconds(x); if(!(v>0)) return t(0); s+=v; } return t(s); } catch(e) { return t(0); }`)],
  lapcur: ["Giro in corso", jsTime(raw("LapCurrentLapTime"))],
  s1: ["Settore 1", sector(1)], s2: ["Settore 2", sector(2)], s3: ["Settore 3", sector(3)],
  fuel: ["Benzina", nc(`format(isnull([${N}Fuel],0),'0.0')+' L'`)],
  flaps: ["Giri benzina", nc(`format(isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],0),'0.0')`)],
  togo: ["Giri mancanti", nc(`if(isnull([${N}RemainingLaps],0)>0, format([${N}RemainingLaps],'0'), '–')`)],
  time: ["Tempo che resta", nc(`format(isnull([${N}SessionTimeLeft],'00:00:00'),'h\\\\:mm\\\\:ss')`)],
  pos: ["Posizione", nc(`if(isnull([${N}Position],0)>0, 'P'+format([${N}Position],'0'), '–')`)],
  ahead: ["Davanti", extNum("Race.GapAhead", "0.0", "+")],
  behind: ["Dietro", extNum("Race.GapBehind", "0.0", "-")],
  inc: ["Incidenti", nc(`format(isnull([${T}PlayerCarMyIncidentCount],0),'0')+'x'`)],
  bias: ["Ripartizione", nc(`if(isnull([${N}BrakeBias],0)>0, format([${N}BrakeBias],'0.0'), '–')`)],
  tc: ["TC", nc(`isnull([${N}TCLevel],'–')`)],
  abs: ["ABS", nc(`isnull([${N}ABSLevel],'–')`)],
  map: ["Mappa", nc(`isnull([${N}EngineMap],'–')`)],
  track: ["Pista", nc(`format(isnull([${N}RoadTemperature],0),'0')+'°'`)],
  air: ["Aria", nc(`format(isnull([${N}AirTemperature],0),'0')+'°'`)],
  lap: ["Giro", nc(`format(isnull([${N}CurrentLap],0),'0')+if(isnull([${N}TotalLaps],0)>0,'/'+format([${N}TotalLaps],'0'),'')`)],
  // pagina Coach: i dati che manda Rare Pit Wall
  cdelta: ["Delta Coach", js(`var d=${ext("Coach.Delta")}; if(d===null||d===undefined) return ${dash}; return ${signed("d")};`), js(`var d=${ext("Coach.Delta")}; if(d===null||d===undefined) return '${C.white}'; return d<0?'${C.pb}':'${C.bad}';`)],
  cgear: ["Marcia · minima", js(`var g=${ext("Coach.CornerGear")}, s=${ext("Coach.CornerMinSpeed")}; if(!g) return ${dash}; return g+'ª'+(s?' · '+format(s,'0'):'');`)],
  cnext: ["Curva dopo", js(`var v=${ext("Coach.NextCorner")}; return v ? String(v).replace('sinistra','sx').replace('destra','dx').substring(0,10) : ${dash};`)],
  catch: ["Ti prende", js(`var n=${ext("Race.CatchNumber")}, c=${ext("Race.CatchCorner")}; if(!n) return ${dash}; return '#'+n+(c?' · c'+c:'');`), nc(`'${C.slow}'`)],
  catchl: ["Tra", extNum("Race.CatchLaps", "0.0", "", " giri"), nc(`'${C.slow}'`)],
  fueladd: ["Da mettere", extNum("Fuel.ToAdd", "0.0", "+", " L")],
  aname: ["Davanti", js(`var v=${ext("Race.AheadName")}; return v ? String(v).substring(0,12) : ${dash};`)],
  tip: ["Consiglio", js(`var v=${ext("Coach.Tip")}; return v ? String(v).substring(0,11) : ${dash};`), nc(`'${C.slow}'`)],
};

const PAGES = {
  gt: {
    Guida: ["delta", "fuel", "flaps", "togo", "lapcur", "last", "best", "inc", "tc", "map", "bias", "abs", "pos"],
    Tempi: ["s1", "s2", "s3", "ideal", "est", "last", "best", "delta", "lapcur", "lap", "pos", "togo", "inc"],
    Strategia: ["fuel", "flaps", "ahead", "behind", "pos", "togo", "time", "inc", "track", "air", "bias", "lap", "delta"],
    Coach: ["cdelta", "cgear", "cnext", "catch", "fueladd", "ahead", "behind", "catchl", "pos", "aname", "flaps", "tip", "lap"],
  },
  formula: {
    Guida: ["delta", "last", "best", "pos", "lapcur", "est", "ideal", "inc", "bias", "lap", "togo", "fuel", "flaps"],
    Tempi: ["s1", "s2", "s3", "ideal", "est", "last", "best", "delta", "lapcur", "lap", "pos", "togo", "inc"],
    Strategia: ["fuel", "flaps", "ahead", "behind", "pos", "togo", "time", "inc", "track", "air", "bias", "lap", "delta"],
    Coach: ["cdelta", "cgear", "cnext", "catch", "fueladd", "ahead", "behind", "catchl", "pos", "aname", "flaps", "tip", "lap"],
  },
};

// ——— elementi di SimHub ———
let sid = 0;
const M = "SimHub.Plugins.OutputPlugins.GraphicalDash.Models.";
const bind = (target, f) => ({ Formula: f, Mode: 2, TargetPropertyName: target });
function bindings(o) {
  const b = {};
  if (o.expr) b.Text = bind("Text", o.expr);
  if (o.colorExpr) b.TextColor = bind("TextColor", o.colorExpr);
  if (o.show) b.Visible = bind("Visible", o.show);
  return Object.keys(b).length ? { Bindings: b } : {};
}
const geo = (o) => ({ Left: o.l, Top: o.t, Width: o.w, Height: o.h, Visible: true, Id: randomUUID(), Name: o.name ?? `Item${sid}`, Sid: sid++ });
function rect(o) {
  const r = o.r ?? 0;
  const border = o.bw ? { BorderColor: o.bc, BorderTop: o.bw, BorderBottom: o.bw, BorderLeft: o.bw, BorderRight: o.bw } : {};
  if (o.bcExpr) border.Bindings = { BorderColor: bind("BorderColor", o.bcExpr) };
  return {
    $type: `${M}RectangleItem, SimHub.Plugins`, IsRectangleItem: true, BackgroundColor: o.bg ?? "#00FFFFFF",
    BorderStyle: { ...border, RadiusTopLeft: r, RadiusTopRight: r, RadiusBottomLeft: r, RadiusBottomRight: r },
    ...geo(o), ...bindings(o),
  };
}
function text(o) {
  return {
    $type: `${M}TextItem, SimHub.Plugins`, IsTextItem: true, Font: o.font ?? GT, FontWeight: o.bold === false ? "Normal" : "Bold", FontStyle: "Normal",
    FontSize: o.size, Text: o.text ?? "–", TextColor: o.color ?? C.white, HorizontalAlignment: o.align ?? 1, VerticalAlignment: o.valign ?? 1,
    TextPadding: o.pad ? { PaddingLeft: o.pad, PaddingRight: o.pad } : {}, BackgroundColor: "#00FFFFFF", BorderStyle: {},
    ...geo(o), ...bindings(o),
  };
}
function gradient(o) {
  return {
    $type: `${M}GradientItem, SimHub.Plugins`,
    Color: { LinearGradientBrush: { "@StartPoint": "0.5,0", "@EndPoint": "0.5,1", "@MappingMode": "RelativeToBoundingBox", "@SpreadMethod": "Pad", "@Opacity": "1", "@xmlns": "http://schemas.microsoft.com/winfx/2006/xaml/presentation", "LinearGradientBrush.GradientStops": { GradientStop: o.stops.map(([c, off]) => ({ "@Color": c, "@Offset": String(off) })) } } },
    BackgroundColor: "#00FFFFFF", BorderStyle: {}, ...geo(o),
  };
}

// ——— stili ———
const LOOK = {
  rare: { bg: "#FF0C0015", slotBg: "#FF170027", slotBorder: "#FF3D006B", r: 14, label: { font: LABEL, size: 15, color: C.p200, caps: true }, value: { font: GT, size: 46 } },
  simple: { bg: "#FF0C0015", slotBg: "#FF17101F", slotBorder: "#FF2A2236", r: 12, label: { font: LABEL, size: 19, color: C.ink }, value: { font: GT, size: 48 } },
  realistic: { bg: "#FF000000", r: 3, label: { font: MONO, size: 16, color: "#FFBDBDBD" }, value: { font: MONO, size: 38 } },
};

/** una casella con etichetta e valore */
function slot(style, cat, key, l, t, w, h, valueSize) {
  const [label, expr, colorExpr] = ITEMS[key];
  const lk = LOOK[style];
  if (style === "realistic") {
    const bc = cat === "formula" ? "#FF8A8A8A" : "#FFE9E9E9";
    return [
      rect({ l, t, w, h, bw: 2, bc, r: 3, name: `${key} box` }),
      text({ l, t: t + 8, w, h: 22, text: label, font: MONO, size: lk.label.size, color: lk.label.color, bold: false, name: `${key} label` }),
      text({ l, t: t + 28, w, h: h - 34, font: MONO, size: valueSize ?? lk.value.size, bold: false, expr, colorExpr, name: key }),
    ];
  }
  return [
    rect({ l, t, w, h, bg: lk.slotBg, bw: 1, bc: lk.slotBorder, r: lk.r, name: `${key} box` }),
    text({ l: l + 24, t: t + h / 2 - 46, w: w - 48, h: 26, text: lk.label.caps ? label.toUpperCase() : label, font: lk.label.font, size: lk.label.size, color: lk.label.color, align: 0, name: `${key} label` }),
    text({ l: l + 22, t: t + h / 2 - 18, w: w - 40, h: 62, size: lk.value.size, align: 0, expr, colorExpr, name: key }),
  ];
}

const GEAR = nc(`isnull([${N}Gear],'N')`);
const SPEED = nc(`format(isnull([${N}SpeedKmh],0),'0')`);
const CORNER = js(`var n=${ext("Coach.Corner")}; return n ? String(n) : ${dash};`);
const DIR = `var d=String(${ext("Coach.CornerDir")}||''); var s=d.indexOf('sinistra')>=0&&d.indexOf('destra')>=0?'esse':d.indexOf('sinistra')>=0?'sx':d.indexOf('destra')>=0?'dx':''; var g=${ext("Coach.CornerGrade")};`;
const BRAKE_SUB = js(`${DIR} var m=${ext("Coach.BrakeDistance")}; if(${ext("Coach.BrakeNow")}) return 'FRENA'; if(m===null||m===undefined) return ${dash}; return format(m,'0')+' m'+(s?' · '+s:'')+(g?' '+g:'');`);
const BRAKE_COLOR = js(`return ${ext("Coach.BrakeNow")} ? '${C.bad}' : '${C.white}';`);

/** barra della frenata a 10 pezzi: si riempie negli ultimi 200 m, rossa quando frenare */
function brakeBar(cx, t) {
  const out = [], n = 10, w = 32, gap = 4, l0 = cx - (n * w + (n - 1) * gap) / 2;
  for (let i = 0; i < n; i++) {
    const l = l0 + i * (w + gap);
    out.push(rect({ l, t, w, h: 18, bg: C.off, r: 4, name: `frenata ${i + 1} spenta` }));
    out.push(rect({ l, t, w, h: 18, bg: C.slow, r: 4, name: `frenata ${i + 1}`, show: js(`var m=${ext("Coach.BrakeDistance")}; return !${ext("Coach.BrakeNow")} && m!==null && m!==undefined && m <= ${200 - i * 20};`) }));
    out.push(rect({ l, t, w, h: 18, bg: C.bad, r: 4, name: `frenata ${i + 1} ora`, show: js(`return !!${ext("Coach.BrakeNow")};`) }));
  }
  return out;
}

/** riga in basso con l'ultima frase di Serena */
function banner(style) {
  const lk = LOOK[style];
  const bg = style === "realistic" ? "#FF000000" : lk.slotBg, bc = style === "realistic" ? "#FFE9E9E9" : lk.slotBorder;
  return [
    rect({ l: 40, t: 630, w: 1200, h: 64, bg, bw: 1, bc, r: 12, name: "Serena box" }),
    text({ l: 62, t: 630, w: 140, h: 64, text: "SERENA", font: LABEL, size: 18, color: style === "rare" ? C.p200 : C.ink, align: 0, name: "Serena label" }),
    text({ l: 200, t: 630, w: 1020, h: 64, font: LABEL, size: 24, bold: false, align: 0, name: "Serena", expr: js(`var v=${ext("Serena.Text")}; return v ? String(v).substring(0,90) : 'Rare Pit Wall: accendi «Manda i dati a SimHub» nella scheda Collegamento';`) }),
  ];
}

function pageItems(style, cat, page) {
  const s = PAGES[cat][page], coach = page === "Coach", items = [];
  const name = text({ l: 980, t: 26, w: 280, h: 30, text: page.toUpperCase(), font: LABEL, size: 14, color: "#59FFFFFF", align: 2, name: "pagina" });
  if (style === "realistic") {
    // griglia del display: 5 colonne, righe 112 / 360 / 112
    const x0 = 26, cw = 236, g = 12, col = (i) => x0 + i * (cw + g);
    s.slice(8, 13).forEach((k, i) => items.push(...slot(style, cat, k, col(i), 92, cw, 112)));
    [[s[0], 0, 214], [s[1], 0, 399], [s[2], 4, 214], [s[3], 4, 399]].forEach(([k, c, t]) => items.push(...slot(style, cat, k, col(c), t, cw, 175, 34)));
    const bc = cat === "formula" ? "#FF8A8A8A" : "#FFE9E9E9", gx = col(1), gw = 3 * cw + 2 * g;
    items.push(rect({ l: gx, t: 214, w: gw, h: 360, bw: 2, bc, name: "cambio" }));
    items.push(text({ l: gx + 20, t: 330, w: 200, h: 24, text: coach ? "FRENATA" : "RPM", font: MONO, size: 15, color: "#FFBDBDBD", bold: false }));
    items.push(text({ l: gx + 20, t: 354, w: 200, h: 60, font: MONO, size: 40, bold: false, expr: coach ? js(`var m=${ext("Coach.BrakeDistance")}; if(${ext("Coach.BrakeNow")}) return 'FRENA'; return (m===null||m===undefined) ? ${dash} : format(m,'0')+' m';`) : nc(`format(isnull([${N}Rpms],0),'0')`), colorExpr: coach ? BRAKE_COLOR : undefined, name: coach ? "frenata" : "giri motore" }));
    items.push(text({ l: gx + 240, t: 214, w: 252, h: 360, font: MONO, size: 250, bold: false, expr: coach ? CORNER : GEAR, name: coach ? "curva" : "marcia" }));
    items.push(text({ l: gx + gw - 220, t: 330, w: 200, h: 24, text: coach ? "CURVA" : "KM/H", font: MONO, size: 15, color: "#FFBDBDBD", bold: false }));
    if (!coach) items.push(rect({ l: gx + gw - 190, t: 356, w: 140, h: 62, bg: "#FF12B84A", r: 3, name: "velocità sfondo" }));
    items.push(text({ l: gx + gw - 220, t: 354, w: 200, h: 66, font: MONO, size: coach ? 44 : 54, bold: false, color: coach ? C.white : "#FF000000", expr: coach ? js(`${DIR} return s ? s+(g?' '+g:'') : ${dash};`) : SPEED, name: coach ? "verso" : "velocità" }));
    // riga in basso: 2fr 1fr 1fr 1fr
    const u = (1228 - 36) / 5;
    if (coach) {
      items.push(rect({ l: 26, t: 584, w: 2 * u, h: 112, bw: 2, bc, r: 3, name: "Serena box" }));
      items.push(text({ l: 26, t: 592, w: 2 * u, h: 22, text: "Serena", font: MONO, size: 16, color: "#FFBDBDBD", bold: false }));
      items.push(text({ l: 36, t: 614, w: 2 * u - 20, h: 74, font: MONO, size: 22, bold: false, name: "Serena", expr: js(`var v=${ext("Serena.Text")}; return v ? String(v).substring(0,34) : ${dash};`) }));
    } else items.push(...slot(style, cat, s[4], 26, 584, 2 * u, 112));
    s.slice(5, 8).forEach((k, i) => items.push(...slot(style, cat, k, 26 + 2 * u + 12 + i * (u + 12), 584, u, 112)));
    items.push(name);
    return items;
  }
  // Rare e Simple: 3 caselle a sinistra, il centro, 3 a destra
  const rare = style === "rare";
  const [left, right, top] = rare ? [38, 38, 100] : [26, 26, 96];
  const bottom = coach ? 112 : rare ? 50 : 30, gap = rare ? 38 : 26, rgap = rare ? 18 : 16, k = rare ? 1.15 : 1.25;
  const width = W - left - right, unit = (width - 2 * gap) / (2 + k), bh = H - top - bottom, rh = (bh - 2 * rgap) / 3;
  const cx = left + unit + gap, cw = unit * k, cy = top + bh / 2;
  s.slice(0, 3).forEach((key, i) => items.push(...slot(style, cat, key, left, top + i * (rh + rgap), unit, rh)));
  s.slice(3, 6).forEach((key, i) => items.push(...slot(style, cat, key, cx + cw + gap, top + i * (rh + rgap), unit, rh)));
  const bigSize = rare ? (coach ? 190 : 230) : coach ? 260 : 300;
  if (rare) {
    const d = coach ? 380 : 440;
    items.push(rect({ l: cx + cw / 2 - d / 2, t: cy - d / 2, w: d, h: d, bg: "#FF0E001A", bw: 16, bc: C.main, r: d / 2, name: "anello", bcExpr: nc(`if(isnull([${N}CarSettings_RPMRedLineReached],0)>0,'#FFFFFFFF',if(isnull([${N}CarSettings_CurrentDisplayedRPMPercent],0)>60,'#FFB55CFF','#FF9600FF'))`) }));
  }
  items.push(text({ l: cx, t: cy - bigSize * 0.62, w: cw, h: bigSize, size: bigSize, expr: coach ? CORNER : GEAR, name: coach ? "curva" : "marcia" }));
  items.push(text({ l: cx, t: cy + bigSize * 0.38, w: cw, h: 56, size: coach ? 34 : rare ? 30 : 46, color: rare ? C.p200 : "#FFC9C2D4", expr: coach ? BRAKE_SUB : SPEED, colorExpr: coach ? BRAKE_COLOR : undefined, name: coach ? "frenata" : "velocità" }));
  if (coach) items.push(...brakeBar(W / 2, 592), ...banner(style));
  items.push(name);
  return items;
}

/** luci di cambiata (GT 10, Formula 15 con le ultime blu; nello stile Rare viola e bianche) e avvisi */
function foreground(style, cat) {
  const items = [], n = cat === "gt" ? 10 : 15, d = cat === "gt" ? 46 : 36, gap = 14, l0 = W / 2 - (n * d + (n - 1) * gap) / 2, t = cat === "gt" ? 22 : 27;
  const pct = `isnull([${N}CarSettings_CurrentDisplayedRPMPercent],0)`, red = `isnull([${N}CarSettings_RPMRedLineReached],0)>0`;
  for (let i = 0; i < n; i++) {
    const color = style === "rare" ? (i < n * 0.7 ? C.p300 : C.white) : cat === "formula" && i >= 12 ? "#FF2A7BFF" : i < n * 0.45 ? "#FF19E05A" : i < n * 0.75 ? "#FFFFD21A" : "#FFFF2A2A";
    const l = l0 + i * (d + gap);
    items.push(rect({ l, t, w: d, h: d, bg: C.off, r: d / 2, name: `luce ${i + 1} spenta` }));
    items.push(rect({ l, t, w: d, h: d, bg: color, r: d / 2, name: `luce ${i + 1}`, show: nc(`${red} || ${pct} >= ${Math.round(((i + 1) / (n + 1)) * 100)}`) }));
  }
  // avvisi: una fascia in basso, sopra a tutto
  const alerts = [
    ["LIMITATORE", "#FF2A7BFF", C.white, nc(`isnull([${N}PitLimiterOn],0)>0`)],
    ["BANDIERA GIALLA", "#FFFFD21A", "#FF000000", nc(`isnull([${N}Flag_Yellow],0)>0`)],
    ["BANDIERA BLU", "#FF2A7BFF", C.white, nc(`isnull([${N}Flag_Blue],0)>0`)],
    ["BENZINA IN RISERVA", "#FFFF4D6A", C.white, nc(`isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],99)>0 && isnull([DataCorePlugin.Computed.Fuel_RemainingLaps],99)<2`)],
  ];
  for (const [label, bg, fg, show] of alerts) {
    items.push(rect({ l: 0, t: 300, w: W, h: 120, bg, name: `avviso ${label}`, show }));
    items.push(text({ l: 0, t: 300, w: W, h: 120, text: label, size: 70, color: fg, name: `avviso ${label} testo`, show }));
  }
  return items;
}

function background(style) {
  if (style === "rare") return [gradient({ l: 0, t: 0, w: W, h: H, stops: [["#FF120020", 0], ["#FF0C0015", 0.55]], name: "sfondo" })];
  return [rect({ l: 0, t: 0, w: W, h: H, bg: LOOK[style].bg, name: "sfondo" })];
}

function screen(o) {
  return {
    InGameScreen: !!o.inGame, IdleScreen: !!o.idle, PitScreen: false, ScreenId: o.id,
    ForegroundLayerScreenId: o.fg ?? null, BackgroundLayerScreenId: o.bgId ?? null,
    IsForegroundLayer: !!o.isFg, IsBackgroundLayer: !!o.isBg, BackgroundColor: o.bgColor ?? "#FF000000", IsSelected: !!o.selected,
    Items: o.items, Id: randomUUID(), Name: o.name, Sid: 0,
  };
}

function build(style, cat) {
  sid = 0;
  const fgId = randomUUID(), bgId = randomUUID();
  const pages = Object.keys(PAGES[cat]);
  const screens = pages.map((p, i) => screen({ id: randomUUID(), name: p, inGame: true, idle: true, fg: fgId, bgId, bgColor: LOOK[style].bg, selected: i === 0, items: pageItems(style, cat, p) }));
  screens.push(screen({ id: fgId, name: "Luci e avvisi", isFg: true, bgColor: "#00000000", items: foreground(style, cat) }));
  screens.push(screen({ id: bgId, name: "Sfondo", isBg: true, bgColor: LOOK[style].bg, items: background(style) }));
  const meta = {
    ScreenCount: screens.length, InGameScreensIndexs: pages.map((_, i) => i), IdleScreensIndexs: pages.map((_, i) => i), MainPreviewIndex: 0, IsOverlay: false, ShowInTaskBar: true,
    Width: W, Height: H, OverlaySizeWarning: true, MetadataVersion: 2, EnableOnDashboardMessaging: true, PitScreensIndexs: [],
  };
  const title = `Rare Pit Wall - ${style[0].toUpperCase()}${style.slice(1)} ${cat === "gt" ? "GT" : "Formula"}`;
  const djson = {
    Version: 2, Id: randomUUID(), BaseHeight: H, BaseWidth: W, BackgroundColor: LOOK[style].bg, Screens: screens,
    SnapToGrid: true, HideLabels: false, ShowForeground: true, ForegroundOpacity: 100, ShowBackground: true, BackgroundOpacity: 100, ShowBoundingRectangles: false,
    GridSize: 10, Images: [], Metadata: meta, ShowOnScreenControls: true, ShowInTaskBar: true, IsOverlay: false, EnableClickThroughOverlay: true, EnableOnDashboardMessaging: true,
  };
  const dir = join(OUT, title);
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, `${title}.djson`), JSON.stringify(djson, null, 1));
  writeFileSync(join(dir, `${title}.djson.metadata`), JSON.stringify({ Category: "Rare Project Motorsport", Title: title, Description: "Cruscotto di Rare Pit Wall: pagine Guida, Tempi, Strategia e Coach. Serve Rare Pit Wall aperto con «Manda i dati a SimHub» acceso.", Author: "Rare Project Motorsport", ...meta }, null, 1));
  return title;
}

rmSync(OUT, { recursive: true, force: true });
for (const style of ["rare", "realistic", "simple"]) for (const cat of ["gt", "formula"]) console.log(build(style, cat));
// il pacchetto per i piloti: le 6 cartelle, il carattere e le istruzioni
for (const f of ["good-timing-bd.otf", "LEGGIMI.txt"]) copyFileSync(join(HERE, f), join(OUT, f));
const zip = join(HERE, "Rare Pit Wall - Cruscotti SimHub.zip");
execFileSync("powershell", ["-NoProfile", "-Command", `Compress-Archive -Path '${OUT}\\*' -DestinationPath '${zip}' -Force`]);
console.log("Pacchetto:", zip);
