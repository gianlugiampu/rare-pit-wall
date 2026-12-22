// Calcoli condivisi tra gli overlay e la finestra da muretto (spotter.ts)

/** Compagno in sessione, con i dati mandati dal suo PC (null = non collegato) */
export type SpotRow = { idx: number; number: string; name: string; pos: number; live: { fuel: number | null; perLap: number | null; tank: number | null; incidents: number | null; lapsRemain: number | null; msg: string | null; msgDone: boolean } | null };
/** Modalità spotter: idx -1 = non si segue nessuno */
export type Spot = { idx: number; team: SpotRow[]; key: string };
type S = { lapsRemain: number | null; timeRemain: number | null; bestLap: number | null; lastLap: number | null; fuelAvg: number | null; fuelHist?: number[] };

export function clock(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
  return h ? `${h}:${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}` : `${m}:${String(r).padStart(2, "0")}`;
}

/** Giri che mancano alla fine (gara a giri o a tempo) */
export function lapsToGo(s: S, f: { lapPct: number }): number | null {
  if (s.lapsRemain != null) return s.lapsRemain + (1 - f.lapPct);
  const ref = s.bestLap ?? s.lastLap;
  if (s.timeRemain != null && ref) return Math.ceil(s.timeRemain / ref) + 1 - f.lapPct;
  return null;
}

export const FLAGS: [number, string, string, string][] = [
  [0x10000 | 0x20000, "NERA", "#000", "#fff"],
  [0x10, "ROSSA", "var(--lap-invalid)", "#fff"],
  [0x1, "SCACCHI", "#fff", "#111"],
  [0x8 | 0x100 | 0x4000 | 0x8000, "GIALLA", "var(--lap-slow)", "#111"],
  [0x20, "BLU", "#2f6fd6", "#fff"],
  [0x2, "ULTIMO GIRO", "#fff", "#111"],
];

/** B1 (8/12/2026): consumo a giro scelto dal pilota, senza i giri con la safety car (ultimi 5, ultimi 10, tutti, il peggiore) */
export function fuelPer(s: S, mode: string): number | null {
  const h = s.fuelHist;
  if (!h?.length || mode === "5") return s.fuelAvg;
  if (mode === "max") return Math.max(...h);
  const l = mode === "10" ? h.slice(-10) : h;
  return l.reduce((a, b) => a + b, 0) / l.length;
}

/** Compagno seguito adesso (undefined = dati tuoi) */
export const followed = (s: { spot?: Spot | null } | null | undefined): SpotRow | undefined => (s?.spot && s.spot.idx >= 0 ? s.spot.team.find((r) => r.idx === s.spot!.idx) : undefined);
