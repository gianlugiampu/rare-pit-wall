//! 35 · Regia per le dirette (bozza approvata da Gianluca il 22/12/2026, «Tutte e due»).
//! Il mini sito del programma (dash.rs) serve `/regia` (banco sul secondo schermo o telecomando sul telefono, stessa pagina)
//! e `/obs/diretta`, una sola sorgente 1920×1080 che accende e spegne le grafiche. Lo stato è qui; `/obs/regia` lo legge.
//! I comandi vogliono il codice di 4 cifre nell'intestazione X-Codice: un altro sito aperto nel browser non la può mandare.

use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const PAGE: &str = include_str!("../regia/index.html");
const GRAFICHE: &[&str] = &["torre", "battaglia", "pilota", "guida", "sponsor"];
/// scene pronte: nome e grafiche accese
const SCENE: &[(&str, &[&str])] = &[
    ("attesa", &["attesa"]),
    ("gara", &["torre", "pilota", "sponsor"]),
    ("battaglia", &["torre", "battaglia"]),
    ("classifica", &["classifica"]),
    ("pulito", &[]),
];
const TITOLO_S: u64 = 10;
const TENTATIVI: u32 = 5;
const BLOCCO: Duration = Duration::from_secs(60);

/// Prossima gara del calendario (dal sito)
#[derive(Clone, Debug, PartialEq)]
pub struct Prossima {
    pub nome: String,
    pub pista: String,
    pub start: i64,
}

/// Inquadratura chiesta dalla regia, eseguita dal lettore di overlay.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Camera {
    Auto(usize),
    /// la battaglia più vicina, una volta sola
    Battaglia,
}

#[derive(Debug, PartialEq)]
enum Effetto {
    Camera(Camera),
    Automatica(bool),
}

struct Regia {
    on: BTreeSet<String>,
    titolo: Option<(String, Instant)>,
    /// inizio scelto a mano (millisecondi), altrimenti quello del calendario
    inizio: Option<i64>,
    codice: String,
    file: Option<PathBuf>,
}

impl Default for Regia {
    fn default() -> Self {
        Regia { on: scena("gara").unwrap_or_default(), titolo: None, inizio: None, codice: nuovo_codice(), file: None }
    }
}

fn scena(nome: &str) -> Option<BTreeSet<String>> {
    SCENE.iter().find(|s| s.0 == nome).map(|s| s.1.iter().map(|g| g.to_string()).collect())
}

/// 4 cifre dal generatore casuale di sistema (quello delle HashMap)
fn nuovo_codice() -> String {
    use std::hash::{BuildHasher, Hasher};
    let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
    format!("{:04}", n % 10_000)
}

static REGIA: LazyLock<Mutex<Regia>> = LazyLock::new(Default::default);
static PROSSIMA: Mutex<Option<Prossima>> = Mutex::new(None);
static CAMERA: Mutex<Option<(Camera, Instant)>> = Mutex::new(None);
/// ultima volta che OBS (non un browser normale) ha chiesto la regia
static OBS: Mutex<Option<Instant>> = Mutex::new(None);
static ERRORI: LazyLock<Mutex<HashMap<IpAddr, (u32, Instant)>>> = LazyLock::new(Default::default);
static APP: OnceLock<AppHandle> = OnceLock::new();

impl Regia {
    /// Applica un comando della pagina. None = comando non valido.
    fn comando(&mut self, v: &Value) -> Option<Vec<Effetto>> {
        let mut out = vec![];
        if let Some(s) = v["scena"].as_str() {
            self.on = scena(s)?;
            if s == "battaglia" {
                out.push(Effetto::Camera(Camera::Battaglia));
            }
        }
        if let Some(g) = v["grafica"].as_str() {
            if !GRAFICHE.contains(&g) {
                return None;
            }
            // le grafiche normali non si vedono sotto quelle a tutto schermo
            self.on.remove("attesa");
            self.on.remove("classifica");
            if v["on"].as_bool()? {
                self.on.insert(g.into());
            } else {
                self.on.remove(g);
            }
        }
        if let Some(t) = v["titolo"].as_str() {
            let t: String = t.trim().chars().filter(|c| !c.is_control()).take(60).collect();
            self.titolo = (!t.is_empty()).then(|| (t, Instant::now()));
        }
        if let Some(i) = v.get("inizio") {
            self.inizio = i.as_i64();
        }
        if let Some(a) = v["auto"].as_bool() {
            out.push(Effetto::Automatica(a));
        }
        if let Some(i) = v["camera"].as_u64() {
            out.push(Effetto::Automatica(false));
            out.push(Effetto::Camera(Camera::Auto(i as usize)));
        }
        Some(out)
    }

    fn stato(&self, prossima: Option<&Prossima>, auto: bool, obs: bool) -> Value {
        let scena = SCENE.iter().find(|s| s.1.len() == self.on.len() && s.1.iter().all(|g| self.on.contains(*g))).map(|s| s.0);
        // un'ora scelta a mano vale fino a 3 ore dopo, poi torna il calendario
        let ora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let mano = self.inizio.filter(|i| *i > ora - 3 * 3_600_000);
        let titolo = self.titolo.as_ref().filter(|t| t.1.elapsed() < Duration::from_secs(TITOLO_S)).map(|t| t.0.as_str());
        json!({
            "on": self.on, "scena": scena, "titolo": titolo, "auto": auto, "obs": obs,
            "attesa": { "inizio": mano.or(prossima.map(|p| p.start)), "aMano": mano.is_some(),
                "nome": prossima.map(|p| p.nome.as_str()), "pista": prossima.map(|p| p.pista.as_str()) },
        })
    }

    fn salva(&self) {
        if let Some(f) = &self.file {
            let _ = std::fs::write(f, json!({ "codice": self.codice, "on": self.on }).to_string());
        }
    }

    fn leggi(&mut self, v: &Value) {
        if let Some(c) = v["codice"].as_str().filter(|c| c.len() == 4 && c.bytes().all(|b| b.is_ascii_digit())) {
            self.codice = c.into();
        }
        if let Some(a) = v["on"].as_array() {
            self.on = a.iter().filter_map(|x| x.as_str()).filter(|x| GRAFICHE.contains(x) || *x == "attesa" || *x == "classifica").map(str::to_string).collect();
        }
    }
}

/// Avvio: il codice e le grafiche accese restano quelli dell'ultima volta
pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    let Ok(dir) = app.path().app_config_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join("regia.json");
    let mut r = REGIA.lock().unwrap();
    if let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str(&t).ok()) {
        r.leggi(&v);
    }
    r.file = Some(f);
    r.salva();
    drop(r);
    aggiorna();
}

/// Chiede al sito la prossima gara (all'avvio e quando si apre la regia)
fn aggiorna() {
    let Some(app) = APP.get() else { return };
    let Some(token) = crate::load_config(app).token else { return };
    tauri::async_runtime::spawn(async move {
        if let Ok(r) = crate::http().get(format!("{}/api/pitwall/me", crate::SITE)).bearer_auth(token).send().await {
            if r.status().is_success() {
                set_prossima(&r.json::<Value>().await.unwrap_or_default()["next"]);
            }
        }
    });
}

/// Dal sito: { name, track, startAt } della prossima gara, startAt in millisecondi
fn set_prossima(v: &Value) {
    *PROSSIMA.lock().unwrap() = v["startAt"].as_i64().map(|start| Prossima { nome: v["name"].as_str().unwrap_or("").into(), pista: v["track"].as_str().unwrap_or("").into(), start });
}

/// Inquadratura da eseguire adesso; la battaglia aspetta al massimo 3 secondi di avere le auto
pub fn camera(auto_pronte: bool) -> Option<Camera> {
    let mut c = CAMERA.lock().unwrap();
    let (cam, at) = (*c)?;
    if at.elapsed() > Duration::from_secs(3) {
        *c = None;
        return None;
    }
    if cam == Camera::Battaglia && !auto_pronte {
        return None;
    }
    *c = None;
    Some(cam)
}

pub struct Risposta {
    pub status: u16,
    pub tipo: &'static str,
    pub body: Vec<u8>,
}

fn stato_ora() -> Value {
    let obs = OBS.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let p = PROSSIMA.lock().unwrap().clone();
    let auto = crate::overlay::director();
    REGIA.lock().unwrap().stato(p.as_ref(), auto, obs)
}

/// Codice giusto? Dopo 5 errori dallo stesso dispositivo si aspetta un minuto. Ok(()) oppure lo stato HTTP dell'errore
fn controlla(ip: IpAddr, dato: Option<&str>, giusto: &str) -> Result<(), u16> {
    let mut e = ERRORI.lock().unwrap();
    if let Some((n, at)) = e.get(&ip).copied() {
        if at.elapsed() > BLOCCO {
            e.remove(&ip);
        } else if n >= TENTATIVI {
            return Err(429);
        }
    }
    match dato {
        Some(d) if d == giusto => {
            e.remove(&ip);
            Ok(())
        }
        // pagina aperta senza codice: non è un tentativo
        None | Some("") => Err(403),
        _ => {
            let x = e.entry(ip).or_insert((0, Instant::now()));
            *x = (x.0 + 1, Instant::now());
            Err(403)
        }
    }
}

/// Indirizzi della regia nel mini sito
pub fn http(req: &mut tiny_http::Request, path: &str) -> Option<Risposta> {
    let json = |status, v: Value| Some(Risposta { status, tipo: "application/json", body: v.to_string().into_bytes() });
    let head = |req: &tiny_http::Request, k: &'static str| req.headers().iter().find(|h| h.field.equiv(k)).map(|h| h.value.as_str().to_string());
    match path {
        "/regia" | "/regia/" => {
            aggiorna();
            Some(Risposta { status: 200, tipo: "text/html; charset=utf-8", body: PAGE.as_bytes().to_vec() })
        }
        "/obs/regia" => {
            if head(req, "User-Agent").is_some_and(|u| u.contains("OBS/")) {
                *OBS.lock().unwrap() = Some(Instant::now());
            }
            json(200, stato_ora())
        }
        "/regia/comando" => {
            if *req.method() != tiny_http::Method::Post {
                return json(405, json!({}));
            }
            let ip = req.remote_addr().map(|a| a.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]));
            let giusto = REGIA.lock().unwrap().codice.clone();
            if let Err(s) = controlla(ip, head(req, "X-Codice").as_deref(), &giusto) {
                return json(s, json!({}));
            }
            if req.body_length().is_none_or(|n| n > 2048) {
                return json(413, json!({}));
            }
            let mut t = String::new();
            let _ = req.as_reader().take(2048).read_to_string(&mut t);
            let Ok(v) = serde_json::from_str::<Value>(&t) else { return json(400, json!({})) };
            let fatto = {
                let mut r = REGIA.lock().unwrap();
                let f = r.comando(&v);
                if f.is_some() {
                    r.salva();
                }
                f
            };
            let Some(effetti) = fatto else { return json(400, json!({})) };
            for e in effetti {
                match e {
                    Effetto::Camera(c) => *CAMERA.lock().unwrap() = Some((c, Instant::now())),
                    Effetto::Automatica(a) => crate::overlay::set_director(APP.get(), a),
                }
            }
            json(200, stato_ora())
        }
        _ => None,
    }
}

/// Per la scheda Overlay → Per la diretta: indirizzi, codice QR e codice di 4 cifre
#[tauri::command]
pub fn regia_info(shared: tauri::State<std::sync::Arc<crate::Shared>>) -> Option<Value> {
    let base = shared.dash_url.lock().unwrap().clone()?;
    let codice = REGIA.lock().unwrap().codice.clone();
    let porta = base.rsplit(':').next()?.to_string();
    let telefono = format!("{base}/regia#{codice}");
    Some(json!({ "pc": format!("http://localhost:{porta}/regia#{codice}"), "telefono": format!("{base}/regia"), "qr": crate::dash::qr_svg(&telefono), "codice": codice }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_e_grafiche() {
        let mut r = Regia::default();
        let s = |r: &Regia| r.stato(None, false, false);
        assert_eq!(s(&r)["scena"], "gara");
        assert_eq!(r.comando(&json!({ "scena": "attesa" })), Some(vec![]));
        assert_eq!(s(&r)["on"], json!(["attesa"]));
        // accendere una grafica toglie quella a tutto schermo
        r.comando(&json!({ "grafica": "torre", "on": true }));
        assert_eq!(s(&r)["on"], json!(["torre"]));
        assert_eq!(s(&r)["scena"], Value::Null);
        assert_eq!(r.comando(&json!({ "scena": "battaglia" })), Some(vec![Effetto::Camera(Camera::Battaglia)]));
        assert_eq!(r.comando(&json!({ "camera": 7 })), Some(vec![Effetto::Automatica(false), Effetto::Camera(Camera::Auto(7))]));
        r.comando(&json!({ "scena": "pulito" }));
        assert_eq!(s(&r)["scena"], "pulito");
        // comandi inventati: niente cambia
        assert_eq!(r.comando(&json!({ "scena": "boh" })), None);
        assert_eq!(r.comando(&json!({ "grafica": "boh", "on": true })), None);
        assert_eq!(s(&r)["scena"], "pulito");
    }

    #[test]
    fn scritta_e_orario() {
        let mut r = Regia::default();
        r.comando(&json!({ "titolo": format!("  {}\n", "è".repeat(80)) }));
        assert_eq!(r.stato(None, false, false)["titolo"].as_str().unwrap().chars().count(), 60);
        r.titolo.as_mut().unwrap().1 -= Duration::from_secs(TITOLO_S + 1);
        assert_eq!(r.stato(None, false, false)["titolo"], Value::Null);
        let p = Prossima { nome: "Round 7".into(), pista: "Spa".into(), start: 1000 };
        assert_eq!(r.stato(Some(&p), false, false)["attesa"]["inizio"], 1000);
        r.comando(&json!({ "inizio": 4_000_000_000_000i64 }));
        assert_eq!(r.stato(Some(&p), false, false)["attesa"]["inizio"], 4_000_000_000_000i64);
        // vecchia: torna il calendario
        r.comando(&json!({ "inizio": 2000 }));
        assert_eq!(r.stato(Some(&p), false, false)["attesa"]["inizio"], 1000);
        r.comando(&json!({ "inizio": null }));
        assert_eq!(r.stato(Some(&p), false, false)["attesa"]["aMano"], false);
    }

    #[test]
    fn codice() {
        for _ in 0..50 {
            assert_eq!(nuovo_codice().len(), 4);
        }
        let (a, b) = (IpAddr::from([10, 0, 0, 1]), IpAddr::from([10, 0, 0, 2]));
        for _ in 0..9 {
            assert_eq!(controlla(a, None, "1234"), Err(403));
        }
        for _ in 0..TENTATIVI {
            assert_eq!(controlla(a, Some("0000"), "1234"), Err(403));
        }
        // bloccato anche col codice giusto, ma solo quel dispositivo
        assert_eq!(controlla(a, Some("1234"), "1234"), Err(429));
        assert_eq!(controlla(b, Some("1234"), "1234"), Ok(()));
        let mut r = Regia::default();
        let prima = r.codice.clone();
        r.leggi(&json!({ "codice": "12x4", "on": ["torre", "boh"] }));
        assert_eq!((r.codice.clone(), r.on.len()), (prima, 1));
    }
}
