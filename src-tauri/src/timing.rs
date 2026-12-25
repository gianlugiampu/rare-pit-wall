//! R0 (10/12/2026) · cronometro nostro per Relative, Classifica e Mappa.
//!
//! Segnalazione di Gianluca: «non funzionano bene come quelli di RaceLab». La Classifica usava la posizione ufficiale
//! di iRacing, che cambia solo quando un'auto passa sul traguardo, e i distacchi erano le stime di iRacing
//! (CarIdxEstTime/F2Time), che sbagliano ai box, nei giri di uscita e con più classi.
//!
//! Qui si fa come il cronometraggio delle gare vere: il giro è diviso in `N` punti e per ogni auto si segna l'ora in
//! cui passa su ognuno (interpolata tra due letture). Il distacco tra due auto è quanto tempo fa quella davanti è
//! passata dal punto dove adesso è quella dietro. L'ordine in gara è dal vivo: giri fatti + punto del giro.

use std::collections::{HashMap, VecDeque};

/// punti di cronometraggio per giro
pub const N: i64 = 200;
/// si tengono 5 giri di passaggi per auto
const KEEP: usize = 5 * N as usize + 10;

#[derive(Default)]
struct CarT {
    /// giri contati da noi (si riallineano a iRacing a metà giro)
    laps: i64,
    prev_pct: f32,
    prev_t: f64,
    /// avanzamento nella gara (giri + punto del giro) all'ultima lettura in pista; None fuori dal mondo
    prog: Option<f64>,
    /// ultimo avanzamento conosciuto, anche se l'auto è uscita dal mondo (per tenerla in classifica)
    last_prog: f64,
    /// passaggi sui punti: (numero del punto dall'inizio della gara, SessionTime)
    cps: VecDeque<(i64, f64)>,
    offs: u32,
    off_since: Option<f64>,
    off_counted: bool,
    pit_prev: bool,
    /// giri all'uscita dai box (per lo stint)
    stint_from: Option<i64>,
    seen: bool,
}

#[derive(Default)]
pub struct Timing {
    cars: HashMap<usize, CarT>,
    /// SessionTime dell'ultima lettura: se torna indietro la gara è ripartita da capo
    last_t: f64,
}

/// Una lettura di un'auto
pub struct Sample {
    pub i: usize,
    /// CarIdxLap
    pub lap: i32,
    pub pct: f32,
    /// CarIdxTrackSurface: -1 fuori dal mondo, 0 fuori pista, 1 piazzola, 2 verso i box, 3 in pista
    pub surf: i32,
    pub pit: bool,
}

impl Timing {
    pub fn reset(&mut self) {
        self.cars.clear();
        self.last_t = 0.0;
    }

    /// Una lettura (`t` = SessionTime). Da chiamare a ogni giro del lettore, per tutte le auto.
    pub fn step(&mut self, t: f64, s: &Sample) {
        // 25/12/2026: gara rifatta partire (contro l'AI) nella stessa sessione, i giri di prima non valgono più
        if t < self.last_t - 2.0 {
            self.cars.clear();
        }
        self.last_t = t;
        if s.surf < 0 || s.pct < 0.0 {
            if let Some(c) = self.cars.get_mut(&s.i) {
                c.prog = None;
            }
            return;
        }
        let c = self.cars.entry(s.i).or_default();
        if !c.seen {
            c.seen = true;
            c.laps = s.lap.max(0) as i64;
            // partenza dai box con la piazzola prima del traguardo: iRacing dà già il giro 1, ma non l'ha ancora iniziato
            if s.lap == 1 && s.pct > 0.8 && (s.pit || s.surf == 1 || s.surf == 2) {
                c.laps = 0;
            }
        }
        if c.prog.is_some() {
            if c.prev_pct > 0.9 && s.pct < 0.1 {
                c.laps += 1;
            } else if c.prev_pct < 0.1 && s.pct > 0.9 {
                c.laps = (c.laps - 1).max(0);
            }
        }
        // 25/12/2026 · griglia a cavallo del traguardo (Zandvoort): chi parte oltre la linea è già nel primo giro, anche se
        // iRacing gli dà ancora il giro 0; senza questo le prime file risultavano ultime fino a un quinto di giro
        if s.lap <= 1 && c.laps == 0 && s.pct < 0.2 && !s.pit && s.surf != 1 && s.surf != 2 {
            c.laps = 1;
        }
        // a metà giro il numero di iRacing è sicuro: ci si riallinea (giri persi durante una disconnessione)
        if (0.2..0.8).contains(&s.pct) && s.lap >= 0 {
            c.laps = s.lap as i64;
        }
        let prog = c.laps as f64 + s.pct as f64;
        if let Some(pp) = c.prog {
            let a = (pp * N as f64).floor() as i64;
            let b = (prog * N as f64).floor() as i64;
            if b < a - N / 2 {
                // tornato indietro di molto (riallineamento): la storia non vale più
                c.cps.clear();
            } else if b > a && b - a <= 40 && t > c.prev_t && prog > pp {
                for cp in a + 1..=b {
                    let f = (cp as f64 / N as f64 - pp) / (prog - pp);
                    let tc = c.prev_t + (t - c.prev_t) * f.clamp(0.0, 1.0);
                    if c.cps.back().is_none_or(|e| e.0 < cp) {
                        c.cps.push_back((cp, tc));
                    }
                }
                while c.cps.len() > KEEP {
                    c.cps.pop_front();
                }
            }
        }
        // uscite di pista: almeno mezzo secondo con le ruote fuori
        if s.surf == 0 {
            let since = *c.off_since.get_or_insert(t);
            if !c.off_counted && t - since > 0.5 {
                c.offs += 1;
                c.off_counted = true;
            }
        } else {
            c.off_since = None;
            c.off_counted = false;
        }
        if c.pit_prev && !s.pit {
            c.stint_from = Some(c.laps);
        }
        c.pit_prev = s.pit;
        c.prev_pct = s.pct;
        c.prev_t = t;
        c.prog = Some(prog);
        c.last_prog = prog;
    }

    /// avanzamento nella gara (anche per chi è uscito dal mondo: l'ultimo conosciuto)
    pub fn progress(&self, i: usize) -> Option<f64> {
        self.cars.get(&i).filter(|c| c.seen).map(|c| c.last_prog)
    }

    pub fn offs(&self, i: usize) -> u32 {
        self.cars.get(&i).map(|c| c.offs).unwrap_or(0)
    }

    /// giri dall'ultima uscita dai box (None se non si è ancora fermato da quando il programma lo vede)
    pub fn stint(&self, i: usize) -> Option<i32> {
        let c = self.cars.get(&i)?;
        c.stint_from.map(|f| (c.laps - f).max(0) as i32)
    }

    /// R1 · Testa a testa (10/12/2026): tempi dei settori di un giro finito, `back` giri fa (0 = l'ultimo).
    /// `bounds`: inizio di ogni settore in frazioni di giro (0, 0.33, 0.66). None se mancano dei passaggi.
    pub fn sectors(&self, i: usize, bounds: &[f32], back: i64) -> Option<Vec<f32>> {
        let c = self.cars.get(&i)?;
        let lap = c.last_prog.floor() - 1.0 - back as f64;
        if lap < 0.0 || bounds.is_empty() {
            return None;
        }
        let mut pts: Vec<f64> = bounds.iter().map(|b| lap + *b as f64).collect();
        pts.push(lap + 1.0 + bounds[0] as f64);
        let ts: Vec<f64> = pts.iter().map(|p| self.time_at(i, *p)).collect::<Option<_>>()?;
        Some(ts.windows(2).map(|w| (w[1] - w[0]) as f32).collect())
    }

    /// R1: media dei settori degli ultimi 3 giri finiti (solo se ci sono tutti e 3)
    pub fn sectors3(&self, i: usize, bounds: &[f32]) -> Option<Vec<f32>> {
        let laps: Vec<Vec<f32>> = (0..3).map(|b| self.sectors(i, bounds, b)).collect::<Option<_>>()?;
        Some((0..laps[0].len()).map(|k| laps.iter().map(|l| l[k]).sum::<f32>() / 3.0).collect())
    }

    /// quando l'auto `i` è passata dal punto `p` (avanzamento nella gara), interpolato tra due punti
    fn time_at(&self, i: usize, p: f64) -> Option<f64> {
        let c = self.cars.get(&i)?;
        let x = p * N as f64;
        let cp = x.floor() as i64;
        let fr = x - cp as f64;
        let k = c.cps.binary_search_by_key(&cp, |e| e.0).ok()?;
        let t0 = c.cps[k].1;
        if let Some(t1) = c.cps.get(k + 1).filter(|e| e.0 == cp + 1).map(|e| e.1) {
            return Some(t0 + (t1 - t0) * fr);
        }
        // tratto in corso: dall'ultimo punto a dove era l'auto all'ultima lettura
        let last = c.last_prog * N as f64;
        if x > last + 1e-9 {
            return None; // non ci è ancora arrivata
        }
        let span = (last - cp as f64).max(1e-9);
        Some(t0 + (c.prev_t - t0) * ((x - cp as f64) / span).clamp(0.0, 1.0))
    }

    /// Distacco in secondi di `b` da `a` (che è davanti nella gara): da quanto tempo `a` è passata da dove è `b` adesso.
    /// None se `a` non ha passaggi abbastanza recenti (più di 3 giri avanti, o appena arrivata).
    pub fn gap(&self, a: usize, b: usize) -> Option<f32> {
        let cb = self.cars.get(&b)?;
        let pb = cb.prog?;
        let ta = self.time_at(a, pb)?;
        Some((cb.prev_t - ta).max(0.0) as f32)
    }

    /// Distacco sulla pista tra me e `o`, senza contare i giri (Relative): positivo = `o` è davanti di tanti secondi.
    pub fn relative(&self, me: usize, o: usize) -> Option<f32> {
        let m = self.cars.get(&me)?;
        let c = self.cars.get(&o)?;
        let (pm, pc) = (m.prog?, c.prog?);
        let mut dp = (pc - pm).rem_euclid(1.0);
        if dp > 0.5 {
            dp -= 1.0;
        }
        let now = m.prev_t.max(c.prev_t);
        if dp >= 0.0 {
            // `o` davanti: quando è passata da dove sono io
            let t = self.time_at(o, pc - dp)?;
            Some((now - t) as f32)
        } else {
            // `o` dietro: quando sono passato io da dove è lei
            let t = self.time_at(me, pm + dp)?;
            Some(-((now - t) as f32))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// due auto sullo stesso giro a velocità costante, la seconda 2 secondi dietro
    #[test]
    fn distacco_costante() {
        let mut tm = Timing::default();
        let lap = 100.0; // secondi al giro
        let mut t = 0.0;
        while t < 250.0 {
            for (i, delay) in [(1usize, 0.0f64), (2, 2.0)] {
                let tt = (t - delay).max(0.0);
                let prog = tt / lap;
                let s = Sample { i, lap: prog.floor() as i32, pct: (prog.fract()) as f32, surf: 3, pit: false };
                tm.step(t, &s);
            }
            t += 1.0 / 60.0;
        }
        let g = tm.gap(1, 2).unwrap();
        assert!((g - 2.0).abs() < 0.05, "distacco {g}");
        let r = tm.relative(2, 1).unwrap();
        assert!((r - 2.0).abs() < 0.05, "relative {r}");
        let r = tm.relative(1, 2).unwrap();
        assert!((r + 2.0).abs() < 0.05, "relative dietro {r}");
        assert!(tm.progress(1).unwrap() > tm.progress(2).unwrap());
        // R1: settori del giro finito, 100 s divisi in tre
        let s = tm.sectors(1, &[0.0, 0.3, 0.7], 0).unwrap();
        assert!((s[0] - 30.0).abs() < 0.05 && (s[1] - 40.0).abs() < 0.05 && (s[2] - 30.0).abs() < 0.05, "settori {s:?}");
        assert!(tm.sectors3(1, &[0.0, 0.5]).is_none());
    }

    /// auto doppiata: un giro dietro, sulla stessa parte di pista
    #[test]
    fn doppiato() {
        let mut tm = Timing::default();
        let mut t = 0.0;
        while t < 350.0 {
            let fast = t / 100.0;
            let slow = t / 110.0;
            tm.step(t, &Sample { i: 1, lap: fast.floor() as i32, pct: fast.fract() as f32, surf: 3, pit: false });
            tm.step(t, &Sample { i: 2, lap: slow.floor() as i32, pct: slow.fract() as f32, surf: 3, pit: false });
            t += 1.0 / 60.0;
        }
        // 350 s: veloce 3,5 giri, lenta 3,18 giri → distacco = 350 - 318,2 = 31,8 s circa
        let g = tm.gap(1, 2).unwrap();
        assert!((g - 31.8).abs() < 0.5, "distacco {g}");
    }

    #[test]
    fn uscite_e_stint() {
        let mut tm = Timing::default();
        let mut t = 0.0;
        for k in 0..600 {
            let pct = (k as f32 / 600.0) % 1.0;
            let surf = if (100..140).contains(&k) { 0 } else { 3 };
            let pit = k < 10;
            tm.step(t, &Sample { i: 5, lap: 1, pct, surf, pit });
            t += 1.0 / 60.0;
        }
        assert_eq!(tm.offs(5), 1);
        assert_eq!(tm.stint(5), Some(0));
    }
}

/// Prova sulla registrazione di 8 secondi di una gara vera (37 auto, multiclasse) che RaceLab mette tra i suoi file
/// (`resources/demodata/race.json`, una riga JSON per lettura). Si lancia a mano:
/// `RACE_JSON=<percorso> cargo test --lib registrazione -- --ignored --nocapture`
#[cfg(test)]
mod registrazione {
    use super::*;

    #[test]
    #[ignore]
    fn registrazione() {
        let Ok(path) = std::env::var("RACE_JSON") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let surf = |s: &str| match s {
            "NotInWorld" => -1,
            "OffTrack" => 0,
            "InPitStall" => 1,
            "AproachingPits" => 2,
            _ => 3,
        };
        let mut tm = Timing::default();
        let mut last: Option<serde_json::Value> = None;
        let mut frames = 0;
        // classe di ogni auto (la stima di iRacing ha un tempo sul giro diverso per classe: si confronta solo la propria)
        let mut class: std::collections::HashMap<usize, i64> = Default::default();
        for line in text.lines() {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            if v["type"] == "s" {
                if let Some(list) = v["data"]["DriverInfo"]["Drivers"].as_array() {
                    for d in list {
                        if let (Some(i), Some(c)) = (d["CarIdx"].as_u64(), d["CarClassID"].as_i64()) {
                            class.insert(i as usize, c);
                        }
                    }
                }
                continue;
            }
            if v["type"] != "t" {
                continue;
            }
            let x = &v["values"];
            let t = x["SessionTime"].as_f64().unwrap();
            let laps = x["CarIdxLap"].as_array().unwrap();
            let pcts = x["CarIdxLapDistPct"].as_array().unwrap();
            let surfs = x["CarIdxTrackSurface"].as_array().unwrap();
            let pits = x["CarIdxOnPitRoad"].as_array().unwrap();
            for i in 0..laps.len() {
                let s = Sample {
                    i,
                    lap: laps[i].as_i64().unwrap() as i32,
                    pct: pcts[i].as_f64().unwrap() as f32,
                    surf: surf(surfs[i].as_str().unwrap_or("")),
                    pit: pits[i].as_bool().unwrap_or(false),
                };
                tm.step(t, &s);
            }
            frames += 1;
            last = Some(x.clone());
        }
        let x = last.unwrap();
        let me = x["PlayerCarIdx"].as_u64().unwrap() as usize;
        let est = x["CarIdxEstTime"].as_array().unwrap();
        let pct = x["CarIdxLapDistPct"].as_array().unwrap();
        let pos = x["CarIdxPosition"].as_array().unwrap();
        println!("letture: {frames}, io = auto {me}");
        println!("auto  pos.uff  ordine.nostro  relativo.nostro  stima.iRacing");
        let mut order: Vec<(usize, f64)> = (0..est.len()).filter_map(|i| tm.progress(i).map(|p| (i, p))).collect();
        order.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let my_est = est[me].as_f64().unwrap();
        let mut checked = 0;
        for (k, (i, _)) in order.iter().enumerate() {
            let p = pct[*i].as_f64().unwrap();
            if p < 0.0 {
                continue;
            }
            let mut d = est[*i].as_f64().unwrap() - my_est;
            while d > 52.0 {
                d -= 105.0;
            }
            while d < -52.0 {
                d += 105.0;
            }
            let r = tm.relative(me, *i);
            if let (Some(r), true) = (r, class.get(i) == class.get(&me)) {
                checked += 1;
                assert!((r as f64 - d).abs() < 0.6, "auto {i}: nostro {r:.2} iRacing {d:.2}");
            }
            println!("{i:>4} cl{:<5} {:>4} {:>14} {:>16} {:>14.2}", class.get(i).copied().unwrap_or(0), pos[*i], k + 1, r.map(|r| format!("{r:.2}")).unwrap_or("-".into()), d);
        }
        assert!(checked >= 3, "troppo poche auto vicine da confrontare");
    }

    /// Zandvoort, 23/12/2026: le prime file sono oltre il traguardo, le altre prima; e la gara rifatta partire
    #[test]
    fn griglia_a_cavallo_del_traguardo() {
        let mut tm = Timing::default();
        let s = |i, lap, pct, surf| Sample { i, lap, pct, surf, pit: surf == 1 };
        let order = |tm: &Timing| {
            let mut v: Vec<usize> = vec![0, 1, 2, 3];
            v.sort_by(|a, b| tm.progress(*b).unwrap().total_cmp(&tm.progress(*a).unwrap()));
            v
        };
        // 0 e 1 oltre la linea, 2 prima della linea, 3 parte dai box (che sono oltre la linea)
        tm.step(20.0, &s(0, 0, 0.018, 3));
        tm.step(20.0, &s(1, 0, 0.004, 3));
        tm.step(20.0, &s(2, 0, 0.996, 3));
        tm.step(20.0, &s(3, 0, 0.03, 1));
        assert_eq!(order(&tm), vec![0, 1, 2, 3]);
        // partiti: la terza passa sul traguardo, iRacing dà il giro 1 a tutte
        tm.step(25.0, &s(0, 1, 0.046, 3));
        tm.step(25.0, &s(1, 1, 0.038, 3));
        tm.step(25.0, &s(2, 1, 0.029, 3));
        assert_eq!(order(&tm), vec![0, 1, 2, 3]);
        assert!((tm.progress(2).unwrap() - 1.029).abs() < 1e-6);
        // secondo giro normale: si conta una volta sola
        for (t, lap, pct) in [(40.0, 1, 0.5), (60.0, 1, 0.95), (62.0, 2, 0.02)] {
            tm.step(t, &s(0, lap, pct, 3));
        }
        assert!((tm.progress(0).unwrap() - 2.02).abs() < 1e-6);
        // Mugello: griglia tutta oltre la linea, la prima al 12% del giro; chi parte dai box (prima della linea) è ultimo
        tm.reset();
        for (i, lap, pct, surf) in [(0, 0, 0.117, 3), (1, 0, 0.099, 3), (2, 0, 0.03, 3), (3, 1, 0.993, 1)] {
            tm.step(26.0, &s(i, lap, pct, surf));
        }
        assert_eq!(order(&tm), vec![0, 1, 2, 3]);
        tm.step(40.0, &s(3, 1, 0.02, 3));
        assert!((tm.progress(3).unwrap() - 1.02).abs() < 1e-6);
        tm.step(62.0, &s(0, 1, 0.5, 3));
        // gara rifatta partire: il tempo torna a zero
        tm.step(0.1, &s(2, 0, 0.996, 3));
        assert_eq!(tm.progress(0), None);
        assert!((tm.progress(2).unwrap() - 0.996).abs() < 1e-6);
    }
}
