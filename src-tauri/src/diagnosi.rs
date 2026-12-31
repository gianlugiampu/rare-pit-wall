//! S2 (29/12/2026) · Diagnosi dell'assetto dalla telemetria (.ibt), a fine uscita.
//! Dai giri puliti si guardano gomme, altezze, bloccaggi, pattinamento ed equilibrio curva per curva; poi si confronta
//! con i commenti del pilota: «si vede», «si vede in parte», «non si vede». Le modifiche al setup le propone consiglio.rs (S3).

use crate::handling::{excess, steer_model, OVER, UNDER};
use crate::ibt::{self, LapAt, Tel};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// giri puliti che servono per dire qualcosa
pub const MIN_LAPS: usize = 3;
/// quota di giri: sopra si vede, tra le due si vede in parte
const YES: f64 = 0.5;
const SOME: f64 = 0.2;
/// ruota bloccata: gira a meno del 70% della velocità dell'auto; pattina: oltre il 12% in più
const LOCK: f32 = 0.70;
const SPIN: f32 = 1.12;
/// altezza media dell'asse (m) sotto cui il fondo è a rischio
const LOW: f32 = 0.002;
/// Super Formula Lights: davanti corre sotto quel limite in ogni uscita (fino a 25 secondi a giro nei file veri):
/// lì l'altezza non dice se tocca, si guarda solo il posteriore
fn front_height(car: i64) -> bool {
    car != crate::consiglio::SFL
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Tyre {
    /// temperatura superficiale (°C) quando la gomma lavora: esterno, centro, interno
    pub out: f32,
    pub mid: f32,
    pub inn: f32,
    /// pressione a caldo (kPa)
    pub press: f32,
}

/// Una curva: in quanti giri (0–1) è successa ogni cosa
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Zone {
    pub n: usize,
    pub s: f64,
    pub e: f64,
    pub apex: f64,
    pub min_spd: f64,
    /// ingresso, centro, uscita
    pub under: [f64; 3],
    pub over: [f64; 3],
    pub lock_f: f64,
    pub lock_r: f64,
    pub spin: f64,
    pub low: f64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Diag {
    /// inizio dell'uscita (secondi dal 1970) e nome del file
    pub at: i64,
    pub file: String,
    pub track_id: i64,
    pub car_id: i64,
    pub laps: usize,
    pub whole: usize,
    pub best: f64,
    pub temp: f32,
    pub wet: bool,
    pub fuel: [f32; 2],
    /// ant. sinistra, ant. destra, post. sinistra, post. destra
    pub tyres: Vec<Tyre>,
    /// altezza minima vera (0,5% dei punti più bassi) davanti e dietro, in mm
    #[serde(deserialize_with = "maybe_nan")]
    pub low_mm: [f32; 2],
    /// secondi per giro sotto il limite, davanti e dietro
    pub low_s: [f64; 2],
    /// l'equilibrio (sotto e sovrasterzo) è stato calcolato
    pub balance: bool,
    pub zones: Vec<Zone>,
    /// impronta del setup con cui ha girato, e i suoi valori (il file si può cancellare: qui resta tutto quello che serve)
    pub setup: String,
    pub values: std::collections::BTreeMap<String, String>,
    pub track: String,
    /// grandezza del file letto: se è cambiata il file non si cancella
    pub size: u64,
    pub sent: bool,
    /// S4: per ogni giro usato, i millisecondi di ogni sessantesimo di pista (per confrontare due uscite curva per curva)
    pub splits: Vec<Vec<u16>>,
    /// ripartizione dei freni usata in macchina (0 = l'auto non la dice)
    pub bias: f32,
    /// S5: litri a giro (0 = non si sa)
    pub per_lap: f32,
}

/// Nel JSON un numero che non c'è diventa «null»: si rilegge come NaN invece di perdere tutto l'archivio
fn maybe_nan<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[f32; 2], D::Error> {
    let v = <[Option<f32>; 2]>::deserialize(d)?;
    Ok(v.map(|x| x.unwrap_or(f32::NAN)))
}

/// Giro a 500 punti per trovare le curve come fa il Coach
fn to_lap(t: &Tel, l: &LapAt) -> Option<crate::coach::Lap> {
    let n = 500;
    let pct = t.c("LapDistPct");
    let (v, thr, brk, gear, steer, dist) = (t.c("Speed"), t.c("Throttle"), t.c("Brake"), t.c("Gear"), t.c("SteeringWheelAngle"), t.c("LapDist"));
    if [v, thr, brk, gear, steer, dist].iter().any(|c| c.len() != t.n) {
        return None;
    }
    let mut out = crate::coach::Lap { n, len_m: dist[l.b - 1] as f64 / pct[l.b - 1].max(0.5) as f64, ..Default::default() };
    let mut j = l.a;
    for k in 0..n {
        let x = k as f32 / (n - 1) as f32;
        while j + 1 < l.b && pct[j] < x {
            j += 1;
        }
        out.t.push((j - l.a) as f64 / t.rate);
        out.spd.push(v[j] as f64 * 3.6);
        out.thr.push(thr[j] as f64 * 100.0);
        out.brk.push(brk[j] as f64 * 100.0);
        out.gear.push(gear[j] as f64);
        out.steer.push((steer[j] as f64).to_degrees());
    }
    Some(out)
}

fn median(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// Tempi di un giro in tratti uguali di pista
const PARTS: usize = 60;
fn splits(pct: &[f32], rate: f64, l: &LapAt) -> Vec<u16> {
    // istante in cui si passa ogni punto, tra una lettura e l'altra
    let mut at = Vec::with_capacity(PARTS + 1);
    let mut j = l.a;
    at.push(0.0);
    for k in 1..PARTS {
        let x = k as f32 / PARTS as f32;
        while j + 1 < l.b && pct[j + 1] < x {
            j += 1;
        }
        let (p, q) = (pct[j], pct[(j + 1).min(l.b - 1)]);
        let f = if q > p { ((x - p) / (q - p)).clamp(0.0, 1.0) as f64 } else { 0.0 };
        at.push(((j - l.a) as f64 + f) / rate);
    }
    at.push(l.secs);
    at.windows(2).map(|w| ((w[1] - w[0]).max(0.0) * 1000.0).round().min(65_000.0) as u16).collect()
}

pub fn analyze(t: &Tel) -> Result<Diag, String> {
    let (all, whole) = ibt::laps(t);
    analyze_laps(t, all, whole)
}

fn analyze_laps(t: &Tel, all: Vec<LapAt>, whole: usize) -> Result<Diag, String> {
    if all.len() < MIN_LAPS {
        return Err(format!("Per la diagnosi servono almeno {MIN_LAPS} giri puliti di fila o quasi: in questa uscita sono {}.", all.len()));
    }
    let need = ["Speed", "Throttle", "Brake", "LatAccel", "YawRate", "SteeringWheelAngle"];
    if need.iter().any(|c| t.c(c).len() != t.n) {
        return Err("In questo file mancano dei dati: la diagnosi non si può fare.".into());
    }
    let best = all.iter().min_by(|a, b| a.secs.total_cmp(&b.secs)).copied().unwrap();
    // le gomme nei primi giri sono fredde: con abbastanza giri i primi due non contano
    let use_laps: Vec<LapAt> = if all.len() >= MIN_LAPS + 2 { all[2..].to_vec() } else { all.clone() };
    let nl = use_laps.len() as f64;
    let (v, thr, brk, lat) = (t.c("Speed"), t.c("Throttle"), t.c("Brake"), t.c("LatAccel"));
    let ix = || use_laps.iter().flat_map(|l| l.a..l.b);
    let mut d = Diag { laps: all.len(), whole, best: best.secs, at: t.start, ..Default::default() };
    let one = |c: &str| ix().next().and_then(|i| t.c(c).get(i).copied()).unwrap_or(0.0);
    d.temp = one("TrackTempCrew");
    d.wet = one("TrackWetness") >= 3.0;
    let f = t.c("FuelLevel");
    if f.len() == t.n {
        d.fuel = [f[use_laps[0].a], f[use_laps.last().unwrap().b - 1]];
        d.per_lap = median(all.iter().map(|l| f[l.a] - f[l.b - 1]).filter(|x| *x > 0.05).collect());
    }

    d.splits = use_laps.iter().take(30).map(|l| splits(t.c("LapDistPct"), t.rate, l)).collect();
    let bb = t.c("dcBrakeBias");
    if bb.len() == t.n {
        d.bias = median(ix().step_by(30).map(|i| bb[i]).collect());
    }

    // gomme: solo quando la ruota è all'esterno della curva (LatAccel positivo = curva a sinistra)
    for w in 0..4 {
        let left = w % 2 == 0;
        let on: Vec<usize> = ix().filter(|i| if left { lat[*i] < -10.0 } else { lat[*i] > 10.0 }).collect();
        let av = |c: &str| {
            let col = t.w(w, c);
            if col.len() != t.n || on.is_empty() { 0.0 } else { (on.iter().map(|i| col[*i] as f64).sum::<f64>() / on.len() as f64) as f32 }
        };
        let (o, i) = if left { ("tempL", "tempR") } else { ("tempR", "tempL") };
        let p = t.w(w, "pressure");
        let press = if p.len() == t.n { median(ix().step_by(6).map(|i| p[i]).collect()) } else { 0.0 };
        d.tyres.push(Tyre { out: av(o), mid: av("tempM"), inn: av(i), press });
    }

    // altezze: media delle due ruote dell'asse, così un cordolo preso da una parte sola non conta
    let mean = |a: usize| -> Vec<f32> {
        let (l, r) = (t.w(a, "rideHeight"), t.w(a + 1, "rideHeight"));
        if l.len() == t.n && r.len() == t.n { l.iter().zip(r).map(|(a, b)| (a + b) / 2.0).collect() } else { vec![] }
    };
    let rh = [if front_height(crate::assetto::ids(&t.yaml).1) { mean(0) } else { vec![] }, mean(2)];
    for (k, h) in rh.iter().enumerate() {
        if h.is_empty() {
            d.low_mm[k] = f32::NAN;
            continue;
        }
        let mut x: Vec<f32> = ix().map(|i| h[i]).collect();
        d.low_s[k] = x.iter().filter(|y| **y < LOW).count() as f64 / t.rate / nl;
        x.sort_by(|a, b| a.total_cmp(b));
        d.low_mm[k] = x[x.len() / 200] * 1000.0;
    }

    // curve
    let zs = to_lap(t, &best).map(crate::coach::zones_of).unwrap_or_default();
    d.zones = zs.iter().enumerate().map(|(i, z)| Zone { n: i + 1, s: z.0, e: z.1, apex: z.2, min_spd: z.3, ..Default::default() }).collect();
    if d.zones.is_empty() {
        return Ok(d);
    }
    let pct = t.c("LapDistPct");
    // la frenata comincia un po' prima della curva
    let ext: Vec<(f64, f64)> = d.zones.iter().map(|z| (z.s - 0.02, z.e)).collect();
    let at = |p: f32| ext.iter().position(|(s, e)| p as f64 >= *s && p as f64 <= *e);
    // rapporto ruota/auto in rettilineo: toglie la differenza di diametro
    let slip: Vec<Vec<f32>> = (0..4)
        .map(|w| {
            let s = t.w(w, "speed");
            if s.len() != t.n {
                return vec![];
            }
            let k = median(ix().filter(|i| v[*i] > 25.0 && lat[*i].abs() < 2.0 && brk[*i] < 0.02).step_by(3).map(|i| s[i] / v[i]).collect());
            let k = if k > 0.5 { k } else { 1.0 };
            s.iter().zip(v).map(|(s, v)| if *v > 1.0 { s / v / k } else { 1.0 }).collect()
        })
        .collect();
    let (st, yaw) = (t.c("SteeringWheelAngle"), t.c("YawRate"));
    let model = steer_model(ix().filter(|i| v[*i] > 12.0 && (2.0..9.0).contains(&lat[*i].abs()) && brk[*i] < 0.05).map(|i| (v[i] as f64, yaw[i] as f64, st[i] as f64)));
    d.balance = model.is_some();
    for l in &use_laps {
        // in ogni curva una cosa conta se dura almeno un decimo di secondo
        let hits = |test: &dyn Fn(usize) -> bool| -> Vec<bool> {
            let mut h = vec![false; ext.len()];
            let mut run = 0;
            for i in l.a..l.b {
                run = if test(i) { run + 1 } else { 0 };
                if run as f64 >= t.rate * 0.1 {
                    if let Some(z) = at(pct[i]) {
                        h[z] = true;
                    }
                }
            }
            h
        };
        let sl = |w: usize, i: usize| slip[w].get(i).copied().unwrap_or(1.0);
        let mut put = |h: Vec<bool>, f: &dyn Fn(&mut Zone) -> &mut f64| {
            for (z, hit) in d.zones.iter_mut().zip(h) {
                if hit {
                    *f(z) += 1.0 / nl;
                }
            }
        };
        put(hits(&|i| brk[i] > 0.1 && v[i] > 8.0 && (sl(0, i) < LOCK || sl(1, i) < LOCK)), &|z| &mut z.lock_f);
        put(hits(&|i| brk[i] > 0.1 && v[i] > 8.0 && (sl(2, i) < LOCK || sl(3, i) < LOCK)), &|z| &mut z.lock_r);
        put(hits(&|i| thr[i] > 0.4 && brk[i] < 0.02 && v[i] > 8.0 && (sl(2, i) > SPIN || sl(3, i) > SPIN)), &|z| &mut z.spin);
        put(hits(&|i| rh.iter().any(|h| h.get(i).is_some_and(|x| *x < LOW))), &|z| &mut z.low);
        let Some(m) = model else { continue };
        // tratti della stessa curva con lo stesso segno, lunghi almeno 0,3 s; la parte (ingresso, centro, uscita) è dove dura di più
        let mut time = vec![[[0.0f64; 3]; 2]; ext.len()];
        let mut run: Option<(usize, usize, usize)> = None; // (tipo, inizio, curva)
        for i in l.a..=l.b {
            let now = (i < l.b && v[i] > 12.0 && lat[i].abs() > 9.0).then(|| at(pct[i])).flatten().and_then(|z| {
                let e = excess(m, v[i] as f64, yaw[i] as f64, st[i] as f64);
                if e > UNDER { Some((0, z)) } else if e < -OVER { Some((1, z)) } else { None }
            });
            if let Some((k, from, z)) = run {
                if now == Some((k, z)) {
                    continue;
                }
                if (i - from) as f64 >= t.rate * 0.3 {
                    for x in from..i {
                        let p = if brk[x] > 0.05 { 0 } else if thr[x] > 0.3 { 2 } else { 1 };
                        time[z][k][p] += 1.0;
                    }
                }
            }
            run = now.map(|(k, z)| (k, i, z));
        }
        for (z, tm) in d.zones.iter_mut().zip(time) {
            for (k, side) in [&mut z.under, &mut z.over].into_iter().enumerate() {
                if let Some(p) = (0..3).filter(|p| tm[k][*p] > 0.0).max_by(|a, b| tm[k][*a].total_cmp(&tm[k][*b])) {
                    side[p] += 1.0 / nl;
                }
            }
        }
    }
    Ok(d)
}

// ——— In parole ———

/// «5» · «2 e 5» · «2, 5 e 7»
fn list(v: &[usize]) -> String {
    match v {
        [] => String::new(),
        [a] => a.to_string(),
        [a @ .., b] => format!("{} e {b}", a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")),
    }
}
pub fn corners(v: &[usize]) -> String {
    format!("{} {}", if v.len() == 1 { "curva" } else { "curve" }, list(v))
}
fn comma(x: f32) -> String {
    format!("{x:.1}").replace('.', ",")
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Item {
    /// "warn" da guardare · "ok" a posto · "info"
    pub level: &'static str,
    pub title: &'static str,
    pub text: String,
}

const NAMES: [&str; 4] = ["anteriore sinistra", "anteriore destra", "posteriore sinistra", "posteriore destra"];

impl Diag {
    fn pick(&self, f: impl Fn(&Zone) -> f64) -> Vec<usize> {
        self.zones.iter().filter(|z| f(z) >= YES).map(|z| z.n).collect()
    }

    /// giri su cui sono fatti i conti
    pub fn used(&self) -> usize {
        if self.laps >= MIN_LAPS + 2 { self.laps - 2 } else { self.laps }
    }

    /// La curva è tra quelle del commento? (lente e veloci: metà più lenta e metà più veloce)
    pub fn of_place(&self, place: &str, z: &Zone) -> bool {
        let mut sp: Vec<f64> = self.zones.iter().map(|z| z.min_spd).collect();
        sp.sort_by(|a, b| a.total_cmp(b));
        let mid = sp.get(sp.len().saturating_sub(1) / 2).copied().unwrap_or(0.0);
        match place {
            "slow" => z.min_spd <= mid,
            "fast" => z.min_spd > mid,
            _ => true,
        }
    }

    /// Cosa si vede nell'uscita, le cose da guardare per prime
    pub fn items(&self) -> Vec<Item> {
        let mut out: Vec<Item> = vec![];
        let mut put = |level, title, text| out.push(Item { level, title, text });
        let up = |s: String| s[..1].to_uppercase() + &s[1..];
        if self.balance {
            let any = |a: &[f64; 3]| a.iter().sum::<f64>();
            let (u, o) = (self.pick(|z| any(&z.under)), self.pick(|z| any(&z.over)));
            if u.is_empty() && o.is_empty() {
                put("ok", "Equilibrio", "Nessuna curva con sottosterzo o sovrasterzo che si ripete.".into());
            }
            if !u.is_empty() {
                put("warn", "Sottosterzo", format!("{}: in almeno metà dei giri serve più sterzo del normale.", up(corners(&u))));
            }
            if !o.is_empty() {
                put("warn", "Sovrasterzo", format!("{}: in almeno metà dei giri il posteriore gira più dello sterzo.", up(corners(&o))));
            }
        } else {
            put("info", "Equilibrio", "In questa uscita non si riesce a misurare sotto e sovrasterzo.".into());
        }
        let (lf, lr) = (self.pick(|z| z.lock_f), self.pick(|z| z.lock_r));
        if !lf.is_empty() {
            put("warn", "Bloccaggi davanti", format!("{}: le anteriori si bloccano in almeno metà dei giri.", up(corners(&lf))));
        }
        if !lr.is_empty() {
            put("warn", "Bloccaggi dietro", format!("{}: le posteriori si bloccano in almeno metà dei giri.", up(corners(&lr))));
        }
        if lf.is_empty() && lr.is_empty() {
            put("ok", "Frenata", "Nessun bloccaggio che si ripete.".into());
        }
        let sp = self.pick(|z| z.spin);
        if sp.is_empty() {
            put("ok", "Trazione", "Nessun pattinamento che si ripete.".into());
        } else {
            put("warn", "Trazione", format!("{}: le posteriori pattinano in almeno metà dei giri.", up(corners(&sp))));
        }
        if !self.low_mm[0].is_finite() && self.low_mm[1].is_finite() {
            if self.low_s[1] >= 0.2 {
                put("warn", "Altezza", format!("Molto bassa dietro per {} secondi a giro: il fondo può toccare. Davanti quest'auto corre sempre bassissima: lì vale quello che senti.", comma(self.low_s[1] as f32)));
            } else {
                put("ok", "Altezza", format!("Dietro nel punto più basso restano {} mm. Davanti quest'auto corre sempre bassissima: lì vale quello che senti.", comma(self.low_mm[1])));
            }
        }
        if self.low_mm.iter().all(|x| x.is_finite()) {
            let worst = if self.low_s[0] >= self.low_s[1] { 0 } else { 1 };
            let side = ["davanti", "dietro"][worst];
            if self.low_s[worst] >= 0.2 {
                let z = self.pick(|z| z.low);
                let wh = if z.is_empty() { String::new() } else { format!(", soprattutto {}", corners(&z)) };
                put("warn", "Altezza", format!("Molto bassa {side} per {} secondi a giro{wh}: il fondo può toccare.", comma(self.low_s[worst] as f32)));
            } else {
                put("ok", "Altezza", format!("Nel punto più basso restano {} mm davanti e {} dietro.", comma(self.low_mm[0]), comma(self.low_mm[1])));
            }
        }
        // gomme: si dice solo ciò che è netto
        for (t, name) in self.tyres.iter().zip(NAMES) {
            if t.mid <= 0.0 {
                continue;
            }
            if t.mid > t.out + 3.0 && t.mid > t.inn + 3.0 {
                put("warn", "Pressione", format!("Gomma {name}: il centro è più caldo dei bordi, la pressione può essere alta."));
            } else if t.mid < t.out - 3.0 && t.mid < t.inn - 3.0 {
                put("warn", "Pressione", format!("Gomma {name}: il centro è più freddo dei bordi, la pressione può essere bassa."));
            }
            if t.out > t.inn + 3.0 {
                put("warn", "Campanatura", format!("Gomma {name}: lavora di più il bordo esterno."));
            }
        }
        out.sort_by_key(|i| match i.level {
            "warn" => 0,
            "info" => 1,
            _ => 2,
        });
        out
    }

    /// Il problema è nelle curve veloci di questa pista? (lente e veloci: metà più lenta e metà più veloce)
    fn fast(&self, said: &crate::assetto::Said, pct: Option<f64>) -> Option<bool> {
        match said.place.as_str() {
            "slow" => return Some(false),
            "fast" => return Some(true),
            _ => {}
        }
        let mut sp: Vec<f64> = self.zones.iter().map(|z| z.min_spd).collect();
        sp.sort_by(|a, b| a.total_cmp(b));
        let mid = *sp.get(sp.len().checked_sub(1)? / 2)?;
        if said.place == "corner" {
            let z = self.corner(said, pct)?;
            return Some(z.min_spd > mid);
        }
        // dappertutto: dove si vede di più
        let sum = |z: &Zone| (if said.problem == "under" { &z.under } else { &z.over }).iter().sum::<f64>();
        let (f, s) = self.zones.iter().fold((0.0, 0.0), |(f, s), z| if z.min_spd > mid { (f + sum(z), s) } else { (f, s + sum(z)) });
        Some(f > s)
    }

    /// La curva del commento. Vale il punto del giro: il numero può cambiare con il giro di riferimento
    pub fn corner(&self, said: &crate::assetto::Said, pct: Option<f64>) -> Option<&Zone> {
        match pct {
            Some(p) => self.zones.iter().filter(|z| p >= z.s - 0.02 && p <= z.e + 0.02).min_by(|a, b| (a.apex - p).abs().total_cmp(&(b.apex - p).abs())),
            None => self.zones.get(said.corner.max(1) as usize - 1),
        }
    }

    /// Il commento del pilota si vede nella telemetria? ("yes" | "some" | "no" | "na", frase)
    pub fn verdict(&self, said: &crate::assetto::Said, pct: Option<f64>) -> (&'static str, String) {
        let phase = match said.phase.as_str() {
            "entry" => Some(0),
            "mid" => Some(1),
            "exit" => Some(2),
            _ => None,
        };
        let f = |a: &[f64; 3]| phase.map(|p| a[p]).unwrap_or(a.iter().sum());
        let share = |z: &Zone| match said.problem.as_str() {
            "under" => f(&z.under),
            "over" => f(&z.over),
            // instabile in frenata: il posteriore si muove o le posteriori si bloccano
            "brake" => z.over[0].max(z.lock_r),
            "traction" => z.spin,
            _ => z.low,
        };
        if said.problem == "kerb" {
            return ("na", "i salti sui cordoli non si controllano ancora dalla telemetria".into());
        }
        if self.zones.is_empty() || (matches!(said.problem.as_str(), "under" | "over" | "brake") && !self.balance) {
            return ("na", "in questa uscita non si può controllare".into());
        }
        if said.problem == "bottom" && !front_height(self.car_id) && self.low_s[1] < 0.2 {
            return ("na", "davanti quest'auto corre sempre bassissima: vale quello che senti".into());
        }
        let laps = |x: f64| format!("nel {:.0}% dei giri", (x * 100.0).min(100.0));
        if said.place == "corner" {
            let Some(z) = self.corner(said, pct) else { return ("na", "questa curva non si trova nella telemetria".into()) };
            let x = share(z);
            if x >= YES {
                return ("yes", format!("si vede, {}", laps(x)));
            }
            if x >= SOME {
                return ("some", format!("si vede solo {}: può essere anche la guida", laps(x)));
            }
            // la stessa cosa in un'altra parte della curva, o il contrario
            let sum = |a: &[f64; 3]| a.iter().sum::<f64>();
            let (same, other, word) = if said.problem == "under" { (&z.under, &z.over, "sovrasterzo") } else { (&z.over, &z.under, "sottosterzo") };
            if matches!(said.problem.as_str(), "under" | "over") {
                if phase.is_some() && sum(same) >= YES {
                    let k = (0..3).max_by(|a, b| same[*a].total_cmp(&same[*b])).unwrap_or(0);
                    return ("some", format!("si vede, ma {}", ["in ingresso", "a centro curva", "in uscita"][k]));
                }
                if f(other) >= YES {
                    return ("no", format!("la telemetria mostra {word}"));
                }
            }
            return ("no", "non si vede".into());
        }
        // più curve: lente e veloci sono la metà più lenta e la metà più veloce di questa pista
        let mut sp: Vec<f64> = self.zones.iter().map(|z| z.min_spd).collect();
        sp.sort_by(|a, b| a.total_cmp(b));
        let mid = sp[(sp.len() - 1) / 2];
        let set: Vec<&Zone> = self
            .zones
            .iter()
            .filter(|z| match said.place.as_str() {
                "slow" => z.min_spd <= mid,
                "fast" => z.min_spd > mid || self.zones.len() == 1,
                _ => true,
            })
            .collect();
        let yes: Vec<usize> = set.iter().filter(|z| share(z) >= YES).map(|z| z.n).collect();
        let some = set.iter().any(|z| share(z) >= SOME);
        if !yes.is_empty() && (said.place == "one" || yes.len() * 2 >= set.len()) {
            return ("yes", format!("si vede in {}", corners(&yes)));
        }
        if !yes.is_empty() {
            return ("some", format!("si vede solo in {}", corners(&yes)));
        }
        if some {
            return ("some", "si vede solo in alcuni giri: può essere anche la guida".into());
        }
        ("no", "non si vede".into())
    }
}

// ——— Dopo ogni uscita ———

/// uscite tenute (servono anche per il confronto tra due setup, S4)
const KEEP: usize = 600;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Store {
    /// il programma accende da solo la registrazione di iRacing
    auto: bool,
    /// cancella da solo i file già letti
    clean: bool,
    runs: Vec<Diag>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
/// (uscita, cosa dire quando la diagnosi non c'è)
static MSG: Mutex<(i64, String)> = Mutex::new((0, String::new()));
/// iRacing sta registrando
static RECORDING: AtomicBool = AtomicBool::new(false);
/// iRacing è aperto
static OPEN: AtomicBool = AtomicBool::new(false);
/// lettura di tutta la cartella: (fatti, totale) e com'è finita
static JOB: Mutex<Option<(usize, usize)>> = Mutex::new(None);
static JOB_END: Mutex<String> = Mutex::new(String::new());

fn with<T>(f: impl FnOnce(&mut Store) -> T) -> T {
    f(STORE.lock().unwrap().get_or_insert_with(Store::default))
}

/// true solo se i riassunti sono davvero sul disco (prima di cancellare un file si controlla questo)
fn save() -> bool {
    let Some(p) = FILE.lock().unwrap().clone() else { return false };
    let text = with(|s| serde_json::to_string(s).unwrap_or_default());
    let tmp = p.with_extension("tmp");
    !text.is_empty() && std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &p).is_ok()
}

/// Riassunti fatti prima di `front_height`: via l'altezza davanti dove non conta. Nelle curve davanti e dietro erano
/// insieme: si tengono solo se anche il dietro era basso
fn front_off(d: &mut Diag) {
    if front_height(d.car_id) || !d.low_mm[0].is_finite() {
        return;
    }
    (d.low_mm[0], d.low_s[0]) = (f32::NAN, 0.0);
    if d.low_s[1] < 0.2 {
        d.zones.iter_mut().for_each(|z| z.low = 0.0);
    }
}

pub fn init(app: &AppHandle) {
    let Ok(dir) = app.path().app_config_dir() else { return };
    let p = dir.join("diagnosi.json");
    if let Ok(t) = std::fs::read_to_string(&p) {
        match serde_json::from_str::<Store>(&t) {
            Ok(mut s) => {
                s.runs.iter_mut().for_each(front_off);
                *STORE.lock().unwrap() = Some(s);
            }
            // non si legge: si mette da parte invece di scriverci sopra
            Err(_) => drop(std::fs::rename(&p, dir.join("diagnosi-vecchia.json"))),
        }
    }
    *FILE.lock().unwrap() = Some(p);
    let app = app.clone();
    std::thread::spawn(move || {
        let mut w = Watch::new(dir.join("telemetria"));
        for k in 0u32.. {
            std::thread::sleep(Duration::from_secs(2));
            if k % 150 == 15 {
                send(&app);
            }
            // si tiene subito, anche mentre si legge tutta la cartella
            if let Some(d) = ibt::dir() {
                w.hold(&d);
            }
            if JOB.lock().unwrap().is_some() {
                continue;
            }
            if k % 30 == 29 {
                clean_read(&app);
            }
            for p in w.ready() {
                read_run(&app, &p);
                w.release(&p);
            }
        }
    });
}

/// Garage 61 cancella i file di telemetria pochi secondi dopo la fine dell'uscita (31/12/2026: persa una gara intera).
/// Appena iRacing crea un file se ne fa un secondo nome in una cartella nostra: stessi dati, niente spazio in più, e se
/// altri cancellano il loro il nostro resta. Letto il file, il nostro nome si toglie; l'originale non si tocca mai.
struct Watch {
    dir: PathBuf,
    /// file già guardati, con la grandezza che avevano
    done: std::collections::HashMap<std::ffi::OsString, u64>,
    /// file in attesa e la loro grandezza al giro prima
    seen: std::collections::HashMap<PathBuf, u64>,
    /// originali da leggere dove sono, quando il secondo nome non si può fare (Documenti su un altro disco)
    direct: Vec<PathBuf>,
    first: bool,
}

impl Watch {
    fn new(dir: PathBuf) -> Watch {
        let _ = std::fs::create_dir_all(&dir);
        Watch { dir, done: Default::default(), seen: Default::default(), direct: vec![], first: true }
    }

    fn hold(&mut self, from: &Path) {
        // la grandezza si chiede al file: quella dell'elenco della cartella resta indietro mentre iRacing scrive
        let mut v: Vec<_> = ibts(from).into_iter().filter_map(|p| std::fs::metadata(&p).ok().and_then(|m| Some((m.modified().ok()?, m.len(), p)))).collect();
        v.retain(|x| x.0.elapsed().unwrap_or_default() < Duration::from_secs(86400));
        v.sort();
        // all'apertura del programma si guarda solo l'ultimo
        if std::mem::take(&mut self.first) {
            for (_, n, p) in v.iter().rev().skip(1) {
                self.done.insert(p.file_name().unwrap_or_default().into(), *n);
            }
        }
        for (_, n, p) in v {
            let Some(name) = p.file_name() else { continue };
            let mine = self.dir.join(name);
            if self.done.get(name) == Some(&n) || self.direct.contains(&p) || mine.exists() {
                continue;
            }
            if std::fs::hard_link(&p, &mine).is_err() {
                self.direct.push(p);
            }
        }
    }

    /// I file finiti: grandezza ferma da un giro all'altro e nessuno che ci scrive
    fn ready(&mut self) -> Vec<PathBuf> {
        let mut out = vec![];
        for p in ibts(&self.dir).into_iter().chain(std::mem::take(&mut self.direct)) {
            let Ok(m) = std::fs::metadata(&p) else { continue };
            if self.seen.insert(p.clone(), m.len()) == Some(m.len()) && !being_written(&p) {
                out.push(p);
            } else if p.parent() != Some(&self.dir) {
                self.direct.push(p);
            }
        }
        out
    }

    fn release(&mut self, p: &Path) {
        let n = self.seen.remove(p).unwrap_or(0);
        self.done.insert(p.file_name().unwrap_or_default().into(), n);
        if p.parent() == Some(&self.dir) {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn ibts(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ibt"))).collect()
}

/// Un altro programma ha il file aperto per scriverci: aprirlo «senza che altri scrivano» non riesce
fn being_written(p: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const READ_AND_DELETE: u32 = 1 | 4;
    std::fs::OpenOptions::new().read(true).share_mode(READ_AND_DELETE).open(p).is_err()
}

/// Legge un file e ne fa il riassunto. None = file che non si legge; Err = uscita senza abbastanza giri puliti
fn summary(p: &Path) -> Option<Result<Diag, (i64, (i64, i64), String)>> {
    let size = std::fs::metadata(p).ok()?.len();
    let t = ibt::read(p)?;
    let yaml = crate::irsdk::legacy_form(&t.yaml);
    let mut d = match analyze(&t) {
        Ok(d) => d,
        Err(e) => return Some(Err((t.start, crate::assetto::ids(&yaml), e))),
    };
    (d.track_id, d.car_id) = crate::assetto::ids(&yaml);
    d.track = crate::irsdk::yaml_value(&yaml, "TrackDisplayName", None).unwrap_or_default();
    d.file = p.file_name()?.to_string_lossy().to_string();
    d.values = crate::laprec::setup_values(&yaml);
    d.setup = crate::assetto::print(&d.values);
    d.size = size;
    // deve potersi rileggere dall'archivio, altrimenti il file non va cancellato
    serde_json::from_str::<Diag>(&serde_json::to_string(&d).ok()?).ok()?;
    Some(Ok(d))
}

fn keep(s: &mut Store, d: Diag) {
    s.runs.retain(|r| r.file != d.file);
    s.runs.push(d);
    s.runs.sort_by_key(|r| r.at);
    let n = s.runs.len().saturating_sub(KEEP);
    s.runs.drain(..n);
}

fn read_run(app: &AppHandle, p: &Path) {
    let Some(r) = summary(p) else { return };
    match r {
        Ok(d) => {
            let (track, car, at) = (d.track_id, d.car_id, d.at);
            with(|s| keep(s, d));
            // riassunti delle versioni prima, senza i tempi curva per curva: se il file c'è ancora si rilegge
            let old: Vec<String> = with(|s| s.runs.iter().filter(|r| r.track_id == track && r.car_id == car && r.splits.is_empty() && at - r.at < 6 * 3600).map(|r| r.file.clone()).collect());
            for f in old {
                if let Some(Ok(n)) = ibt::dir().and_then(|d| summary(&d.join(f))) {
                    with(|s| keep(s, n));
                }
            }
            save();
            send(app);
        }
        // solo se parla della pista e dell'auto della scheda
        Err((at, ids, text)) if ids == crate::assetto::current() => *MSG.lock().unwrap() = (at, text),
        Err(_) => {}
    }
    let _ = app.emit("assetto-changed", ());
}

/// I file di telemetria della cartella, fermi da almeno un minuto (quello che iRacing sta scrivendo non si tocca)
fn files(dir: &Path) -> Vec<(PathBuf, u64)> {
    let mut v: Vec<(PathBuf, u64)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("ibt")))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let still = m.modified().ok()?.elapsed().is_ok_and(|a| a > Duration::from_secs(60));
            (m.is_file() && still).then(|| (e.path(), m.len()))
        })
        .collect();
    v.sort();
    v
}

/// «Cancella da solo»: via i file già letti, se nel frattempo non sono cambiati
fn clean_read(app: &AppHandle) {
    if !with(|s| s.clean) || RECORDING.load(Ordering::Relaxed) {
        return;
    }
    let Some(dir) = ibt::dir() else { return };
    let known: std::collections::HashMap<String, u64> = with(|s| s.runs.iter().map(|r| (r.file.clone(), r.size)).collect());
    let old: Vec<_> = files(&dir).into_iter().filter(|(p, n)| p.file_name().is_some_and(|f| known.get(f.to_string_lossy().as_ref()) == Some(n))).collect();
    if old.is_empty() || !save() {
        return;
    }
    if old.iter().filter(|(p, _)| std::fs::remove_file(p).is_ok()).count() > 0 {
        let _ = app.emit("assetto-changed", ());
    }
}

#[derive(Default, Debug, PartialEq)]
struct Swept {
    kept: usize,
    short: usize,
    bad: usize,
    left: usize,
    bytes: u64,
}

/// Fa il riassunto di ogni file e poi lo cancella, dieci alla volta: prima si salva l'archivio, poi si cancella.
/// I file che non si leggono restano dove sono. `step` riceve quanti file sono fatti e dice se andare avanti.
fn sweep(dir: &Path, mut save: impl FnMut() -> bool, mut step: impl FnMut(usize, usize) -> bool) -> Swept {
    let all = files(dir);
    let mut out = Swept::default();
    let mut n = 0;
    for part in all.chunks(10) {
        let mut done = vec![];
        for (p, size) in part {
            if !step(n, all.len()) {
                break;
            }
            n += 1;
            match summary(p) {
                Some(Ok(d)) if d.size == *size => {
                    with(|s| keep(s, d));
                    done.push((p, size, true));
                }
                Some(Err(_)) => done.push((p, size, false)),
                _ => out.bad += 1,
            }
        }
        if !save() {
            out.left = all.len() - out.kept - out.short - out.bad;
            return out;
        }
        for (p, size, good) in done {
            if std::fs::remove_file(p).is_ok() {
                out.bytes += size;
                *(if good { &mut out.kept } else { &mut out.short }) += 1;
            }
        }
    }
    out.left = all.len() - out.kept - out.short - out.bad;
    out
}

fn gb(b: u64) -> String {
    let g = b as f64 / 1e9;
    if g >= 1.0 { format!("{} GB", comma(g as f32)) } else { format!("{:.0} MB", b as f64 / 1e6) }
}

/// Quanti file ci sono e quanto occupano
#[tauri::command(async)]
pub fn diagnosi_files() -> serde_json::Value {
    let v = ibt::dir().map(|d| files(&d)).unwrap_or_default();
    serde_json::json!({ "count": v.len(), "size": gb(v.iter().map(|x| x.1).sum()) })
}

#[tauri::command]
pub fn diagnosi_clean(on: bool) {
    with(|s| s.clean = on);
    save();
}

/// Tasto «Tieni i riassunti e cancella i file» (il pilota ha già confermato nella scheda)
#[tauri::command]
pub fn diagnosi_sweep(app: AppHandle) -> Result<(), String> {
    if OPEN.load(Ordering::Relaxed) {
        return Err("Chiudi prima iRacing: mentre è aperto i file non si toccano.".into());
    }
    let dir = ibt::dir().ok_or("Cartella della telemetria non trovata.")?;
    {
        let mut j = JOB.lock().unwrap();
        if j.is_some() {
            return Ok(());
        }
        *j = Some((0, 0));
    }
    JOB_END.lock().unwrap().clear();
    std::thread::spawn(move || {
        let r = sweep(&dir, save, |n, tot| {
            *JOB.lock().unwrap() = Some((n, tot));
            if n % 5 == 0 {
                let _ = app.emit("assetto-changed", ());
            }
            !OPEN.load(Ordering::Relaxed)
        });
        let mut t = format!("Liberati {}: {} riassunti tenuti, {} file senza abbastanza giri puliti cancellati.", gb(r.bytes), r.kept, r.short);
        if r.bad + r.left > 0 {
            t += &format!(" {} file non letti o non cancellati sono rimasti nella cartella.", r.bad + r.left);
        }
        *JOB_END.lock().unwrap() = t;
        *JOB.lock().unwrap() = None;
        let _ = app.emit("assetto-changed", ());
        send(&app);
    });
    Ok(())
}

/// Manda al sito i riassunti nuovi, dieci alla volta (se il sito non è ancora pronto restano in coda)
fn send(app: &AppHandle) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let Some(token) = crate::load_config(app).token else { return };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            let runs: Vec<Diag> = with(|s| s.runs.iter().rev().filter(|r| !r.sent && !r.values.is_empty()).take(10).cloned().collect());
            if runs.is_empty() {
                break;
            }
            let res = crate::http()
                .post(format!("{}/api/pitwall/setup-runs", crate::SITE))
                .bearer_auth(token.clone())
                .timeout(Duration::from_secs(20))
                .json(&serde_json::json!({ "runs": runs.iter().map(|r| {
                    let mut v = serde_json::to_value(r).unwrap_or_default();
                    // i tempi dei tratti servono solo qui
                    if let Some(o) = v.as_object_mut() {
                        o.remove("splits");
                        // un setup comprato resta sul PC
                        if crate::assetto::bought(r.track_id, &r.values) { o.remove("values"); }
                    }
                    v
                }).collect::<Vec<_>>() }))
                .send()
                .await;
            if !res.map(|r| r.status().is_success()).unwrap_or(false) {
                break;
            }
            with(|s| s.runs.iter_mut().filter(|r| runs.iter().any(|x| x.file == r.file && x.size == r.size)).for_each(|r| r.sent = true));
            if !save() {
                break;
            }
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// Accende la registrazione di iRacing una volta per uscita (solo se il pilota l'ha chiesto)
#[derive(Default)]
pub struct Recorder {
    tries: u8,
    last: Option<Instant>,
}

impl Recorder {
    pub fn tick(&mut self, s: &mut crate::irsdk::Irsdk, on_track: bool) {
        if self.last.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
            return;
        }
        self.last = Some(Instant::now());
        OPEN.store(true, Ordering::Relaxed);
        let Some(active) = s.get("IsDiskLoggingActive").map(|v| v.as_bool()) else { return };
        RECORDING.store(active, Ordering::Relaxed);
        if !on_track {
            self.tries = 0;
        } else if active {
            self.tries = 3; // già accesa: se il pilota la spegne resta spenta fino alla prossima uscita
        } else if self.tries < 3 && with(|s| s.auto) {
            self.tries += 1;
            crate::clips::broadcast(10, 1, 0); // comando «telemetria», 1 = comincia
        }
    }
}

pub fn closed() {
    OPEN.store(false, Ordering::Relaxed);
    RECORDING.store(false, Ordering::Relaxed);
}

/// Per la scheda «Assetto»: l'ultima uscita con questa pista e questa auto
pub fn state(track: i64, car: i64) -> serde_json::Value {
    let msg = MSG.lock().unwrap().clone();
    with(|s| {
        let d = s.runs.iter().rev().find(|d| d.track_id == track && d.car_id == car);
        let msg = if msg.0 > d.map(|d| d.at).unwrap_or(0) { msg.1 } else { String::new() };
        serde_json::json!({
            "auto": s.auto, "clean": s.clean, "job": *JOB.lock().unwrap(), "jobEnd": *JOB_END.lock().unwrap(), "recording": RECORDING.load(Ordering::Relaxed), "msg": msg,
            "run": d.map(|d| serde_json::json!({ "at": d.at, "laps": d.laps, "best": d.best, "temp": d.temp, "wet": d.wet, "tyres": d.tyres, "items": d.items() })),
        })
    })
}

/// S4 · uscite con questa pista e quest'auto da un certo momento, in ordine
pub fn since(track: i64, car: i64, at: i64) -> Vec<Diag> {
    with(|s| s.runs.iter().filter(|d| d.track_id == track && d.car_id == car && d.at >= at).cloned().collect())
}

/// S5 · le uscite di tutte le piste con le auto che non sono F4: i suoi setup vengono già dai file, con fisso o libero
pub fn not_f4() -> Vec<Diag> {
    with(|s| s.runs.iter().filter(|d| d.car_id != crate::consiglio::F4).cloned().collect())
}

/// S5 · litri a giro nell'ultima uscita in cui si conoscono
pub fn per_lap(track: i64, car: i64) -> Option<f32> {
    with(|s| s.runs.iter().rev().find(|d| d.track_id == track && d.car_id == car && d.per_lap > 0.0).map(|d| d.per_lap))
}

/// Confronto di un commento con l'uscita a cui si riferisce: la più recente cominciata prima del commento, se no la prima dopo
pub fn check(track: i64, car: i64, at: u64, setup: &str, said: &crate::assetto::Said, pct: Option<f64>) -> Option<(&'static str, String)> {
    run_of(track, car, at, setup, |d| d.verdict(said, pct))
}

/// Il problema del commento è nelle curve veloci?
pub fn fast(track: i64, car: i64, at: u64, setup: &str, said: &crate::assetto::Said, pct: Option<f64>) -> Option<bool> {
    run_of(track, car, at, setup, |d| d.fast(said, pct)).flatten()
}

/// È il posteriore quello che resta basso più a lungo?
pub fn rear_low(track: i64, car: i64, at: u64, setup: &str) -> bool {
    run_of(track, car, at, setup, |d| d.low_s[1] > d.low_s[0] && (front_height(car) || d.low_s[1] >= 0.2)).unwrap_or(false)
}

/// Bloccaggi davanti che si ripetono nell'ultima uscita: (inizio dell'uscita, curve, quota di giri più alta)
pub fn locks(track: i64, car: i64, now: u64) -> Option<(i64, String, f64)> {
    with(|s| {
        let d = s.runs.iter().rev().find(|d| d.track_id == track && d.car_id == car)?;
        let z = d.pick(|z| z.lock_f);
        (!z.is_empty() && now as i64 - d.at < 6 * 3600).then(|| (d.at, corners(&z), d.zones.iter().map(|z| z.lock_f).fold(0.0, f64::max)))
    })
}

fn run_of<T>(track: i64, car: i64, at: u64, setup: &str, f: impl FnOnce(&Diag) -> T) -> Option<T> {
    with(|s| {
        let at = at as i64;
        let here = |d: &&Diag| d.track_id == track && d.car_id == car;
        // oltre 6 ore è un'altra giornata; con un altro setup non si confronta
        let before = s.runs.iter().rev().filter(here).find(|d| d.at <= at).filter(|d| at - d.at < 6 * 3600 && (setup.is_empty() || d.setup == setup));
        // commento lasciato prima di partire (in griglia, ai box): vale la prima uscita dopo, con lo stesso setup
        let after = || s.runs.iter().filter(here).find(|d| d.at > at && d.at - at < 6 * 3600 && !setup.is_empty() && d.setup == setup);
        before.or_else(after).map(f)
    })
}

/// Per le prove: un'uscita già letta
#[cfg(test)]
pub fn put(d: Diag) {
    with(|s| keep(s, d));
}
/// Per le prove: legge un file vero
#[cfg(test)]
pub fn read_test(p: &Path) -> Option<Diag> {
    summary(p)?.ok()
}

#[tauri::command]
pub fn diagnosi_auto(on: bool) {
    with(|s| s.auto = on);
    save();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handling;

    #[test]
    #[ignore]
    fn misure() {
        let car = std::env::var("IBT_CAR").unwrap_or("formulair04".into());
        let max: usize = std::env::var("IBT_MAX").ok().and_then(|x| x.parse().ok()).unwrap_or(24);
        let mut fs: Vec<_> = std::fs::read_dir(ibt::dir().unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&car)).filter(|p| (25_000_000..90_000_000).contains(&std::fs::metadata(p).unwrap().len())).collect();
        fs.sort();
        let step = (fs.len() / max).max(1);
        let fs: Vec<_> = fs.into_iter().step_by(step).collect();
        std::thread::scope(|sc| {
            for part in 0..4 {
                let fs = &fs;
                sc.spawn(move || {
                    for p in fs.iter().skip(part).step_by(4) {
                        let t0 = std::time::Instant::now();
                        let name = p.file_stem().unwrap().to_string_lossy().chars().skip(car_skip(p)).take(26).collect::<String>();
                        let r = ibt::read(p).ok_or("illeggibile".to_string()).and_then(|t| analyze(&t));
                        let out = match r {
                            Err(e) => format!("{name}: {e}"),
                            Ok(d) => {
                                let ty: Vec<String> = d.tyres.iter().map(|t| format!("{:.0}/{:.0}/{:.0} {:.0}", t.out, t.mid, t.inn, t.press)).collect();
                                let z: Vec<String> = d.zones.iter().map(|z| format!("{}[{:.0}] U{:.1}/{:.1}/{:.1} O{:.1}/{:.1}/{:.1} LF{:.1} LR{:.1} S{:.1} B{:.1}", z.n, z.min_spd, z.under[0], z.under[1], z.under[2], z.over[0], z.over[1], z.over[2], z.lock_f, z.lock_r, z.spin, z.low)).collect();
                                format!("{name} giri {}/{} {:.1}s | {} | min {:.1} {:.1} mm, {:.2} {:.2} s | {}\n   {}", d.laps, d.whole, d.best, ty.join(" , "), d.low_mm[0], d.low_mm[1], d.low_s[0], d.low_s[1], t0.elapsed().as_millis(), z.join("\n   ")) + &d.items().iter().map(|i| format!("\n   > {} {}: {}", i.level, i.title, i.text)).collect::<String>()
                            }
                        };
                        println!("{out}");
                    }
                });
            }
        });
    }
    /// Stesso setup, stessa uscita divisa in due: il confronto non deve dire né meglio né peggio (solo lettura)
    #[test]
    #[ignore]
    fn confronto_senza_modifiche() {
        let max: usize = std::env::var("IBT_MAX").ok().and_then(|x| x.parse().ok()).unwrap_or(40);
        let mut fs: Vec<_> = std::fs::read_dir(ibt::dir().unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&std::env::var("IBT_CAR").unwrap_or("formulair04".into()))).filter(|p| (25_000_000..250_000_000).contains(&std::fs::metadata(p).unwrap().len())).collect();
        fs.sort();
        let step = (fs.len() / max).max(1);
        let fs: Vec<_> = fs.into_iter().step_by(step).collect();
        let tot = Mutex::new(std::collections::BTreeMap::<String, usize>::new());
        std::thread::scope(|sc| {
            for part in 0..4 {
                let (fs, tot) = (&fs, &tot);
                sc.spawn(move || {
                    for p in fs.iter().skip(part).step_by(4) {
                        let Some(t) = ibt::read(p) else { continue };
                        let (all, whole) = ibt::laps(&t);
                        if all.len() < 6 {
                            continue;
                        }
                        let (x, y) = all.split_at(all.len() / 2);
                        let (Ok(mut a), Ok(mut b)) = (analyze_laps(&t, x.to_vec(), whole), analyze_laps(&t, y.to_vec(), whole)) else { continue };
                        // le uscite lunghe sono poche: si provano anche metà con 3 o 4 giri, più difficili
                        (a.laps, b.laps) = (a.laps.max(5), b.laps.max(5));
                        let ms: i64 = a.splits[0].iter().map(|x| *x as i64).sum();
                        assert!((ms as f64 / 1000.0 - x[if x.len() >= MIN_LAPS + 2 { 2 } else { 0 }].secs).abs() < 0.1);
                        *tot.lock().unwrap().entry(format!("uscite con {} giri", all.len())).or_default() += 1;
                        let c = crate::confronto::bases(&[a.clone()], &[b.clone()], ["A", "B"]).unwrap();
                        *tot.lock().unwrap().entry(format!("due basi: {}", if c.kind == "bad" { c.title } else { c.kind.into() })).or_default() += 1;
                        // e se la seconda base fosse davvero più veloce, di quanto se ne accorge?
                        for pm in [5u32, 10] {
                            let mut f = b.clone();
                            f.splits.iter_mut().flatten().for_each(|x| *x = (*x as u32 * (1000 - pm) / 1000) as u16);
                            let c = crate::confronto::bases(&[a.clone()], &[f], ["A", "B"]).unwrap();
                            *tot.lock().unwrap().entry(format!("due basi, B più veloce del {},{}%: {}", pm / 10, pm % 10, if c.kind == "bad" { c.title } else { c.kind.into() })).or_default() += 1;
                        }
                        for z in &a.zones {
                            for k in ["under", "over"] {
                                for feel in ["yes", "no"] {
                                    let s = crate::assetto::Said { problem: k.into(), place: "corner".into(), corner: z.n as i32, ..Default::default() };
                                    let c = crate::confronto::compare(&[a.clone()], &[b.clone()], &s, None, feel).unwrap();
                                    *tot.lock().unwrap().entry(format!("{feel} {}", if c.kind == "bad" { c.title.clone() } else { c.kind.into() })).or_default() += 1;
                                    for r in c.rows.iter().filter(|r| !r.level.is_empty() && feel == "yes" && k == "under" && r.name != "Il tuo parere") {
                                        *tot.lock().unwrap().entry(format!("  segnale {} {}", r.name.split(" in curva").next().unwrap(), r.level)).or_default() += 1;
                                    }
                                }
                            }
                        }
                    }
                });
            }
        });
        println!("{:#?}", tot.lock().unwrap());
    }
    /// Quante curve segnala il Coach sui file veri (lette 20 volte al secondo, come dal vivo): lente e veloci
    #[test]
    #[ignore]
    fn coach_sui_file_veri() {
        let mut fs: Vec<_> = std::fs::read_dir(ibt::dir().unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("formulair04")).filter(|p| (25_000_000..90_000_000).contains(&std::fs::metadata(p).unwrap().len())).collect();
        fs.sort();
        let (mut tot, mut under, mut over, mut silent) = ([0; 2], [0; 2], [0; 2], 0);
        for p in fs.iter().step_by(2) {
            let Some(t) = ibt::read(p) else { continue };
            let (ls, _) = ibt::laps(&t);
            let Some(best) = ls.iter().min_by(|a, b| a.secs.total_cmp(&b.secs)) else { continue };
            let zs = crate::coach::zones_of(to_lap(&t, best).unwrap());
            let mut calm = vec![];
            for l in &ls {
                let c = |n: &str, i: usize| t.c(n)[i] as f64;
                let pts: Vec<handling::Pt> = (l.a..l.b).step_by(3).map(|i| handling::Pt { pct: c("LapDistPct", i), t: i as f64 / t.rate, v: c("Speed", i), thr: c("Throttle", i), brk: c("Brake", i), steer: c("SteeringWheelAngle", i), yaw: c("YawRate", i), lat_g: c("LatAccel", i) / 9.81 }).collect();
                calm.extend(pts.iter().filter_map(handling::calm));
                let Some(m) = steer_model(calm.iter().copied()) else { silent += 1; continue };
                let evs = handling::analyze(&pts, &zs.iter().map(|z| (z.0, z.1)).collect::<Vec<_>>(), m);
                for (i, z) in zs.iter().enumerate() {
                    let k = (z.3 > 100.0) as usize;
                    tot[k] += 1;
                    under[k] += evs.iter().any(|e| e.n == i + 1 && e.kind == handling::Kind::Under) as i32;
                    over[k] += evs.iter().any(|e| e.n == i + 1 && e.kind == handling::Kind::Over) as i32;
                }
            }
        }
        println!("curve [lente, veloci] {tot:?} sottosterzo {under:?} sovrasterzo {over:?} giri muti {silent}");
    }
    fn car_skip(p: &std::path::Path) -> usize {
        p.file_stem().unwrap().to_string_lossy().find('_').map(|i| i + 1).unwrap_or(0)
    }

    /// Su una COPIA di file veri (IBT_COPY = cartella): riassunti salvati, file cancellati, quelli rovinati restano
    #[test]
    #[ignore]
    fn tieni_e_cancella() {
        let dir = PathBuf::from(std::env::var("IBT_COPY").unwrap());
        assert!(!dir.to_string_lossy().contains("iRacing"));
        std::fs::write(dir.join("rovinato.ibt"), [0u8; 500]).unwrap();
        std::fs::write(dir.join("appunti.txt"), "x").unwrap();
        let names = |d: &Path| { let mut v: Vec<_> = std::fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect(); v.sort(); v };
        let n = names(&dir).len();
        // appena scritti: non si toccano
        assert_eq!(files(&dir).len(), n - 2);
        // archivio che non si salva: non si cancella niente
        let r = sweep(&dir, || false, |_, _| true);
        assert_eq!((r.kept, r.short, names(&dir).len()), (0, 0, n));
        // iRacing aperto a metà: si ferma
        assert_eq!(sweep(&dir, || true, |_, _| false).kept, 0);
        assert_eq!(names(&dir).len(), n);
        let r = sweep(&dir, || true, |_, _| true);
        println!("{r:?} {}", gb(r.bytes));
        assert_eq!(names(&dir), ["appunti.txt", "rovinato.ibt"]);
        with(|s| {
            assert!(s.runs.len() >= r.kept && s.runs.windows(2).all(|w| w[0].at <= w[1].at));
            if let Ok(o) = std::env::var("IBT_OUT") { std::fs::write(o, serde_json::to_string(&s.runs).unwrap()).unwrap(); }
            println!("archivio {} byte per uscita", serde_json::to_string(s).unwrap().len() / s.runs.len().max(1));
            assert!(s.runs.iter().all(|x| !x.values.is_empty() && x.track_id > 0 && x.car_id > 0 && !x.track.is_empty()));
        });
    }

    /// Solo lettura: quante uscite della cartella vera danno un riassunto e quanto pesano
    #[test]
    #[ignore]
    fn conta_uscite() {
        let all = files(&ibt::dir().unwrap());
        let out: Vec<(char, u64, usize)> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..4).map(|k| { let all = &all; sc.spawn(move || all.iter().skip(k).step_by(4).map(|(p, n)| match summary(p) {
                Some(Ok(d)) => ('R', *n, d.laps),
                Some(Err(_)) => ('C', *n, ibt::read(p).map(|t| ibt::laps(&t).1).unwrap_or(0)),
                None => ('X', *n, 0),
            }).collect::<Vec<_>>()) }).collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        for k in ['R', 'C', 'X'] {
            let v: Vec<_> = out.iter().filter(|x| x.0 == k).collect();
            println!("CONTA {k} file {} peso {} senza giri interi {}", v.len(), gb(v.iter().map(|x| x.1).sum()), v.iter().filter(|x| x.2 == 0).count());
        }
    }

    #[test]
    fn archivio_senza_altezze() {
        let d = Diag { low_mm: [f32::NAN, 3.0], ..Default::default() };
        let r: Diag = serde_json::from_str(&serde_json::to_string(&d).unwrap()).unwrap();
        assert!(r.low_mm[0].is_nan() && r.low_mm[1] == 3.0);
        // archivio della beta.18, senza i campi nuovi
        assert!(serde_json::from_str::<Store>(r#"{"auto":true,"runs":[{"at":1,"file":"a.ibt","lowMm":[1.0,null]}]}"#).unwrap().runs[0].low_mm[1].is_nan());
    }

    fn zone(n: usize, spd: f64) -> Zone {
        Zone { n, s: n as f64 * 0.1, e: n as f64 * 0.1 + 0.05, apex: n as f64 * 0.1 + 0.02, min_spd: spd, ..Default::default() }
    }
    fn said(problem: &str, phase: &str, place: &str, corner: i32) -> crate::assetto::Said {
        crate::assetto::Said { problem: problem.into(), phase: phase.into(), place: place.into(), corner, strength: 0 }
    }

    #[test]
    fn taratura_dello_sterzo() {
        // auto finta: sterzo = 0,3 · curvatura + 0,06 · g
        let pt = |v: f64, g: f64| {
            let yaw = g * 9.81 / v;
            (v, yaw, 0.3 * yaw / v * 100.0 + 0.06 * g)
        };
        let pts: Vec<_> = (0..600).map(|i| pt(15.0 + (i % 50) as f64, if i % 2 == 0 { 0.6 } else { -0.4 })).collect();
        let m = steer_model(pts.iter().copied()).unwrap();
        assert!((m.0 - 0.3).abs() < 1e-6 && (m.1 - 0.06).abs() < 1e-6);
        // stesso equilibrio in curva lenta e veloce, a destra e a sinistra: nessun falso sovrasterzo
        for (v, g) in [(16.0, 1.2), (60.0, 1.8), (16.0, -1.2)] {
            let (v, y, s) = pt(v, g);
            assert!(excess(m, v, y, s).abs() < 1e-6);
            assert!(excess(m, v, y, s * 1.6) > UNDER);
            assert!(excess(m, v, y, s * 0.4) < -OVER);
        }
        assert!(steer_model(pts.iter().copied().take(50)).is_none());
        // sempre la stessa velocità: non si può distinguere, non si dice niente
        assert!(steer_model((0..600).map(|_| pt(30.0, 0.5))).is_none());
    }

    #[test]
    fn commenti_e_telemetria() {
        let mut d = Diag { balance: true, zones: vec![zone(1, 60.0), zone(2, 70.0), zone(3, 150.0), zone(4, 160.0)], ..Default::default() };
        d.zones[0].under = [0.0, 0.0, 0.8];
        d.zones[1].over = [0.3, 0.0, 0.0];
        d.zones[2].spin = 1.0;
        let v = |x: crate::assetto::Said, p| d.verdict(&x, p);
        assert_eq!(v(said("under", "exit", "corner", 1), None), ("yes", "si vede, nel 80% dei giri".into()));
        // il punto del giro vale più del numero
        assert_eq!(v(said("under", "exit", "corner", 4), Some(0.12)).0, "yes");
        assert_eq!(v(said("under", "entry", "corner", 1), None), ("some", "si vede, ma in uscita".into()));
        assert_eq!(v(said("over", "", "corner", 1), None), ("no", "la telemetria mostra sottosterzo".into()));
        assert_eq!(v(said("over", "entry", "corner", 2), None).0, "some");
        assert_eq!(v(said("brake", "", "corner", 2), None).0, "some");
        assert_eq!(v(said("under", "", "slow", 0), None), ("yes", "si vede in curva 1".into()));
        assert_eq!(v(said("under", "", "all", 0), None).0, "some");
        assert_eq!(v(said("under", "", "fast", 0), None).0, "no");
        assert_eq!(v(said("traction", "", "one", 0), None).0, "yes");
        assert_eq!(v(said("kerb", "", "all", 0), None).0, "na");
        assert_eq!(v(said("under", "", "corner", 9), None).0, "na");
        // lente o veloci: serve a scegliere tra barre e ali
        assert_eq!(d.fast(&said("under", "", "all", 0), None), Some(false));
        assert_eq!(d.fast(&said("under", "", "corner", 4), None), Some(true));
        assert_eq!(d.fast(&said("under", "", "corner", 4), Some(0.12)), Some(false));
        assert_eq!(Diag::default().fast(&said("under", "", "all", 0), None), None);
        d.balance = false;
        assert_eq!(d.verdict(&said("under", "", "all", 0), None).0, "na");
        assert_eq!(d.verdict(&said("traction", "", "corner", 3), None).0, "yes");
    }

    /// Commento in griglia: la gara comincia dopo
    #[test]
    fn commento_prima_della_gara() {
        let run = |file: &str, at: i64, setup: &str, laps: usize| Diag { file: file.into(), track_id: 987_656, car_id: 165, at, setup: setup.into(), laps, ..Default::default() };
        let laps = |at: u64, setup: &str| run_of(987_656, 165, at, setup, |d| d.laps);
        put(run("dopo-altro-setup.ibt", 1_000_100, "b", 5));
        assert_eq!(laps(1_000_000, "a"), None);
        put(run("gara.ibt", 1_000_200, "a", 6));
        assert_eq!(laps(1_000_000, "a"), Some(6));
        put(run("prima.ibt", 999_000, "a", 7));
        assert_eq!(laps(1_000_000, "a"), Some(7)); // quella prima vale di più
        assert_eq!(laps(1_000_300, "a"), Some(6));
        assert_eq!(laps(900_000, "a"), None); // un'altra giornata
    }

    /// Come fa Garage 61: il file sparisce appena finito, ma si legge lo stesso; l'originale di chi lo tiene resta
    #[test]
    fn telemetria_cancellata_da_altri() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("rare-g61-{}", std::process::id()));
        let (from, mine) = (base.join("telemetry"), base.join("nostra"));
        std::fs::create_dir_all(&from).unwrap();
        for f in ["vecchio.ibt", "ultimo.ibt"] {
            std::fs::write(from.join(f), f).unwrap();
            std::thread::sleep(Duration::from_millis(30));
        }
        let mut w = Watch::new(mine.clone());
        w.hold(&from);
        // all'apertura solo l'ultimo
        assert_eq!(ibts(&mine), [mine.join("ultimo.ibt")]);
        assert!(w.ready().is_empty());
        assert_eq!(w.ready(), [mine.join("ultimo.ibt")]);
        w.release(&mine.join("ultimo.ibt"));
        assert!(from.join("ultimo.ibt").exists() && ibts(&mine).is_empty());
        w.hold(&from);
        assert!(ibts(&mine).is_empty()); // già letto

        // iRacing scrive una gara: finché è aperto non è pronto, anche se la grandezza è ferma
        let mut f = std::fs::File::create(from.join("gara.ibt")).unwrap();
        f.write_all(b"primi giri").unwrap();
        w.hold(&from);
        assert!(w.ready().is_empty() && w.ready().is_empty());
        f.write_all(b", ultimi giri").unwrap();
        drop(f);
        std::fs::remove_file(from.join("gara.ibt")).unwrap(); // Garage 61
        w.hold(&from);
        w.ready();
        assert_eq!(w.ready(), [mine.join("gara.ibt")]);
        assert_eq!(std::fs::read(mine.join("gara.ibt")).unwrap(), b"primi giri, ultimi giri");
        w.release(&mine.join("gara.ibt"));
        assert!(ibts(&mine).is_empty() && ibts(&from).len() == 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Copia dell'archivio vero (DIAG_FILE, solo lettura): l'altezza cambia solo per la Super Formula Lights
    #[test]
    #[ignore]
    fn archivio_vero() {
        let mut s: Store = serde_json::from_str(&std::fs::read_to_string(std::env::var("DIAG_FILE").unwrap()).unwrap()).unwrap();
        let warn = |s: &Store| {
            let mut m = std::collections::BTreeMap::<i64, [usize; 2]>::new();
            for d in &s.runs {
                let e = m.entry(d.car_id).or_default();
                e[0] += 1;
                e[1] += d.items().iter().any(|i| i.title == "Altezza" && i.level == "warn") as usize;
            }
            m
        };
        let a = warn(&s);
        s.runs.iter_mut().for_each(front_off);
        let b = warn(&s);
        println!("auto: [uscite, avvisi altezza]\nprima {a:?}\ndopo  {b:?}");
        assert!(a.iter().all(|(k, v)| *k == crate::consiglio::SFL || b[k] == *v));
    }

    /// Super Formula Lights: l'altezza davanti non conta, quella dietro sì
    #[test]
    fn altezza_super_formula_lights() {
        let said = crate::assetto::Said { problem: "bottom".into(), place: "all".into(), ..Default::default() };
        let mut d = Diag { car_id: crate::consiglio::SFL, low_mm: [f32::NAN, 7.0], zones: vec![zone(1, 60.0), zone(2, 70.0)], ..Default::default() };
        assert_eq!(d.verdict(&said, None).0, "na");
        assert!(d.items().iter().any(|i| i.title == "Altezza" && i.level == "ok" && i.text.starts_with("Dietro")));
        d.low_s = [0.0, 0.7];
        d.zones.iter_mut().for_each(|z| z.low = 1.0);
        assert_eq!(d.verdict(&said, None).0, "yes");
        assert!(d.items().iter().any(|i| i.title == "Altezza" && i.level == "warn"));
        // riassunto di una versione prima
        (d.low_mm[0], d.low_s) = (-3.0, [22.0, 0.1]);
        front_off(&mut d);
        assert!(d.low_mm[0].is_nan() && d.low_s == [0.0, 0.1] && d.zones[0].low == 0.0 && d.verdict(&said, None).0 == "na");
        // la F4 resta com'era
        d.car_id = crate::consiglio::F4;
        d.low_s = [0.0, 0.0];
        d.zones.iter_mut().for_each(|z| z.low = 0.0);
        assert_eq!(d.verdict(&said, None).0, "no");
    }

    #[test]
    fn conclusioni() {
        let t = |out, mid, inn| Tyre { out, mid, inn, press: 120.0 };
        let mut d = Diag { balance: true, low_mm: [6.1, 14.0], zones: vec![zone(1, 60.0), zone(2, 70.0), zone(3, 90.0)], tyres: vec![t(70.0, 72.0, 74.0); 4], ..Default::default() };
        assert!(d.items().iter().all(|i| i.level == "ok"));
        d.zones[0].lock_f = 1.0;
        d.zones[2].lock_f = 0.5;
        d.low_s = [0.6, 0.0];
        d.tyres[1] = t(70.0, 80.0, 74.0);
        d.tyres[2] = t(80.0, 76.0, 74.0);
        let x = d.items();
        assert_eq!(x[0].text, "Curve 1 e 3: le anteriori si bloccano in almeno metà dei giri.");
        assert_eq!(x.iter().filter(|i| i.level == "warn").count(), 4);
    }
}
