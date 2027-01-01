//! S1 (29/12/2026) · Diario dell'assetto (bozza approvata da Gianluca: scheda «Assetto» e riquadro ai box).
//! Il pilota dice cosa fa l'auto (dove, quando, cosa, quanto) dalla scheda, dal riquadro «Com'è l'auto?» o a voce.
//! Ogni commento resta legato al setup con cui ha girato (letto da iRacing) e a pista, auto e giro.
//! I commenti si salvano sul PC e vanno al sito appena possibile: senza internet restano in coda.
//! Le curve seguono le frenate del Coach (non i numeri ufficiali): con il numero si salva anche il punto del giro.

use crate::condivisi::{self, Team};
use crate::garage::{self, Garage, Left, Mode};
use crate::partenza;
use crate::consiglio::{self, Book, Now, Opt};
use crate::irsdk;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// (chiave, parole) di cosa fa l'auto
const PROBLEMS: [(&str, &str); 6] =
    [("under", "Sottosterza"), ("over", "Sovrasterza"), ("brake", "Instabile in frenata"), ("traction", "Poca trazione"), ("bottom", "Tocca il fondo"), ("kerb", "Salta sui cordoli")];
const PHASES: [(&str, &str); 3] = [("entry", "In ingresso"), ("mid", "A centro curva"), ("exit", "In uscita")];
const STRENGTH: [&str; 4] = ["", "poco", "abbastanza", "tanto"];
/// commenti tenuti sul PC
const KEEP: usize = 400;

fn words(list: &[(&str, &str)], key: &str) -> String {
    list.iter().find(|(k, _)| *k == key).map(|(_, w)| w.to_lowercase()).unwrap_or_default()
}

/// Cosa ha detto il pilota
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Said {
    pub problem: String,
    /// vuoto se non detto (o se il problema è la frenata)
    pub phase: String,
    /// "corner" (con numero), "all", "slow", "fast", "one" (una curva, senza dire quale)
    pub place: String,
    pub corner: i32,
    /// 1 poco, 2 abbastanza, 3 tanto; 0 = non detto
    pub strength: u8,
}

impl Said {
    fn valid(&self) -> bool {
        PROBLEMS.iter().any(|(k, _)| *k == self.problem)
            && (self.phase.is_empty() || PHASES.iter().any(|(k, _)| *k == self.phase))
            && match self.place.as_str() {
                "corner" => (1..=60).contains(&self.corner),
                "all" | "slow" | "fast" | "one" => true,
                _ => false,
            }
            && self.strength <= 3
    }

    fn place_words(&self) -> String {
        match self.place.as_str() {
            "corner" => format!("curva {}", self.corner),
            "slow" => "nelle curve lente".into(),
            "fast" => "nelle curve veloci".into(),
            "one" => "in una curva".into(),
            _ => "dappertutto".into(),
        }
    }

    /// «curva 5, sottosterza in uscita, tanto» · «sovrasterza dappertutto, tanto»
    pub fn text(&self) -> String {
        let mut what = words(&PROBLEMS, &self.problem);
        if !self.phase.is_empty() {
            what = format!("{what} {}", words(&PHASES, &self.phase));
        }
        let base = if self.place == "corner" { format!("{}, {what}", self.place_words()) } else { format!("{what} {}", self.place_words()) };
        match self.strength {
            0 => base,
            q => format!("{base}, {}", STRENGTH[q.min(3) as usize]),
        }
    }
}

/// Un commento salvato
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    pub id: String,
    /// secondi dal 1970
    pub at: u64,
    pub session: String,
    pub session_type: String,
    pub track_id: i64,
    pub car_id: i64,
    pub track: String,
    pub car: String,
    #[serde(flatten)]
    pub said: Said,
    /// punto del giro della curva (0–1)
    pub pct: Option<f64>,
    /// giri completati quando l'ha detto
    pub lap: i32,
    pub track_temp: Option<f32>,
    pub fixed: Option<bool>,
    /// "scheda" | "box" | "voce"
    pub source: String,
    /// impronta del setup di quei giri (i valori sono in Store.setups)
    pub setup: String,
    pub sent: bool,
    pub deleted: bool,
}

/// Una curva della mappa: numero = posizione nell'elenco
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Corner {
    /// inizio, punto più lento e fine, in frazioni di giro
    pub s: f64,
    pub a: f64,
    pub e: f64,
}

/// Dove e con cosa si sta girando (resta anche dopo aver chiuso iRacing, per commentare a fine uscita)
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Ctx {
    pub session: String,
    pub session_type: String,
    pub track_id: i64,
    pub car_id: i64,
    pub track: String,
    pub car: String,
    pub fixed: Option<bool>,
    pub track_temp: Option<f32>,
    pub bias: Option<f32>,
    pub lap: i32,
    pub run_laps: i32,
    pub corners: Vec<Corner>,
    pub points: Vec<[f32; 2]>,
    /// setup montato adesso e setup con cui si è girato l'ultima volta
    pub setup_now: BTreeMap<String, String>,
    pub setup_run: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Store {
    notes: Vec<Note>,
    setups: BTreeMap<String, BTreeMap<String, String>>,
    ctx: Ctx,
    /// S3: prova in corso e prove fatte
    advice: Book,
    /// S5: setup di ogni pista e scheda dei valori
    start: partenza::Shelf,
    /// S6: setup condivisi e modifiche provate dal team
    team: Team,
    /// overlay «Da cambiare» nel garage
    #[serde(skip)]
    garage: Garage,
}

impl Store {
    fn add(&mut self, said: Said, source: &str, at: u64, id: String) -> Option<Note> {
        if !said.valid() || self.ctx.track_id == 0 {
            return None;
        }
        let mut said = said;
        if said.problem == "brake" {
            said.phase.clear(); // la fase è già nella frase
        }
        let c = &self.ctx;
        let setup = if c.setup_run.is_empty() { &c.setup_now } else { &c.setup_run };
        let hash = if setup.is_empty() { String::new() } else { print(setup) };
        let pct = (said.place == "corner").then(|| c.corners.get(said.corner as usize - 1).map(|z| z.a)).flatten();
        let n = Note {
            id,
            at,
            session: c.session.clone(),
            session_type: c.session_type.clone(),
            track_id: c.track_id,
            car_id: c.car_id,
            track: c.track.clone(),
            car: c.car.clone(),
            said,
            pct,
            lap: c.lap,
            track_temp: c.track_temp,
            fixed: c.fixed,
            source: source.into(),
            setup: hash.clone(),
            sent: false,
            deleted: false,
        };
        if !hash.is_empty() {
            let values = setup.clone();
            self.setups.entry(hash).or_insert(values);
        }
        self.notes.push(n.clone());
        self.prune();
        Some(n)
    }

    /// Si tolgono i più vecchi già sul sito; poi i setup che non servono più
    fn prune(&mut self) {
        while self.notes.len() > KEEP {
            let i = self.notes.iter().position(|n| n.sent).unwrap_or(0);
            self.notes.remove(i);
        }
        let used: std::collections::HashSet<&String> = self.notes.iter().map(|n| &n.setup).collect();
        self.setups.retain(|k, _| used.contains(k));
    }

    fn last_id(&self) -> Option<String> {
        self.notes.iter().rev().find(|n| !n.deleted && n.session == self.ctx.session).map(|n| n.id.clone())
    }
}

/// Impronta dei valori (FNV-1a a 64 bit: uguale a ogni avvio del programma)
pub fn print(v: &BTreeMap<String, String>) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in v.iter().flat_map(|(k, x)| k.bytes().chain([1]).chain(x.bytes()).chain([2])) {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Store) -> T) -> T {
    f(STORE.lock().unwrap().get_or_insert_with(Store::default))
}

fn save() {
    let Some(p) = FILE.lock().unwrap().clone() else { return };
    let text = with(|s| serde_json::to_string(s).unwrap_or_default());
    // prima un file a parte, poi si scambia: se il PC si spegne a metà i commenti non si perdono
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

pub fn init(app: &AppHandle) {
    let Ok(dir) = app.path().app_config_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("assetto.json");
    let old: Option<Store> = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok());
    let mut old = old.unwrap_or_default();
    old.start.tidy();
    *STORE.lock().unwrap() = Some(old);
    *FILE.lock().unwrap() = Some(p);
    std::thread::spawn({
        let app = app.clone();
        move || {
            if crate::ibt::dir().is_some_and(|d| scan(&d) > 0) {
                save();
                changed(&app);
            }
            // l'archivio delle uscite si apre subito dopo questo
            std::thread::sleep(Duration::from_secs(3));
            let runs = crate::diagnosi::not_f4();
            if with(|s| s.start.learn_runs(&runs)) {
                save();
                changed(&app);
            }
        }
    });
    // i commenti rimasti in coda si riprovano all'avvio e ogni 5 minuti
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        loop {
            send(&app);
            sync(&app);
            std::thread::sleep(Duration::from_secs(300));
        }
    });
}

/// S5 · I setup delle auto con la scheda nei file di telemetria nuovi: pista, valori, fisso o libero. Quanti ne ha trovati
fn scan(dir: &std::path::Path) -> usize {
    let seen = with(|s| consiglio::CARS.map(|c| (c, s.start.seen(c))));
    let from = seen.iter().map(|x| x.1).min().unwrap_or(0);
    let when = |p: &std::path::Path| std::fs::metadata(p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs());
    let mut v: Vec<(u64, PathBuf)> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ibt"))).filter_map(|p| Some((when(&p)?, p))).filter(|x| x.0 > from).collect();
    v.sort();
    let mut n = 0;
    for (at, p) in v {
        let hit = crate::ibt::head(&p).filter(|(_, y)| ["FrontMainplaneAngle", "FrontDivePlanes", "RearBeamWing", "InCarAdjustments", "HeavePerchOffset"].iter().any(|k| y.contains(k))).and_then(|(start, y)| {
            let y = irsdk::legacy_form(&y);
            let (track, car) = ids(&y);
            let fixed = irsdk::yaml_value(&y, "IsFixedSetup", None)?.trim() == "1";
            let name = irsdk::yaml_value(&y, "TrackDisplayName", None).unwrap_or_default();
            let new = seen.iter().any(|x| x.0 == car && at > x.1);
            new.then(|| with(|s| s.start.learn(car, track, name.trim(), fixed, start.max(0) as u64, &crate::laprec::setup_values(&y))))
        });
        n += (hit == Some(true)) as usize;
        with(|s| consiglio::CARS.iter().for_each(|c| s.start.saw(*c, at)));
    }
    n
}

// ——— Invio al sito ———

/// Manda i commenti nuovi e quelli tolti (un invio alla volta)
fn send(app: &AppHandle) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let Some(token) = crate::load_config(app).token else { return };
    if BUSY.swap(true, Ordering::SeqCst) {
        return; // chi sta mandando ricontrolla alla fine
    }
    tauri::async_runtime::spawn(async move {
        loop {
            let (notes, remove) = with(|s| {
                let notes: Vec<serde_json::Value> = s
                    .notes
                    .iter()
                    .filter(|n| !n.sent && !n.deleted)
                    .take(40)
                    .map(|n| {
                        let mut v = serde_json::to_value(n).unwrap_or_default();
                        // un setup comprato resta sul PC: parte solo il commento
                        let own = |v: &&BTreeMap<String, String>| !s.team.secret(n.track_id, v);
                        v["setup"] = serde_json::to_value(s.setups.get(&n.setup).filter(own)).unwrap_or_default();
                        v
                    })
                    .collect();
                let remove: Vec<String> = s.notes.iter().filter(|n| n.deleted).take(100).map(|n| n.id.clone()).collect();
                (notes, remove)
            });
            if notes.is_empty() && remove.is_empty() {
                break;
            }
            let ids: Vec<String> = notes.iter().filter_map(|n| n["id"].as_str().map(String::from)).collect();
            let res = crate::http()
                .post(format!("{}/api/pitwall/setup-notes", crate::SITE))
                .bearer_auth(token.clone())
                .timeout(Duration::from_secs(20))
                .json(&serde_json::json!({ "notes": notes, "remove": remove }))
                .send()
                .await;
            // sito non raggiungibile o non ancora aggiornato: restano in coda
            if !res.map(|r| r.status().is_success()).unwrap_or(false) {
                break;
            }
            with(|s| {
                for n in s.notes.iter_mut().filter(|n| ids.contains(&n.id)) {
                    n.sent = true;
                }
                s.notes.retain(|n| !remove.contains(&n.id));
            });
            save();
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

/// S6 · Setup condivisi e prove finite vanno al sito; poi si rilegge la memoria del team
fn sync(app: &AppHandle) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    /// ogni quanto si rilegge, in secondi
    const EVERY: u64 = 1800;
    let Some(token) = crate::load_config(app).token else { return };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let url = format!("{}/api/pitwall/setup-team", crate::SITE);
        let mut posted = false;
        loop {
            let ((share, gone), trials) = with(|s| (s.team.queue(), s.trials()));
            if share.is_empty() && gone.is_empty() && trials.is_empty() {
                break;
            }
            let body = serde_json::json!({ "share": share, "unshare": gone, "trials": trials });
            let res = crate::http().post(&url).bearer_auth(token.clone()).timeout(Duration::from_secs(20)).json(&body).send().await;
            // sito non raggiungibile o non ancora aggiornato: resta in coda
            if !res.map(|r| r.status().is_success()).unwrap_or(false) {
                break;
            }
            with(|s| {
                s.team.done(&share, &gone);
                s.advice.tries.iter_mut().filter(|t| trials.iter().any(|v| v["id"] == trial_id(t))).for_each(|t| t.sent = true);
            });
            posted = true;
            save();
        }
        // solo l'auto di adesso
        let car = with(|s| s.ctx.car_id);
        if partenza::knows(car) && (posted || with(|s| secs().saturating_sub(s.team.at(car)) > EVERY)) {
            let res = crate::http().get(&url).query(&[("car", car)]).bearer_auth(token).timeout(Duration::from_secs(20)).send().await;
            if let Some(r) = res.ok().filter(|r| r.status().is_success()) {
                if let Ok(c) = r.json::<condivisi::Cloud>().await {
                    with(|s| s.team.learn(car, c, secs()));
                    save();
                }
            }
        }
        BUSY.store(false, Ordering::SeqCst);
        let _ = app.emit("assetto-changed", ());
    });
}

fn trial_id(t: &consiglio::Try) -> String {
    format!("{:x}-{}", t.at, t.adj)
}

/// Setup comprato? Allora i suoi valori non escono dal PC
pub fn bought(track: i64, values: &BTreeMap<String, String>) -> bool {
    with(|s| s.team.secret(track, values))
}

fn changed(app: &AppHandle) {
    save();
    let _ = app.emit("assetto-changed", ());
    send(app);
}

fn add(app: &AppHandle, said: Said, source: &str) -> Option<Note> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let n = with(|s| s.add(said, source, now.as_secs(), format!("{:x}", now.as_nanos())))?;
    changed(app);
    Some(n)
}

fn remove(app: &AppHandle, id: &str) -> bool {
    // si tiene finché il sito non conferma di averlo tolto
    let hit = with(|s| s.notes.iter_mut().find(|n| n.id == id && !n.deleted).map(|n| n.deleted = true).is_some());
    if hit {
        changed(app);
    }
    hit
}

// ——— Dati da iRacing ———

/// Numeri iRacing di pista e auto del pilota
pub fn ids(yaml: &str) -> (i64, i64) {
    let idx = irsdk::yaml_value(yaml, "DriverCarIdx", None).unwrap_or_default();
    let num = |v: Option<String>| v.and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    (num(irsdk::yaml_value(yaml, "TrackID", None)), num(irsdk::driver_value(yaml, &idx, "CarID")))
}

/// Pista e auto della scheda
pub fn current() -> (i64, i64) {
    with(|s| (s.ctx.track_id, s.ctx.car_id))
}

/// Informazioni della sessione cambiate (anche a ogni modifica del setup)
pub fn on_info(yaml: &str, track: &str, car: &str) {
    let (track_id, car_id) = ids(yaml);
    let fixed = irsdk::yaml_value(yaml, "IsFixedSetup", None).map(|v| v.trim() == "1");
    let setup = crate::laprec::setup_values(yaml);
    with(|s| {
        let c = &mut s.ctx;
        if c.track_id != track_id || c.car_id != car_id {
            c.corners.clear();
            c.points.clear();
            c.setup_run.clear();
        }
        (c.track_id, c.car_id, c.fixed) = (track_id, car_id, fixed);
        c.track = track.to_string();
        c.car = car.to_string();
        if !setup.is_empty() {
            c.setup_now = setup;
        }
    });
}

/// Giro pulito più veloce: la forma della pista, dagli stessi punti usati per le curve
pub fn on_best_lap(data: &serde_json::Value) {
    let arr = |k: &str| -> Vec<f64> { data[k].as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default() };
    let pts = project(&arr("lat"), &arr("lon"));
    if !pts.is_empty() {
        with(|s| s.ctx.points = pts);
    }
}

/// Coordinate → punti in metri dal primo
fn project(lat: &[f64], lon: &[f64]) -> Vec<[f32; 2]> {
    if lat.len() != lon.len() || lat.len() < 50 {
        return vec![];
    }
    let k = lat[0].to_radians().cos();
    lat.iter().zip(lon).map(|(a, o)| [((o - lon[0]) * k * 111_320.0) as f32, ((a - lat[0]) * 110_540.0) as f32]).collect()
}

/// Curve del riferimento del Coach
fn plan_corners() -> Vec<Corner> {
    let Some(p) = crate::coach::current_plan() else { return vec![] };
    let last = (p.lap.n - 1) as f64;
    p.zones
        .iter()
        .map(|z| {
            let (s, e) = ((z.s * last) as usize, ((z.e * last) as usize).min(p.lap.n - 1));
            let a = (s..=e).min_by(|a, b| p.lap.spd[*a].total_cmp(&p.lap.spd[*b])).unwrap_or(s);
            Corner { s: z.s, a: a as f64 / last, e: z.e }
        })
        .collect()
}

#[derive(Default)]
pub struct Watch {
    session: String,
    /// giri completati all'uscita dai box
    run_from: Option<i32>,
    stopped: Option<Instant>,
    slow: Option<Instant>,
    was_pit: bool,
    shown: bool,
    sent_box: Option<Instant>,
    rec: crate::diagnosi::Recorder,
}

impl Watch {
    /// Una lettura (20 volte al secondo)
    pub fn tick(&mut self, app: &AppHandle, s: &mut irsdk::Irsdk, session_type: &str) {
        let on_track = s.get("IsOnTrack").map(|v| v.as_bool()).unwrap_or(false);
        let pit = s.get("OnPitRoad").map(|v| v.as_bool()).unwrap_or(false);
        let speed = s.get("Speed").map(|v| v.as_f64()).unwrap_or(0.0);
        let lap = s.get("LapCompleted").map(|v| v.as_i32()).unwrap_or(0).max(0);
        self.rec.tick(s, on_track);
        // due volte al secondo i dati lenti
        if self.slow.map(|t| t.elapsed() > Duration::from_millis(500)).unwrap_or(true) {
            self.slow = Some(Instant::now());
            let key = crate::coach::CUR_SESSION.lock().unwrap().clone();
            if key != self.session {
                self.session = key.clone();
                self.run_from = None;
                BOX.lock().unwrap().reset();
                with(|st| {
                    st.ctx.session = key;
                    st.ctx.run_laps = 0;
                    st.ctx.setup_run.clear();
                });
                save();
            }
            let temp = s.get("TrackTempCrew").or_else(|| s.get("TrackTemp")).map(|v| v.as_f64() as f32);
            let bias = s.get("dcBrakeBias").map(|v| v.as_f64() as f32).filter(|b| *b > 0.0);
            let corners = plan_corners();
            let moved = with(|st| {
                let c = &mut st.ctx;
                c.session_type = session_type.to_string();
                c.lap = lap;
                (c.track_temp, c.bias) = (temp, bias);
                if !corners.is_empty() {
                    c.corners = corners;
                }
                if on_track && !pit && c.setup_run != c.setup_now {
                    c.setup_run = c.setup_now.clone();
                    if let Some(fixed) = c.fixed {
                        st.start.learn(c.car_id, c.track_id, &c.track, fixed, secs(), &c.setup_run);
                    }
                }
                st.advice.read(st.ctx.car_id, st.ctx.track_id, &st.ctx.setup_now, st.ctx.bias)
            });
            if moved {
                save();
            }
            garage::LIVE.store(true, Ordering::SeqCst);
            garage_tick(app, on_track);
        }
        if on_track {
            if !pit && (self.was_pit || self.run_from.is_none() || self.run_from > Some(lap)) {
                self.run_from = Some(lap); // uscita dai box: comincia una nuova uscita
                BOX.lock().unwrap().reset();
            }
            if pit && !self.was_pit {
                save(); // rientro: i dati dell'uscita restano anche se il programma si chiude
            }
            self.was_pit = pit;
            let run = self.run_from.map(|f| lap - f).unwrap_or(0);
            with(|st| st.ctx.run_laps = run);
        }
        let still = on_track && pit && speed < 0.5;
        if !still {
            self.stopped = None;
        } else if self.stopped.is_none() {
            self.stopped = Some(Instant::now());
        }
        // in gara il riquadro non compare: durante una sosta si guarda altro
        let run = with(|st| st.ctx.run_laps);
        let show = self.stopped.map(|t| t.elapsed() > Duration::from_millis(1500)).unwrap_or(false) && run >= 1 && session_type != "Race";
        BOX_ON.store(show, Ordering::SeqCst);
        let again = show && self.sent_box.map(|t| t.elapsed() > Duration::from_secs(1)).unwrap_or(true);
        if show != self.shown || again {
            self.shown = show;
            self.sent_box = Some(Instant::now());
            emit_box(app);
        }
    }

    /// iRacing chiuso: il riquadro sparisce, i commenti si possono ancora dare dalla scheda
    pub fn closed(&mut self, app: &AppHandle) {
        if garage::LIVE.swap(false, Ordering::SeqCst) {
            with(|s| s.garage.close());
            garage_tick(app, false);
        }
        if !self.session.is_empty() {
            *self = Watch::default();
            crate::diagnosi::closed();
            BOX_ON.store(false, Ordering::SeqCst);
            emit_box(app);
            save();
        }
    }
}

// ——— Overlay «Da cambiare» nel garage ———

impl Store {
    /// Cosa manca, dalla scheda dei valori o dalla prova in corso
    fn to_change(&self) -> Left {
        let c = &self.ctx;
        match self.garage.mode {
            Mode::Off => Left::Gone,
            Mode::Sheet => garage::from_sheet(&self.start.json(&self.start_now())),
            Mode::Trial => self.advice.to_change(c.car_id, c.track_id, &c.setup_now, c.bias),
        }
    }
}

/// Aggiorna l'overlay; apre o chiude la finestra quando serve
fn garage_tick(app: &AppHandle, on_track: bool) {
    let v = with(|s| {
        let left = s.to_change();
        s.garage.step(left, (s.ctx.car_id, s.ctx.track_id), on_track, Instant::now())
    });
    let show = v["show"] == true;
    let was = garage::OPEN.swap(show, Ordering::SeqCst);
    if was != show {
        crate::overlay::sync(app);
        let _ = app.emit("assetto-changed", ());
    }
    if show || was {
        let _ = app.emit_filter("ov-garage", v, crate::overlay::is_overlay_target);
    }
}

/// "sheet" | "trial" apre l'overlay, "off" lo chiude, "next" salta la voce (async: apre finestre)
#[tauri::command]
pub async fn assetto_garage(app: AppHandle, key: String) {
    with(|s| {
        let car = (s.ctx.car_id, s.ctx.track_id);
        match key.as_str() {
            "sheet" => s.garage.open(Mode::Sheet, car),
            "trial" => s.garage.open(Mode::Trial, car),
            "next" => {
                let left = s.to_change();
                s.garage.skip(true, left);
            }
            _ => s.garage.close(),
        }
    });
    // in auto o fuori lo dice la lettura dopo: qui non si chiude niente da solo
    let show = with(|s| s.garage.mode != Mode::Off) && garage::LIVE.load(Ordering::SeqCst);
    if garage::OPEN.swap(show, Ordering::SeqCst) != show {
        crate::overlay::sync(&app);
    }
    if !show {
        let _ = app.emit_filter("ov-garage", serde_json::json!({ "show": false }), crate::overlay::is_overlay_target);
    }
}

// ——— Riquadro ai box «Com'è l'auto?» ———

static BOX_ON: AtomicBool = AtomicBool::new(false);
static BOX: Mutex<BoxQ> = Mutex::new(BoxQ::new());

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    What,
    When,
    Where,
    Which,
    Done,
}

struct BoxQ {
    step: Step,
    sel: usize,
    problem: usize,
    phase: Option<usize>,
    text: String,
}

impl BoxQ {
    const fn new() -> BoxQ {
        BoxQ { step: Step::What, sel: 0, problem: 0, phase: None, text: String::new() }
    }
    fn reset(&mut self) {
        *self = BoxQ::new();
    }
    fn options(&self, corners: usize) -> Vec<String> {
        match self.step {
            Step::What => PROBLEMS.iter().map(|p| p.1.to_string()).collect(),
            Step::When => PHASES.iter().map(|p| p.1.to_string()).collect(),
            Step::Where => ["Curve lente", "Curve veloci", "Dappertutto", "Solo una curva"].map(String::from).to_vec(),
            Step::Which => (1..=corners).map(|n| n.to_string()).collect(),
            Step::Done => vec!["Un altro commento".into()],
        }
    }
    fn shift(&mut self, d: i32, corners: usize) {
        let n = self.options(corners).len().max(1) as i32;
        self.sel = (self.sel as i32 + d).rem_euclid(n) as usize;
    }
    /// Conferma: va avanti; alla fine restituisce il commento
    fn confirm(&mut self, corners: usize) -> Option<Said> {
        let i = self.sel;
        self.sel = 0;
        let place = match self.step {
            Step::What => {
                self.problem = i.min(5);
                self.phase = None;
                self.step = if PROBLEMS[self.problem].0 == "brake" { Step::Where } else { Step::When };
                return None;
            }
            Step::When => {
                self.phase = Some(i.min(2));
                self.step = Step::Where;
                return None;
            }
            Step::Where if i == 3 && corners > 0 => {
                self.step = Step::Which;
                return None;
            }
            Step::Where => (["slow", "fast", "all", "one"][i.min(3)], 0),
            Step::Which => ("corner", i as i32 + 1),
            Step::Done => {
                self.reset();
                return None;
            }
        };
        let said = Said {
            problem: PROBLEMS[self.problem].0.into(),
            phase: self.phase.map(|p| PHASES[p].0.to_string()).unwrap_or_default(),
            place: place.0.into(),
            corner: place.1,
            strength: 0,
        };
        self.step = Step::Done;
        self.text = format!("Segnato: {}.", said.text());
        Some(said)
    }
    fn json(&self, corners: usize) -> serde_json::Value {
        let brake = self.step != Step::What && PROBLEMS[self.problem].0 == "brake";
        let (q, n) = match self.step {
            Step::What => ("Cosa fa?", "1 di 3"),
            Step::When => ("Quando?", "2 di 3"),
            Step::Where => ("Dove?", if brake { "2 di 2" } else { "3 di 3" }),
            Step::Which => ("Quale curva?", if brake { "2 di 2" } else { "3 di 3" }),
            Step::Done => (self.text.as_str(), "Fatto"),
        };
        serde_json::json!({ "q": q, "step": n, "opts": self.options(corners), "sel": self.sel, "many": self.step == Step::Which })
    }
}

fn emit_box(app: &AppHandle) {
    let corners = with(|s| s.ctx.corners.len());
    let mut v = BOX.lock().unwrap().json(corners);
    v["show"] = BOX_ON.load(Ordering::SeqCst).into();
    v["keys"] = ["ass_su", "ass_giu", "ass_ok"].map(crate::controls::bound).to_vec().into();
    let _ = app.emit_filter("ov-assetto", v, crate::overlay::is_overlay_target);
}

/// Tasti del volante: su, giù, conferma (solo con il riquadro sullo schermo)
pub fn key(app: &AppHandle, action: &str) {
    // nel garage su e giù scorrono le voci da cambiare
    if garage::is_open() {
        if action != "ass_ok" {
            with(|s| {
                let left = s.to_change();
                s.garage.skip(action == "ass_giu", left);
            });
        }
        return;
    }
    if !BOX_ON.load(Ordering::SeqCst) || !crate::overlay::is_open(app, "assetto") {
        return;
    }
    let corners = with(|s| s.ctx.corners.len());
    let done = {
        let mut b = BOX.lock().unwrap();
        match action {
            "ass_su" => b.shift(-1, corners),
            "ass_giu" => b.shift(1, corners),
            _ => {}
        }
        if action == "ass_ok" { b.confirm(corners) } else { None }
    };
    if let Some(said) = done {
        add(app, said, "box");
    }
    emit_box(app);
}

// ——— A voce ———

const NUMBERS: [&str; 20] = [
    "uno", "due", "tre", "quattro", "cinque", "sei", "sette", "otto", "nove", "dieci", "undici", "dodici", "tredici", "quattordici", "quindici", "sedici", "diciassette", "diciotto", "diciannove", "venti",
];
const ORDINALS: [&str; 10] = ["prima", "seconda", "terza", "quarta", "quinta", "sesta", "settima", "ottava", "nona", "decima"];

fn number(w: &str) -> Option<i32> {
    if let Some(i) = NUMBERS.iter().position(|n| *n == w) {
        return Some(i as i32 + 1);
    }
    // ventuno, ventidue, ventitré… trenta
    let units = |r: &str| NUMBERS[..9].iter().position(|n| *n == r.replace('é', "e")).map(|i| i as i32 + 1);
    match w {
        "ventuno" => Some(21),
        "ventotto" => Some(28),
        "trenta" => Some(30),
        _ => w.strip_prefix("venti").and_then(units).map(|u| 20 + u),
    }
}

/// Parole che il riconoscimento usa per i commenti (il modello conosce «sottosterzo», non «sottosterza»)
pub fn grammar() -> Vec<String> {
    let mut v: Vec<String> = [
        "sottosterzo", "sovrasterzo", "sotto sterza", "sovra sterza", "instabile in frenata", "poca trazione", "tocca il fondo", "salta sui cordoli", "in ingresso", "in entrata", "a centro curva", "in uscita",
        "dappertutto", "nelle curve lente", "nelle curve veloci", "poco", "abbastanza", "tanto", "molto",
    ]
    .map(String::from)
    .to_vec();
    v.extend(NUMBERS.iter().map(|n| format!("curva {n}")));
    v.extend(ORDINALS.iter().map(|n| format!("{n} curva")));
    v
}

/// La frase potrebbe essere un commento? (allora si rilegge l'audio con le parole dei commenti)
pub fn hint(text: &str) -> bool {
    // «sottosterza» detta in fretta diventa «sotto stessa», «sotto senza»…
    const SIGNS: [&str; 11] = ["sterz", "instabil", "trazion", "cordol", "fondo", "sotto s", "sovra", "sopra s", "dappertutto", "curve lente", "curve veloci"];
    let w: Vec<&str> = text.split_whitespace().collect();
    !question(text) && (SIGNS.iter().any(|x| text.contains(x)) || w.windows(2).any(|p| p[0] == "curva" && number(p[1]).is_some()))
}

fn question(text: &str) -> bool {
    ["dove", "perché", "quanto", "quando", "come", "cosa"].contains(&text.split_whitespace().next().unwrap_or(""))
}

/// «curva cinque sottosterzo in uscita tanto» → commento. Serve sempre cosa fa l'auto; senza il dove vale dappertutto
pub fn parse(text: &str) -> Option<Said> {
    if question(text) {
        return None;
    }
    let t = text.replace('\'', " ");
    let w: Vec<&str> = t.split_whitespace().collect();
    let has = |p: &str| t.contains(p);
    let problem = if has("sottosterz") || has("sotto sterz") {
        "under"
    } else if has("sovrasterz") || has("sovra sterz") || has("sopra sterz") {
        "over"
    } else if has("instabil") && has("frena") {
        "brake"
    } else if has("trazion") {
        "traction"
    } else if has("tocca") && (has("fondo") || has("terra")) {
        "bottom"
    } else if has("cordol") && (has("salt") || has("rimbalz")) {
        "kerb"
    } else {
        return None;
    };
    let corner = w.windows(2).find_map(|p| {
        if p[0] == "curva" {
            number(p[1])
        } else if p[1] == "curva" {
            ORDINALS.iter().position(|o| *o == p[0]).map(|i| i as i32 + 1)
        } else {
            None
        }
    });
    // «venti due» detto in due parole
    let corner = corner.map(|c| {
        let next = w.iter().position(|x| *x == "curva").and_then(|i| w.get(i + 2)).and_then(|x| number(x)).filter(|n| *n < 10);
        if c == 20 { c + next.unwrap_or(0) } else { c }
    });
    let phase = if problem == "brake" {
        ""
    } else if has("ingresso") || has("entrata") || has("inserimento") {
        "entry"
    } else if has("centro") || has("metà") || has("percorrenza") {
        "mid"
    } else if has("uscita") {
        "exit"
    } else {
        ""
    };
    let place = if corner.is_some() {
        "corner"
    } else if has("lente") {
        "slow"
    } else if has("veloci") {
        "fast"
    } else {
        "all"
    };
    let strength = if w.contains(&"poco") {
        1
    } else if w.contains(&"abbastanza") {
        2
    } else if w.contains(&"tanto") || w.contains(&"molto") {
        3
    } else {
        0
    };
    Some(Said { problem: problem.into(), phase: phase.into(), place: place.into(), corner: corner.unwrap_or(0), strength })
}

/// Commento detto al microfono: si salva e si ripete quello che si è capito
pub fn from_voice(app: &AppHandle, text: &str) {
    let answer = match parse(text) {
        Some(said) => match add(app, said, "voce") {
            Some(n) => format!("Segnato: {}.", n.said.text()),
            None => "Il commento lo segno quando sei in una sessione".into(),
        },
        None => "Non ho capito".into(),
    };
    crate::say_text(&answer);
}

pub fn undo(app: &AppHandle) {
    let ok = with(|s| s.last_id()).map(|id| remove(app, &id)).unwrap_or(false);
    crate::say_text(if ok { "Cancellato." } else { "Non c'è nessun commento da cancellare" });
}

// ——— Consiglio (S3) ———

fn secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Un problema da risolvere: nasce da un commento, o dai bloccaggi visti nella telemetria
struct Case {
    note: String,
    key: String,
    title: String,
    watch: String,
    said: Said,
    pct: Option<f64>,
    /// (colore, frase) della telemetria
    seen: (&'static str, String),
    /// perché non c'è un consiglio
    stop: Option<&'static str>,
    opts: Vec<Opt>,
}

impl Store {
    fn now(&self, at: u64) -> Now<'_> {
        let c = &self.ctx;
        let values = if c.setup_now.is_empty() { &c.setup_run } else { &c.setup_now };
        Now { car: c.car_id, track: c.track_id, values, bias: c.bias, fixed: c.fixed == Some(true), at }
    }

    /// Le strade, nell'ordine che viene dalle prove del team
    fn options(&self, key: &str, now: &Now) -> Vec<Opt> {
        let mut l = self.advice.options(key, now);
        self.team.order(now.car, key, &mut l);
        l
    }

    /// I problemi aperti di questa pista, quelli confermati dalla telemetria per primi
    fn cases(&self, at: u64) -> Vec<Case> {
        let now = self.now(at);
        if !consiglio::knows(now.car) {
            return vec![];
        }
        let mut out: Vec<Case> = vec![];
        for n in self.notes.iter().rev().filter(|n| !n.deleted && n.track_id == now.track && n.car_id == now.car && at.saturating_sub(n.at) < 6 * 3600) {
            let s = &n.said;
            let seen = crate::diagnosi::check(n.track_id, n.car_id, n.at, &n.setup, s, n.pct);
            let ends = |fast: bool| format!("{}_{}", s.problem, if fast { "fast" } else { "slow" });
            let (key, stop) = match s.problem.as_str() {
                "under" | "over" => match crate::diagnosi::fast(n.track_id, n.car_id, n.at, &n.setup, s, n.pct) {
                    Some(f) => (ends(f), None),
                    None => (ends(s.place == "fast"), Some("Per il consiglio serve la telemetria di quell'uscita, con almeno 3 giri puliti. Arriva quando esci dall'auto.")),
                },
                "bottom" if crate::diagnosi::rear_low(n.track_id, n.car_id, n.at, &n.setup) => ("bottom_rear".into(), None),
                k => (k.to_string(), None),
            };
            // vale il commento più recente, se non è già risolto
            if out.iter().any(|c| c.key == key) || self.advice.solved_after(&key, now.car, now.track, n.at as i64) {
                continue;
            }
            let stop = stop.or(match (&seen, s.problem.as_str()) {
                (_, "kerb") => None,
                // Super Formula Lights davanti: la telemetria non può dirlo, vale il pilota
                (Some(("na", _)), "bottom") if now.car == consiglio::SFL => None,
                (None, _) => Some("Per il consiglio serve la telemetria di quell'uscita, con almeno 3 giri puliti. Arriva quando esci dall'auto."),
                (Some(("no", _)), _) => Some("Per ora non cambiare niente. La telemetria non conferma: può essere la guida. Fai altri 5 giri e ne riparliamo."),
                (Some(("na", _)), _) => Some("Per ora non cambiare niente. In questa uscita la telemetria non basta per controllare."),
                _ => None,
            });
            let phase = words(&PHASES, &s.phase);
            let watch = capital(&if phase.is_empty() { s.place_words() } else { format!("{}, {phase}", s.place_words()) });
            let opts = if stop.is_some() { vec![] } else { self.options(&key, &now) };
            out.push(Case { note: n.id.clone(), key, title: capital(&s.text()), watch, said: s.clone(), pct: n.pct, seen: seen.unwrap_or(("na", "non ancora arrivata".into())), stop, opts });
        }
        if let Some((run, z, x)) = crate::diagnosi::locks(now.track, now.car, at) {
            if !self.advice.solved_after("lock", now.car, now.track, run) {
                let opts = self.options("lock", &now);
                out.push(Case { note: String::new(), key: "lock".into(), title: format!("{}: blocca le anteriori", capital(&z)), watch: format!("Frenata di {z}"), said: Said { problem: "lock".into(), place: "all".into(), ..Default::default() }, pct: None, seen: ("yes", format!("si vede, nel {:.0}% dei giri", (x * 100.0).min(100.0))), stop: None, opts });
            }
        }
        out.sort_by_key(|c| (c.stop.is_some(), c.opts.is_empty(), c.seen.0 != "yes"));
        out
    }

    fn advice_json(&self) -> serde_json::Value {
        let at = secs();
        let c = &self.ctx;
        let fixed = c.fixed == Some(true);
        let cases: Vec<serde_json::Value> = self
            .cases(at)
            .into_iter()
            .map(|x| {
                let msg = x.stop.or_else(|| x.opts.is_empty().then_some(if fixed { FIXED } else { NONE }));
                serde_json::json!({ "key": x.key, "title": x.title, "watch": x.watch, "seen": x.seen, "msg": msg, "opts": x.opts })
            })
            .collect();
        serde_json::json!({
            "car": consiglio::knows(c.car_id),
            "cases": cases,
            "trial": self.advice.running(c.car_id, c.track_id).map(|t| {
                let mut v = t.json(fixed);
                v["cmp"] = serde_json::to_value(self.cmp()).unwrap_or_default();
                v
            }),
            "log": self.advice.history(c.car_id, c.track_id, at),
        })
    }

    /// S4 · giri prima e dopo la modifica in prova. Prima il parere del pilota, poi i dati: così non lo influenzano
    fn cmp(&self) -> Option<crate::confronto::Cmp> {
        let t = self.advice.running(self.ctx.car_id, self.ctx.track_id).filter(|t| !t.back && t.at > 0 && !t.feel.is_empty())?;
        let (mut a, mut b) = (vec![], vec![]);
        for d in crate::diagnosi::since(t.track, t.car, t.at as i64 - 6 * 3600) {
            match t.side(&d) {
                Some(true) => b.push(d),
                Some(false) => a.push(d),
                None => {}
            }
        }
        crate::confronto::compare(&a, &b, &t.said, t.pct, &t.feel)
    }

    fn decide(&mut self, keep: bool) -> Option<consiglio::Trial> {
        let v = self.cmp().map(|c| c.kind).unwrap_or("");
        let run = self.advice.running(self.ctx.car_id, self.ctx.track_id);
        let secret = run.is_some_and(|t| self.team.secret(self.ctx.track_id, t.before()));
        let t = self.advice.decide(keep, v, self.ctx.car_id, self.ctx.track_id, secs());
        if let (Some(_), true, Some(l)) = (&t, secret, self.advice.tries.last_mut()) {
            l.sent = true; // prova fatta su un setup comprato: resta sul PC
        }
        if let Some(t) = t.as_ref().filter(|_| keep) {
            self.start.keep(t.car, t.track, &t.adj, t.to); // la scheda dei valori segue
        }
        t
    }

    /// S5 · per la scheda dei valori
    fn start_now(&self) -> partenza::Now<'_> {
        let c = &self.ctx;
        let trying = self.advice.running(c.car_id, c.track_id).filter(|t| t.set && !t.back).map(|t| t.adj.as_str());
        partenza::Now { car: c.car_id, track: c.track_id, name: &c.track, values: &c.setup_now, at: secs(), per_lap: crate::diagnosi::per_lap(c.track_id, c.car_id), trying }
    }

    /// Setup di partenza: solo le auto con la scheda, e solo dove il setup si può cambiare. true = scheda nuova, da salvare
    fn start_json(&mut self) -> (serde_json::Value, bool) {
        if !partenza::knows(self.ctx.car_id) || self.ctx.fixed != Some(false) {
            return (serde_json::Value::Null, false);
        }
        let new = self.start.ensure(self.ctx.car_id, self.ctx.track_id, secs(), &self.advice.tries);
        let now = self.start_now();
        let mut j = self.start.json(&now);
        let mates = self.team.mates(now.car, now.track);
        j["mates"] = mates.iter().map(|m| serde_json::json!([m.id, m.name])).collect();
        // in evidenza uno solo: il più recente che il pilota non ha già visto
        j["mate"] = mates.iter().filter(|m| !self.team.skipped(m)).find_map(|m| self.start.versus(m, &now).map(|v| serde_json::json!({ "id": m.id, "name": m.name, "laps": m.laps, "temp": m.temp, "wet": m.wet, "kept": m.kept, "at": m.at, "rows": v["rows"], "same": v["same"] }))).unwrap_or_default();
        (j, new)
    }

    /// S6 · il setup con cui ha girato, se si può condividere: auto con la scheda, setup libero, non uno fisso di iRacing
    fn shareable(&self) -> Option<condivisi::Run<'_>> {
        let c = &self.ctx;
        let car = c.car_id;
        if c.fixed != Some(false) || c.track_id == 0 {
            return None;
        }
        let sheet = partenza::sheet_of(car, &c.setup_run).filter(|s| !self.start.stock(car, s))?;
        let runs: Vec<_> = crate::diagnosi::since(c.track_id, car, 0).into_iter().filter(|d| partenza::sheet_of(car, &d.values).is_some_and(|s| partenza::same_of(car, &s, &sheet))).collect();
        // giri dalla telemetria o contati dal vivo: sono gli stessi, vale il numero più alto
        let laps: usize = runs.iter().map(|d| d.laps).sum();
        let temp = if laps > 0 { Some(runs.iter().map(|d| d.temp * d.laps as f32).sum::<f32>() / laps as f32) } else { c.track_temp };
        Some(condivisi::Run { car, track: c.track_id, name: &c.track, laps: (laps as u32).max(self.start.laps(car, c.track_id, &sheet)), temp, wet: runs.iter().any(|d| d.wet), changes: condivisi::changes(&self.advice.tries, car, c.track_id, &sheet), sheet })
    }

    /// Prove finite da mandare: solo quelle con un esito del confronto («non si può dire» non conta)
    fn trials(&self) -> Vec<serde_json::Value> {
        let name = |t: &consiglio::Try| if t.track == self.ctx.track_id { self.ctx.track.clone() } else { String::new() };
        let l = self.advice.tries.iter().filter(|t| !t.sent && partenza::knows(t.car) && matches!(t.verdict.as_str(), "yes" | "no" | "mix") && t.from != t.to);
        l.take(40).map(|t| serde_json::json!({ "id": trial_id(t), "at": t.at, "trackId": t.track, "carId": t.car, "track": name(t), "problem": t.problem, "adj": t.adj, "from": t.from, "to": t.to, "verdict": t.verdict })).collect()
    }

    fn try_it(&mut self, key: &str, id: &str, limit: bool) -> Option<consiglio::Trial> {
        let at = secs();
        let x = self.cases(at).into_iter().find(|c| c.key == key)?;
        let o = x.opts.iter().find(|o| o.id == id)?;
        let mut book = std::mem::take(&mut self.advice);
        let now = self.now(at);
        if limit {
            book.limit(o, &now, key, &x.note);
        } else {
            book.start(o, &now, key, &x.note, &x.title, &x.watch, &x.said, x.pct);
        }
        self.advice = book;
        self.advice.trial.clone()
    }
}

const NONE: &str = "Per questo problema non ho altre strade. Meglio guardare la guida con il Coach.";
const FIXED: &str = "Con il setup fisso qui non puoi cambiare niente. Meglio guardare la guida con il Coach.";

/// Giro pulito finito: conta per la modifica in prova
pub fn on_clean_lap() {
    with(|s| {
        let (car, track, v) = (s.ctx.car_id, s.ctx.track_id, std::mem::take(&mut s.ctx.setup_run));
        if s.ctx.fixed == Some(false) {
            s.start.lap(car, track, &v);
        }
        s.ctx.setup_run = v;
    });
    if with(|s| s.advice.lap(s.ctx.car_id, s.ctx.track_id)) {
        save();
    }
}

/// A voce o dal volante: cosa cambio, perché, com'è andata
pub fn advise(action: &str) {
    let text = with(|s| {
        let (car, track) = (s.ctx.car_id, s.ctx.track_id);
        let run = s.advice.running(car, track).cloned();
        let not = match &run {
            Some(t) if t.back => format!("{}.", t.say()),
            Some(t) if t.set => "Prima fai almeno un giro pulito.".into(),
            Some(_) => "Il cambio non l'ho ancora visto nel setup.".into(),
            None => "Non c'è nessuna modifica in prova.".to_string(),
        };
        let judge = |s: &mut Store, r: &str| {
            if !s.advice.feel(r, car, track) {
                return not.clone();
            }
            s.cmp().map(|c| c.say()).unwrap_or_else(|| "Segnato. Esci dall'auto e confronto i giri. Se hai già deciso, dimmi la tengo o torno a prima.".into())
        };
        match action {
            "ass_meglio" => judge(s, "yes"),
            "ass_uguale" => judge(s, "eq"),
            "ass_peggio" => judge(s, "no"),
            "ass_confronto" => match &run {
                Some(t) if t.set && !t.back && t.feel.is_empty() => "Prima dimmi tu: meglio, uguale o peggio?".into(),
                Some(t) if t.set && !t.back => s.cmp().map(|c| c.say()).unwrap_or_else(|| "Mi manca la telemetria. Arriva quando esci dall'auto.".into()),
                _ => not,
            },
            "ass_tengo" => match s.decide(true) {
                Some(_) => "Bene, teniamola. Se vuoi passiamo al prossimo problema.".into(),
                None => not,
            },
            "ass_torno" => match s.decide(false) {
                Some(_) => s.advice.running(car, track).map(|t| format!("{}. Poi chiedimi cosa cambiare.", t.say().replacen("Prima rimetti", "Allora rimetti", 1))).unwrap_or_default(),
                None => not,
            },
            "ass_perche" => match &run {
                Some(t) if !t.back => t.reason(),
                _ => "Prima chiedimi cosa cambiare.".into(),
            },
            _ => {
                if let Some(t) = &run {
                    return if t.back || !t.set { format!("{}.", t.say()) } else { format!("Stai provando {}. Dimmi se va meglio, uguale o peggio.", t.say().to_lowercase()) };
                }
                if !consiglio::knows(car) {
                    return "Per ora il consiglio c'è solo per la Formula 4, la Ligier, la Super Formula Lights, otto GT3 e tre GTP. L'elenco è nella Guida.".into();
                }
                let first = s.cases(secs()).into_iter().next();
                match first {
                    None => "Prima dimmi cosa fa l'auto.".into(),
                    Some(c) => match (c.stop, c.opts.first()) {
                        (None, Some(o)) => {
                            let say = o.say.clone();
                            s.try_it(&c.key, o.id, false);
                            format!("{say}. Solo quella, poi fai cinque giri.")
                        }
                        (Some(m), _) => m.into(),
                        _ => if s.ctx.fixed == Some(true) { FIXED.into() } else { NONE.into() },
                    },
                }
            }
        }
    });
    save();
    crate::say_text(&text);
}

/// S5 · tasti della scheda dei valori
#[tauri::command]
pub fn assetto_start(key: String, value: String) {
    with(|s| {
        let mut shelf = std::mem::take(&mut s.start);
        shelf.set(&key, &value, &s.start_now());
        s.start = shelf;
        s.garage.again();
    });
    save();
}

/// S6 · "share" | "bought" | "mine" | "remove" | "free" per il proprio setup, "from" | "skip" (con l'id) per quello di un compagno
#[tauri::command]
pub fn assetto_team(app: AppHandle, key: String, value: String) {
    with(|s| {
        let mut team = std::mem::take(&mut s.team);
        match key.as_str() {
            "skip" => team.skip(&value),
            "from" => {
                if let Some(m) = team.mate(&value) {
                    let mut shelf = std::mem::take(&mut s.start);
                    shelf.from_mate(m, &s.start_now());
                    s.start = shelf;
                    s.garage.again();
                }
            }
            k => {
                if let Some(r) = s.shareable() {
                    team.set(k, &r, secs());
                }
            }
        }
        s.team = team;
    });
    save();
    sync(&app);
}

#[tauri::command]
pub fn assetto_try(problem: String, id: String, limit: bool) {
    with(|s| {
        // una prova alla volta
        if s.advice.running(s.ctx.car_id, s.ctx.track_id).is_none() {
            s.try_it(&problem, &id, limit);
        }
    });
    save();
}

/// "yes" | "eq" | "no" com'è andata · "more" altri giri · "keep" la tiene · "back" torna a prima · "stop" lascia stare (o valore già rimesso)
#[tauri::command]
pub fn assetto_answer(app: AppHandle, result: String) {
    with(|s| {
        match result.as_str() {
            "stop" => {
                s.advice.trial = None;
                if s.garage.mode == Mode::Trial {
                    s.garage.close();
                }
            }
            "keep" | "back" => drop(s.decide(result == "keep")),
            r => drop(s.advice.feel(if r == "more" { "" } else { r }, s.ctx.car_id, s.ctx.track_id)),
        }
    });
    save();
    sync(&app);
}

// ——— Scheda «Assetto» ———

/// Le voci del setup che si guardano per prime: (nome, valore)
fn summary(v: &BTreeMap<String, String>) -> Vec<(&'static str, String)> {
    let clean = |x: &str| x.replace("Â°", "°").replace(" deg", "°").replace("clicks", "clic").replace('.', ",");
    let find = |last: &[&str], path: &str| {
        v.iter().find(|(k, _)| k.contains(path) && last.contains(&k.rsplit(" > ").next().unwrap_or(""))).map(|(_, x)| clean(x))
    };
    const ARB: &[&str] = &["ArbBlade", "ArbBlades", "ArbSetting", "AntiRollBar"];
    let mut out = vec![];
    let mut put = |n, x: Option<String>| {
        if let Some(x) = x {
            out.push((n, x));
        }
    };
    put("ala anteriore", find(&["FrontMainplaneAngle", "FrontWingAngle", "FrontWingSetting", "FrontFlapAngle"], ""));
    put("ala posteriore", find(&["RearWingAngle", "RearWingSetting", "WingSetting", "WingAngle"], ""));
    put("barra anteriore", find(ARB, "> Front >"));
    put("barra posteriore", find(ARB, "> Rear >"));
    put("molle anteriori", find(&["SpringRate"], "LeftFront"));
    put("molle posteriori", find(&["SpringRate"], "LeftRear"));
    put("freni", find(&["BrakePressureBias", "BrakeBias"], ""));
    out
}

#[tauri::command]
pub fn assetto_state(app: AppHandle) -> serde_json::Value {
    let on = crate::overlay::item_on("assetto");
    let paired = crate::load_config(&app).token.is_some();
    let (start, new) = with(|s| s.start_json());
    if new {
        save();
    }
    with(|s| {
        let c = &s.ctx;
        let setup = if c.setup_run.is_empty() { &c.setup_now } else { &c.setup_run };
        let notes: Vec<serde_json::Value> = s
            .notes
            .iter()
            .rev()
            .filter(|n| !n.deleted && n.session == c.session)
            .map(|n| {
                let seen = crate::diagnosi::check(n.track_id, n.car_id, n.at, &n.setup, &n.said, n.pct);
                serde_json::json!({ "id": n.id, "said": n.said, "pct": n.pct, "lap": n.lap, "sent": n.sent, "seen": seen })
            })
            .collect();
        serde_json::json!({
            "session": c.session, "track": c.track, "car": c.car, "runLaps": c.run_laps, "temp": c.track_temp, "fixed": c.fixed, "bias": c.bias,
            "corners": c.corners, "points": c.points, "notes": notes, "setup": summary(setup), "box": on, "paired": paired, "diag": crate::diagnosi::state(c.track_id, c.car_id), "advice": s.advice_json(), "start": start,
            "share": s.shareable().map(|r| s.team.json(&r)),
            "keys": (["ass_su", "ass_giu", "ass_ok"].map(crate::controls::bound)),
            "live": garage::LIVE.load(Ordering::SeqCst), "garage": match s.garage.mode { Mode::Off => "", Mode::Sheet => "sheet", Mode::Trial => "trial" },
        })
    })
}

#[tauri::command]
pub fn assetto_add(app: AppHandle, said: Said) -> Result<(), String> {
    add(&app, said, "scheda").map(|_| ()).ok_or_else(|| "Il commento si salva dopo essere entrati in una sessione di iRacing.".into())
}

#[tauri::command]
pub fn assetto_remove(app: AppHandle, id: String) {
    remove(&app, &id);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(problem: &str, phase: &str, place: &str, corner: i32, strength: u8) -> Said {
        Said { problem: problem.into(), phase: phase.into(), place: place.into(), corner, strength }
    }

    #[test]
    fn frasi_a_voce() {
        for (t, want, back) in [
            ("curva cinque sottosterzo in uscita", said("under", "exit", "corner", 5, 0), "curva 5, sottosterza in uscita"),
            ("sovrasterzo dappertutto tanto", said("over", "", "all", 0, 3), "sovrasterza dappertutto, tanto"),
            ("sotto sterza a centro curva nelle curve lente", said("under", "mid", "slow", 0, 0), "sottosterza a centro curva nelle curve lente"),
            ("prima curva instabile in frenata poco", said("brake", "", "corner", 1, 1), "curva 1, instabile in frenata, poco"),
            ("curva venti due tocca il fondo", said("bottom", "", "corner", 22, 0), "curva 22, tocca il fondo"),
            ("curva ventitré poca trazione in uscita", said("traction", "exit", "corner", 23, 0), "curva 23, poca trazione in uscita"),
            ("salta sui cordoli", said("kerb", "", "all", 0, 0), "salta sui cordoli dappertutto"),
        ] {
            let got = parse(t).unwrap_or_else(|| panic!("{t}"));
            assert_eq!(got, want, "{t}");
            assert!(got.valid());
            assert_eq!(got.text(), back);
        }
        for t in ["dove sottosterzo", "quanta benzina ho", "curva cinque", "tocca a me", "come vado in uscita"] {
            assert_eq!(parse(t), None, "{t}");
        }
    }

    #[test]
    fn riquadro_ai_box() {
        let mut b = BoxQ::new();
        assert_eq!(b.options(9).len(), 6);
        b.shift(-1, 9);
        assert_eq!(b.sel, 5);
        b.shift(1, 9);
        assert!(b.confirm(9).is_none()); // sottosterza
        b.shift(2, 9);
        assert!(b.confirm(9).is_none()); // in uscita
        b.shift(3, 9);
        assert!(b.confirm(9).is_none()); // solo una curva → quale
        assert_eq!((b.step, b.options(9).len()), (Step::Which, 9));
        b.shift(4, 9);
        assert_eq!(b.confirm(9), Some(said("under", "exit", "corner", 5, 0)));
        assert_eq!(b.text, "Segnato: curva 5, sottosterza in uscita.");
        assert!(b.confirm(9).is_none()); // un altro commento
        // in frenata non si chiede quando; senza curve conosciute non si chiede quale
        b.shift(2, 0);
        b.confirm(0);
        assert_eq!(b.step, Step::Where);
        b.shift(3, 0);
        assert_eq!(b.confirm(0), Some(said("brake", "", "one", 0, 0)));
    }

    /// S3 · dal commento al consiglio: telemetria che manca, che conferma, che smentisce; poi la prova e il problema risolto
    #[test]
    fn dal_commento_al_consiglio() {
        use crate::diagnosi::{put, Diag, Zone};
        let at = secs();
        let mut s = Store::default();
        s.ctx.session = "sub-1".into();
        (s.ctx.track_id, s.ctx.car_id) = (987_654, consiglio::F4);
        s.ctx.setup_run = [("Chassis > Front > ArbBlade", "5"), ("Chassis > Rear > ArbBlade", "3"), ("TiresAero > Aero > FrontMainplaneAngle", "2 deg"), ("Chassis > Front > BrakePressureBias", "57.2%")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        s.ctx.setup_now = s.ctx.setup_run.clone();
        assert!(s.cases(at).is_empty());
        let n = s.add(said("under", "mid", "corner", 1, 2), "scheda", at - 60, "a".into()).unwrap();
        // la telemetria non è ancora arrivata
        assert!(s.cases(at)[0].stop.is_some());
        let z = |n: usize, spd: f64, u: f64, l: f64| Zone { n, s: n as f64 * 0.1, e: n as f64 * 0.1 + 0.05, apex: n as f64 * 0.1 + 0.02, min_spd: spd, under: [0.0, u, 0.0], lock_f: l, ..Default::default() };
        put(Diag { at: at as i64 - 600, file: "prova-s3".into(), track_id: 987_654, car_id: consiglio::F4, laps: 8, balance: true, setup: n.setup.clone(), zones: vec![z(1, 70.0, 0.7, 0.0), z(2, 90.0, 0.0, 0.6), z(3, 180.0, 0.0, 0.0), z(4, 200.0, 0.8, 0.0)], ..Default::default() });
        s.add(said("under", "mid", "corner", 4, 2), "scheda", at - 50, "b".into());
        s.add(said("over", "", "corner", 3, 2), "scheda", at - 40, "c".into());
        let c = s.cases(at);
        let list: Vec<(&str, bool, Vec<&str>)> = c.iter().map(|c| (c.key.as_str(), c.stop.is_some(), c.opts.iter().map(|o| o.id).collect())).collect();
        assert_eq!(list, [("under_fast", false, vec!["fw"]), ("under_slow", false, vec!["farb", "rarb"]), ("lock", false, vec!["bias"]), ("over_fast", true, vec![])]);
        assert_eq!((c[1].title.as_str(), c[1].watch.as_str()), ("Curva 1, sottosterza a centro curva, abbastanza", "Curva 1, a centro curva"));
        assert_eq!(c[2].title, "Curva 2: blocca le anteriori");
        // la prova, fino a «meglio»
        assert!(s.try_it("under_slow", "farb", false).is_some());
        s.ctx.setup_now.insert("Chassis > Front > ArbBlade".into(), "4".into());
        let (car, track) = (s.ctx.car_id, s.ctx.track_id);
        assert!(s.advice.read(car, track, &s.ctx.setup_now, None) && s.advice.lap(car, track));
        assert_eq!(s.advice_json()["trial"]["laps"], 1);
        assert!(s.advice_json()["trial"]["cmp"].is_null()); // prima il parere, poi i dati
        assert!(s.advice.feel("yes", car, track) && s.cmp().is_none()); // l'uscita nuova non c'è ancora
        let lap = |ms: u16| (0..60).map(|k| if k == 7 { ms } else { 1500 }).collect::<Vec<u16>>();
        let mk = |file: &str, at: i64, v: &BTreeMap<String, String>, u: f64, ms: u16| Diag { at, file: file.into(), track_id: 987_654, car_id: consiglio::F4, laps: 8, balance: true, setup: print(v), values: v.clone(), zones: vec![z(1, 70.0, u, 0.0), z(2, 90.0, 0.0, 0.6), z(3, 180.0, 0.0, 0.0), z(4, 200.0, 0.8, 0.0)], splits: vec![lap(ms), lap(ms + 20), lap(ms - 20), lap(ms), lap(ms + 10), lap(ms)], ..Default::default() };
        put(mk("prova-s3", at as i64 - 600, &s.ctx.setup_run, 0.7, 1700));
        put(mk("prova-s4", at as i64 + 60, &s.ctx.setup_now, 0.1, 1500));
        // un'uscita con un altro setup non entra nel confronto
        let mut other = s.ctx.setup_run.clone();
        other.insert("Chassis > Rear > ArbBlade".into(), "1".into());
        put(mk("prova-altro", at as i64 + 30, &other, 0.0, 1500));
        let c = s.cmp().unwrap();
        assert_eq!((c.kind, c.a.laps, c.b.laps), ("yes", 8, 8));
        assert!(s.decide(true).is_some() && s.advice.tries.last().is_some_and(|t| t.verdict == "yes" && t.feel == "yes"));
        // S6: la prova va al team una volta sola; senza esito del confronto non parte
        let l = s.trials();
        assert_eq!((l.len(), &l[0]["adj"], &l[0]["problem"], &l[0]["verdict"], l[0]["to"].as_f64()), (1, &serde_json::json!("farb"), &serde_json::json!("under_slow"), &serde_json::json!("yes"), Some(4.0)));
        s.advice.tries[0].verdict = "unk".into();
        assert!(s.trials().is_empty());
        s.advice.tries[0].verdict = "yes".into();
        s.advice.tries[0].sent = true;
        assert!(s.trials().is_empty());
        // setup che la scheda non sa leggere per intero, o fisso: niente da condividere
        assert!(s.shareable().is_none());
        assert!(s.cases(at).iter().all(|c| c.key != "under_slow"));
        // setup fisso: restano i freni
        s.ctx.fixed = Some(true);
        assert_eq!(s.cases(at).iter().filter(|c| !c.opts.is_empty()).map(|c| c.key.as_str()).collect::<Vec<_>>(), ["lock"]);
        // altra auto: niente
        s.ctx.car_id = 1;
        assert!(s.cases(at).is_empty() && s.advice_json()["car"] == false);
        // archivio di prima, senza le prove
        assert!(serde_json::from_str::<Store>(r#"{"notes":[],"ctx":{"trackId":3}}"#).unwrap().advice.trial.is_none());
    }

    /// Ligier JS P320: il consiglio c'è, e la prova finita va al team
    #[test]
    fn consiglio_ligier() {
        use crate::diagnosi::{put, Diag, Zone};
        let at = secs();
        let mut s = Store::default();
        s.ctx.session = "sub-2".into();
        (s.ctx.track_id, s.ctx.car_id, s.ctx.fixed) = (987_656, consiglio::LIGIER, Some(false));
        s.ctx.setup_run = [("Chassis > Front > ArbSetting", "Medium"), ("Chassis > Front > ArbSize", "14.5 mm"), ("Chassis > BrakesInCarMisc > BrakePressureBias", "59.0%")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        s.ctx.setup_now = s.ctx.setup_run.clone();
        s.team.learn(consiglio::F4, condivisi::Cloud::default(), at); // il sito ha già risposto, ma per la F4
        let n = s.add(said("under", "mid", "corner", 1, 2), "scheda", at - 60, "l".into()).unwrap();
        put(Diag { at: at as i64 - 600, file: "prova-ligier".into(), track_id: 987_656, car_id: consiglio::LIGIER, laps: 8, balance: true, setup: n.setup.clone(), zones: vec![Zone { n: 1, s: 0.1, e: 0.15, apex: 0.12, min_spd: 70.0, under: [0.0, 0.7, 0.0], ..Default::default() }], ..Default::default() });
        let c = s.cases(at);
        assert_eq!((c[0].key.as_str(), c[0].stop), ("under_slow", None));
        assert_eq!(c[0].opts.iter().map(|o| o.id).collect::<Vec<_>>(), ["farb", "farbsize"]);
        assert!(c[0].opts.iter().all(|o| o.team.is_none()));
        let j = s.advice_json();
        assert_eq!((&j["car"], &j["cases"][0]["opts"][1]["to"]), (&serde_json::json!(true), &serde_json::json!("il valore subito sotto")));
        assert!(s.try_it("under_slow", "farbsize", false).is_some());
        s.ctx.setup_now.insert("Chassis > Front > ArbSize".into(), "13.0 mm".into());
        let (car, track) = (s.ctx.car_id, s.ctx.track_id);
        assert!(s.advice.read(car, track, &s.ctx.setup_now, None) && s.advice.lap(car, track) && s.advice.feel("yes", car, track));
        assert_eq!(s.advice_json()["trial"]["to"], "13,0 mm");
        assert!(s.decide(true).is_some());
        s.advice.tries[0].verdict = "yes".into();
        let l = s.trials();
        assert_eq!((l.len(), &l[0]["carId"], &l[0]["adj"]), (1, &serde_json::json!(consiglio::LIGIER), &serde_json::json!("farbsize")));
        assert!(s.shareable().is_none()); // setup non completo
    }

    /// Prova con uscite vere: IBT_DIR, otto uscite di IBT_CAR, di solito la F4 (solo lettura)
    #[test]
    #[ignore]
    fn consiglio_con_dati_veri() {
        let mut fs: Vec<_> = std::fs::read_dir(std::env::var("IBT_DIR").unwrap()).unwrap().flatten().map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with(&std::env::var("IBT_CAR").unwrap_or("formulair04".into()))).filter(|p| (25_000_000..60_000_000).contains(&std::fs::metadata(p).unwrap().len())).collect();
        fs.sort();
        let step = (fs.len() / 8).max(1);
        std::thread::scope(|sc| {
            for p in fs.iter().step_by(step).take(8) {
                sc.spawn(move || {
                    let Some(d) = crate::diagnosi::read_test(p) else { return };
                    let b = Book::default();
                    let now = Now { car: d.car_id, track: d.track_id, values: &d.values, bias: None, fixed: false, at: 0 };
                    let mut out = format!("auto {} giri {}", d.car_id, d.laps);
                    for k in ["under_slow", "under_fast", "over_slow", "over_fast", "brake", "lock", "traction", "bottom", "kerb"] {
                        out += &format!("\n   {k}: {}", b.options(k, &now).iter().map(|o| format!("{} {}→{}", o.id, o.from, o.to)).collect::<Vec<_>>().join(" · "));
                    }
                    for x in ["under", "over", "traction", "brake"] {
                        out += &format!("\n   {x}: {:?}", d.verdict(&said(x, "", "all", 0, 0), None));
                    }
                    println!("{out}");
                });
            }
        });
    }

    /// S6 · dai giri puliti alla domanda, e da «è comprato» a niente che esce dal PC
    #[test]
    fn da_condividere() {
        let mut s = Store::default();
        (s.ctx.track_id, s.ctx.car_id, s.ctx.fixed, s.ctx.track) = (987_655, consiglio::F4, Some(false), "Suzuka".into());
        s.ctx.setup_run = partenza::tests::raw(2, 8, false);
        s.start.learn(consiglio::F4, 987_655, "Suzuka", false, 1_800_000_000, &s.ctx.setup_run);
        let v = s.ctx.setup_run.clone();
        (0..5).for_each(|_| s.start.lap(consiglio::F4, 987_655, &v));
        let mut team = Team::default();
        let r = s.shareable().unwrap();
        assert_eq!((r.laps, s.team.json(&r)["state"].as_str()), (5, Some("ask")));
        team.set("bought", &r, 1);
        assert!(team.bought(consiglio::F4, 987_655, &partenza::sheet(&v).unwrap()) && team.queue().0.is_empty());
        // lo stesso setup, ma è quello fisso di iRacing
        s.start.learn(consiglio::F4, 1, "Monza", true, 1_800_000_000, &v);
        assert!(s.shareable().is_none());
        s.ctx.fixed = Some(true);
        assert!(s.shareable().is_none());
    }

    /// Overlay del garage: solo le voci sbagliate della scheda, e la sola modifica in prova
    #[test]
    fn da_cambiare_nel_garage() {
        let mut s = Store::default();
        (s.ctx.track_id, s.ctx.car_id, s.ctx.fixed, s.ctx.track) = (987_656, consiglio::F4, Some(false), "Suzuka".into());
        let good = partenza::tests::raw(2, 10, false);
        s.start.learn(consiglio::F4, 987_656, "Suzuka", false, 1_800_000_000, &good);
        assert!(s.start.ensure(consiglio::F4, 987_656, 1_800_100_000, &[]));
        s.garage.open(Mode::Sheet, (consiglio::F4, 987_656));
        assert_eq!(s.to_change(), Left::Unread); // setup non ancora letto
        s.ctx.setup_now = partenza::tests::raw(1, 5, false);
        let Left::Rows(r) = s.to_change() else { panic!() };
        assert_eq!(r.iter().map(|x| (x["value"].as_str().unwrap(), x["now"].as_str().unwrap())).collect::<Vec<_>>(), [("2°", "1°"), ("10°", "5°")]);
        s.ctx.setup_now = good.clone();
        assert_eq!(s.to_change(), Left::Rows(vec![]));
        // modifica in prova: una voce, che sparisce quando il valore è montato
        let (car, track) = (consiglio::F4, 987_656);
        s.ctx.setup_run = good.clone();
        let o = s.options("under_slow", &s.now(1_800_100_000)).into_iter().find(|o| o.id == "farb").unwrap();
        s.advice.start(&o, &consiglio::Now { ..Store { ctx: s.ctx.clone(), ..Default::default() }.now(1_800_100_000) }, "under_slow", "", "", "", &Said::default(), None);
        s.garage.open(Mode::Trial, (car, track));
        let Left::Rows(r) = s.to_change() else { panic!() };
        assert_eq!((r.len(), &r[0]["value"], &r[0]["now"]), (1, &serde_json::json!("4"), &serde_json::json!("5")));
        s.ctx.setup_now.insert("Chassis > Front > ArbBlade".into(), "4".into());
        s.advice.read(car, track, &s.ctx.setup_now, None);
        assert_eq!(s.to_change(), Left::Rows(vec![]));
        // torno a prima: torna la voce, con il valore vecchio
        s.advice.decide(false, "", car, track, 1_800_100_500);
        let Left::Rows(r) = s.to_change() else { panic!() };
        assert_eq!((&r[0]["value"], &r[0]["now"]), (&serde_json::json!("5"), &serde_json::json!("4")));
        s.ctx.setup_now.clear();
        assert_eq!(s.to_change(), Left::Unread);
    }

    fn store() -> Store {
        let mut s = Store::default();
        s.ctx.session = "sub-1".into();
        s.ctx.track_id = 168;
        s.ctx.corners = vec![Corner { s: 0.1, a: 0.12, e: 0.15 }];
        s.ctx.setup_run = [("Chassis > Rear > ArbBlade".to_string(), "3".to_string())].into();
        // setup già cambiato ai box: il commento vale per quello con cui ha girato
        s.ctx.setup_now = [("Chassis > Rear > ArbBlade".to_string(), "2".to_string())].into();
        s
    }

    #[test]
    fn commento_legato_al_setup_dei_giri() {
        let mut s = store();
        let n = s.add(said("under", "exit", "corner", 1, 2), "scheda", 1, "a".into()).unwrap();
        assert_eq!(n.pct, Some(0.12));
        assert_eq!(s.setups[&n.setup]["Chassis > Rear > ArbBlade"], "3");
        // curva oltre quelle conosciute: si salva senza il punto
        assert_eq!(s.add(said("under", "", "corner", 9, 0), "voce", 2, "b".into()).unwrap().pct, None);
        assert_eq!(s.last_id().as_deref(), Some("b"));
        s.notes[1].deleted = true;
        assert_eq!(s.last_id().as_deref(), Some("a"));
        assert!(s.add(said("boh", "", "all", 0, 0), "scheda", 3, "c".into()).is_none());
        s.ctx.track_id = 0;
        assert!(s.add(said("under", "", "all", 0, 0), "scheda", 3, "c".into()).is_none());
    }

    #[test]
    fn restano_quelli_da_mandare() {
        let mut s = store();
        for i in 0..KEEP + 10 {
            s.add(said("under", "", "all", 0, 0), "scheda", i as u64, format!("{i}"));
            s.notes.last_mut().unwrap().sent = i % 2 == 0;
        }
        assert!(s.notes.len() <= KEEP);
        assert_eq!(s.notes[0].id, "1"); // il primo non mandato c'è ancora
        assert_eq!(s.setups.len(), 1);
        // il file si rilegge uguale
        let back: Store = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.notes.len(), s.notes.len());
        assert_eq!(back.notes[0].said, s.notes[0].said);
    }

    #[test]
    fn voci_del_setup() {
        let v: BTreeMap<String, String> = [
            ("TiresAero > Aero > FrontMainplaneAngle", "2 deg"), ("TiresAero > Aero > RearWingAngle", "10Â°"), ("Chassis > Front > ArbBlade", "5"), ("Chassis > Rear > ArbBlade", "3"),
            ("Chassis > LeftFront > SpringRate", "106 N/mm"), ("Chassis > LeftRear > SpringRate", "124 N/mm"), ("Chassis > Front > BrakePressureBias", "58.0%"),
        ].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let s = summary(&v);
        assert_eq!(s.len(), 7);
        assert_eq!(s[0], ("ala anteriore", "2°".to_string()));
        assert_eq!(s[1].1, "10°");
        assert_eq!(s[3], ("barra posteriore", "3".to_string()));
    }

    #[test]
    fn forma_della_pista() {
        let lat: Vec<f64> = (0..100).map(|i| 45.0 + i as f64 * 1e-5).collect();
        let p = project(&lat, &vec![9.0; 100]);
        assert_eq!(p[0], [0.0, 0.0]);
        assert!((p[99][1] - 109.4).abs() < 0.5);
        assert!(project(&lat, &[]).is_empty());
    }

    /// Sui file veri (solo lettura): quali piste trova e quali basi propone per una nuova
    #[test]
    #[ignore]
    fn setup_dai_file_veri() {
        let t = std::time::Instant::now();
        let n = scan(&crate::ibt::dir().unwrap());
        println!("{n} setup di F4 in {} ms", t.elapsed().as_millis());
        assert_eq!(scan(&crate::ibt::dir().unwrap()), 0); // già letti
        with(|s| {
            let e = BTreeMap::new();
            let now = partenza::Now { car: consiglio::F4, track: 999_999, name: "Nuova", values: &e, at: secs(), per_lap: None, trying: None };
            let j = s.start.json(&now);
            println!("{} piste, basi {} e {}", j["others"].as_array().unwrap().len(), j["two"]["from"], j["two"]["rows"]);
            // DUMP = file dove scrivere gli stati della scheda, per guardarla
            let Ok(f) = std::env::var("DUMP") else { return };
            let v = |name: &str| s.start.values_of(name);
            let mut out = vec![("nuova", s.start.json(&partenza::Now { values: &v("Suzuka"), ..now }))];
            let suz = |values, per_lap, trying| partenza::Now { car: consiglio::F4, track: s.start.track_of("Suzuka"), name: "Suzuka", values, at: secs(), per_lap, trying };
            let mut sh: partenza::Shelf = serde_json::from_str(&serde_json::to_string(&s.start).unwrap()).unwrap();
            let (a, b) = (v("Suzuka"), v("Phillip Island"));
            sh.ensure(consiglio::F4, s.start.track_of("Suzuka"), secs(), &[]);
            out.push(("giusta", sh.json(&suz(&a, None, None))));
            out.push(("sbagliata", sh.json(&suz(&b, None, Some("rarb")))));
            sh.set("variant", "qual", &suz(&a, Some(1.72), None));
            out.push(("qualifica", sh.json(&suz(&a, Some(1.72), None))));
            sh.set("two", "0", &suz(&a, None, None));
            out.push(("prova", sh.json(&suz(&a, None, None))));
            std::fs::write(f, serde_json::to_string(&serde_json::Map::from_iter(out.into_iter().map(|(k, x)| (k.to_string(), x)))).unwrap()).unwrap();
        });
    }

    /// Ligier su una copia dell'archivio vero (COPIA): legge il setup montato? DUMP = dove scrivere gli stati della scheda
    #[test]
    #[ignore]
    fn ligier_dal_file_vero() {
        let mut s: Store = serde_json::from_str(&std::fs::read_to_string(std::env::var("COPIA").unwrap()).unwrap()).unwrap();
        println!("auto {} pista {} fisso {:?}, archivio F4 con {} setup", s.ctx.car_id, s.ctx.track, s.ctx.fixed, s.start.json(&partenza::Now { car: consiglio::F4, ..s.start_now() })["others"].as_array().unwrap().len());
        assert_eq!(s.ctx.car_id, consiglio::LIGIER);
        let v = s.ctx.setup_now.clone();
        assert!(partenza::sheet_of(consiglio::LIGIER, &v).is_some());
        let mut out = serde_json::Map::new();
        s.ctx.fixed = Some(false);
        out.insert("nuova".into(), s.start_json().0);
        let mut go = |s: &mut Store, k: &str, x: &str, name: &str| {
            let mut shelf = std::mem::take(&mut s.start);
            shelf.set(k, x, &s.start_now());
            s.start = shelf;
            out.insert(name.into(), s.start_json().0);
        };
        go(&mut s, "two", "1", "prova");
        go(&mut s, "now", "", "montato");
        go(&mut s, "variant", "safe", "sicura");
        for (k, j) in &out {
            println!("{k}: {} {}/{} {}", j["title"], j["ok"], j["tot"], j["two"]);
        }
        std::fs::write(std::env::var("DUMP").unwrap(), serde_json::to_string(&out).unwrap()).unwrap();
    }

    /// Un'altra auto (AUTO) sulla copia dell'archivio vero delle uscite (COPIA): quali basi per una pista nuova?
    #[test]
    #[ignore]
    fn dai_riassunti_veri() {
        let car: i64 = std::env::var("AUTO").map_or(consiglio::SFL, |x| x.parse().unwrap());
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("COPIA").unwrap()).unwrap()).unwrap();
        let runs: Vec<crate::diagnosi::Diag> = serde_json::from_value(j["runs"].clone()).unwrap();
        let mine: Vec<_> = runs.iter().filter(|d| d.car_id == car).collect();
        println!("{} uscite, lette {}", mine.len(), mine.iter().filter(|d| partenza::sheet_of(car, &d.values).is_some()).count());
        let mut sh = partenza::Shelf::default();
        assert!(sh.learn_runs(&runs));
        let v = mine.last().unwrap().values.clone();
        let now = partenza::Now { car: car, track: 999_999, name: "Nuova", values: &v, at: secs(), per_lap: None, trying: None };
        let mut out = serde_json::Map::new();
        out.insert("nuova".into(), sh.json(&now));
        println!("{:#}", out["nuova"]);
        sh.set("two", "1", &now);
        out.insert("prova".into(), sh.json(&now));
        let t = partenza::Now { track: mine.last().unwrap().track_id, ..now };
        sh.ensure(car, t.track, secs(), &[]);
        out.insert("nota".into(), sh.json(&t));
        println!("{} / {} {}/{}", out["nota"]["title"], out["nota"]["why"], out["nota"]["ok"], out["nota"]["tot"]);
        std::fs::write(std::env::var("DUMP").unwrap(), serde_json::to_string(&out).unwrap()).unwrap();
    }
}
