//! P3 · Cruscotto sul telefono: un piccolo sito sulla rete di casa.
//! Il telefono (stessa Wi-Fi) apre http://<ip-del-PC>:8765 dal QR code della finestrella e chiede i dati
//! ~15 volte al secondo a /dati. Solo lettura, niente dati personali: marcia, giri, tempi, benzina.

use serde::Serialize;
use std::sync::{Arc, Mutex};

const PAGE: &str = include_str!("../dash/index.html");
const FONT: &[u8] = include_bytes!("../../src/assets/good-timing-bd.woff2");
const LOGO: &str = include_str!("../../src/assets/r-mark.svg");
/// Scheda Cruscotto (3/12/2026): configurazione di base (stile, pagine, caselle) per GT e Formula
pub const DEFAULT_CONFIG: &str = include_str!("../../src/dash-default.json");

/// Configurazione del cruscotto scelta nella scheda Cruscotto, con un numero che cresce a ogni modifica
/// (il telefono la richiede e si ridisegna quando cambia)
pub static CONFIG: Mutex<(u64, serde_json::Value)> = Mutex::new((0, serde_json::Value::Null));

pub fn set_config(v: serde_json::Value) {
    let mut c = CONFIG.lock().unwrap();
    c.0 += 1;
    c.1 = v;
}

/// Pagina Coach del Cruscotto (12/12/2026, richiesta di Gianluca: «falle uguali» tra telefono e SimHub):
/// gli stessi valori che vanno a SimHub (overlay::simhub_values), preparati quando un telefono chiede i dati
pub static COACH: Mutex<Option<serde_json::Map<String, serde_json::Value>>> = Mutex::new(None);
/// ultima richiesta di /dati (millisecondi): il telefono è collegato se ha chiesto negli ultimi 3 secondi
static LAST_ASK: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// un telefono (o l'anteprima della scheda Cruscotto) sta guardando il cruscotto
pub fn active() -> bool {
    now_ms() - LAST_ASK.load(std::sync::atomic::Ordering::Relaxed) < 3000
}

/// Dati per il cruscotto (aggiornati dalla lettura di iRacing)
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Dash {
    pub connected: bool,
    pub on_track: bool,
    pub gear: i32,
    pub speed_kmh: i32,
    pub rpm: f32,
    pub sl_first: f32,
    pub sl_shift: f32,
    pub sl_blink: f32,
    pub delta: Option<f32>,
    pub last_lap: Option<f32>,
    pub best_lap: Option<f32>,
    pub fuel_l: f32,
    pub fuel_laps: Option<f32>,
    pub position: i32,
    pub cars: i32,
    pub lap: i32,
    pub track: String,
    pub car: String,
    // ——— scheda Cruscotto (3/12/2026): dati per le caselle a scelta ———
    pub lap_cur: f32,
    pub lap_pct: f32,
    pub sectors: Vec<f32>,
    pub best_clean: Option<f32>,
    pub laps_togo: Option<i32>,
    pub time_remain: Option<f64>,
    pub gap_ahead: Option<f32>,
    pub gap_behind: Option<f32>,
    pub incidents: i32,
    pub inc_limit: Option<i32>,
    pub bias: Option<f32>,
    pub tc: Option<f32>,
    pub abs: Option<f32>,
    pub map: Option<f32>,
    pub track_temp: Option<f32>,
    pub air_temp: Option<f32>,
    pub flags: u32,
    pub pit_road: bool,
    pub limiter: bool,
    /// "gt" o "formula": quale cruscotto usare
    pub cat: String,
}

/// Avvia il mini sito; restituisce l'indirizzo da aprire sul telefono
pub fn start(dash: Arc<Mutex<Dash>>) -> Option<String> {
    let ip = local_ip_address::local_ip().ok()?;
    let mut bound = None;
    for port in 8765..8776 {
        if let Ok(server) = tiny_http::Server::http(("0.0.0.0", port)) {
            bound = Some((server, port));
            break;
        }
    }
    let (server, port) = bound?;
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let path = req.url().split('?').next().unwrap_or("/").to_string();
            let header = |k: &str, v: &str| tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap();
            // 35: regia per le dirette (pagina, stato e comandi)
            if let Some(r) = crate::regia::http(&mut req, &path) {
                let res = tiny_http::Response::from_data(r.body).with_status_code(r.status).with_header(header("Content-Type", r.tipo)).with_header(header("Cache-Control", "no-store"));
                let _ = req.respond(res);
                continue;
            }
            // P8.5: grafiche per la diretta (OBS)
            if let Some((ctype, body)) = crate::overlay::obs_http(&path) {
                let res = tiny_http::Response::from_data(body).with_header(header("Content-Type", ctype)).with_header(header("Cache-Control", "no-store"));
                let _ = req.respond(res);
                continue;
            }
            let res = match path.as_str() {
                "/dati" => {
                    LAST_ASK.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
                    let mut v = serde_json::to_value(&*dash.lock().unwrap()).unwrap_or_default();
                    if let (Some(o), Some(c)) = (v.as_object_mut(), COACH.lock().unwrap().clone()) {
                        o.insert("coach".into(), serde_json::Value::Object(c));
                    }
                    let body = v.to_string();
                    tiny_http::Response::from_string(body).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-store"))
                }
                // scheda Cruscotto: la configurazione della categoria in uso (o di quella chiesta dall'anteprima)
                "/config" => {
                    let q = req.url().split_once('?').map(|(_, q)| q.to_string()).unwrap_or_default();
                    let want = q.split('&').find_map(|kv| kv.strip_prefix("cat=")).map(|c| c.to_string());
                    let cat = want.unwrap_or_else(|| dash.lock().unwrap().cat.clone());
                    let cat = if cat == "formula" { "formula" } else { "gt" };
                    let (rev, cfg) = CONFIG.lock().unwrap().clone();
                    let one = cfg.get(cat).cloned().unwrap_or(serde_json::Value::Null);
                    let body = serde_json::json!({ "rev": rev, "cat": cat, "cfg": one }).to_string();
                    tiny_http::Response::from_string(body).with_header(header("Content-Type", "application/json")).with_header(header("Cache-Control", "no-store"))
                }
                "/font.woff2" => tiny_http::Response::from_data(FONT.to_vec()).with_header(header("Content-Type", "font/woff2")),
                "/logo.svg" => tiny_http::Response::from_string(LOGO).with_header(header("Content-Type", "image/svg+xml")),
                _ => tiny_http::Response::from_string(PAGE).with_header(header("Content-Type", "text/html; charset=utf-8")),
            };
            let _ = req.respond(res);
        }
    });
    Some(format!("http://{ip}:{port}"))
}

/// QR code (SVG) dell'indirizzo, da mostrare nella finestrella
pub fn qr_svg(url: &str) -> String {
    qrcode::QrCode::new(url.as_bytes())
        .map(|c| c.render::<qrcode::render::svg::Color>().min_dimensions(180, 180).quiet_zone(true).build())
        .unwrap_or_default()
}
