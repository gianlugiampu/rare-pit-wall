//! I10 (22/12/2026) · leader di classe e doppiaggi; I11 · cambio pilota nelle gare a squadre (endurance).
//! Qui ci sono solo i calcoli e le frasi: i dati li prepara `lib.rs`, quando parlare lo decide `engineer.rs`.

use crate::engineer::{say_gap_pub as gap_words, say_time_pub as time_words, Tele};
use std::sync::Mutex;
use std::time::Instant;

// ——— I10 · leader e doppiaggi ———

/// Un'auto in gara: giri fatti con la virgola (`prog`), passo degli ultimi giri, posizione di classe
#[derive(Clone, Debug, Default)]
pub struct Car {
    pub num: String,
    pub prog: f64,
    pub pace: Option<f32>,
    pub class: i32,
    pub class_pos: i32,
    pub pos: i32,
    /// in pista (non ai box e non fuori dal mondo)
    pub track: bool,
}

/// Il primo della tua classe, visto da te
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leader {
    pub num: String,
    /// sei tu
    pub me: bool,
    /// è anche il primo assoluto: quando finisce lui finiscono tutti
    pub overall: bool,
    /// giri interi di ritardo e distacco in secondi (se sei nello stesso giro)
    pub laps_down: i32,
    pub gap: f32,
    pub pace: Option<f32>,
    /// quanto è più veloce di te a giro (secondi, negativo = più lento)
    pub faster: Option<f32>,
    /// tra quanti tuoi giri ti doppia (la prossima volta)
    pub laps_to: Option<f32>,
}

pub fn leader(me: &Car, cars: &[Car]) -> Option<Leader> {
    if me.class_pos == 1 {
        return Some(Leader { num: me.num.clone(), me: true, overall: me.pos == 1, pace: me.pace, ..Default::default() });
    }
    let l = cars.iter().find(|c| c.class == me.class && c.class_pos == 1)?;
    let diff = l.prog - me.prog;
    if me.class_pos <= 0 || diff <= 0.0 {
        return None;
    }
    let rate = match (me.pace, l.pace) {
        (Some(m), Some(p)) if p > 0.0 => Some(m / p - 1.0),
        _ => None,
    };
    let to_next = 1.0 - diff.fract() as f32;
    Some(Leader {
        num: l.num.clone(),
        me: false,
        overall: l.pos == 1,
        laps_down: diff.floor() as i32,
        gap: diff.fract() as f32 * l.pace.or(me.pace).unwrap_or(0.0),
        pace: l.pace,
        faster: me.pace.zip(l.pace).map(|(m, p)| m - p),
        laps_to: rate.filter(|r| *r > 0.0005).map(|r| to_next / r),
    })
}

/// Il doppiato della tua classe più vicino davanti a te in pista
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lapped {
    pub num: String,
    pub gap: f32,
    /// settore (da 1) dove lo raggiungi, e tra quanti giri
    pub sector: Option<usize>,
    pub laps: Option<f32>,
    /// quanti doppiati ci sono entro 15 secondi
    pub count: usize,
}

pub fn lapped(me: &Car, cars: &[Car], starts: &[f32]) -> Option<Lapped> {
    let pace = me.pace.filter(|p| *p > 0.0)?;
    let mut near: Vec<(f32, &Car)> = cars
        .iter()
        .filter(|c| c.track && c.class == me.class)
        .filter_map(|c| {
            let ahead = (c.prog - me.prog).rem_euclid(1.0);
            // giri che gli dai: quanto sei avanti in gara più quanto ti è davanti in pista (sempre un numero intero)
            let laps = (me.prog - c.prog + ahead).round() as i32;
            let gap = ahead as f32 * pace;
            (laps >= 1 && gap <= 15.0).then_some((gap, c))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (gap, c) = *near.first()?;
    let laps = c.pace.filter(|p| *p > pace + 0.05).map(|p| (gap / pace) / (1.0 - pace / p));
    let sector = laps.filter(|x| *x <= 1.5 && starts.len() > 1).map(|x| {
        let at = ((me.prog + x as f64).rem_euclid(1.0)) as f32;
        starts.iter().rposition(|s| at >= *s).unwrap_or(0) + 1
    });
    Some(Lapped { num: c.num.clone(), gap, sector, laps, count: near.len() })
}

/// «Doppiato davanti, il 45 a 6 secondi: lo prendi nel settore 2» (solo se manca poco)
pub fn lapped_text(l: &Lapped) -> Option<String> {
    let soon = l.laps.map_or(l.gap < 3.0, |x| x <= 1.5);
    if !soon || l.num.is_empty() {
        return None;
    }
    let head = if l.count > 1 { format!("{} doppiati davanti, il primo è il {} a {}", l.count, l.num, gap_words(l.gap)) } else { format!("Doppiato davanti, il {} a {}", l.num, gap_words(l.gap)) };
    Some(match l.sector {
        Some(k) => format!("{head}: lo prendi nel settore {k}"),
        None => head,
    })
}

/// «Il primo, il 7, ti doppia tra circa 2 giri…»: solo se succede prima della fine e manca poco
pub fn lapping_text(l: &Leader, remain: Option<f32>, fuel_per_lap: Option<f32>, must_stop: bool) -> Option<String> {
    let n = l.laps_to.filter(|n| !l.me && *n <= 3.0)?;
    if remain.is_some_and(|r| n >= r) {
        return None;
    }
    let when = match n.round() as i32 {
        0 | 1 => "in questo giro".to_string(),
        k => format!("tra circa {k} giri"),
    };
    let mut s = format!("Il primo, il {}, ti doppia {when}: lascialo passare senza perdere tempo", l.num);
    if l.overall {
        s += ". Farai un giro in meno";
        if let Some(p) = fuel_per_lap.filter(|p| must_stop && *p >= 0.5) {
            s += &format!(", al box metti {} litr{} in meno", p.round() as i32, if p.round() as i32 == 1 { "o" } else { "i" });
        }
    }
    Some(s)
}

/// Distacco dal primo (a voce «quanto è il primo», e da sola ogni 10 giri)
pub fn leader_text(t: &Tele, full: bool) -> String {
    let Some(l) = &t.leader else {
        return "Il distacco dal primo lo so in gara, dopo la partenza".into();
    };
    if l.me {
        let mut s = "Sei tu il primo".to_string();
        if let Some(g) = t.gap_behind {
            s += &format!(", dietro {} a {}", if t.behind_num.is_empty() { "chi ti segue".to_string() } else { format!("il {}", t.behind_num) }, gap_words(g));
        }
        if let Some(x) = &t.lapped {
            s += &format!(". Davanti il doppiato {} a {}", x.num, gap_words(x.gap));
        }
        return s;
    }
    let mut s = match (l.laps_down, l.gap > 0.0) {
        (0, true) => format!("Il primo, il {}, è a {}", l.num, gap_words(l.gap)),
        (0, false) => format!("Il primo è il {}", l.num),
        (1, _) => format!("Il primo, il {}, ha un giro di vantaggio", l.num),
        (n, _) => format!("Il primo, il {}, ha {n} giri di vantaggio", l.num),
    };
    if let Some(d) = l.faster.filter(|d| d.abs() >= 0.1) {
        s += &format!(", {} {} a giro", gap_words(d), if d > 0.0 { "più veloce di te" } else { "più lento di te" });
    }
    if full {
        if let Some(p) = l.pace {
            s += &format!(". Gira in {}", time_words(p));
        }
        let remain = remain_laps(t);
        if let Some(n) = l.laps_to.filter(|n| remain.map_or(*n <= 30.0, |r| *n < r)) {
            s += &format!(". Di questo passo ti doppia tra circa {} gir{}", (n.round() as i32).max(1), if n < 1.5 { "o" } else { "i" });
        } else if remain.is_some() && l.laps_to.is_some() && l.laps_down == 0 {
            s += ". Non ti doppia prima della fine";
        }
    }
    s
}

pub fn doppiati_text(t: &Tele) -> String {
    match &t.lapped {
        Some(l) => lapped_text(l).unwrap_or_else(|| format!("Il doppiato più vicino è il {} a {}", l.num, gap_words(l.gap))),
        None => "Nessun doppiato vicino davanti".into(),
    }
}

pub fn remain_laps(t: &Tele) -> Option<f32> {
    t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
        (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil()),
        _ => None,
    })
}

// ——— I11 · cambio pilota ———

/// Un turno del piano salvato sul sito (pagina Strategia): secondi da adesso
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub driver: String,
    pub mine: bool,
    pub from: f64,
    pub to: f64,
}

/// Quello che il sito sa della macchina quando guida un compagno
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mate {
    pub driver: String,
    pub fuel_laps: Option<f32>,
    pub fuel_per_lap: Option<f32>,
    pub pace: Option<f32>,
}

/// Piano e dati del compagno arrivati dal sito, con l'ora in cui sono arrivati
static SITE: Mutex<Option<(Instant, Vec<Turn>, Option<Mate>)>> = Mutex::new(None);

/// Risposta del sito: { stints: [{driver, mine, from, to}], live: {driver, fuelLaps, fuelPerLap, pace5} }
pub fn store(v: &serde_json::Value) {
    if !v.is_object() {
        return;
    }
    let turns = v["stints"]
        .as_array()
        .map(|a| a.iter().filter_map(|s| Some(Turn { driver: s["driver"].as_str()?.to_string(), mine: s["mine"].as_bool().unwrap_or(false), from: s["from"].as_f64()?, to: s["to"].as_f64()? })).collect())
        .unwrap_or_default();
    let n = |x: &serde_json::Value| x.as_f64().map(|x| x as f32).filter(|x| *x > 0.0);
    let mate = v["live"].is_object().then(|| Mate { driver: v["live"]["driver"].as_str().unwrap_or("").to_string(), fuel_laps: n(&v["live"]["fuelLaps"]), fuel_per_lap: n(&v["live"]["fuelPerLap"]), pace: n(&v["live"]["pace5"]) });
    let mut s = SITE.lock().unwrap();
    // quando torni a guidare tu il sito non manda più i dati del compagno: restano gli ultimi, per il passaggio di consegne
    let mate = mate.or_else(|| s.as_ref().and_then(|x| x.2.clone()));
    *s = Some((Instant::now(), turns, mate));
}

pub fn clear() {
    *SITE.lock().unwrap() = None;
}

/// Turni con i secondi aggiornati ad adesso e dati del compagno (vecchi al massimo 5 minuti)
pub fn site() -> (Vec<Turn>, Option<Mate>) {
    match SITE.lock().unwrap().as_ref() {
        Some((at, turns, mate)) => {
            let e = at.elapsed().as_secs_f64();
            (turns.iter().map(|x| Turn { from: x.from - e, to: x.to - e, ..x.clone() }).collect(), mate.clone().filter(|_| e < 300.0))
        }
        None => (vec![], None),
    }
}

/// Gara a squadre: chi guida adesso e il piano dei turni
#[derive(Clone, Debug, Default)]
pub struct Team {
    /// pilota al volante (nome intero) e se sei tu
    pub driver: String,
    pub me: bool,
    pub turns: Vec<Turn>,
    pub mate: Option<Mate>,
}

/// Gara a squadre? E chi è al volante della tua macchina (nome, id), dalle informazioni di iRacing
pub fn driver_now(yaml: &str) -> Option<(String, bool)> {
    use crate::irsdk::yaml_value;
    if yaml_value(yaml, "TeamRacing", None).as_deref() != Some("1") {
        return None;
    }
    let idx = yaml_value(yaml, "DriverCarIdx", None)?;
    let my_id = yaml_value(yaml, "DriverUserID", None).unwrap_or_default();
    let part = yaml.split("\n - CarIdx: ").skip(1).find(|p| p.lines().next().map(str::trim) == Some(idx.trim()))?;
    let id = yaml_value(part, "UserID", None).unwrap_or_default();
    Some((yaml_value(part, "UserName", None).unwrap_or_default(), !id.is_empty() && id == my_id))
}

fn first(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or("")
}

fn minutes(sec: f64) -> String {
    let m = (sec / 60.0).round().max(1.0) as i32;
    if m == 1 {
        "un minuto".into()
    } else if m < 60 {
        format!("{m} minuti")
    } else {
        let (h, r) = (m / 60, m % 60);
        let ore = if h == 1 { "un'ora".to_string() } else { format!("{h} ore") };
        if r < 5 { ore } else { format!("{ore} e {r} minuti") }
    }
}

impl Team {
    /// Prossimo cambio dal piano: chi sale e tra quanti secondi
    pub fn next_change(&self) -> Option<(&Turn, f64)> {
        let k = self.turns.iter().position(|x| x.from <= 0.0 && x.to > 0.0);
        // la gara vera non segue mai il piano al minuto: guidi tu ma il piano dice un altro
        if let Some(cur) = k.map(|k| &self.turns[k]).filter(|c| self.me && !c.mine) {
            if -cur.from <= cur.to {
                return Some((cur, 0.0)); // sei in ritardo sul cambio: è adesso
            }
        }
        let mine_now = self.me && self.turns.iter().any(|x| x.mine);
        let cur = k.map(|k| self.turns[k].driver.as_str()).unwrap_or(self.driver.as_str());
        // sei salito prima del previsto: il prossimo cambio è dopo il tuo turno
        let start = if mine_now { self.turns.iter().find(|x| x.mine && x.to > 0.0).map_or(0.0, |x| x.from.max(0.0)) } else { 0.0 };
        let next = self.turns.iter().find(|x| x.from > start && if mine_now { !x.mine } else { !x.driver.eq_ignore_ascii_case(cur) })?;
        // si scende alla fine dell'ultimo turno di chi guida, non dopo la sosta
        let end = self.turns.iter().filter(|x| x.to > 0.0 && x.to <= next.from + 1.0).map(|x| x.to).fold(0.0, f64::max);
        Some((next, if end > 0.0 { end } else { next.from }))
    }
    /// Il tuo prossimo turno (se non stai guidando)
    pub fn my_turn(&self) -> Option<f64> {
        self.turns.iter().find(|x| x.mine && x.from > 0.0).map(|x| x.from)
    }
}

/// «Cambio pilota»: a voce, e la base degli avvisi
pub fn cambio_text(t: &Tele) -> String {
    let Some(team) = &t.team else {
        return "Il cambio pilota c'è solo nelle gare a squadre".into();
    };
    let next = team.next_change();
    if team.me {
        return match next {
            Some((n, s)) => format!("Cambio pilota tra {}, sale {}", minutes(s), first(&n.driver)),
            None if team.turns.is_empty() => "Il piano dei turni non c'è: preparatelo sul sito, nella pagina Strategia".into(),
            None => "Nessun altro cambio nel piano: finisci tu la gara".into(),
        };
    }
    let mut s = if team.driver.is_empty() { "Guida un compagno".to_string() } else { format!("Guida {}", first(&team.driver)) };
    if let Some(l) = team.mate.as_ref().and_then(|m| m.fuel_laps) {
        s += &format!(", ha benzina per {} gir{}", l.floor() as i32, if l.floor() as i32 == 1 { "o" } else { "i" });
    }
    match (team.my_turn(), next) {
        (Some(x), _) => s + &format!(". Tocca a te tra {}", minutes(x)),
        (None, Some((n, x))) => s + &format!(". Tra {} sale {}", minutes(x), first(&n.driver)),
        _ => s,
    }
}

/// Chi sale: tutto quello che serve sapere, in una frase
pub fn handover_text(t: &Tele) -> String {
    let mut p = vec![];
    if t.position > 0 {
        let mut s = format!("siete P{}", t.position);
        if let Some(g) = t.gap_ahead.filter(|_| !t.ahead_num.is_empty()) {
            s += &format!(", davanti il {} a {}", t.ahead_num, gap_words(g));
        }
        if let Some(g) = t.gap_behind.filter(|_| !t.behind_num.is_empty()) {
            s += &format!(", dietro il {} a {}", t.behind_num, gap_words(g));
        }
        p.push(s);
    }
    if let Some(per) = t.fuel_per_lap.filter(|x| *x > 0.05 && t.fuel_l > 0.5) {
        p.push(format!("benzina per {} giri", (t.fuel_l / per).floor() as i32));
    }
    if let Some(l) = t.inc_limit.filter(|l| *l > 0) {
        p.push(format!("incidenti della squadra {} su {l}", t.incidents));
    }
    let fix = t.repair_left + t.opt_repair_left;
    if fix >= 1.0 {
        p.push(format!("danni da riparare, {} secondi", fix.round() as i32));
    }
    if let Some(m) = t.team.as_ref().and_then(|x| x.mate.as_ref()) {
        if let Some(pace) = m.pace {
            p.push(format!("{} girava in {}", if m.driver.is_empty() { "il compagno" } else { first(&m.driver) }, time_words(pace)));
        }
    }
    p.push("gomme fredde nel primo giro".into());
    let body = p
        .iter()
        .map(|x| {
            let mut c = x.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(". ");
    format!("Cambio fatto, tocca a te. {body}")
}

/// Avvisi del cambio pilota: cosa si è già detto
#[derive(Default, Debug)]
pub struct Watch {
    last: Option<(String, bool)>,
    /// avvisi già detti per il prossimo cambio (chi sale, livello)
    change: Option<(String, u8)>,
    fuel_said: bool,
    /// passaggio di consegne da dire appena sei in macchina
    handover: bool,
    pit_said: bool,
}

impl Watch {
    /// Da chiamare a ogni lettura, in gara; restituisce le frasi da dire (testo, importante)
    pub fn update(&mut self, t: &Tele) -> Vec<(String, bool)> {
        let mut out = vec![];
        let Some(team) = &t.team else { return out };
        // chi guida è cambiato
        let now = (team.driver.clone(), team.me);
        match &self.last {
            None => self.last = Some(now),
            Some(prev) if *prev != now => {
                let was_me = prev.1;
                self.last = Some(now);
                self.change = None;
                self.fuel_said = false;
                self.pit_said = false;
                self.handover = team.me && !was_me;
                if !team.me && !team.driver.is_empty() {
                    out.push((if was_me { format!("Bel lavoro. Adesso guida {}", first(&team.driver)) } else { format!("Cambio pilota: adesso guida {}", first(&team.driver)) }, false));
                }
            }
            _ => {}
        }
        if self.handover && t.on_track && team.me {
            self.handover = false;
            out.push((handover_text(t), true));
        }
        if t.session_state != 4 {
            return out;
        }
        if let Some((n, sec)) = team.next_change() {
            // al volante: a 10 e a 3 minuti; se tocca a te: a 15 e a 5 minuti. Gli altri non sentono niente
            let (l1, l2) = if team.me { (600.0, 180.0) } else { (900.0, 300.0) };
            let level = if sec <= l2 { 2 } else if sec <= l1 { 1 } else { 0 };
            let said = self.change.as_ref().filter(|c| c.0 == n.driver).map_or(0, |c| c.1);
            if level > said && (team.me || n.mine) {
                self.change = Some((n.driver.clone(), level));
                let when = minutes(sec);
                out.push(match (team.me, level) {
                    (true, 1) => (format!("Tra {when} cambio pilota: sale {}", first(&n.driver)), false),
                    (true, _) => (format!("Cambio pilota alla prossima sosta: sale {}. Porta la macchina ai box intera", first(&n.driver)), true),
                    (false, 1) => (format!("Tocca a te tra {when}: comincia a prepararti"), true),
                    (false, _) => (format!("Tocca a te tra {when}: mettiti al volante"), true),
                });
            }
            // il compagno resta senza benzina prima di quanto dice il piano
            if !team.me && n.mine && !self.fuel_said && sec < 1800.0 {
                if let Some(l) = team.mate.as_ref().and_then(|m| m.fuel_laps).filter(|l| *l < 3.0) {
                    self.fuel_said = true;
                    out.push((format!("{} ha benzina per {} gir{}: tieniti pronto", first(&team.driver), l.floor().max(1.0) as i32, if l < 2.0 { "o" } else { "i" }), true));
                }
            }
            // entri ai box e il cambio è adesso
            if team.me && t.on_pit_road && t.on_track && sec < 420.0 && !self.pit_said {
                self.pit_said = true;
                out.push((format!("Cambio pilota: fermati in piazzola e scendi, sale {}", first(&n.driver)), true));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(num: &str, prog: f64, pace: f32, class_pos: i32) -> Car {
        Car { num: num.into(), prog, pace: Some(pace), class: 1, class_pos, pos: class_pos, track: true }
    }

    #[test]
    fn primo_di_classe() {
        let me = car("28", 10.2, 102.0, 5);
        let l = leader(&me, &[car("7", 10.7, 100.0, 1)]).unwrap();
        assert_eq!((l.laps_down, l.gap.round() as i32), (0, 50));
        // guadagna il 2% di giro a giro: mezzo giro in 25 giri
        assert!((l.laps_to.unwrap() - 25.0).abs() < 0.1, "{l:?}");
        assert!(lapping_text(&l, Some(40.0), Some(2.5), true).is_none());
        let l = leader(&me, &[car("7", 11.16, 100.0, 1)]).unwrap();
        assert_eq!(lapping_text(&l, Some(20.0), Some(2.6), true).unwrap(), "Il primo, il 7, ti doppia tra circa 2 giri: lascialo passare senza perdere tempo. Farai un giro in meno, al box metti 3 litri in meno");
        // la gara finisce prima
        assert!(lapping_text(&l, Some(1.0), Some(2.6), true).is_none());
        // più lento di te: non ti doppia
        assert!(leader(&me, &[car("7", 10.7, 103.0, 1)]).unwrap().laps_to.is_none());
        assert!(leader(&car("28", 10.2, 100.0, 1), &[]).unwrap().me);
    }

    #[test]
    fn frase_primo() {
        let me = car("28", 10.2, 102.0, 5);
        let t = Tele { leader: leader(&me, &[car("7", 10.7, 100.0, 1)]), laps_remain: Some(10), ..Default::default() };
        assert_eq!(leader_text(&t, false), "Il primo, il 7, è a 50 secondi, 2 secondi più veloce di te a giro");
        assert_eq!(leader_text(&t, true), "Il primo, il 7, è a 50 secondi, 2 secondi più veloce di te a giro. Gira in 1 minuto 40 e 0. Non ti doppia prima della fine");
    }

    #[test]
    fn doppiati() {
        let starts = [0.0, 0.3, 0.6];
        let me = car("28", 20.10, 100.0, 1);
        // un giro sotto, 5 secondi davanti in pista, 10 secondi a giro più lento: lo prendi tra mezzo giro
        let l = lapped(&me, &[car("45", 19.15, 110.0, 20), car("7", 20.15, 100.0, 2)], &starts).unwrap();
        assert_eq!((l.num.as_str(), l.sector, l.count), ("45", Some(3), 1));
        assert_eq!(lapped_text(&l).unwrap(), "Doppiato davanti, il 45 a 5 secondi: lo prendi nel settore 3");
        // chi è nel tuo giro non è un doppiato; e nemmeno chi ti ha doppiato
        assert!(lapped(&me, &[car("7", 20.15, 100.0, 2), car("9", 21.15, 100.0, 1)], &starts).is_none());
        // a cavallo del traguardo
        let me = car("28", 19.98, 100.0, 1);
        assert_eq!(lapped(&me, &[car("45", 19.03, 110.0, 20)], &starts).unwrap().num, "45");
        // troppo lontano da raggiungere: niente avviso
        let l = lapped(&me, &[car("45", 19.03, 100.4, 20)], &starts).unwrap();
        assert!(lapped_text(&l).is_none());
    }

    const YAML: &str = "WeekendInfo:\n TeamRacing: 1\nDriverInfo:\n DriverCarIdx: 3\n DriverUserID: 111\n Drivers:\n - CarIdx: 2\n   UserName: Altro\n   UserID: 5\n - CarIdx: 3\n   UserName: Luca Nader\n   UserID: 222\n";

    #[test]
    fn chi_guida() {
        assert_eq!(driver_now(YAML), Some(("Luca Nader".into(), false)));
        assert_eq!(driver_now(&YAML.replace("222", "111")).unwrap().1, true);
        assert_eq!(driver_now(&YAML.replace("TeamRacing: 1", "TeamRacing: 0")), None);
    }

    fn turn(driver: &str, mine: bool, from: f64, to: f64) -> Turn {
        Turn { driver: driver.into(), mine, from, to }
    }

    #[test]
    fn avvisi_al_volante() {
        let mut w = Watch::default();
        let team = |s: f64| Team { driver: "Gianluca Rossi".into(), me: true, turns: vec![turn("Gianluca", true, -3000.0, s), turn("Nader", false, s + 60.0, s + 3600.0)], mate: None };
        let t = |s: f64| Tele { team: Some(team(s)), session_state: 4, on_track: true, ..Default::default() };
        assert!(w.update(&t(2000.0)).is_empty());
        assert_eq!(w.update(&t(590.0))[0].0, "Tra 10 minuti cambio pilota: sale Nader");
        assert!(w.update(&t(580.0)).is_empty());
        assert_eq!(w.update(&t(170.0))[0].0, "Cambio pilota alla prossima sosta: sale Nader. Porta la macchina ai box intera");
        assert_eq!(w.update(&Tele { on_pit_road: true, ..t(60.0) })[0].0, "Cambio pilota: fermati in piazzola e scendi, sale Nader");
        assert_eq!(cambio_text(&t(1800.0)), "Cambio pilota tra 30 minuti, sale Nader");
    }

    #[test]
    fn piano_e_gara_non_coincidono() {
        let mk = |x: f64| Team { driver: "Gianluca Rossi".into(), me: true, turns: vec![turn("Gianluca", true, -9000.0, x - 60.0), turn("Nader", false, x, x + 3600.0), turn("Gianluca", true, x + 3660.0, x + 7000.0), turn("Lupini", false, x + 7060.0, x + 9000.0)], mate: None };
        // cambio in ritardo di 2 minuti: è adesso, sale Nader
        let team = mk(-120.0);
        let (n, s) = team.next_change().unwrap();
        assert_eq!((n.driver.as_str(), s), ("Nader", 0.0));
        // salito 5 minuti prima del previsto: il prossimo è Lupini, alla fine del tuo turno
        let team = mk(-3360.0);
        let (n, s) = team.next_change().unwrap();
        assert_eq!((n.driver.as_str(), s), ("Lupini", 3640.0));
    }

    #[test]
    fn avvisi_fuori_e_consegne() {
        let mut w = Watch::default();
        let base = Team { driver: "Luca Nader".into(), me: false, turns: vec![turn("Nader", false, -3000.0, 800.0), turn("Gianluca", true, 860.0, 4000.0)], mate: Some(Mate { driver: "Nader".into(), fuel_laps: Some(9.4), fuel_per_lap: Some(2.5), pace: Some(101.2) }) };
        let mut t = Tele { team: Some(base.clone()), session_state: 4, ..Default::default() };
        assert_eq!(w.update(&t)[0].0, "Tocca a te tra 13 minuti: comincia a prepararti");
        assert_eq!(cambio_text(&t), "Guida Luca, ha benzina per 9 giri. Tocca a te tra 14 minuti");
        // sali tu: la frase si dice solo quando sei in macchina
        t.team = Some(Team { driver: "Gianluca Rossi".into(), me: true, turns: vec![], ..base });
        assert!(w.update(&t).is_empty());
        t = Tele { on_track: true, position: 5, gap_ahead: Some(12.0), ahead_num: "7".into(), fuel_l: 50.0, fuel_per_lap: Some(2.5), incidents: 6, inc_limit: Some(40), ..t };
        assert_eq!(w.update(&t)[0].0, "Cambio fatto, tocca a te. Siete P5, davanti il 7 a 12 secondi. Benzina per 20 giri. Incidenti della squadra 6 su 40. Nader girava in 1 minuto 41 e 2. Gomme fredde nel primo giro");
        assert!(w.update(&t).is_empty());
    }

    #[test]
    fn dal_sito() {
        store(&serde_json::json!({ "stints": [{ "driver": "Nader", "mine": false, "from": -10.0, "to": 100.0 }], "live": { "driver": "Nader", "fuelLaps": 8.2, "fuelPerLap": 2.4, "pace5": null } }));
        let (turns, mate) = site();
        assert_eq!(turns.len(), 1);
        assert_eq!(mate.unwrap().fuel_per_lap, Some(2.4));
        clear();
    }
}
