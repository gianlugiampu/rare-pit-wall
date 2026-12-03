// Prova grafica del cruscotto senza iRacing: serve la pagina con dati simulati (auto che accelera e cambia marcia).
// Uso: node scripts/dash-mock.mjs  →  http://localhost:8790
// Scheda Cruscotto (3/12/2026): risponde anche a /config (come il programma) e a /set (la finestra di prova salva qui).
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const font = readFileSync(root + "src/assets/good-timing-bd.woff2");
const logo = readFileSync(root + "src/assets/r-mark.svg");
let cfg = JSON.parse(readFileSync(root + "src/dash-default.json", "utf8"));
let rev = 1;
const t0 = Date.now();

function data() {
  const t = (Date.now() - t0) / 1000;
  const cycle = t % 3; // ogni 3 s una marcia
  const gear = 2 + (Math.floor(t / 3) % 5);
  const rpm = 4200 + cycle * 1000;
  const lapCur = t % 105;
  return {
    connected: true, onTrack: true, gear, speedKmh: Math.round(90 + gear * 25 + cycle * 10), rpm,
    slFirst: 5400, slShift: 6900, slBlink: 7100,
    delta: Math.sin(t / 4) * 0.45, lastLap: 105.602, bestLap: 105.389, bestClean: 105.389,
    fuelL: 22.4 - t * 0.01, fuelLaps: 8.1, position: 8, cars: 37, lap: 14, track: "Imola", car: "FIA F4",
    lapCur, lapPct: lapCur / 105, sectors: [0, 0.33, 0.66], lapsTogo: 9, timeRemain: 900 - t, gapAhead: 1.4, gapBehind: 0.7,
    incidents: 4, incLimit: 17, bias: 54.5, tc: 3, abs: 2, map: 1, trackTemp: 31.5, airTemp: 22.1,
    flags: Math.floor(t / 20) % 2 ? 0x20 : 0, pitRoad: false, limiter: false, cat: "gt",
  };
}

const json = (res, v) => {
  res.setHeader("Content-Type", "application/json");
  res.end(JSON.stringify(v));
};
createServer((req, res) => {
  const [p, q = ""] = req.url.split("?");
  res.setHeader("Access-Control-Allow-Origin", "*");
  res.setHeader("Access-Control-Allow-Headers", "*");
  res.setHeader("Cache-Control", "no-store");
  if (req.method === "OPTIONS") return res.end();
  if (p === "/dati") return json(res, data());
  if (p === "/config") {
    const c = /cat=formula/.test(q) ? "formula" : "gt";
    return json(res, { rev, cat: c, cfg: cfg[c] });
  }
  if (p === "/get") return json(res, cfg);
  if (p === "/set") {
    let b = "";
    req.on("data", (c) => (b += c));
    req.on("end", () => {
      cfg = JSON.parse(b);
      rev++;
      res.end("ok");
    });
    return;
  }
  if (p === "/font.woff2") { res.setHeader("Content-Type", "font/woff2"); return res.end(font); }
  if (p === "/logo.svg") { res.setHeader("Content-Type", "image/svg+xml"); return res.end(logo); }
  res.setHeader("Content-Type", "text/html; charset=utf-8");
  res.end(readFileSync(root + "src-tauri/dash/index.html"));
}).listen(8790, () => console.log("Cruscotto di prova su http://localhost:8790"));
