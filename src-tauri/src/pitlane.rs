//! C5 · Ingresso e uscita box (proposta approvata da Gianluca l'11/12/2026, idea da Coach Dave Delta).
//! A ogni sosta il tempo si divide in tre: ingresso (gli ultimi 300 m prima della corsia box), corsia (senza il tempo
//! da fermo) e uscita (i primi 300 m dopo la corsia). Si confronta con il tuo meglio della sessione per ogni parte,
//! e si guarda dove freni per il limitatore. Serena lo dice e l'overlay «Sosta» lo mostra per qualche secondo.

use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

/// Metri prima e dopo la corsia box che contano come ingresso e uscita
pub const WIN_M: f64 = 300.0;
const BRAKE_ON: f32 = 0.3;

/// Serena dice il confronto dopo l'uscita (motore acceso, impostazione «ingresso e uscita box»)
pub static VOICE: AtomicBool = AtomicBool::new(true);

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    /// secondi: ingresso, corsia in movimento, fermo nella piazzola, uscita
    pub entry: f32,
    pub lane: f32,
    pub stop: f32,
    pub exit: f32,
    /// metri prima della corsia dove hai iniziato a frenare (None = non hai frenato nei 300 m)
    pub brake_m: Option<f32>,
}

/// Ultima sosta (per l'overlay): la sosta, il meglio della sessione prima di questa, secondi di sessione alla fine
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub pass: Pass,
    pub best: Option<Pass>,
    pub at: f64,
}
pub static LAST: Mutex<Option<Report>> = Mutex::new(None);

enum State {
    Idle,
    Lane { t_in: f64, entry: Option<f32>, brake_m: Option<f32>, stop: f32, prev_t: f64 },
    Exiting { pass: Pass, ok: bool, t_out: f64, pct_out: f32 },
}

pub struct Tracker {
    buf: VecDeque<(f64, f32, f32)>,
    state: State,
    best: Option<Pass>,
    session: String,
}

impl Default for Tracker {
    fn default() -> Self {
        Tracker { buf: VecDeque::new(), state: State::Idle, best: None, session: String::new() }
    }
}

/// Metri percorsi da `from` a `to` (frazioni di giro, anche passando il traguardo)
fn ahead(from: f32, to: f32, len_m: f64) -> f64 {
    ((to - from) as f64).rem_euclid(1.0) * len_m
}

impl Tracker {
    /// Un passo (60 volte al secondo). Restituisce la sosta appena finita (dopo i 300 m di uscita).
    pub fn step(&mut self, session: &str, t: f64, pct: f32, brake: f32, speed_kmh: f32, on_pit: bool, len_m: f64) -> Option<Report> {
        if session != self.session {
            *self = Tracker { session: session.to_string(), ..Default::default() };
        }
        if !(0.0..=1.0).contains(&pct) || len_m < 500.0 {
            return None;
        }
        self.buf.push_back((t, pct, brake));
        while self.buf.front().is_some_and(|b| t - b.0 > 40.0) {
            self.buf.pop_front();
        }
        match &mut self.state {
            State::Idle => {
                if on_pit {
                    let (entry, brake_m) = self.entry_from_buffer(t, pct, len_m);
                    self.state = State::Lane { t_in: t, entry, brake_m, stop: 0.0, prev_t: t };
                }
                None
            }
            State::Lane { t_in, entry, brake_m, stop, prev_t } => {
                if speed_kmh < 3.0 {
                    *stop += (t - *prev_t) as f32;
                }
                *prev_t = t;
                if !on_pit {
                    let lane = ((t - *t_in) as f32 - *stop).max(0.0);
                    let pass = Pass { entry: entry.unwrap_or(0.0), lane, stop: *stop, exit: 0.0, brake_m: *brake_m };
                    self.state = State::Exiting { pass, ok: entry.is_some(), t_out: t, pct_out: pct };
                }
                None
            }
            State::Exiting { pass, ok, t_out, pct_out } => {
                if on_pit || t - *t_out > 60.0 {
                    self.state = State::Idle; // rientrato subito o qualcosa di strano (traino): niente confronto
                    return None;
                }
                if ahead(*pct_out, pct, len_m) < WIN_M || ahead(*pct_out, pct, len_m) > len_m * 0.5 {
                    return None;
                }
                let mut p = *pass;
                p.exit = (t - *t_out) as f32;
                let ok = *ok;
                self.state = State::Idle;
                if !ok {
                    return None;
                }
                let report = Report { pass: p, best: self.best, at: t };
                self.best = Some(match self.best {
                    None => p,
                    Some(b) => Pass { entry: b.entry.min(p.entry), lane: b.lane.min(p.lane), stop: b.stop.min(p.stop), exit: b.exit.min(p.exit), brake_m: if p.entry <= b.entry { p.brake_m } else { b.brake_m } },
                });
                *LAST.lock().unwrap() = Some(report.clone());
                Some(report)
            }
        }
    }

    /// Ingresso: tempo dagli ultimi 300 m prima della corsia; frenata: il primo colpo di freno in quei 300 m
    fn entry_from_buffer(&self, t: f64, pct: f32, len_m: f64) -> (Option<f32>, Option<f32>) {
        let mut start: Option<usize> = None;
        for (i, b) in self.buf.iter().enumerate().rev() {
            let d = ahead(b.1, pct, len_m);
            if d > len_m * 0.5 {
                break; // salto strano della posizione
            }
            if d >= WIN_M {
                start = Some(i);
                break;
            }
        }
        let Some(s) = start else { return (None, None) };
        let entry = (t - self.buf[s].0) as f32;
        let brake_m = self.buf.iter().skip(s).find(|b| b.2 >= BRAKE_ON).map(|b| ahead(b.1, pct, len_m) as f32);
        (Some(entry), brake_m)
    }
}

/// «8 e 4»
fn secs(x: f32) -> String {
    let d = (x * 10.0).round() as i64;
    format!("{} e {}", d / 10, d % 10)
}

/// Differenza a voce: «mezzo secondo più lento», «un decimo meglio», «come il tuo meglio»
fn diff(x: f32) -> String {
    let d = (x.abs() * 10.0).round() as i64;
    let how = if x > 0.0 { "più lento" } else { "meglio" };
    match d {
        0 => "come il tuo meglio".into(),
        1 => format!("un decimo {how}"),
        5 => format!("mezzo secondo {how}"),
        10 => format!("un secondo {how}"),
        n if n < 10 => format!("{n} decimi {how}"),
        n => format!("{} e {} {how}", n / 10, n % 10),
    }
}

/// La frase di Serena dopo l'uscita
pub fn line(r: &Report) -> String {
    let p = &r.pass;
    let Some(b) = r.best else {
        return format!("Box: ingresso {}, corsia {}, uscita {}", secs(p.entry), secs(p.lane), secs(p.exit));
    };
    let mut parts = vec![
        format!("ingresso {}, {}", secs(p.entry), diff(p.entry - b.entry)),
        format!("uscita {}, {}", secs(p.exit), diff(p.exit - b.exit)),
    ];
    if (p.lane - b.lane).abs() >= 0.3 {
        parts.insert(1, format!("corsia {}, {}", secs(p.lane), diff(p.lane - b.lane)));
    }
    let mut s = format!("Box: {}", parts.join("; "));
    if let (Some(m), Some(bm)) = (p.brake_m, b.brake_m) {
        let d = (m - bm).round() as i64;
        if d >= 15 {
            s.push_str(&format!(". Freni per il limitatore {d} metri prima del tuo meglio"));
        } else if d <= -15 {
            s.push_str(&format!(". Freni per il limitatore {} metri dopo: attento al limite", -d));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Giro finto di 3000 m a 50 m/s; corsia box da 0,9 a 0,1 (passa il traguardo) a 20 m/s con 25 s fermo a 0,0
    fn run(tr: &mut Tracker, slow_entry: bool) -> Option<Report> {
        let len = 3000.0;
        let dt = 1.0 / 60.0;
        let mut t = 0.0;
        let mut pct: f64 = 0.5;
        let mut out = None;
        let mut stopped = 0.0;
        for _ in 0..60 * 400 {
            let p = pct.rem_euclid(1.0);
            let on_pit = !(0.1..0.9).contains(&p);
            let before = !on_pit && p > 0.8;
            let mut v = if on_pit { 20.0 } else { 50.0 };
            if before && slow_entry {
                v = 35.0;
            }
            let mut brake = if before && p > (if slow_entry { 0.83 } else { 0.86 }) { 0.6 } else { 0.0 };
            if on_pit && p < 0.5 && p >= 0.0 && stopped < 25.0 && pct >= 1.0 {
                v = 0.0;
                stopped += dt;
                brake = 0.0;
            }
            if let Some(r) = tr.step("s", t, p as f32, brake, v as f32 * 3.6, on_pit, len) {
                out = Some(r);
            }
            pct += v * dt / len;
            t += dt;
            if pct > 1.6 {
                break;
            }
        }
        out
    }

    #[test]
    fn sosta_divisa_in_tre() {
        let mut tr = Tracker::default();
        let r = run(&mut tr, false).expect("prima sosta");
        assert!((r.pass.entry - 6.0).abs() < 0.2, "{:?}", r.pass); // 300 m a 50 m/s
        assert!((r.pass.exit - 6.0).abs() < 0.2, "{:?}", r.pass);
        assert!((r.pass.stop - 25.0).abs() < 0.2, "{:?}", r.pass);
        assert!(r.best.is_none());
        assert!(line(&r).starts_with("Box: ingresso 6 e 0, corsia"), "{}", line(&r));
        // seconda sosta con ingresso più lento e frenata prima
        let mut tr2 = Tracker { best: tr.best, session: "s".into(), ..Default::default() };
        let r2 = run(&mut tr2, true).expect("seconda sosta");
        assert!(r2.pass.entry > r.pass.entry + 1.0, "{:?}", r2.pass);
        let l = line(&r2);
        assert!(l.contains("più lento") && l.contains("metri prima del tuo meglio"), "{l}");
    }

    #[test]
    fn parole() {
        assert_eq!(diff(0.5), "mezzo secondo più lento");
        assert_eq!(diff(-0.14), "un decimo meglio");
        assert_eq!(diff(0.02), "come il tuo meglio");
        assert_eq!(secs(8.44), "8 e 4");
    }
}
