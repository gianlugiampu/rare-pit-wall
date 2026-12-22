//! I12 (22/12/2026) · i box dei compagni: Serena dice quando un compagno Rare entra ai box, quanto si ferma, dove
//! rientra e quando sta per fermarsi. Ingresso, sosta e posizione vengono da iRacing; benzina e litri dal sito
//! (solo se il compagno ha il pit wall dal vivo acceso).

use crate::engineer::{say_gap_pub as gap_words, Tele};
use std::collections::HashMap;

/// Un'auto Rare letta da iRacing
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub idx: usize,
    pub num: String,
    pub name: String,
    /// in corsia box, fermo in piazzola
    pub pit: bool,
    pub stall: bool,
    /// giri fatti con la virgola (None = non è in pista)
    pub prog: Option<f64>,
    /// posizione in pista adesso e distacco da te in giri (+ = davanti)
    pub pos: i32,
    pub ahead: Option<f64>,
    /// dal sito: litri e consumo a giro
    pub fuel: Option<f32>,
    pub per_lap: Option<f32>,
}

/// L'ultima sosta di un compagno
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stop {
    pub secs: f32,
    pub litres: Option<f32>,
    /// giri fatti da quando è uscito
    pub laps_ago: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mate {
    pub num: String,
    pub name: String,
    pub pos: i32,
    /// distacco da te: secondi (+ = davanti) o, da un giro in su, i giri interi
    pub gap: Option<f32>,
    pub laps: i32,
    /// secondi da quando è entrato in corsia box
    pub pit: Option<f32>,
    /// secondi da quando è uscito
    pub out: Option<f32>,
    pub stops: i32,
    pub last: Option<Stop>,
    /// giri di benzina
    pub fuel_laps: Option<f32>,
}

#[derive(Default)]
struct State {
    pit: bool,
    t_in: Option<f64>,
    t_out: Option<f64>,
    prog_out: f64,
    prev_t: f64,
    secs: f32,
    stops: i32,
    last: Option<Stop>,
    fuel_in: Option<f32>,
}

/// Cronometro delle soste dei compagni
#[derive(Default)]
pub struct Tracker {
    cars: HashMap<usize, State>,
}

impl Tracker {
    pub fn reset(&mut self) {
        self.cars.clear();
    }

    /// `now`: secondi di sessione; `lap_s`: il tuo giro, per trasformare i giri di distacco in secondi
    pub fn step(&mut self, now: f64, lap_s: Option<f32>, seen: &[Seen]) -> Vec<Mate> {
        let mut out: Vec<Mate> = seen
            .iter()
            .map(|c| {
                // chi è già ai box alla prima lettura (via dai box, programma appena aperto) non conta come sosta
                let st = self.cars.entry(c.idx).or_insert_with(|| State { pit: c.pit, prev_t: now, ..Default::default() });
                let dt = (now - st.prev_t).clamp(0.0, 1.0) as f32;
                st.prev_t = now;
                // fuori dal mondo (garage o disconnesso): resta com'era
                if c.prog.is_some() {
                    if c.pit && !st.pit {
                        (st.t_in, st.t_out, st.secs) = (Some(now), None, 0.0);
                    }
                    if !c.pit && st.pit && st.t_in.is_some() {
                        (st.t_in, st.t_out) = (None, Some(now));
                        st.prog_out = c.prog.unwrap_or(0.0);
                        if st.secs >= 2.0 {
                            st.stops += 1;
                            st.last = Some(Stop { secs: st.secs, ..Default::default() });
                        }
                    }
                    st.pit = c.pit;
                }
                if c.pit && c.stall && st.t_in.is_some() {
                    st.secs += dt;
                }
                if !st.pit && st.t_out.is_none_or(|t| now - t > 30.0) {
                    st.fuel_in = c.fuel;
                }
                if let (Some(l), Some(p)) = (st.last.as_mut(), c.prog) {
                    l.laps_ago = (p - st.prog_out).max(0.0) as i32;
                    // i litri si vedono poco dopo l'uscita, quando arrivano i dati nuovi dal sito
                    if l.litres.is_none() && st.t_out.is_some_and(|t| now - t < 30.0) {
                        l.litres = st.fuel_in.zip(c.fuel).map(|(a, b)| b - a).filter(|x| *x > 1.0);
                    }
                }
                let laps = c.ahead.map_or(0, |a| a.trunc() as i32);
                Mate {
                    num: c.num.clone(),
                    name: c.name.clone(),
                    pos: c.pos,
                    gap: c.ahead.filter(|_| laps == 0).zip(lap_s).map(|(a, l)| a as f32 * l),
                    laps,
                    pit: st.t_in.map(|t| (now - t) as f32),
                    out: st.t_out.map(|t| (now - t) as f32),
                    stops: st.stops,
                    last: st.last.clone(),
                    fuel_laps: c.fuel.zip(c.per_lap).filter(|(_, p)| *p > 0.05).map(|(f, p)| f / p),
                }
            })
            .collect();
        out.sort_by_key(|m| if m.pos > 0 { m.pos } else { 999 });
        out
    }
}

/// «G. Giampuzzo» o «Luca Nader2» → «Giampuzzo», «Nader»; senza nome si usa il numero
fn who(m: &Mate) -> String {
    let n = m.name.trim_end_matches(|c: char| c.is_ascii_digit()).trim();
    let n = n.split_once(". ").map_or_else(|| n.split_once(' ').map_or(n, |x| x.1), |x| x.1);
    if n.is_empty() { format!("Il {}", m.num) } else { n.to_string() }
}

/// «a 6 secondi davanti a te», «un giro dietro di te»
fn place(m: &Mate) -> Option<String> {
    let side = |ahead: bool| if ahead { "davanti a te" } else { "dietro di te" };
    if m.laps != 0 {
        let n = m.laps.abs();
        return Some(if n == 1 { format!("un giro {}", side(m.laps > 0)) } else { format!("{n} giri {}", side(m.laps > 0)) });
    }
    m.gap.map(|g| format!("a {} {}", gap_words(g), side(g > 0.0)))
}

fn laps_word(l: f32) -> String {
    let n = l.floor().max(1.0) as i32;
    if n == 1 { "un giro".into() } else { format!("{n} giri") }
}

fn secs_word(s: f32) -> String {
    let n = s.round() as i32;
    if n < 60 {
        format!("{n} secondi")
    } else {
        let (m, r) = (n / 60, n % 60);
        let min = if m == 1 { "1 minuto".to_string() } else { format!("{m} minuti") };
        if r == 0 { min } else { format!("{min} e {r}") }
    }
}

/// Deve ancora fermarsi: la benzina non basta per i giri che mancano (None = non si sa quanti ne mancano)
fn must_stop(fuel_laps: f32, t: &Tele) -> Option<bool> {
    crate::squadra::remain_laps(t).map(|r| fuel_laps < r + 0.3)
}

fn in_text(m: &Mate) -> String {
    match m.gap.filter(|g| g.abs() < 30.0) {
        Some(g) => format!("{}, {}, è ai box", who(m), if g > 0.0 { "davanti a te" } else { "dietro di te" }),
        None => format!("{} è ai box", who(m)),
    }
}

/// «Nader è fuori dai box: fermo 28 secondi, 40 litri. È P7, a 12 secondi dietro di te»
fn out_text(m: &Mate, stopped: bool) -> String {
    let mut s = format!("{} è fuori dai box", who(m));
    match m.last.as_ref().filter(|_| stopped) {
        Some(l) => {
            s += &format!(": fermo {}", secs_word(l.secs));
            if let Some(x) = l.litres {
                s += &format!(", {} litri", x.round() as i32);
            }
        }
        None => s += " senza fermarsi",
    }
    if m.pos > 0 {
        s += &format!(". È P{}", m.pos);
        if let Some(p) = place(m) {
            s += &format!(", {p}");
        }
    }
    s
}

/// Risposta a «box dei compagni»
pub fn text(t: &Tele) -> String {
    if t.session != "Race" {
        return "I box dei compagni li seguo solo in gara".into();
    }
    if t.mates.is_empty() {
        return "Nessun compagno in questa gara".into();
    }
    let one = |m: &Mate| {
        if let Some(s) = m.pit {
            return format!("{} è ai box da {}", who(m), secs_word(s.max(1.0)));
        }
        if m.pos <= 0 {
            return format!("{} non è in pista", who(m));
        }
        let mut p = vec![format!("{} è P{}", who(m), m.pos)];
        p.push(match (m.stops, &m.last) {
            (1, Some(l)) => format!("una sosta, {}", if l.laps_ago < 1 { "appena fatta".into() } else { format!("{} fa", laps_word(l.laps_ago as f32)) }),
            (n, Some(l)) if n > 1 => format!("{n} soste, l'ultima {}", if l.laps_ago < 1 { "appena fatta".into() } else { format!("{} fa", laps_word(l.laps_ago as f32)) }),
            _ => "nessuna sosta".into(),
        });
        if let Some(f) = m.fuel_laps {
            p.push(match must_stop(f, t) {
                Some(false) => "con la benzina arriva in fondo".into(),
                Some(true) => format!("si ferma entro {}", laps_word(f)),
                None => format!("ha benzina per {}", laps_word(f)),
            });
        }
        p.join(", ")
    };
    t.mates.iter().take(4).map(one).collect::<Vec<_>>().join(". ")
}

/// 13 (22/12/2026) · gioco di squadra: il compagno è subito davanti o dietro. `mine`: il tuo passo degli ultimi 3 giri
pub fn play_text(t: &Tele, mine: f32) -> Option<String> {
    // negli ultimi 2 giri niente consigli di scambio
    if crate::squadra::remain_laps(t).is_some_and(|r| r <= 2.0) {
        return None;
    }
    let near = |num: &str, gap: Option<f32>| t.mates.iter().find(|m| m.num == num && m.pit.is_none()).filter(|_| gap.is_some_and(|g| g < 1.5));
    // positivo = il compagno è più veloce; oltre 3 secondi è un'altra classe o ha un problema
    let diff = |pace: Option<(f32, Option<f32>)>| pace.map(|p| mine - p.0).filter(|d| d.abs() < 3.0);
    if let (Some(m), Some(d)) = (near(&t.behind_num, t.gap_behind), diff(t.behind_pace)) {
        if d >= 0.3 {
            return Some(format!("{} dietro è più veloce di {}: se vi accordate, fai strada e resta in scia", who(m), gap_words(d)));
        }
        // stesso passo e qualcuno da prendere: insieme si va più forte
        if d.abs() < 0.2 && t.gap_ahead.is_some_and(|g| (1.5..8.0).contains(&g)) {
            return Some(format!("{} dietro ha il tuo passo: non lottate, insieme prendete il {}", who(m), t.ahead_num));
        }
    }
    if let (Some(m), Some(d)) = (near(&t.ahead_num, t.gap_ahead), diff(t.ahead_pace)) {
        if d <= -0.3 {
            return Some(format!("Sei più veloce di {} di {}: chiedi strada, senza rischi", who(m), gap_words(-d)));
        }
        if d.abs() < 0.2 && t.gap_behind.is_some_and(|g| g < 3.0) {
            return Some(format!("{} davanti ha il tuo passo: resta in scia, così staccate il {}", who(m), t.behind_num));
        }
    }
    None
}

/// Cosa è già stato detto di ogni compagno
#[derive(Default)]
pub struct Watch {
    said: HashMap<String, Said>,
}

#[derive(Default)]
struct Said {
    entry: bool,
    stops: i32,
    soon: bool,
}

impl Watch {
    /// Da chiamare a ogni lettura in gara
    pub fn update(&mut self, t: &Tele) -> Vec<String> {
        let mut out = vec![];
        for m in &t.mates {
            let s = self.said.entry(m.num.clone()).or_insert_with(|| Said { stops: m.stops, ..Default::default() });
            match (m.pit, m.out) {
                // 1,5 secondi: niente frasi se la linea dei box è solo sfiorata
                (Some(sec), _) if sec > 1.5 && !s.entry => {
                    s.entry = true;
                    out.push(in_text(m));
                }
                // 5 secondi dopo l'uscita: posizione e litri sono quelli giusti
                (None, Some(sec)) if s.entry && sec > 5.0 => {
                    out.push(out_text(m, m.stops > s.stops));
                    *s = Said { stops: m.stops, ..Default::default() };
                }
                _ => {}
            }
            if m.pit.is_none() && !s.entry && !s.soon && m.pos > 0 {
                if let Some(f) = m.fuel_laps.filter(|f| *f < 2.5 && must_stop(*f, t) == Some(true)) {
                    s.soon = true;
                    let mut x = format!("{} si ferma entro {}", who(m), laps_word(f));
                    let mine = t.fuel_per_lap.filter(|p| *p > 0.05).map(|p| t.fuel_l / p);
                    if mine.is_some_and(|l| (l.floor() - f.floor()).abs() < 1.0 && must_stop(l, t) == Some(true)) {
                        x += ". Anche tu: potete trovarvi ai box insieme";
                    }
                    out.push(x);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(prog: f64, pit: bool, stall: bool, fuel: f32) -> Seen {
        Seen { idx: 4, num: "41".into(), name: "L. Nader".into(), pit, stall, prog: Some(prog), pos: 7, ahead: Some(-0.12), fuel: Some(fuel), per_lap: Some(2.5) }
    }
    fn tele(mates: Vec<Mate>) -> Tele {
        Tele { session: "Race".into(), session_state: 4, mates, laps_remain: Some(20), ..Default::default() }
    }

    #[test]
    fn sosta_completa() {
        let (mut tr, mut w) = (Tracker::default(), Watch::default());
        let mut said = vec![];
        let mut now = 0.0;
        let mut go = |secs: f64, c: &Seen, said: &mut Vec<String>| {
            for _ in 0..(secs * 20.0) as i32 {
                now += 0.05;
                said.extend(w.update(&tele(tr.step(now, Some(100.0), &[c.clone()]))));
            }
        };
        go(3.0, &seen(10.9, false, false, 20.0), &mut said);
        go(10.0, &seen(10.98, true, false, 20.0), &mut said);
        assert_eq!(said, ["Nader, dietro di te, è ai box"]);
        go(28.0, &seen(10.99, true, true, 40.0), &mut said);
        go(8.0, &seen(11.02, true, false, 60.0), &mut said);
        go(10.0, &seen(11.1, false, false, 60.0), &mut said);
        assert_eq!(said.len(), 2);
        assert_eq!(said[1], "Nader è fuori dai box: fermo 28 secondi, 40 litri. È P7, a 12 secondi dietro di te");
        let m = tr.step(now, Some(100.0), &[seen(14.2, false, false, 40.0)]);
        assert_eq!(text(&tele(m)), "Nader è P7, una sosta, 3 giri fa, si ferma entro 16 giri");
    }

    #[test]
    fn senza_sosta_e_gia_ai_box() {
        let (mut tr, mut w) = (Tracker::default(), Watch::default());
        // via dalla corsia box: niente frasi
        for k in 0..200 {
            let c = seen(1.0, k < 100, false, 50.0);
            assert!(w.update(&tele(tr.step(k as f64 * 0.05, Some(100.0), &[c]))).is_empty());
        }
        // passaggio per una penalità
        let mut said = vec![];
        for k in 200..900 {
            let c = seen(5.0, k < 600, false, 50.0);
            said.extend(w.update(&tele(tr.step(k as f64 * 0.05, Some(100.0), &[c]))));
        }
        assert_eq!(said[1], "Nader è fuori dai box senza fermarsi. È P7, a 12 secondi dietro di te");
        assert_eq!(said.len(), 2);
    }

    #[test]
    fn sta_per_fermarsi() {
        let m = Mate { num: "41".into(), name: "Luca Nader2".into(), pos: 3, fuel_laps: Some(2.3), ..Default::default() };
        let mut w = Watch::default();
        let t = Tele { fuel_l: 6.0, fuel_per_lap: Some(2.5), ..tele(vec![m.clone()]) };
        assert_eq!(w.update(&t), ["Nader si ferma entro 2 giri. Anche tu: potete trovarvi ai box insieme"]);
        assert!(w.update(&t).is_empty());
        // a 2 giri dalla fine la benzina basta: niente avviso
        let t = Tele { laps_remain: Some(1), ..tele(vec![m]) };
        assert!(Watch::default().update(&t).is_empty());
        assert_eq!(text(&t), "Nader è P3, nessuna sosta, con la benzina arriva in fondo");
        assert_eq!(text(&tele(vec![])), "Nessun compagno in questa gara");
    }

    #[test]
    fn gioco_di_squadra() {
        let m = Mate { num: "41".into(), name: "L. Nader".into(), pos: 6, ..Default::default() };
        let mut t = Tele { behind_num: "41".into(), gap_behind: Some(0.8), behind_pace: Some((99.6, None)), ahead_num: "7".into(), gap_ahead: Some(4.0), ..tele(vec![m]) };
        assert_eq!(play_text(&t, 100.0).unwrap(), "Nader dietro è più veloce di 4 decimi: se vi accordate, fai strada e resta in scia");
        assert_eq!(play_text(&t, 99.7).unwrap(), "Nader dietro ha il tuo passo: non lottate, insieme prendete il 7");
        t.laps_remain = Some(2);
        assert!(play_text(&t, 100.0).is_none());
        // un avversario non è un compagno
        t = Tele { behind_num: "9".into(), laps_remain: Some(20), ..t };
        assert!(play_text(&t, 100.0).is_none());
        t = Tele { ahead_num: "41".into(), gap_ahead: Some(1.0), ahead_pace: Some((100.5, None)), ..t };
        assert_eq!(play_text(&t, 100.0).unwrap(), "Sei più veloce di Nader di 5 decimi: chiedi strada, senza rischi");
    }

    #[test]
    fn distacchi_in_giri() {
        let mut c = seen(9.0, false, false, 30.0);
        c.ahead = Some(-1.4);
        let m = Tracker::default().step(1.0, Some(100.0), &[c]);
        assert_eq!(place(&m[0]).unwrap(), "un giro dietro di te");
        assert_eq!(in_text(&m[0]), "Nader è ai box");
    }
}
