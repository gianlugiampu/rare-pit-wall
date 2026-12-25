//! P6 · Clip automatiche: durante la gara segna da solo i momenti salienti delle auto del team
//! (sorpassi fatti e subiti, fuori pista, incidenti del pilota, giri veloci, partenza, duelli, ultimo giro, traguardo).
//! A fine gara l'elenco va al sito (area piloti + riassunto su Discord) e resta nel programma con «Vai al momento»,
//! che fa saltare il replay di iRacing a quel punto e inquadra l'auto.

use crate::irsdk::{self, Irsdk};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Moment {
    pub key: String,
    pub kind: String,
    pub car: String,
    #[serde(rename = "carNumber", default)]
    pub car_number: String,
    pub text: String,
    pub lap: i32,
    pub t: f64,
    /// F23: punto della pista (frazione di giro) dei sorpassi, per l'allenatore di sorpasso del sito
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pct: Option<f32>,
    /// B4: momento di un avversario (chi ti precede o ti segue, auto di riferimento): resta nel programma
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opp: bool,
}

/// Elenco della gara salvato sul PC (per «Vai al momento» anche dopo)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct RaceMoments {
    pub subsession: i64,
    pub session_num: i32,
    pub track: String,
    pub moments: Vec<Moment>,
    /// tipo di sessione (Race, Practice, Qualify…): i momenti segnati a mano valgono in tutte
    #[serde(default)]
    pub session_type: String,
}

#[derive(Clone)]
struct Car {
    number: String,
    name: String,
    cust_id: i64,
    pace: bool,
    class_id: i32,
}

/// Stato di un duello (auto del team, avversario)
struct Battle {
    since_lap: i32,
    since_t: f64,
    laps: i32,
    last_lap: i32,
}

#[derive(Default)]
pub struct Detector {
    cars: HashMap<usize, Car>,
    team: Vec<usize>,
    pub race: RaceMoments,
    // per i sorpassi: ordine relativo (squadra, altra) → (segno, da quando)
    order: HashMap<(usize, usize), (i8, f64, bool)>,
    pit_until: HashMap<usize, f64>,
    off_since: HashMap<usize, f64>,
    off_said: HashMap<usize, f64>,
    lap_done: HashMap<usize, i32>,
    best: HashMap<usize, f32>,
    start_pos: HashMap<usize, i32>,
    started: bool,
    battles: HashMap<(usize, usize), Battle>,
    prev_flags: u32,
    my_inc: i32,
    my_idx: usize,
    pub dirty: bool,
    /// B4: avversari (uscite di pista, bandiere per auto, giro più veloce della classe)
    opp_off_since: HashMap<usize, f64>,
    opp_off_said: HashMap<usize, f64>,
    opp_flags: HashMap<usize, u32>,
    class_best: f32,
    /// diagnosi (registro del sito): letture, stato più alto visto, letture con la tua auto senza posizione
    diag_ticks: u64,
    diag_state: i32,
    diag_skip: u64,
}

const WHITE: u32 = 0x2;

impl Detector {
    /// Informazioni della sessione: numeri, nomi e quali auto sono del team (numeri cliente iRacing dal sito)
    pub fn on_session_info(&mut self, yaml: &str, team_ids: &[i64], my_idx: usize) {
        self.cars.clear();
        for part in yaml.split("\n - CarIdx: ").skip(1) {
            let idx: usize = match part.lines().next().and_then(|l| l.trim().parse().ok()) {
                Some(i) => i,
                None => continue,
            };
            let get = |k: &str| irsdk::yaml_value(part, k, None).unwrap_or_default();
            let user = get("UserName");
            let team = get("TeamName");
            self.cars.insert(
                idx,
                Car {
                    number: get("CarNumber"),
                    name: if team.is_empty() || team == user { user } else { format!("{team} ({user})") },
                    cust_id: get("UserID").parse().unwrap_or(0),
                    pace: get("CarIsPaceCar") == "1" || get("IsSpectator") == "1",
                    class_id: get("CarClassID").parse().unwrap_or(0),
                },
            );
        }
        self.my_idx = my_idx;
        let mut team: Vec<usize> = self.cars.iter().filter(|(_, c)| !c.pace && team_ids.contains(&c.cust_id)).map(|(i, _)| *i).collect();
        if !team.contains(&my_idx) {
            team.push(my_idx);
        }
        self.team = team;
    }

    /// Riga di diagnosi per il registro del sito (per capire perché una gara ha pochi momenti)
    pub fn diag(&self) -> String {
        let me = self.cars.get(&self.my_idx);
        format!(
            "auto lette {}, team {:?}, tu #{} (idx {}, in elenco: {}), letture {}, senza posizione {}, stato max {}, giri visti {}",
            self.cars.len(),
            self.team,
            me.map(|c| c.number.clone()).unwrap_or_default(),
            self.my_idx,
            me.is_some(),
            self.diag_ticks,
            self.diag_skip,
            self.diag_state,
            self.lap_done.get(&self.my_idx).copied().unwrap_or(-1)
        )
    }

    /// Nuova gara: si riparte da zero
    /// Auto del team seguite (per il registro di diagnosi)
    pub fn team_count(&self) -> usize {
        self.team.len()
    }

    pub fn start_race(&mut self, subsession: i64, session_num: i32, track: &str) {
        let (cars, team, my_idx) = (std::mem::take(&mut self.cars), std::mem::take(&mut self.team), self.my_idx);
        *self = Detector::default();
        (self.cars, self.team, self.my_idx) = (cars, team, my_idx);
        self.race = RaceMoments { subsession, session_num, track: track.into(), moments: Vec::new(), session_type: "Race".into() };
    }

    fn label(&self, i: usize) -> String {
        self.cars.get(&i).map(|c| format!("#{} {}", c.number, c.name)).unwrap_or_else(|| format!("auto {i}"))
    }
    fn number(&self, i: usize) -> String {
        self.cars.get(&i).map(|c| c.number.clone()).unwrap_or_default()
    }

    fn add(&mut self, key: String, kind: &str, car: usize, text: String, lap: i32, t: f64) {
        let opp = !self.team.contains(&car);
        let m = Moment { key, kind: kind.into(), car: self.label(car), car_number: self.number(car), text, lap, t, pct: None, opp };
        match self.race.moments.iter_mut().find(|x| x.key == m.key) {
            Some(x) => *x = m,
            None => self.race.moments.push(m),
        }
        self.dirty = true;
    }

    /// F23: punto della pista di un momento
    fn set_pct(&mut self, key: &str, pct: Option<f32>) {
        if let Some(m) = self.race.moments.iter_mut().find(|m| m.key == key) {
            m.pct = pct;
        }
    }

    /// V3 · «segna questo momento»: un momento della tua auto all'istante, per rivederlo e farne una clip
    pub fn mark(&mut self, s: &mut Irsdk) {
        let m = self.mark_moment(s);
        self.add(m.key, "mark", self.my_idx, m.text, m.lap, m.t);
    }

    /// Il momento segnato dal pilota (anche fuori gara: prova, qualifica)
    pub fn mark_moment(&self, s: &mut Irsdk) -> Moment {
        let t = s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0);
        let lap = s.get_at("CarIdxLapCompleted", self.my_idx).map(|v| v.as_i32()).unwrap_or(0) + 1;
        Moment { key: format!("mark-{}", t as i64), kind: "mark".into(), car: self.label(self.my_idx), car_number: self.number(self.my_idx), text: "momento segnato dal pilota".into(), lap, t: (t - 5.0).max(0.0), pct: None, opp: false }
    }

    /// Da chiamare a ogni lettura (20 volte al secondo) durante una sessione di gara
    /// `race`: posizioni dal vivo, come in Classifica (quelle ufficiali al via non ci sono ancora e poi arrivano in ritardo)
    pub fn update(&mut self, s: &mut Irsdk, race: &crate::overlay::muretto::Live) {
        let f = |s: &mut Irsdk, k: &str| s.get(k).map(|v| v.as_f64()).unwrap_or(0.0);
        let t = f(s, "SessionTime");
        let state = s.get("SessionState").map(|v| v.as_i32()).unwrap_or(0);
        let flags = s.get("SessionFlags").map(|v| v.as_i32() as u32).unwrap_or(0);
        let n = 64usize;
        let geti = |s: &mut Irsdk, k: &str, i: usize| s.get_at(k, i).map(|v| v.as_i32()).unwrap_or(-1);
        let getf = |s: &mut Irsdk, k: &str, i: usize| s.get_at(k, i).map(|v| v.as_f64() as f32).unwrap_or(-1.0);
        // posizione in pista di ogni auto: giro + frazione di giro
        let mut prog = vec![f32::NAN; n];
        let mut pit = vec![false; n];
        let mut surface = vec![-1; n];
        for i in 0..n {
            let lap = geti(s, "CarIdxLap", i);
            let pct = getf(s, "CarIdxLapDistPct", i);
            surface[i] = geti(s, "CarIdxTrackSurface", i);
            pit[i] = s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false);
            if lap >= 0 && pct >= 0.0 && surface[i] >= 0 && !self.cars.get(&i).map(|c| c.pace).unwrap_or(true) {
                prog[i] = lap as f32 + pct;
            }
            if pit[i] {
                self.pit_until.insert(i, t + 10.0);
            }
        }
        let recent_pit = |me: &Self, i: usize| me.pit_until.get(&i).map(|u| *u > t).unwrap_or(false);

        // ——— Partenza (verde) ———
        if state == 4 && !self.started {
            self.started = true;
            for &i in &self.team.clone() {
                let p = if race.is_empty() { geti(s, "CarIdxPosition", i) } else { race.pos(i) };
                if p > 0 {
                    self.start_pos.insert(i, p);
                }
            }
            let car = self.team.first().copied().unwrap_or(self.my_idx);
            self.add("start".into(), "start", car, "Partenza".into(), 1, t);
        }

        self.diag_ticks += 1;
        self.diag_state = self.diag_state.max(state);
        if self.my_idx < n && prog[self.my_idx].is_nan() {
            self.diag_skip += 1;
        }
        let team = self.team.clone();
        for &a in &team {
            if prog[a].is_nan() {
                continue;
            }
            let lap_a = prog[a].floor() as i32;
            // ——— Sorpassi fatti e subiti (stesso giro, entrambe in pista, niente box negli ultimi 10 s, dopo il primo giro) ———
            for b in 0..n {
                if b == a || prog[b].is_nan() {
                    continue;
                }
                let diff = prog[a] - prog[b];
                if diff.abs() > 0.05 {
                    self.order.remove(&(a, b));
                    continue;
                }
                let sign: i8 = if diff > 0.0 { 1 } else { -1 };
                let clean = !pit[a] && !pit[b] && !recent_pit(self, a) && !recent_pit(self, b) && lap_a >= 2 && state == 4;
                match self.order.get(&(a, b)).copied() {
                    None => {
                        self.order.insert((a, b), (sign, t, true));
                    }
                    Some((old, since, confirmed)) => {
                        if sign != old {
                            self.order.insert((a, b), (sign, t, false));
                        } else if !confirmed && t - since > 2.0 {
                            // scambio di posizione confermato da 2 secondi
                            self.order.insert((a, b), (sign, since, true));
                            if clean {
                                let other = self.label(b);
                                let at = Some(prog[a].fract());
                                if sign > 0 {
                                    let k = format!("ov-{a}-{b}-{lap_a}");
                                    self.add(k.clone(), "overtake", a, format!("sorpasso su {other}"), lap_a, since);
                                    self.set_pct(&k, at);
                                } else if !team.contains(&b) {
                                    let k = format!("lo-{a}-{b}-{lap_a}");
                                    self.add(k.clone(), "lost", a, format!("superato da {other}"), lap_a, since);
                                    self.set_pct(&k, at);
                                }
                            }
                        }
                    }
                }
            }
            // ——— Fuori pista (più di mezzo secondo, al massimo uno ogni 15 s) ———
            if surface[a] == 0 && !pit[a] {
                let since = *self.off_since.entry(a).or_insert(t);
                let said = self.off_said.get(&a).copied().unwrap_or(-100.0);
                if t - since > 0.5 && t - said > 15.0 {
                    self.off_said.insert(a, t);
                    self.add(format!("off-{a}-{}", t as i64), "offtrack", a, "fuori pista".into(), lap_a, since);
                }
            } else {
                self.off_since.remove(&a);
            }
            // ——— Fine giro: giri veloci, primo giro, duelli, traguardo ———
            let done = geti(s, "CarIdxLapCompleted", a);
            let prev = self.lap_done.insert(a, done).unwrap_or(done);
            if done > prev && done >= 1 {
                let last = getf(s, "CarIdxLastLapTime", a);
                if done == 1 {
                    if let (Some(&sp), p) = (self.start_pos.get(&a), if race.is_empty() { geti(s, "CarIdxPosition", a) } else { race.pos(a) }) {
                        if p > 0 {
                            let d = sp - p;
                            let txt = match d {
                                0 => format!("primo giro: resta P{p}"),
                                d if d > 0 => format!("primo giro: da P{sp} a P{p} (+{d})"),
                                d => format!("primo giro: da P{sp} a P{p} ({d})"),
                            };
                            self.add(format!("l1-{a}"), "start", a, txt, 1, t);
                        }
                    }
                }
                if last > 0.0 && done >= 2 {
                    let best_mine = self.best.get(&a).copied().unwrap_or(f32::MAX);
                    if last < best_mine {
                        self.best.insert(a, last);
                        // giro più veloce di tutta la gara?
                        let mut fastest = true;
                        for b in 0..n {
                            let bb = getf(s, "CarIdxBestLapTime", b);
                            if b != a && bb > 0.0 && bb < last - 0.0005 {
                                fastest = false;
                                break;
                            }
                        }
                        let lap_txt = fmt_lap(last);
                        if fastest {
                            self.add(format!("fastest-{a}"), "fastest", a, format!("giro più veloce della gara: {lap_txt}"), done, t);
                        } else if best_mine < f32::MAX {
                            self.add(format!("fl-{a}"), "fastlap", a, format!("suo giro più veloce: {lap_txt}"), done, t);
                        }
                    }
                }
                self.update_battles(a, done, &prog, t, last, &pit);
                if state >= 5 {
                    let p = geti(s, "CarIdxPosition", a);
                    let cp = geti(s, "CarIdxClassPosition", a);
                    let txt = if p > 0 { format!("traguardo: P{p}{}", if cp > 0 && cp != p { format!(" (classe P{cp})") } else { String::new() }) } else { "traguardo".into() };
                    self.add(format!("fin-{a}"), "finish", a, txt, done, t);
                }
            }
        }

        // ——— Ultimo giro (bandiera bianca) ———
        if flags & WHITE != 0 && self.prev_flags & WHITE == 0 {
            let lap = self.lap_done.values().max().copied().unwrap_or(0) + 1;
            let car = self.team.first().copied().unwrap_or(self.my_idx);
            self.add("lastlap".into(), "lastlap", car, "ultimo giro".into(), lap, t);
        }
        self.prev_flags = flags;

        self.update_opponents(s, &prog, &pit, &surface, t, state);

        // ——— Incidenti del pilota con il programma ———
        let inc = s.get("PlayerCarMyIncidentCount").map(|v| v.as_i32()).unwrap_or(0);
        if inc > self.my_inc && state == 4 {
            let d = inc - self.my_inc;
            let lap = self.lap_done.get(&self.my_idx).copied().unwrap_or(0) + 1;
            self.add(format!("inc-{}", t as i64), "incident", self.my_idx, format!("incidente +{d}x (totale {inc}x)"), lap, (t - 2.0).max(0.0));
        }
        self.my_inc = inc;
    }

    /// B4 · momenti degli avversari: chi ti precede e chi ti segue nella tua classe (uscite di pista, danni, penalità)
    /// e il giro più veloce della classe fatto da un avversario (l'auto di riferimento)
    fn update_opponents(&mut self, s: &mut Irsdk, prog: &[f32], pit: &[bool], surface: &[i32], t: f64, state: i32) {
        let me = self.my_idx;
        if state != 4 || me >= prog.len() || prog[me].is_nan() {
            return;
        }
        let my_class = self.cars.get(&me).map(|c| c.class_id).unwrap_or(0);
        let rivals: Vec<bool> = (0..prog.len()).map(|i| i != me && !self.team.contains(&i) && !prog[i].is_nan() && self.cars.get(&i).map(|c| !c.pace && c.class_id == my_class).unwrap_or(false)).collect();
        let rival = |i: usize| rivals[i];
        // in gara: il più vicino davanti e il più vicino dietro (giri compresi)
        let mut ahead: Option<usize> = None;
        let mut behind: Option<usize> = None;
        for i in 0..prog.len() {
            if !rival(i) {
                continue;
            }
            let d = prog[i] - prog[me];
            if d > 0.0 && ahead.map(|a| d < prog[a] - prog[me]).unwrap_or(true) {
                ahead = Some(i);
            }
            if d < 0.0 && behind.map(|b| d > prog[b] - prog[me]).unwrap_or(true) {
                behind = Some(i);
            }
        }
        let lap_of = |i: usize| prog[i].floor() as i32;
        for (who, place) in [(ahead, "davanti a te"), (behind, "dietro di te")] {
            let Some(i) = who else { continue };
            // fuori pista per più di mezzo secondo, al massimo uno ogni 20 s
            if surface[i] == 0 && !pit[i] {
                let since = *self.opp_off_since.entry(i).or_insert(t);
                let said = self.opp_off_said.get(&i).copied().unwrap_or(-100.0);
                if t - since > 0.5 && t - said > 20.0 {
                    self.opp_off_said.insert(i, t);
                    self.add(format!("ooff-{i}-{}", t as i64), "offtrack", i, format!("fuori pista ({place})"), lap_of(i), since);
                }
            } else {
                self.opp_off_since.remove(&i);
            }
            // bandiere dell'auto: danni (disco arancione), penalità (nera)
            let fl = s.get_at("CarIdxSessionFlags", i).map(|v| v.as_i32() as u32).unwrap_or(0);
            let prev = self.opp_flags.insert(i, fl).unwrap_or(fl);
            let new = fl & !prev;
            if new & 0x100000 != 0 {
                self.add(format!("orep-{i}-{}", t as i64), "incident", i, format!("danni: deve fermarsi ai box ({place})"), lap_of(i), (t - 3.0).max(0.0));
            }
            if new & 0x10000 != 0 {
                self.add(format!("oblk-{i}-{}", t as i64), "incident", i, format!("penalità, bandiera nera ({place})"), lap_of(i), (t - 3.0).max(0.0));
            }
        }
        // giro più veloce della tua classe fatto da un avversario (dal secondo giro)
        for i in 0..prog.len() {
            if !rival(i) || lap_of(i) < 2 {
                continue;
            }
            let b = s.get_at("CarIdxBestLapTime", i).map(|v| v.as_f64() as f32).unwrap_or(-1.0);
            if b > 0.0 && (self.class_best == 0.0 || b < self.class_best - 0.0005) {
                // il migliore della classe in assoluto (anche del team)?
                let team_best = self.team.iter().filter_map(|&a| s.get_at("CarIdxBestLapTime", a).map(|v| v.as_f64() as f32)).filter(|x| *x > 0.0).fold(f32::MAX, f32::min);
                self.class_best = b;
                if b < team_best {
                    self.add("ofast".into(), "fastest", i, format!("giro più veloce della classe: {} (auto di riferimento)", fmt_lap(b)), lap_of(i), t);
                }
            }
        }
    }

    /// Duello: entro 1 secondo da un'altra auto per almeno 3 giri di fila
    fn update_battles(&mut self, a: usize, lap: i32, prog: &[f32], t: f64, last: f32, pit: &[bool]) {
        let lap_s = if last > 10.0 { last } else { 100.0 };
        let mut near = Vec::new();
        for (b, p) in prog.iter().enumerate() {
            if b == a || p.is_nan() || pit[b] || pit[a] {
                continue;
            }
            let gap = (prog[a] - p).abs() * lap_s;
            if gap < 1.0 {
                near.push(b);
            }
        }
        for b in near {
            let other = self.label(b);
            let e = self.battles.entry((a, b)).or_insert(Battle { since_lap: lap, since_t: t, laps: 0, last_lap: lap - 1 });
            if e.last_lap != lap - 1 {
                *e = Battle { since_lap: lap, since_t: t, laps: 0, last_lap: lap - 1 };
            }
            e.laps += 1;
            e.last_lap = lap;
            if e.laps >= 3 {
                let (since_lap, since_t, laps) = (e.since_lap, e.since_t, e.laps);
                self.add(format!("bt-{a}-{b}-{since_lap}"), "battle", a, format!("duello con {other} per {laps} giri (dal giro {since_lap})"), since_lap, since_t);
            }
        }
    }
}

fn fmt_lap(s: f32) -> String {
    let ms = (s * 1000.0).round() as i64;
    format!("{}:{:02}.{:03}", ms / 60000, (ms % 60000) / 1000, ms % 1000)
}

/// «Vai al momento»: fa saltare il replay di iRacing a quel punto (5 s prima) e inquadra l'auto
#[cfg(windows)]
pub fn jump_to(session_num: i32, t: f64, car_number: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{RegisterWindowMessageW, SendNotifyMessageW, HWND_BROADCAST};
    let name: Vec<u16> = "IRSDK_BROADCASTMSG\0".encode_utf16().collect();
    let mk = |lo: i32, hi: i32| ((lo as u32 & 0xffff) | ((hi as u32 & 0xffff) << 16)) as usize;
    unsafe {
        let msg = RegisterWindowMessageW(name.as_ptr());
        if msg == 0 {
            return;
        }
        // irsdk_BroadcastCamSwitchNum = 1 (numero auto, gruppo telecamere 0 = quello attuale, telecamera 0)
        if let Ok(num) = car_number.trim().parse::<i32>() {
            SendNotifyMessageW(HWND_BROADCAST, msg, mk(1, num), 0);
        }
        // irsdk_BroadcastReplaySearchSessionTime = 12 (sessione, millisecondi)
        let ms = ((t - 5.0).max(0.0) * 1000.0) as isize;
        SendNotifyMessageW(HWND_BROADCAST, msg, mk(12, session_num), ms);
    }
}

#[cfg(not(windows))]
pub fn jump_to(_session_num: i32, _t: f64, _car_number: &str) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn giro() {
        assert_eq!(fmt_lap(105.389), "1:45.389");
    }
}
