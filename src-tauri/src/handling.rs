//! T2 · Sottosterzo e sovrasterzo (bozza approvata da Gianluca il 10/12/2026, idea presa da Trophi.ai).
//! Il Coach confronta quanto sterzi con quanto l'auto gira davvero (velocità di rotazione, YawRate di iRacing).
//! Se sterzi tanto e l'auto gira poco è **sottosterzo** (l'auto allarga); se gira più di quanto sterzi, o controsterzi,
//! è **sovrasterzo** (il posteriore scappa). Si dice in quale curva e in quale parte (ingresso, centro, uscita), con un
//! consiglio; se succede quasi ogni giro nella stessa curva, avvisa che può essere l'assetto.
//!
//! Quanto sterzo serve cambia da auto ad auto e con la velocità: si tara da solo sui punti tranquilli della sessione
//! (`steer_model`, dal 29/12/2026 lo stesso della diagnosi S2, provato sulle telemetrie vere).

use std::collections::VecDeque;
use std::sync::Mutex;

/// Un campione della tua auto: punto del giro, tempo, velocità (m/s), gas e freno (0-1), sterzo (rad), rotazione (rad/s), G laterale
#[derive(Clone, Copy, Default, Debug)]
pub struct Pt {
    pub pct: f64,
    pub t: f64,
    pub v: f64,
    pub thr: f64,
    pub brk: f64,
    pub steer: f64,
    pub yaw: f64,
    pub lat_g: f64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Under,
    Over,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Entry,
    Mid,
    Exit,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Event {
    /// curva del Coach (da 1)
    pub n: usize,
    pub kind: Kind,
    pub phase: Phase,
    /// quanto è durato (secondi)
    pub dur: f64,
}

/// sotto questa velocità (m/s) non si guarda: tornanti lentissimi e box confondono il calcolo
const MIN_V: f64 = 12.0;
/// sterzo in più o in meno del previsto (in proporzione) perché conti
pub const UNDER: f64 = 0.4;
pub const OVER: f64 = 0.4;
/// quanto deve durare perché conti (secondi)
const MIN_DUR: f64 = 0.3;

fn phase_of(p: &Pt) -> Phase {
    if p.brk > 0.05 {
        Phase::Entry
    } else if p.thr > 0.3 {
        Phase::Exit
    } else {
        Phase::Mid
    }
}

/// Quanto sterzo serve all'auto per girare: `steer = a·curvatura + b·accelerazione laterale` (modello lineare), tarato
/// sui punti tranquilli dell'uscita. Al limite, più sterzo del previsto = sottosterzo, meno = sovrasterzo.
/// Prima si guardava solo rotazione / (velocità × sterzo): senza la velocità, nelle curve lente usciva quasi sempre sovrasterzo.
pub fn steer_model(pts: impl Iterator<Item = (f64, f64, f64)>) -> Option<(f64, f64)> {
    let (mut kk, mut kg, mut gg, mut ks, mut gs, mut ss, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0);
    for (v, yaw, steer) in pts {
        // pesi simili ai due termini: curvatura in 1/100 m, accelerazione in g
        let (k, g) = (yaw / v * 100.0, v * yaw / 9.81);
        kk += k * k;
        kg += k * g;
        gg += g * g;
        ks += k * steer;
        gs += g * steer;
        ss += steer * steer;
        n += 1;
    }
    let det = kk * gg - kg * kg;
    if n < 200 || det.abs() < 1e-9 {
        return None;
    }
    let (a, b) = ((ks * gg - gs * kg) / det, (gs * kk - ks * kg) / det);
    // taratura poco affidabile (poche curve diverse, tante salite): meglio non dire niente sull'equilibrio
    let fit = (a * ks + b * gs) / ss.max(1e-9);
    (a > 0.0 && b > -0.1 * a && b < 0.6 * a && fit > 0.85).then_some((a, b))
}

/// Più (o meno) sterzo del previsto, in proporzione: 0,3 = il 30% in più
pub fn excess((a, b): (f64, f64), v: f64, yaw: f64, steer: f64) -> f64 {
    let want = a * yaw / v * 100.0 + b * v * yaw / 9.81;
    let sign = if yaw >= 0.0 { 1.0 } else { -1.0 };
    (steer - want) * sign / (want * sign).max(0.08)
}

/// Punto tranquillo, buono per la taratura: (velocità, rotazione, sterzo)
pub fn calm(p: &Pt) -> Option<(f64, f64, f64)> {
    (p.v > MIN_V && p.brk < 0.05 && (0.2..0.9).contains(&p.lat_g.abs())).then_some((p.v, p.yaw, p.steer))
}

/// Le curve del giro in cui l'auto ha sottosterzato o sovrasterzato. `zones`: (inizio, fine) delle curve del Coach.
pub fn analyze(pts: &[Pt], zones: &[(f64, f64)], model: (f64, f64)) -> Vec<Event> {
    let mut out: Vec<Event> = vec![];
    for (zi, &(s, e)) in zones.iter().enumerate() {
        let inz: Vec<&Pt> = pts.iter().filter(|p| if s <= e { p.pct >= s && p.pct <= e } else { p.pct >= s || p.pct <= e }).collect();
        // tratti di fila con lo stesso problema
        let mut run: Option<(Kind, Phase, f64, f64)> = None; // (tipo, parte, inizio, ultimo)
        let mut best: Option<Event> = None;
        let close = |run: &mut Option<(Kind, Phase, f64, f64)>, best: &mut Option<Event>| {
            if let Some((k, ph, t0, t1)) = run.take() {
                let dur = t1 - t0;
                if dur >= MIN_DUR && best.map_or(true, |b| dur > b.dur) {
                    *best = Some(Event { n: zi + 1, kind: k, phase: ph, dur });
                }
            }
        };
        for p in inz {
            let kind = if p.v < MIN_V || p.lat_g.abs() < 0.9 {
                None
            } else {
                match excess(model, p.v, p.yaw, p.steer) {
                    e if e > UNDER => Some(Kind::Under),
                    e if e < -OVER => Some(Kind::Over),
                    _ => None,
                }
            };
            match (kind, run) {
                (Some(k), Some((rk, _, _, _))) if k == rk => {
                    if let Some(r) = run.as_mut() {
                        r.3 = p.t;
                    }
                }
                (Some(k), _) => {
                    close(&mut run, &mut best);
                    run = Some((k, phase_of(p), p.t, p.t));
                }
                (None, _) => close(&mut run, &mut best),
            }
        }
        close(&mut run, &mut best);
        if let Some(b) = best {
            out.push(b);
        }
    }
    out
}

fn phase_words(p: Phase) -> &'static str {
    match p {
        Phase::Entry => "in ingresso",
        Phase::Mid => "a centro curva",
        Phase::Exit => "in uscita",
    }
}

/// Il consiglio per un problema: «Curva 3, sottosterzo in ingresso: entri troppo veloce, frena un po' prima o sterza più dolce»
pub fn line(e: &Event, repeated: usize, of: usize) -> String {
    let what = match e.kind {
        Kind::Under => "sottosterzo",
        Kind::Over => "sovrasterzo",
    };
    let tip = match (e.kind, e.phase) {
        (Kind::Under, Phase::Entry) => "entri troppo veloce, frena un po' prima o sterza più dolce",
        (Kind::Under, Phase::Mid) => "porti troppa velocità a centro curva, aspetta la rotazione prima di dare gas",
        (Kind::Under, Phase::Exit) => "dai gas troppo presto, aspetta di raddrizzare un po' lo sterzo",
        (Kind::Over, Phase::Entry) => "rilasci il freno di colpo mentre sterzi, lascialo più piano",
        (Kind::Over, Phase::Mid) => "il posteriore scappa a centro curva, stai più morbido sullo sterzo",
        (Kind::Over, Phase::Exit) => "il posteriore scappa in uscita, dai gas più piano fino a raddrizzare",
    };
    let mut s = format!("Curva {}, {what} {}: {tip}", e.n, phase_words(e.phase));
    if repeated >= 3 {
        s = format!("Curva {}, {what} {} già {repeated} giri su {of}: forse è l'assetto, non la guida", e.n, phase_words(e.phase));
    }
    s
}

/// Gli ultimi giri analizzati, per sapere se un problema si ripete nella stessa curva
#[derive(Default)]
pub struct History {
    key: String,
    laps: VecDeque<Vec<Event>>,
}

impl History {
    /// Aggiunge un giro (chiave = sessione + piano del Coach) e dà la frase da dire, se c'è.
    /// `only_repeated`: solo i problemi che tornano almeno 2 volte negli ultimi 4 giri.
    pub fn push(&mut self, key: &str, evs: Vec<Event>, only_repeated: bool) -> Option<String> {
        if self.key != key {
            self.key = key.to_string();
            self.laps.clear();
        }
        self.laps.push_back(evs);
        if self.laps.len() > 4 {
            self.laps.pop_front();
        }
        let cur = self.laps.back()?;
        let count = |e: &Event| self.laps.iter().filter(|l| l.iter().any(|x| x.n == e.n && x.kind == e.kind)).count();
        // il più ripetuto, poi il più lungo
        let pick = cur.iter().max_by(|a, b| count(a).cmp(&count(b)).then(a.dur.total_cmp(&b.dur)))?;
        let rep = count(pick);
        if only_repeated && rep < 2 {
            return None;
        }
        Some(line(pick, rep, self.laps.len()))
    }
}

pub static HISTORY: Mutex<Option<History>> = Mutex::new(None);
/// impostazioni (dalla scheda Voce): acceso e solo i problemi ripetuti
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub static ONLY_REPEATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

#[cfg(test)]
mod tests {
    use super::*;

    /// un giro finto: rettilineo, poi una curva a sinistra tra 0.4 e 0.6; `yaw_gain` < 1 = l'auto gira meno del dovuto
    fn giro(yaw_gain_curve: f64, countersteer: bool) -> Vec<Pt> {
        let mut v = vec![];
        let n = 3000;
        for k in 0..n {
            let pct = k as f64 / n as f64;
            let t = pct * 100.0;
            let speed = 40.0;
            // curve tranquille per la taratura (0.1-0.3) e la curva da guardare (0.4-0.6)
            let (steer, gain, lat) = if (0.1..0.3).contains(&pct) {
                (0.1, 1.0, 0.4)
            } else if (0.4..0.6).contains(&pct) {
                (0.3, yaw_gain_curve, 1.2)
            } else {
                (0.0, 1.0, 0.0)
            };
            let mut yaw = 0.05 * speed * steer * gain;
            let mut steer = steer;
            if countersteer && (0.5..0.52).contains(&pct) {
                steer = -0.15;
                yaw = 0.5;
            }
            v.push(Pt { pct, t, v: speed, thr: if pct >= 0.5 { 0.6 } else { 0.0 }, brk: if pct < 0.45 && pct >= 0.4 { 0.5 } else { 0.0 }, steer, yaw, lat_g: lat });
        }
        v
    }

    #[test]
    fn niente_se_va_tutto_bene() {
        assert!(analyze(&giro(1.0, false), &[(0.4, 0.6)], (0.2, 0.0)).is_empty());
    }

    #[test]
    fn sottosterzo() {
        let e = analyze(&giro(0.4, false), &[(0.4, 0.6)], (0.2, 0.0));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].kind, Kind::Under);
        assert_eq!(e[0].n, 1);
    }

    #[test]
    fn controsterzo_e_sovrasterzo() {
        let e = analyze(&giro(1.0, true), &[(0.4, 0.6)], (0.2, 0.0));
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].kind, Kind::Over);
        assert_eq!(e[0].phase, Phase::Exit);
    }

    #[test]
    fn ripetuto() {
        let mut h = History::default();
        let ev = Event { n: 3, kind: Kind::Under, phase: Phase::Entry, dur: 0.5 };
        assert_eq!(h.push("a", vec![ev], true), None);
        assert!(h.push("a", vec![ev], true).unwrap().starts_with("Curva 3, sottosterzo in ingresso"));
        h.push("a", vec![ev], true);
        assert!(h.push("a", vec![ev], true).unwrap().contains("4 giri su 4"));
        // sessione nuova: si riparte
        assert_eq!(h.push("b", vec![ev], true), None);
    }
}
