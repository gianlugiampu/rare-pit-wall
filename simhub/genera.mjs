// I 6 cruscotti SimHub del team (C1, 12/12/2026, bozze approvate da Gianluca: «Sì, costruiscili»).
// Gli stessi 3 stili del Cruscotto sul telefono (Rare, Realistic, Simple) in versione GT e Formula, con 4 pagine:
// Guida, Tempi, Strategia (le caselle di src/dash-default.json) e Coach.
// Il disegno è in src/simhub-dash.ts, lo stesso del tasto «Esporta su SimHub» della scheda Cruscotto.
// Uso: node simhub/genera.mjs  → cartelle in simhub/cruscotti/ (finiscono dentro il programma) e lo zip per i piloti.
import { copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { buildSimhubDash } from "../src/simhub-dash.ts";

const HERE = dirname(fileURLToPath(import.meta.url)), OUT = join(HERE, "cruscotti");
const def = JSON.parse(readFileSync(join(HERE, "../src/dash-default.json"), "utf8"));

rmSync(OUT, { recursive: true, force: true });
for (const style of ["rare", "realistic", "simple"]) {
  for (const cat of ["gt", "formula"]) {
    const title = `Rare Pit Wall - ${style[0].toUpperCase()}${style.slice(1)} ${cat === "gt" ? "GT" : "Formula"}`;
    const cfg = {
      ...def[cat], style, center: "speed",
      lights: style === "realistic" ? "barra" : "pallini",
      colors: style === "rare" ? "rare" : "contrasto",
      alerts: { flags: true, limiter: true, fuel: true },
    };
    const { djson, meta } = buildSimhubDash(cfg, cat, title, { leds: cat === "formula" ? 15 : 10 });
    const dir = join(OUT, title);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, `${title}.djson`), djson);
    writeFileSync(join(dir, `${title}.djson.metadata`), meta);
    console.log(title);
  }
}
// il pacchetto per i piloti: le 6 cartelle, il carattere e le istruzioni
for (const f of ["good-timing-bd.otf", "LEGGIMI.txt"]) copyFileSync(join(HERE, f), join(OUT, f));
const zip = join(HERE, "Rare Pit Wall - Cruscotti SimHub.zip");
execFileSync("powershell", ["-NoProfile", "-Command", `Compress-Archive -Path '${OUT}\\*' -DestinationPath '${zip}' -Force`]);
console.log("Pacchetto:", zip);
