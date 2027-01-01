//! Rare Pit Wall · programma per Windows del team Rare Project Motorsport.
//! P1 (base): legge iRacing, mostra lo stato nella finestrella e nell'icona vicino all'orologio,
//! si abbina all'account del pilota con un codice preso dal Profilo dell'area piloti.

mod allenamento;
mod assetto;
mod consiglio;
mod partenza;
mod confronto;
mod ascolto;
mod clips;
pub mod coach;
mod controls;
mod dash;
mod engineer;
mod handling;
mod diagnosi;
mod ibt;
mod reffile;
mod irsdk;
mod laprec;
mod live;
mod strategia;
mod timing;
mod moments;
mod overlay;
mod piani;
mod radio;
mod regia;
mod frasi;
mod garage;
mod memoria;
mod condivisi;
mod compagni;
mod squadra;
mod pitlane;
mod simhub;
mod spotter;
mod storia;
mod trackmap;
mod voice;

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WindowEvent,
};

/// Domanda fatta con un comando rapido («benzina», «distacchi», «posizione», «tempi»): la dice l'ingegnere
pub static ASK: Mutex<Option<String>> = Mutex::new(None);
/// Nome del pilota (solo il primo), per «Nuovo record personale, Gianluca!» (idea 17, 3/12/2026)
pub static DRIVER_FIRST: Mutex<String> = Mutex::new(String::new());
/// Nome breve della pista (per il saluto di Serena a inizio sessione)
pub static TRACK_SHORT: Mutex<String> = Mutex::new(String::new());
/// Inizio dei settori della pista (frazioni di giro), per il settore debole detto da Serena
pub static SECTORS: Mutex<Vec<f32>> = Mutex::new(Vec::new());
/// V3 · «segna questo momento» (lo prende il rilevatore dei momenti)
pub static MARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Frase da dire subito (es. «Delta sul migliore della sessione» dopo il comando rapido)
static SAY_TEXT: Mutex<Option<String>> = Mutex::new(None);
/// P9: il programma, per chi deve eseguire un comando da un altro thread (comandi a voce)
pub static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

pub fn say_text(t: &str) {
    *SAY_TEXT.lock().unwrap() = Some(t.to_string());
}

pub const SITE: &str = "https://rareprojectmotorsport.com";
const VERSION: &str = env!("CARGO_PKG_VERSION");

// Icone vicino all'orologio: senza pallino = in attesa di iRacing, pallino verde = collegato a iRacing
const TRAY_IDLE: &[u8] = include_bytes!("../icons/tray-idle.png");
const TRAY_ON: &[u8] = include_bytes!("../icons/tray-on.png");

// ——— Impostazioni salvate sul PC ———
#[derive(Serialize, Deserialize, Default, Clone)]
struct Config {
    token: Option<String>,
    driver: Option<String>,
    /// P4: impostazioni dell'ingegnere a voce
    #[serde(default)]
    engineer: engineer::Settings,
    /// P5: accensione automatica del pit wall nelle gare del calendario (salvato «spento», così di base è acceso)
    #[serde(default)]
    pitwall_auto_off: bool,
    /// P9: microfono per i comandi a voce (vuoto = quello di Windows)
    #[serde(default)]
    mic: String,
    /// F10: avvio con Windows spento dal pilota (di base acceso)
    #[serde(default)]
    autostart_off: bool,
    /// Impostazioni dal sito: data dell'ultima modifica fatta sul sito già applicata qui
    #[serde(default)]
    site_settings_at: String,
    /// C2: ultima disposizione del team chiesta dal sito («Usa») già presa
    #[serde(default)]
    layout_req_at: String,
    /// Canale beta (21/12/2026, scelta di Gianluca): riceve anche le versioni di prova (pre-release su GitHub)
    #[serde(default)]
    beta: bool,
}

/// Toglie l'abbinamento ma tiene le impostazioni (voce, volume…)
fn clear_pairing(app: &AppHandle) {
    let mut c = load_config(app);
    c.token = None;
    c.driver = None;
    save_config(app, &c);
}

fn config_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("config.json"))
}
fn load_config(app: &AppHandle) -> Config {
    config_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}
fn save_config(app: &AppHandle, c: &Config) {
    if let Some(p) = config_path(app) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, serde_json::to_string_pretty(c).unwrap_or_default());
    }
}

// ——— Stato di iRacing mostrato nella finestrella ———
#[derive(Serialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    iracing: bool,
    on_track: bool,
    track: String,
    car: String,
    session: String,
    lap: i32,
    position: i32,
    fuel_l: f32,
    fuel_laps: Option<f32>,
    incidents: i32,
    speed_kmh: i32,
    gear: i32,
    /// Esito dell'ultimo invio della classifica al sito (P2)
    result: Option<String>,
    /// P5: stato del pit wall dal vivo
    live: LiveInfo,
}

struct Shared {
    status: Mutex<Status>,
    tray: Mutex<Option<TrayIcon>>,
    result: Mutex<Option<String>>,
    /// P3: dati del cruscotto sul telefono e indirizzo del mini sito sulla rete di casa
    dash: Arc<Mutex<dash::Dash>>,
    dash_url: Mutex<Option<String>>,
    /// P4: impostazioni dell'ingegnere, voci disponibili, frase di prova da dire subito
    engineer: Mutex<engineer::Settings>,
    voices: Mutex<Vec<engineer::VoiceInfo>>,
    say: Mutex<Option<String>>,
    voice_status: Arc<Mutex<voice::VoiceStatus>>,
    /// P5: pit wall dal vivo
    live_manual: Mutex<bool>,
    live_event: Mutex<Option<String>>,
    live_info: Mutex<LiveInfo>,
    radio: Mutex<Vec<String>>,
    /// P6: numeri cliente iRacing dei piloti del team e momenti dell'ultima gara
    team_ids: Mutex<Vec<i64>>,
    last_moments: Mutex<Option<moments::RaceMoments>>,
}

/// P6 · piloti del team (numeri cliente iRacing), per segnare i momenti di tutte le auto del team
fn fetch_team(app: &AppHandle, shared: Arc<Shared>) {
    let Some(token) = load_config(app).token else { return };
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(r) = http().get(format!("{SITE}/api/pitwall/me")).bearer_auth(token).send().await {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let ids: Vec<i64> = v["team"].as_array().cloned().unwrap_or_default().iter().filter_map(|t| t["custId"].as_i64()).collect();
            // B4: etichette del team sugli avversari
            if let Some(arr) = v["tags"].as_array() {
                let tags = arr.iter().filter_map(|t| Some((t["custId"].as_i64()?, (t["tag"].as_str()?.to_string(), t["note"].as_str().unwrap_or("").to_string(), t["by"].as_str().unwrap_or("").to_string())))).collect();
                overlay::set_tags(&app2, tags);
            }
            if !ids.is_empty() {
                overlay::set_team(ids.clone());
                *shared.team_ids.lock().unwrap() = ids;
            }
            // F41: disegni delle piste del calendario, scaricati in anticipo
            let maps: Vec<(String, String, String)> = v["maps"].as_array().cloned().unwrap_or_default().iter().filter_map(|m| Some((m["id"].as_i64()?.to_string(), m["name"].as_str()?.to_string(), m["config"].as_str().unwrap_or("").to_string()))).collect();
            if !maps.is_empty() {
                overlay::prefetch_maps(maps);
            }
        }
    });
}

fn moments_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_local_data_dir().ok().map(|d| d.join("momenti-ultima-gara.json"))
}

/// P6 · manda i momenti al sito (e li salva sul PC per «Vai al momento»)
/// Momenti salvati sul PC per la scheda Replay (gara, o momenti segnati in prova e qualifica)
fn keep_moments(app: &AppHandle, shared: &Arc<Shared>, race: &moments::RaceMoments) {
    if let Some(p) = moments_path(app) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, serde_json::to_string(race).unwrap_or_default());
    }
    *shared.last_moments.lock().unwrap() = Some(race.clone());
}

fn send_moments(app: &AppHandle, shared: Arc<Shared>, race: moments::RaceMoments, final_: bool) {
    if race.moments.is_empty() {
        return;
    }
    keep_moments(app, &shared, &race);
    let Some(token) = load_config(app).token else { return };
    tauri::async_runtime::spawn(async move {
        let _ = http()
            .post(format!("{SITE}/api/pitwall/moments"))
            .bearer_auth(token)
            .timeout(Duration::from_secs(30))
            .json(&serde_json::json!({ "subsession": race.subsession, "sessionNum": race.session_num, "track": race.track, "final": final_, "moments": race.moments.iter().filter(|m| !m.opp).collect::<Vec<_>>() }))
            .send()
            .await;
    });
}

#[derive(Serialize, Clone, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveInfo {
    on: bool,
    manual: bool,
    auto: bool,
    text: String,
    messages: Vec<String>,
}

/// P5 · chiede al sito se la sessione è una gara del calendario (accensione automatica del pit wall)
fn live_probe(app: &AppHandle, shared: Arc<Shared>, subsession: i64, session: String) {
    let Some(token) = load_config(app).token else { return };
    tauri::async_runtime::spawn(async move {
        let res = http()
            .post(format!("{SITE}/api/pitwall/live"))
            .bearer_auth(token)
            .json(&serde_json::json!({ "probe": true, "subsession": subsession, "session": session, "auto": true }))
            .send()
            .await;
        if let Ok(r) = res {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            *shared.live_event.lock().unwrap() = if v["active"].as_bool() == Some(true) { v["event"].as_str().map(String::from) } else { None };
        }
    });
}

/// I11 · chi aspetta il suo turno: piano dei turni e dati della macchina guidata dal compagno
fn live_watch(app: &AppHandle, body: serde_json::Value) {
    let Some(token) = load_config(app).token else { return };
    tauri::async_runtime::spawn(async move {
        if let Ok(r) = http().post(format!("{SITE}/api/pitwall/live")).bearer_auth(token).json(&body).send().await {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            squadra::store(&v["team"]);
        }
    });
}

/// P5 · manda i dati al sito e riceve i messaggi del team
fn live_send(app: &AppHandle, shared: Arc<Shared>, body: serde_json::Value) {
    let Some(token) = load_config(app).token else { return };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let res = http().post(format!("{SITE}/api/pitwall/live")).bearer_auth(token).json(&body).send().await;
        let mut info = shared.live_info.lock().unwrap().clone();
        match res {
            Ok(r) if r.status().is_success() => {
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let event = v["event"].as_str().unwrap_or("fuori calendario").to_string();
                info.text = format!("In diretta · {event}");
                squadra::store(&v["team"]);
                if let Some(list) = v["planned"].as_array() {
                    *PLANNED.lock().unwrap() = list
                        .iter()
                        .filter_map(|m| Some((m["id"].as_str()?.to_string(), m["lap"].as_i64()? as i32, m["author"].as_str().unwrap_or("Box").to_string(), m["text"].as_str()?.to_string())))
                        .collect();
                }
                for m in v["messages"].as_array().cloned().unwrap_or_default() {
                    let (who, text) = (m["author"].as_str().unwrap_or("Box"), m["text"].as_str().unwrap_or(""));
                    if text.is_empty() {
                        continue;
                    }
                    shared.radio.lock().unwrap().push(format!("Dal box: {text}"));
                    overlay::push_box(&app, who, text);
                    info.messages.insert(0, format!("{who}: «{text}»"));
                    info.messages.truncate(3);
                }
            }
            _ => info.text = "Pit wall: sito non raggiungibile, riprovo".into(),
        }
        *shared.live_info.lock().unwrap() = info;
    });
}

/// Giri di una sessione per Analisi (tutte le auto del team, anche fuori calendario)
fn send_session(app: &AppHandle, body: serde_json::Value) {
    let Some(token) = load_config(app).token else { return };
    tauri::async_runtime::spawn(async move {
        let res = http().post(format!("{SITE}/api/pitwall/session")).bearer_auth(token.clone()).timeout(Duration::from_secs(30)).json(&body).send().await;
        match res {
            Ok(r) if r.status().is_success() => {}
            Ok(r) => site_log(Some(token), format!("giri della sessione non salvati: {}", r.status())),
            Err(_) => {}
        }
    });
}

/// F15 · «1:46,2, 3 decimi dal migliore»
fn lap_words(secs: f64, best: f64) -> String {
    let t = (secs * 10.0).round() as i64;
    let base = format!("{} minut{} {} e {}", t / 600, if t / 600 == 1 { "o" } else { "i" }, (t % 600) / 10, t % 10);
    let d = ((secs - best) * 10.0).round() as i64;
    if best < f64::MAX && d > 0 {
        format!("{base}, {} dal migliore", if d < 10 { format!("{d} decim{}", if d == 1 { "o" } else { "i" }) } else { format!("{} e {}", d / 10, d % 10) })
    } else {
        base
    }
}

#[tauri::command]
fn set_commentary(on: bool) {
    coach::COMMENT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Segnalazione di un problema dal pilota (scheda Collegamento): va al sito, pagina Admin, e avvisa l'admin
#[tauri::command]
async fn send_bug(app: AppHandle, shared: tauri::State<'_, Arc<Shared>>, message: String, tech: bool) -> Result<(), String> {
    let token = load_config(&app).token.ok_or("PC non collegato al sito")?;
    let context = if tech {
        let st = shared.status.lock().unwrap().clone();
        let errors = app.path().app_local_data_dir().ok().and_then(|d| std::fs::read_to_string(d.join("errori.log")).ok()).unwrap_or_default();
        serde_json::json!({ "version": VERSION, "iracing": st.iracing, "track": st.track, "car": st.car, "session": st.session, "lap": st.lap, "errors": errors.lines().rev().take(5).collect::<Vec<_>>() })
    } else {
        serde_json::json!({ "version": VERSION })
    };
    let r = http()
        .post(format!("{SITE}/api/pitwall/bug"))
        .bearer_auth(token)
        .timeout(Duration::from_secs(30))
        .json(&serde_json::json!({ "message": message.chars().take(3000).collect::<String>(), "context": context }))
        .send()
        .await
        .map_err(|_| "Sito non raggiungibile: riprova tra poco".to_string())?;
    if r.status().is_success() { Ok(()) } else { Err(format!("Non inviata (errore {})", r.status().as_u16())) }
}

/// Stabilità · errore della finestra (JavaScript): va nel registro del sito
#[tauri::command]
fn report_error(app: AppHandle, message: String) {
    site_log(load_config(&app).token, format!("errore nella finestra: {}", message.chars().take(300).collect::<String>()));
}

/// Stabilità · se il programma si chiude per un errore, il motivo si scrive in un file e si manda al sito al riavvio
fn install_crash_log(app: &AppHandle) {
    let Ok(dir) = app.path().app_local_data_dir() else { return };
    let file = dir.join("errori.log");
    // errori della volta prima: si mandano al sito e si cancellano
    if let Ok(text) = std::fs::read_to_string(&file) {
        for line in text.lines().filter(|l| !l.trim().is_empty()).take(5) {
            site_log(load_config(app).token, format!("errore (chiusura imprevista): {}", line.chars().take(400).collect::<String>()));
        }
        let _ = std::fs::remove_file(&file);
    }
    let _ = std::fs::create_dir_all(&dir);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
            use std::io::Write;
            let _ = writeln!(f, "v{VERSION} · {place} · {msg}");
        }
        prev(info);
    }));
}

/// P12: giro migliore del compagno più veloce (stessa pista e auto) per il coach
fn fetch_reference(app: &AppHandle, key: String) {
    let Some(token) = load_config(app).token else { return };
    let Some((track, car)) = key.split_once('-').map(|(a, b)| (a.to_string(), b.to_string())) else { return };
    let (track_b, car_b) = (track.clone(), car.clone());
    tauri::async_runtime::spawn(async move {
        let url = format!("{SITE}/api/pitwall/reference?track={track}&car={car}");
        let Ok(r) = http().get(url).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
        if !r.status().is_success() {
            return;
        }
        let Ok(v) = r.json::<serde_json::Value>().await else { return };
        if let Some(lap) = v.get("data").and_then(coach::Lap::from_json) {
            let name = v["name"].as_str().unwrap_or("il compagno").split_whitespace().next().unwrap_or("il compagno").to_string();
            *coach::MATE.lock().unwrap() = Some((key, name, lap));
        }
    });
    // C7: classi della lega del campionato della gara di adesso (si usano solo nelle sessioni di lega)
    if let Some(token) = load_config(app).token {
        tauri::async_runtime::spawn(async move {
            let Ok(r) = http().get(format!("{SITE}/api/pitwall/league-classes")).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
            let Ok(v) = r.json::<serde_json::Value>().await else { return };
            let list = v["classes"].as_array().map(|a| {
                a.iter()
                    .filter_map(|c| Some(overlay::LeagueClass { name: c["name"].as_str()?.to_string(), from: c["from"].as_i64()? as i32, to: c["to"].as_i64()? as i32, color: c["color"].as_str().unwrap_or("#9600ff").to_string() }))
                    .collect::<Vec<_>>()
            });
            overlay::set_league(list.unwrap_or_default());
        });
    }
    // C4: riferimento della serie della settimana scelto dal team per questa pista e auto
    if let Some(token) = load_config(app).token {
        let (t3, c3, k3) = (track_b.clone(), car_b.clone(), format!("{track_b}-{car_b}"));
        tauri::async_runtime::spawn(async move {
            let url = format!("{SITE}/api/pitwall/weekly-ref?track={t3}&car={c3}");
            let Ok(r) = http().get(url).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
            if !r.status().is_success() {
                *coach::WEEK.lock().unwrap() = None;
                return;
            }
            let Ok(v) = r.json::<serde_json::Value>().await else { return };
            if let Some(lap) = v.get("data").and_then(coach::Lap::from_json) {
                let who = v["name"].as_str().unwrap_or("riferimento").split_whitespace().next().unwrap_or("riferimento").to_string();
                let series = v["series"].as_str().unwrap_or_default().to_string();
                *coach::WEEK.lock().unwrap() = Some((k3, who.clone(), lap));
                if coach::PREF.lock().unwrap().as_str() == "settimana" {
                    let s = if series.is_empty() { String::new() } else { format!(" della {series}") };
                    say_text(&format!("Caricato il riferimento della settimana{s}: giro di {who}"));
                }
            }
        });
    }
    // I8 · memoria della pista: le tue gare passate qui, dal sito
    if let Some(token) = load_config(app).token {
        let t4 = track_b.clone();
        tauri::async_runtime::spawn(async move {
            let url = format!("{SITE}/api/pitwall/history?track={t4}");
            let Ok(r) = http().get(url).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
            let Ok(v) = r.json::<serde_json::Value>().await else { return };
            let list: Vec<memoria::Past> = v["races"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|x| Some(memoria::Past { date: x["date"].as_str()?.to_string(), pos: x["pos"].as_i64().map(|p| p as i32), best: x["bestMs"].as_f64()? as f32 / 1000.0 }))
                .collect();
            *memoria::PAST.lock().unwrap() = Some((t4, list));
        });
    }
    // Delta «migliore di sempre»: il tuo giro più veloce con questa pista e auto, dal sito
    if let Some(token) = load_config(app).token {
        let (t2, c2, k2) = (track_b.clone(), car_b.clone(), format!("{track_b}-{car_b}"));
        tauri::async_runtime::spawn(async move {
            let url = format!("{SITE}/api/pitwall/reference?track={t2}&car={c2}&who=me");
            let Ok(r) = http().get(url).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
            if !r.status().is_success() {
                return;
            }
            let Ok(v) = r.json::<serde_json::Value>().await else { return };
            if let Some(lap) = v.get("data").and_then(coach::Lap::from_json) {
                *coach::MY_BEST.lock().unwrap() = Some((k2, lap));
            }
        });
    }
    // F14: tratto dello stile di guida da migliorare (per il Coach a voce)
    if let Some(token) = load_config(app).token {
        tauri::async_runtime::spawn(async move {
            let Ok(r) = http().get(format!("{SITE}/api/pitwall/style")).bearer_auth(token).timeout(Duration::from_secs(60)).send().await else { return };
            let Ok(v) = r.json::<serde_json::Value>().await else { return };
            *coach::STYLE.lock().unwrap() = v["weak"].as_str().unwrap_or("").to_string();
        });
    }
    // F7: classifica del team con questa pista e auto
    let Some(token) = load_config(app).token else { return };
    let key2 = format!("{track_b}-{car_b}");
    let (track, car) = (track_b, car_b);
    tauri::async_runtime::spawn(async move {
        let url = format!("{SITE}/api/pitwall/board?track={track}&car={car}");
        let Ok(r) = http().get(url).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
        let Ok(v) = r.json::<serde_json::Value>().await else { return };
        let board: Vec<(String, f32)> = v["board"].as_array().map(|a| a.iter().filter_map(|x| Some((x["name"].as_str()?.to_string(), x["ms"].as_f64()? as f32 / 1000.0))).collect()).unwrap_or_default();
        allenamento::set_board(key2, board);
    });
}

/// Messaggio nel registro di diagnosi del sito (se il PC è abbinato): così si vede cosa succede senza screenshot
/// Frasi a voce scritte dal pilota (4/12/2026): salvate in frasi.json
fn custom_phrases_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("frasi.json"))
}
fn load_custom_phrases(app: &AppHandle) {
    let v: Vec<(String, String)> = custom_phrases_path(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    ascolto::set_custom(v);
}
fn save_custom_phrases(app: &AppHandle, v: Vec<(String, String)>) -> Result<(), String> {
    if let Some(p) = custom_phrases_path(app) {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(p, serde_json::to_string(&v).unwrap_or_default()).map_err(|e| e.to_string())?;
    }
    ascolto::set_custom(v);
    Ok(())
}
#[tauri::command]
fn voice_custom_get() -> Vec<(String, String)> {
    ascolto::custom()
}
/// Aggiunge una frase del pilota: niente doppioni e solo parole che il riconoscimento conosce
#[tauri::command]
async fn voice_custom_add(app: AppHandle, phrase: String, action: String) -> Result<String, String> {
    let f = ascolto::normalize(&phrase);
    if f.is_empty() {
        return Err("Scrivi la frase.".into());
    }
    if f.split_whitespace().count() > 8 {
        return Err("Frase troppo lunga: al massimo 8 parole.".into());
    }
    if !controls::ACTIONS.iter().any(|(a, _)| *a == action) && !ascolto::FRASI.iter().any(|(_, a)| *a == action) {
        return Err("Comando non valido.".into());
    }
    if let Some(a) = ascolto::action_of(&f) {
        let name = guide_voice().into_iter().find(|c| c["id"] == a).and_then(|c| c["name"].as_str().map(|s| s.to_string())).unwrap_or(a);
        return Err(format!("«{f}» c'è già: fa «{name}»."));
    }
    let g = f.clone();
    let unknown = tauri::async_runtime::spawn_blocking(move || ascolto::unknown_words(&g)).await.map_err(|e| e.to_string())??;
    if !unknown.is_empty() {
        return Err(format!(
            "Il riconoscimento non conosce {}: {}. Prova con altre parole.",
            if unknown.len() == 1 { "questa parola" } else { "queste parole" },
            unknown.iter().map(|w| format!("«{w}»")).collect::<Vec<_>>().join(", ")
        ));
    }
    let mut v = ascolto::custom();
    v.push((f.clone(), action));
    save_custom_phrases(&app, v)?;
    Ok(f)
}
#[tauri::command]
fn voice_custom_remove(app: AppHandle, phrase: String) -> Result<(), String> {
    let v: Vec<(String, String)> = ascolto::custom().into_iter().filter(|(f, _)| *f != phrase).collect();
    save_custom_phrases(&app, v)
}

/// Scheda Guida (4/12/2026): i comandi di Serena presi dal programma, così la pagina della Guida è sempre aggiornata.
/// Per ogni comando: nome, frasi a voce e se si può mettere su un tasto del volante.
#[tauri::command]
fn guide_voice() -> Vec<serde_json::Value> {
    const EXTRA: &[(&str, &str)] = &[
        ("delta_best", "Delta sul tuo migliore della sessione"),
        ("delta_session", "Delta sul migliore della sessione (di tutti)"),
        ("delta_last", "Delta sul tuo ultimo giro"),
        ("delta_mate", "Delta sul compagno più veloce"),
        ("delta_alltime", "Delta sul tuo migliore di sempre"),
        ("coach", "Chiedi: dove perdo tempo (Coach)"),
        ("passo", "Chiedi: passo degli avversari"),
        ("soste", "Chiedi: soste degli avversari"),
        ("risparmio", "Chiedi: quanta benzina risparmiare"),
        ("margine", "Chiedi: quanto posso rallentare"),
        ("sosta", "Chiedi: quanto dura la sosta"),
        ("seguito", "Chiedi: e poi? (continua dall'ultima domanda)"),
        ("set_no_tempi", "Serena: non dirmi i tempi"),
        ("set_si_tempi", "Serena: dimmi i tempi"),
        ("set_no_distacchi", "Serena: non dirmi i distacchi"),
        ("set_si_distacchi", "Serena: dimmi i distacchi"),
        ("set_normali", "Serena: parla normale"),
        ("set_secco", "Serena: parla corto (secco)"),
        ("set_calmo", "Serena: parla con calma"),
        ("set_sempre", "Serena: parlami anche in curva"),
        ("set_rettilinei", "Serena: parlami sui rettilinei"),
    ];
    let mut order: Vec<&str> = controls::ACTIONS.iter().map(|(k, _)| *k).collect();
    for (k, _) in ascolto::FRASI {
        if !order.contains(k) {
            order.push(k);
        }
    }
    order
        .into_iter()
        .map(|k| {
            let button = controls::ACTIONS.iter().find(|(a, _)| *a == k);
            let name = button.map(|(_, n)| *n).or_else(|| EXTRA.iter().find(|(a, _)| *a == k).map(|(_, n)| *n)).unwrap_or(k);
            let phrases: Vec<&str> = ascolto::FRASI.iter().filter(|(_, a)| *a == k).map(|(f, _)| *f).collect();
            // frasi scritte dal pilota (si vedono a parte)
            let mine: Vec<String> = ascolto::custom().into_iter().filter(|(_, a)| a == k).map(|(f, _)| f).collect();
            serde_json::json!({ "id": k, "name": name, "phrases": phrases, "mine": mine, "button": button.is_some() })
        })
        .collect()
}
/// Scheda Guida: il «?» del popup di un overlay apre la finestra sulla pagina giusta
#[tauri::command]
async fn guide_open(app: AppHandle, page: String) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("show-guide", page);
    }
}

/// Scheda Cruscotto (3/12/2026): configurazione salvata sul PC (dash.json), di base quella di dash-default.json
fn dash_config_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("cruscotto.json"))
}
fn load_dash_config(app: &AppHandle) -> serde_json::Value {
    let default: serde_json::Value = serde_json::from_str(dash::DEFAULT_CONFIG).unwrap_or_default();
    dash_config_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter(|v| v.get("gt").is_some() && v.get("formula").is_some())
        .map(add_coach_page)
        .unwrap_or(default)
}
/// 12/12/2026: la pagina Coach arriva una volta sola anche nei cruscotti già personalizzati (se c'è posto)
fn add_coach_page(mut cfg: serde_json::Value) -> serde_json::Value {
    if cfg.get("coachV1").and_then(|v| v.as_bool()).unwrap_or(false) {
        return cfg;
    }
    let default: serde_json::Value = serde_json::from_str(dash::DEFAULT_CONFIG).unwrap_or_default();
    for cat in ["gt", "formula"] {
        let coach = default[cat]["pages"].as_array().and_then(|p| p.iter().find(|x| x["coach"] == true)).cloned();
        if let (Some(pages), Some(coach)) = (cfg[cat]["pages"].as_array_mut(), coach) {
            if pages.len() < 6 && !pages.iter().any(|x| x["coach"] == true) {
                pages.push(coach);
            }
        }
    }
    cfg["coachV1"] = serde_json::Value::Bool(true);
    cfg
}
#[tauri::command]
fn dash_config_get(app: AppHandle) -> serde_json::Value {
    let cur = dash::CONFIG.lock().unwrap().1.clone();
    if cur.is_null() { load_dash_config(&app) } else { cur }
}
#[tauri::command]
fn dash_config_set(app: AppHandle, cfg: serde_json::Value) -> Result<(), String> {
    if cfg.get("gt").is_none() || cfg.get("formula").is_none() {
        return Err("Configurazione non valida".into());
    }
    if let Some(p) = dash_config_path(&app) {
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(p, cfg.to_string()).map_err(|e| e.to_string())?;
    }
    dash::set_config(cfg);
    Ok(())
}
#[tauri::command]
fn dash_config_default() -> serde_json::Value {
    serde_json::from_str(dash::DEFAULT_CONFIG).unwrap_or_default()
}

/// Idea 41: ultima sessione salvata sul PC (si vede nella scheda In pista)
fn last_session_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("ultima-sessione.json"))
}
fn save_last_session(app: &AppHandle, v: &serde_json::Value) {
    if let Some(p) = last_session_path(app) {
        let _ = std::fs::write(p, v.to_string());
    }
    let _ = app.emit("last-session", ());
}
#[tauri::command]
fn last_session(app: AppHandle) -> Option<serde_json::Value> {
    std::fs::read_to_string(last_session_path(&app)?).ok().and_then(|s| serde_json::from_str(&s).ok())
}
/// ora attuale in secondi (per «Ultima sessione», la data la scrive la finestra)
fn chrono_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Idea 45: frase detta al microfono che i comandi non conoscono → registro del sito, per aggiungere quelle vere
pub fn log_unheard(app: &AppHandle, text: &str) {
    site_log(load_config(app).token, format!("comando a voce non capito: «{text}»"));
}

/// Idea 43 (3/12/2026): impostazioni di Serena salvate nei preset degli overlay
pub fn engineer_value(app: &AppHandle) -> serde_json::Value {
    serde_json::to_value(load_config(app).engineer).unwrap_or_default()
}
pub fn set_engineer_value(app: &AppHandle, v: &serde_json::Value) {
    let Ok(mut s) = serde_json::from_value::<engineer::Settings>(v.clone()) else { return };
    // voce e uscita audio restano quelle del PC
    let cur = load_config(app).engineer;
    s.voice = cur.voice;
    s.out_device = cur.out_device;
    let shared = app.state::<Arc<Shared>>().inner().clone();
    apply_engineer(app, &shared, s);
    push_settings(app);
    let _ = app.emit("engineer-changed", ());
}

fn site_log(token: Option<String>, message: String) {
    let Some(token) = token else { return };
    tauri::async_runtime::spawn(async move {
        let _ = http()
            .post(format!("{SITE}/api/pitwall/log"))
            .bearer_auth(token)
            .json(&serde_json::json!({ "message": message }))
            .send()
            .await;
    });
}

/// Client per parlare con il sito (connessione sicura di Windows)
fn http() -> reqwest::Client {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert("x-pitwall-version", reqwest::header::HeaderValue::from_static(VERSION));
    reqwest::Client::builder().default_headers(headers).timeout(Duration::from_secs(15)).build().unwrap_or_default()
}

/// P2 · Manda al sito le informazioni di sessione con la classifica della gara: il sito trova l'evento e salva i risultati
fn send_results(app: &AppHandle, shared: Arc<Shared>, yaml: String, session_num: i32, official: bool) {
    let Some(token) = load_config(app).token else { return };
    *shared.result.lock().unwrap() = Some("Invio la classifica al sito…".into());
    tauri::async_runtime::spawn(async move {
        let res = http()
            .post(format!("{SITE}/api/pitwall/results"))
            .bearer_auth(token)
            .timeout(Duration::from_secs(60))
            .json(&serde_json::json!({ "yaml": yaml, "sessionNum": session_num, "official": official, "live": true }))
            .send()
            .await;
        let msg = match res {
            Ok(r) => {
                let ok = r.status().is_success();
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let text = v["message"].as_str().or(v["error"].as_str()).unwrap_or("").to_string();
                if ok { format!("✓ {text}") } else { format!("Classifica non inviata: {text}") }
            }
            Err(_) => "Classifica non inviata: sito non raggiungibile".into(),
        };
        *shared.result.lock().unwrap() = Some(msg);
    });
}

/// Legge iRacing due volte al secondo e manda lo stato alla finestra
fn start_reader(app: AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        let mut sdk: Option<irsdk::Irsdk> = None;
        let mut info_rev = -1;
        let (mut track, mut car, mut session) = (String::new(), String::new(), String::new());
        let mut last_lap = -1;
        let mut fuel_at_lap: Option<f32> = None;
        let mut fuel_per_lap: Vec<f32> = Vec::new();
        let mut was_connected = false;
        let mut cars = 0; // auto in pista (per «P8 / 37» sul cruscotto)
        let mut tick: u32 = 0;
        // P2: classifica di fine gara
        let mut cur_yaml = String::new();
        // P13: lunghezza della pista e posizioni delle auto nell'ultimo secondo (per le auto ferme davanti)
        let mut track_len_m: f32 = 0.0;
        // P13: tempo perso con una sosta, imparato dalle soste delle altre auto
        let mut pit_learn = strategia::PitLearn::default();
        let mut mates_pit = compagni::Tracker::default();
        // 12: errori di chi lotta con te, per auto e curva
        let mut rival_errs: std::collections::HashMap<(usize, usize), u32> = Default::default();
        let mut mates_fetch = std::time::Instant::now();
        // F1: battaglia con la stessa auto
        let mut battle = strategia::Battle::default();
        // difesa della posizione: chi ti segue entro un secondo, dove è più forte di te
        let mut defense = strategia::Battle::defender();
        // F32: box automatico (eri in corsia box nel giro prima)
        let mut was_pit_road = false;
        // F27: eri in pista (per il riepilogo quando esci)
        let mut was_on_track = false;
        // F15: replay commentato (giro che si sta guardando, frasi, prossima frase, ultimo punto del giro)
        let mut comment: (i32, Vec<(f64, String)>, usize, f64) = (-1, vec![], 0, 0.0);
        let mut pct_hist: std::collections::VecDeque<Vec<f32>> = Default::default();
        // I7: settori di tutte le auto
        let mut rival_sec = engineer::RivalSectors::default();
        // momenti di chi ti precede e ti segue (4/12/2026): auto → (bandiere, superficie, ultima uscita detta)
        let mut rival_seen: std::collections::HashMap<usize, (u32, i32, Option<std::time::Instant>)> = Default::default();
        let (mut subsession, mut session_num, mut official) = (String::new(), 0, false);
        // numero della sessione di gara del weekend (dallo YAML) e se la sessione in corso è quella: più sicuro del
        // nome della sessione, che durante la gara poteva cambiare (Spa 27/11: momenti cercati solo per 14 letture)
        let mut race_num: Option<i32> = None;
        let mut last_session_name = String::new();
        let mut sent: std::collections::HashSet<String> = Default::default();
        let mut pending: Option<(String, String, i32)> = None; // gara finita ma classifica non ancora ufficiale
        // P4: ingegnere a voce (la voce di Windows vive in questo thread)
        let mut eng = engineer::Engineer::new(voice_dir(&app));
        *DRIVER_FIRST.lock().unwrap() = load_config(&app).driver.unwrap_or_default().split_whitespace().next().unwrap_or("").to_string();
        *shared.voices.lock().unwrap() = eng.voices();
        let mut inc_limit: Option<i32> = None;
        // I9: riparazioni veloci concesse (None = senza limite)
        let mut fast_limit: Option<i32> = None;
        // I11: gara a squadre, chi è al volante (nome, sei tu); I10: primo di classe e doppiati (2 volte al secondo)
        let mut team_now: Option<(String, bool)> = None;
        let (mut leader, mut lapped) = (None, None);
        // P5: pit wall dal vivo
        let mut tracker = live::Tracker::default();
        let mut wall = overlay::muretto::Field::default();
        let mut last_t = 0.0f64;
        let mut live_key = String::new();
        // P6: momenti salienti della gara
        let mut detector = moments::Detector::default();
        // momenti segnati a mano fuori gara (prova, qualifica): solo sul PC, per il replay e le clip
        let mut marks = moments::RaceMoments::default();
        let mut moments_sent_at: Option<std::time::Instant> = None;
        // giri di tutte le sessioni per Analisi
        let mut laprec: Option<laprec::LapRec> = None;
        let mut diario = assetto::Watch::default();
        // P12: pista e auto per cui si è già chiesto il giro del compagno al sito
        let mut mate_asked = String::new();
        loop {
            if sdk.is_none() {
                sdk = irsdk::Irsdk::open();
            }
            let mut st = Status::default();
            let mut close = false;
            if let Some(s) = sdk.as_mut() {
                if s.connected() {
                    st.iracing = true;
                    // Informazioni della sessione (pista, auto, tipo): si rileggono solo quando cambiano
                    if s.session_info_update() != info_rev {
                        info_rev = s.session_info_update();
                        let yaml = s.session_info();
                        track = irsdk::yaml_value(&yaml, "TrackDisplayName", None).unwrap_or_default();
                        *SECTORS.lock().unwrap() = overlay::sectors(&yaml);
                        *TRACK_SHORT.lock().unwrap() = irsdk::yaml_value(&yaml, "TrackDisplayShortName", None).filter(|x| !x.is_empty()).unwrap_or_else(|| track.clone());
                        let idx = irsdk::yaml_value(&yaml, "DriverCarIdx", None).unwrap_or_default();
                        car = irsdk::driver_value(&yaml, &idx, "CarScreenName").unwrap_or_default();
                        let num = s.get("SessionNum").map(|v| v.as_i32()).unwrap_or(0);
                        session = irsdk::session_value(&yaml, num, "SessionType").unwrap_or_default();
                        // diagnosi: se il nome della sessione cambia senza cambiare sessione, si scrive nel registro
                        if session != last_session_name {
                            if !last_session_name.is_empty() {
                                site_log(load_config(&app).token, format!("sessione: «{last_session_name}» → «{session}» (SessionNum {num})"));
                            }
                            last_session_name = session.clone();
                        }
                        subsession = irsdk::yaml_value(&yaml, "SubSessionID", None).unwrap_or_default();
                        // la gara del weekend (anche se si sta guardando un'altra sessione, es. nel replay)
                        let race = irsdk::race_session(&yaml);
                        race_num = race.map(|r| r.0);
                        session_num = race.map(|r| r.0).unwrap_or(num);
                        official = race.map(|r| r.1).unwrap_or(false);
                        cars = (yaml.matches("CarIsPaceCar: 0").count() as i32 - yaml.matches("IsSpectator: 1").count() as i32).max(0);
                        inc_limit = irsdk::yaml_value(&yaml, "IncidentLimit", None).and_then(|v| v.parse().ok());
                        fast_limit = irsdk::yaml_value(&yaml, "FastRepairsLimit", None).and_then(|v| v.parse().ok());
                        team_now = squadra::driver_now(&yaml);
                        assetto::on_info(&yaml, &track, &car);
                        tracker.on_session_info(&yaml);
                        let team_ids = shared.team_ids.lock().unwrap().clone();
                        detector.on_session_info(&yaml, &team_ids, tracker.car_idx.max(0) as usize);
                        if let Some(r) = laprec.as_mut() {
                            r.update_info(&yaml, &team_ids);
                        }
                        track_len_m = irsdk::yaml_value(&yaml, "TrackLength", None)
                            .and_then(|v| v.split_whitespace().next().and_then(|n| n.parse::<f32>().ok()))
                            .map(|km| km * 1000.0)
                            .unwrap_or(0.0);
                        cur_yaml = yaml;
                    }
                    // nuova sessione (controllata a ogni lettura: iRacing può cambiare sessione qualche istante dopo aver
                    // aggiornato i dati, e prima la gara poteva non essere «avviata»): stint da zero, momenti, calendario
                    let num = s.get("SessionNum").map(|v| v.as_i32()).unwrap_or(0);
                    let in_race = race_num == Some(num) || session == "Race";
                    let key = format!("{subsession}-{num}");
                    // 25/12/2026 · gara contro l'AI rifatta partire: stessa sessione ma il tempo torna a zero. Vale come una nuova
                    let now_t = s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0);
                    let replay = s.get("IsReplayPlaying").map(|v| v.as_bool()).unwrap_or(false);
                    if restarted(last_t, now_t, replay) && key == live_key {
                        live_key.clear();
                        eng.restart();
                    }
                    last_t = now_t;
                    if key != live_key && !subsession.is_empty() {
                        live_key = key;
                        session = irsdk::session_value(&cur_yaml, num, "SessionType").unwrap_or_default();
                        tracker.reset();
                        wall.reset();
                        let token = load_config(&app).token;
                        // P6: gara finita (cambio di sessione): si mandano i momenti; nuova gara: si riparte
                        if detector.race.subsession != 0 {
                            site_log(token.clone(), format!("gara finita: {} momenti trovati · {}", detector.race.moments.len(), detector.diag()));
                        }
                        if detector.dirty {
                            detector.dirty = false;
                            send_moments(&app, shared.clone(), detector.race.clone(), true);
                        }
                        marks = moments::RaceMoments { subsession: subsession.parse().unwrap_or(0), session_num: num, track: track.clone(), moments: Vec::new(), session_type: session.clone() };
                        if in_race {
                            detector.start_race(subsession.parse().unwrap_or(0), num, &track);
                            site_log(token, format!("gara iniziata: seguo {} auto del team · {track}", detector.team_count()));
                        } else {
                            detector.race.subsession = 0;
                        }
                        // Analisi: si chiudono i giri della sessione finita e si parte con la nuova
                        if let Some(mut r) = laprec.take() {
                            if let Some(body) = r.take_body(true) {
                                send_session(&app, body);
                            }
                        }
                        let team_ids = shared.team_ids.lock().unwrap().clone();
                        pit_learn.reset();
                        mates_pit.reset();
                        rival_errs.clear();
                        squadra::clear();
                        laprec = Some(laprec::LapRec::start(&cur_yaml, subsession.parse().unwrap_or(0), &session, &team_ids, tracker.car_idx.max(0) as usize));
                        fetch_team(&app, shared.clone());
                        *shared.live_event.lock().unwrap() = None;
                        live_probe(&app, shared.clone(), subsession.parse().unwrap_or(0), session.clone());
                    }
                    if let Some(r) = laprec.as_ref() {
                        // giro del compagno più veloce: per il coach e per il Delta «compagno»
                        let k = r.ref_key();
                        if k != mate_asked && !k.starts_with("0-") && !k.ends_with("-0") {
                            mate_asked = k.clone();
                            *coach::CUR.lock().unwrap() = k;
                            fetch_reference(&app, r.ref_key());
                        }
                    }
                    diario.tick(&app, s, &session);
                    if let Some(r) = laprec.as_mut() {
                        r.tick(s);
                        if let Some(body) = r.take_body(false) {
                            send_session(&app, body);
                        }
                    }
                    // Classifica ufficiale della gara: si manda subito, una volta sola per gara
                    let key = format!("{subsession}-{session_num}");
                    if official && !sent.contains(&key) {
                        send_results(&app, shared.clone(), cur_yaml.clone(), session_num, true);
                        sent.insert(key.clone());
                        pending = None;
                    }
                    if session == "Race" {
                        let state = s.get("SessionState").map(|v| v.as_i32()).unwrap_or(0);
                        if !sent.contains(&key) {
                            if state >= 5 && pending.as_ref().map(|p| p.1.len()) != Some(cur_yaml.len()) {
                                // bandiera a scacchi: tengo da parte la classifica nel caso iRacing venga chiuso prima
                                pending = Some((key, cur_yaml.clone(), session_num));
                            }
                        }
                    } else if let Some((key, yaml, num)) = pending.take() {
                        // si è passati a un'altra sessione senza classifica ufficiale: mando l'ultima vista
                        if sent.insert(key) {
                            send_results(&app, shared.clone(), yaml, num, false);
                        }
                    }
                    st.track = track.clone();
                    st.car = car.clone();
                    st.session = session.clone();
                    st.on_track = s.get("IsOnTrack").map(|v| v.as_bool()).unwrap_or(false);
                    st.lap = s.get("Lap").map(|v| v.as_i32()).unwrap_or(0);
                    // 25/12/2026 · in gara posizione, vicini e distacchi sono quelli della Classifica (cronometro sulla pista): quelli
                    // ufficiali di iRacing cambiano solo sul traguardo, e l'ingegnere parlava con i dati del giro prima
                    wall.tick(s);
                    let my_idx = s.get("PlayerCarIdx").map(|v| v.as_i32()).unwrap_or(-1);
                    let race_now = if my_idx >= 0 { wall.live(s, my_idx as usize, &session) } else { Default::default() };
                    st.position = if race_now.is_empty() { s.get("PlayerCarPosition").map(|v| v.as_i32()).unwrap_or(0) } else { race_now.pos(my_idx as usize) };
                    st.fuel_l = s.get("FuelLevel").map(|v| v.as_f64() as f32).unwrap_or(0.0);
                    st.incidents = s.get("PlayerCarMyIncidentCount").map(|v| v.as_i32()).unwrap_or(0);
                    st.speed_kmh = s.get("Speed").map(|v| (v.as_f64() * 3.6).round() as i32).unwrap_or(0);
                    st.gear = s.get("Gear").map(|v| v.as_i32()).unwrap_or(0);
                    // Consumo medio degli ultimi 5 giri → giri di benzina rimasti
                    if st.lap != last_lap {
                        if let Some(prev) = fuel_at_lap {
                            let used = prev - st.fuel_l;
                            if used > 0.05 && st.lap == last_lap + 1 {
                                fuel_per_lap.push(used);
                                if fuel_per_lap.len() > 5 {
                                    fuel_per_lap.remove(0);
                                }
                            }
                        }
                        fuel_at_lap = Some(st.fuel_l);
                        last_lap = st.lap;
                    }
                    if !fuel_per_lap.is_empty() {
                        let avg = fuel_per_lap.iter().sum::<f32>() / fuel_per_lap.len() as f32;
                        st.fuel_laps = Some(st.fuel_l / avg);
                    }
                    // P3: dati per il cruscotto sul telefono
                    let f = |s: &mut irsdk::Irsdk, k: &str| s.get(k).map(|v| v.as_f64() as f32).unwrap_or(0.0);
                    let delta_ok = s.get("LapDeltaToBestLap_OK").map(|v| v.as_bool()).unwrap_or(false);
                    let positive = |x: f32| if x > 0.0 { Some(x) } else { None };
                    *shared.dash.lock().unwrap() = dash::Dash {
                        connected: true,
                        on_track: st.on_track,
                        gear: st.gear,
                        speed_kmh: st.speed_kmh,
                        rpm: f(s, "RPM"),
                        sl_first: f(s, "PlayerCarSLFirstRPM"),
                        sl_shift: f(s, "PlayerCarSLShiftRPM"),
                        sl_blink: f(s, "PlayerCarSLBlinkRPM"),
                        // il tuo giro pulito più veloce (come il Delta); prima del primo giro pulito quello di iRacing
                        delta: crate::coach::clean_best_delta(f(s, "LapDistPct"), f(s, "LapCurrentLapTime"))
                            .map(|(d, _)| d)
                            .or(if delta_ok { Some(f(s, "LapDeltaToBestLap")) } else { None }),
                        last_lap: positive(f(s, "LapLastLapTime")),
                        best_lap: positive(f(s, "LapBestLapTime")),
                        fuel_l: st.fuel_l,
                        fuel_laps: st.fuel_laps,
                        position: st.position,
                        cars,
                        lap: st.lap,
                        track: st.track.clone(),
                        car: st.car.clone(),
                        // scheda Cruscotto (3/12/2026)
                        lap_cur: f(s, "LapCurrentLapTime"),
                        lap_pct: f(s, "LapDistPct"),
                        sectors: SECTORS.lock().unwrap().clone(),
                        best_clean: crate::coach::clean_best_delta(f(s, "LapDistPct"), f(s, "LapCurrentLapTime")).map(|(_, t)| t),
                        incidents: st.incidents,
                        bias: s.get("dcBrakeBias").map(|v| v.as_f64() as f32),
                        tc: s.get("dcTractionControl").map(|v| v.as_f64() as f32),
                        abs: s.get("dcABS").map(|v| v.as_f64() as f32),
                        map: s.get("dcFuelMixture").or_else(|| s.get("dcEnginePower")).or_else(|| s.get("dcThrottleShape")).map(|v| v.as_f64() as f32),
                        flags: overlay::session_flags(s),
                        pit_road: s.get("OnPitRoad").map(|v| v.as_bool()).unwrap_or(false),
                        limiter: s.get("EngineWarnings").map(|v| v.as_i32() & 0x10 != 0).unwrap_or(false),
                        cat: overlay::current_cat(),
                        ..Default::default()
                    };
                    // P4: distacchi da chi precede e da chi segue (tempo dietro al leader, CarIdxF2Time)
                    let me = s.get("PlayerCarIdx").map(|v| v.as_i32()).unwrap_or(-1);
                    let (mut gap_ahead, mut gap_behind) = (None, None);
                    let (mut ahead_idx, mut behind_idx) = (-1, -1);
                    let mut others: Vec<(String, i32, f32)> = vec![];
                    // F12/F13: tutte le altre auto in classifica (indice, tempo dietro al leader)
                    let mut field: Vec<(usize, f32)> = vec![];
                    let (mut mate_gap, mut mate_pos, mut mate_num) = (None, 0, String::new());
                    let mut my_f2_all = 0.0f32;
                    if me >= 0 && st.position > 0 && !race_now.is_empty() {
                        my_f2_all = race_now.get(me as usize).map_or(0.0, |c| c.f2);
                        for i in (0..64).filter(|i| *i != me as usize) {
                            let Some(c) = race_now.get(i).filter(|c| c.pos > 0) else { continue };
                            if let Some((num, _, _, rare)) = overlay::car_brief(i) {
                                // V2: il compagno più vicino in classifica
                                if rare && (mate_pos == 0 || (c.pos - st.position).abs() < (mate_pos - st.position).abs()) {
                                    (mate_gap, mate_pos, mate_num) = (c.gap, c.pos, num.clone());
                                }
                                others.push((num, c.pos, c.f2));
                                field.push((i, c.f2));
                            }
                        }
                        let near = |p: i32| race_now.at(p).map(|(i, c)| (i as i32, c.gap.map(f32::abs).filter(|g| *g < 600.0)));
                        if let Some(x) = near(st.position - 1) {
                            (ahead_idx, gap_ahead) = x;
                        }
                        if let Some(x) = near(st.position + 1) {
                            (behind_idx, gap_behind) = x;
                        }
                    } else if me >= 0 && st.position > 0 {
                        let my_f2 = s.get_at("CarIdxF2Time", me as usize).map(|v| v.as_f64() as f32).unwrap_or(0.0);
                        for i in 0..64 {
                            let Some(p) = s.get_at("CarIdxPosition", i).map(|v| v.as_i32()) else { break };
                            let f2 = s.get_at("CarIdxF2Time", i).map(|v| v.as_f64() as f32).unwrap_or(0.0);
                            my_f2_all = my_f2;
                            if i != me as usize && p > 0 {
                                if let Some((num, _, _, rare)) = overlay::car_brief(i) {
                                    // V2: il compagno più vicino in classifica
                                    if rare && (mate_pos == 0 || (p - st.position).abs() < (mate_pos - st.position).abs()) {
                                        (mate_gap, mate_pos, mate_num) = (Some(my_f2 - f2), p, num.clone());
                                    }
                                    others.push((num, p, f2));
                                    field.push((i, f2));
                                }
                            }
                            if p == st.position - 1 {
                                gap_ahead = Some(my_f2 - f2).filter(|g| *g > 0.0 && *g < 600.0);
                                ahead_idx = i as i32;
                            } else if p == st.position + 1 {
                                gap_behind = Some(f2 - my_f2).filter(|g| *g > 0.0 && *g < 600.0);
                                behind_idx = i as i32;
                            }
                        }
                    }
                    // Momenti di chi ti precede e ti segue (idea di Gianluca del 4/12/2026), solo in gara
                    let mut rival_news: Vec<(String, bool, bool)> = vec![];
                    if session == "Race" {
                        for (idx, ahead) in [(ahead_idx, true), (behind_idx, false)] {
                            if idx < 0 {
                                continue;
                            }
                            let i = idx as usize;
                            let flags = s.get_at("CarIdxSessionFlags", i).map(|v| v.as_i32() as u32).unwrap_or(0);
                            let surf = s.get_at("CarIdxTrackSurface", i).map(|v| v.as_i32()).unwrap_or(-1);
                            let Some(prev) = rival_seen.get(&i).copied() else {
                                // auto appena arrivata davanti o dietro: si parte da come è adesso
                                rival_seen.insert(i, (flags, surf, None));
                                continue;
                            };
                            let num = overlay::car_brief(i).map(|c| c.0).unwrap_or_default();
                            let who = match (num.is_empty(), ahead) {
                                (true, true) => "Chi ti precede".to_string(),
                                (true, false) => "Chi ti segue".to_string(),
                                (false, true) => format!("Il {num} davanti"),
                                (false, false) => format!("Il {num} dietro"),
                            };
                            let new = flags & !prev.0;
                            if new & 0x20000 != 0 {
                                rival_news.push((format!("{who} è squalificato"), true, false));
                            } else if new & 0x10000 != 0 {
                                rival_news.push((format!("{who} ha una penalità: deve passare dai box"), true, false));
                            } else if new & 0x100000 != 0 {
                                rival_news.push((format!("{who} ha danni: deve fermarsi ai box"), true, false));
                            } else if new & 0x80000 != 0 {
                                rival_news.push((format!("{who} ha un avvertimento della direzione gara"), false, false));
                            }
                            let mut said = prev.2;
                            // uscita di pista: da pista (3) a fuori (0), al massimo una frase ogni 20 secondi per auto
                            if prev.1 == 3 && surf == 0 && said.map_or(true, |t| t.elapsed() > Duration::from_secs(20)) {
                                said = Some(std::time::Instant::now());
                                let pct = s.get_at("CarIdxLapDistPct", i).map(|v| v.as_f64()).unwrap_or(-1.0);
                                let corner = crate::coach::current_plan().and_then(|plan| {
                                    plan.zones.iter().position(|z| pct >= z.s - 0.01 && pct <= z.e + 0.02).or_else(|| plan.zones.iter().rposition(|z| z.s <= pct))
                                });
                                let text = match corner {
                                    Some(c) => format!("{who} è andato fuori in curva {}", c + 1),
                                    None => format!("{who} è andato fuori pista"),
                                };
                                // 12 · duello: chi è davanti sbaglia sempre nello stesso punto
                                let n = corner.map_or(0, |c| {
                                    let n = rival_errs.entry((i, c)).or_insert(0);
                                    *n += 1;
                                    *n
                                });
                                match corner {
                                    Some(c) if n >= 2 && ahead => rival_news.push((format!("{who} ha sbagliato {n} volte in curva {}: lì puoi provarci", c + 1), true, true)),
                                    _ => rival_news.push((text, false, true)),
                                }
                            }
                            rival_seen.insert(i, (flags, surf, said));
                        }
                    } else {
                        rival_seen.clear();
                        rival_errs.clear();
                    }
                    // P13: auto ferma o lentissima in pista davanti (entro 800 m), dalle posizioni di un secondo fa
                    let mut slow_ahead_m: Option<f32> = None;
                    let mut faster_behind: Option<f32> = None;
                    // 20: l'auto più vicina in pista davanti e dietro (secondi), di qualsiasi classe e giro
                    let (mut near_ahead_s, mut near_behind_s): (Option<f32>, Option<f32>) = (None, None);
                    // I2 (21/12/2026): chi arriva a doppiarti (o di una classe più veloce), per «Bandiera blu: arriva il 33»
                    let mut blue_by = String::new();
                    let mut traffic_ahead_s: Option<f32> = None;
                    if me >= 0 && track_len_m > 0.0 {
                        let pcts: Vec<f32> = (0..64).map(|i| s.get_at("CarIdxLapDistPct", i).map(|v| v.as_f64() as f32).unwrap_or(-1.0)).collect();
                        let best = f(s, "LapBestLapTime");
                        if best > 0.0 && pcts[me as usize] >= 0.0 {
                            for i in (0..64).filter(|i| *i != me as usize && pcts[*i] >= 0.0) {
                                if s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false) {
                                    continue;
                                }
                                let ahead = (pcts[i] - pcts[me as usize]).rem_euclid(1.0) * best;
                                near_ahead_s = Some(near_ahead_s.map_or(ahead, |x| x.min(ahead)));
                                near_behind_s = Some(near_behind_s.map_or(best - ahead, |x| x.min(best - ahead)));
                            }
                        }
                        if pct_hist.len() >= 20 {
                            let old = &pct_hist[0];
                            let mine = pcts[me as usize];
                            for i in 0..64 {
                                if i == me as usize || pcts[i] < 0.0 || old[i] < 0.0 || mine < 0.0 {
                                    continue;
                                }
                                let surf = s.get_at("CarIdxTrackSurface", i).map(|v| v.as_i32()).unwrap_or(-1);
                                let pit = s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false);
                                if surf != 3 || pit {
                                    continue; // solo auto in pista, non ai box
                                }
                                let mut moved = pcts[i] - old[i];
                                if moved < -0.5 {
                                    moved += 1.0;
                                }
                                if (moved * track_len_m).abs() > 8.0 {
                                    continue; // più di ~30 km/h: si muove
                                }
                                let mut d = pcts[i] - mine;
                                if d < 0.0 {
                                    d += 1.0;
                                }
                                let m = d * track_len_m;
                                if m > 30.0 && m < 800.0 {
                                    slow_ahead_m = Some(slow_ahead_m.map_or(m, |x| x.min(m)));
                                }
                            }
                        }
                        // Traffico in qualifica (2/12/2026): auto in pista davanti entro 3 secondi e più lenta di te
                        let my_ms = st.speed_kmh as f32 / 3.6;
                        if pct_hist.len() >= 20 && my_ms > 15.0 {
                            let old = &pct_hist[0];
                            let mine = pcts[me as usize];
                            let wrap = |x: f32| if x < -0.5 { x + 1.0 } else { x };
                            let my_moved = wrap(mine - old[me as usize]);
                            for i in 0..64 {
                                if i == me as usize || pcts[i] < 0.0 || old[i] < 0.0 || mine < 0.0 {
                                    continue;
                                }
                                if s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false) {
                                    continue;
                                }
                                let mut d = pcts[i] - mine;
                                if d < 0.0 {
                                    d += 1.0;
                                }
                                let m = d * track_len_m;
                                let secs = m / my_ms;
                                if m > 5.0 && secs < 3.0 && wrap(pcts[i] - old[i]) < my_moved * 0.9 {
                                    traffic_ahead_s = Some(traffic_ahead_s.map_or(secs, |x: f32| x.min(secs)));
                                }
                            }
                        }
                        // P13: auto di una classe più veloce dietro di te in pista (entro il 20% del giro)
                        let my_class = overlay::car_brief(me as usize).map(|c| (c.1, c.2));
                        if let Some((my_cls, my_lap)) = my_class.filter(|c| c.1 > 0.0) {
                            for i in 0..64 {
                                if i == me as usize || pcts[i] < 0.0 || pcts[me as usize] < 0.0 {
                                    continue;
                                }
                                let Some((_, cls, lap, _)) = overlay::car_brief(i) else { continue };
                                if cls == my_cls || lap <= 0.0 || lap > my_lap - 1.0 {
                                    continue;
                                }
                                if s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false) {
                                    continue;
                                }
                                let mut d = pcts[me as usize] - pcts[i];
                                if d < 0.0 {
                                    d += 1.0;
                                }
                                if d < 0.2 {
                                    let secs = d * lap; // tempo che gli serve per arrivare dove sei tu
                                    faster_behind = Some(faster_behind.map_or(secs, |x: f32| x.min(secs)));
                                }
                            }
                        }
                        // I2: auto più vicina dietro di te in pista (entro l'8% del giro) con più giri fatti o di una classe più veloce
                        if pcts[me as usize] >= 0.0 {
                            let my_laps = s.get_at("CarIdxLapCompleted", me as usize).map(|v| v.as_i32()).unwrap_or(0);
                            let my_cls = overlay::car_brief(me as usize).map(|c| (c.1, c.2));
                            let mut best: Option<(f32, String)> = None;
                            for i in 0..64 {
                                if i == me as usize || pcts[i] < 0.0 || s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false) {
                                    continue;
                                }
                                let mut d = pcts[me as usize] - pcts[i];
                                if d < 0.0 {
                                    d += 1.0;
                                }
                                if d > 0.08 {
                                    continue;
                                }
                                let laps = s.get_at("CarIdxLapCompleted", i).map(|v| v.as_i32()).unwrap_or(0);
                                let Some((num, cls, lap, _)) = overlay::car_brief(i) else { continue };
                                let faster_class = my_cls.is_some_and(|(c, l)| cls != c && lap > 0.0 && l > 0.0 && lap < l - 1.0);
                                if (laps > my_laps || faster_class) && best.as_ref().map_or(true, |b| d < b.0) {
                                    best = Some((d, num));
                                }
                            }
                            blue_by = best.map(|b| b.1).unwrap_or_default();
                        }
                        let starts = SECTORS.lock().unwrap().clone();
                        let pit: Vec<bool> = (0..64).map(|i| s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false)).collect();
                        rival_sec.update(&starts, &pcts, s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0), &pit);
                        pct_hist.push_back(pcts);
                        if pct_hist.len() > 20 {
                            pct_hist.pop_front();
                        }
                    }
                    // I10 · primo di classe e doppiati, dai giri fatti da ogni auto (giro in corso + posizione nel giro)
                    if session != "Race" || me < 0 {
                        (leader, lapped) = (None, None);
                    } else if tick % 10 == 0 {
                        let mut list: Vec<(usize, squadra::Car)> = vec![];
                        for i in 0..64 {
                            let pct = s.get_at("CarIdxLapDistPct", i).map(|v| v.as_f64()).unwrap_or(-1.0);
                            let Some((pos, prog)) = race_now.get(i).filter(|c| c.pos > 0 && pct >= 0.0).and_then(|c| Some((c.pos, c.prog?))) else { continue };
                            let Some((num, class, _, _)) = overlay::car_brief(i) else { continue };
                            let track = s.get_at("CarIdxTrackSurface", i).map(|v| v.as_i32()).unwrap_or(-1) == 3 && !s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false);
                            list.push((i, squadra::Car { num, prog, pace: pit_learn.pace(i).map(|p| p.0), class, class_pos: 0, pos, track }));
                        }
                        // posizione di classe contata qui: vale anche con le classi della lega
                        list.sort_by_key(|(_, c)| c.pos);
                        let mut count: std::collections::HashMap<i32, i32> = Default::default();
                        for (_, c) in list.iter_mut() {
                            let n = count.entry(c.class).or_insert(0);
                            *n += 1;
                            c.class_pos = *n;
                        }
                        let mine = list.iter().position(|(i, _)| *i == me as usize).map(|k| list.remove(k).1);
                        let others: Vec<squadra::Car> = list.into_iter().map(|(_, c)| c).collect();
                        leader = mine.as_ref().and_then(|m| squadra::leader(m, &others));
                        lapped = mine.as_ref().and_then(|m| squadra::lapped(m, &others, &SECTORS.lock().unwrap()));
                    }
                    // I12 · box dei compagni: ingresso, sosta e uscita da iRacing, benzina dal sito
                    let mut mates = vec![];
                    if session == "Race" && me >= 0 && s.get("SessionState").map(|v| v.as_i32()) == Some(4) {
                        let rare: Vec<_> = overlay::rare_cars().into_iter().filter(|c| c.0 != me as usize).collect();
                        if !rare.is_empty() {
                            // giri fatti da ogni auto: posizioni e distacchi giusti anche subito dopo una sosta
                            let progs: Vec<Option<f64>> = (0..64)
                                .map(|i| {
                                    s.get_at("CarIdxLapDistPct", i).map(|v| v.as_f64()).filter(|p| *p >= 0.0)?;
                                    race_now.get(i).filter(|c| c.pos > 0)?.prog
                                })
                                .collect();
                            let mine = progs[me as usize];
                            let seen: Vec<compagni::Seen> = rare
                                .into_iter()
                                .filter(|c| c.0 < 64)
                                .map(|(idx, num, name)| {
                                    let prog = progs[idx];
                                    let live = spotter::live_of(idx).unwrap_or_default();
                                    compagni::Seen {
                                        idx,
                                        num,
                                        name,
                                        pit: s.get_at("CarIdxOnPitRoad", idx).map(|v| v.as_bool()).unwrap_or(false),
                                        // CarIdxTrackSurface 1 = in piazzola
                                        stall: s.get_at("CarIdxTrackSurface", idx).map(|v| v.as_i32()) == Some(1),
                                        prog,
                                        pos: prog.map_or(0, |p| 1 + progs.iter().flatten().filter(|x| **x > p).count() as i32),
                                        ahead: prog.zip(mine).map(|(a, b)| a - b),
                                        fuel: live.fuel,
                                        per_lap: live.per_lap,
                                    }
                                })
                                .collect();
                            let lap_s = pit_learn.pace(me as usize).map(|p| p.0).or_else(|| Some(f(s, "LapBestLapTime")).filter(|x| *x > 0.0));
                            mates = mates_pit.step(s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0), lap_s, &seen);
                            // ogni 10 secondi, ogni 4 se un compagno è ai box o è appena uscito
                            let busy = mates.iter().any(|m| m.pit.is_some() || m.out.is_some_and(|o| o < 30.0));
                            if st.on_track && mates_fetch.elapsed().as_secs() >= if busy { 4 } else { 10 } {
                                mates_fetch = std::time::Instant::now();
                                spotter::fetch(&app, subsession.parse().unwrap_or(0));
                            }
                        }
                    }
                    // I11 · gara a squadre: chi guida (se sei in pista sei tu) e il piano dei turni
                    let team = team_now.as_ref().map(|(name, mine)| {
                        let (turns, mate) = squadra::site();
                        squadra::Team { driver: name.clone(), me: *mine || st.on_track, turns, mate }
                    });
                    let my_fuel = if fuel_per_lap.is_empty() { None } else { Some(fuel_per_lap.iter().sum::<f32>() / fuel_per_lap.len() as f32) };
                    // appena salito non hai ancora un consumo tuo: vale quello del compagno
                    let fuel_avg = my_fuel.or_else(|| team.as_ref().and_then(|x| x.mate.as_ref()).and_then(|m| m.fuel_per_lap));
                    let laps_remain = s.get("SessionLapsRemainEx").map(|v| v.as_i32()).filter(|v| *v >= 0 && *v < 32000);
                    let time_remain = s.get("SessionTimeRemain").map(|v| v.as_f64()).filter(|v| *v > 0.0 && *v < 86_400.0);
                    let tele = engineer::Tele {
                        session: session.clone(),
                        on_track: st.on_track,
                        on_pit_road: s.get("OnPitRoad").map(|v| v.as_bool()).unwrap_or(false),
                        lap_completed: s.get("LapCompleted").map(|v| v.as_i32()).unwrap_or(0),
                        last_lap: f(s, "LapLastLapTime"),
                        best_lap: f(s, "LapBestLapTime"),
                        fuel_l: st.fuel_l,
                        fuel_per_lap: fuel_avg,
                        position: st.position,
                        laps_remain,
                        time_remain: if laps_remain.is_some() { None } else { time_remain },
                        flags: overlay::session_flags(s),
                        // I11: nelle gare a squadre il limite vale per la squadra
                        incidents: if team.is_some() { s.get("PlayerCarTeamIncidentCount").map(|v| v.as_i32()).unwrap_or(st.incidents) } else { st.incidents },
                        inc_limit,
                        // CarLeftRight: 0 spento, 1 libero, 2+ auto affiancate
                        car_alongside: s.get("CarLeftRight").map(|v| v.as_i32() >= 2).unwrap_or(false),
                        car_lr: s.get("CarLeftRight").map(|v| v.as_i32()).unwrap_or(0),
                        lap_pct: s.get("LapDistPct").map(|v| v.as_f64() as f32).unwrap_or(-1.0),
                        lap_cur: s.get("LapCurrentLapTime").map(|v| v.as_f64() as f32).unwrap_or(0.0),
                        session_state: s.get("SessionState").map(|v| v.as_i32()).unwrap_or(0),
                        throttle: f(s, "Throttle"),
                        brake: f(s, "Brake"),
                        steer: f(s, "SteeringWheelAngle"),
                        gap_ahead,
                        gap_behind,
                        speed_kmh: st.speed_kmh as f32,
                        slow_ahead_m,
                        traffic_ahead_s,
                        track_short: TRACK_SHORT.lock().unwrap().clone(),
                        rival_news,
                        blue_by,
                        engine_warn: s.get("EngineWarnings").map(|v| v.as_i32()).unwrap_or(0),
                        // I2: gomma più consumata (0–1 = quanta ne resta), iRacing la aggiorna ai box
                        tyre_wear: ["LF", "RF", "LR", "RR"]
                            .iter()
                            .flat_map(|w| ["L", "M", "R"].map(|z| f(s, &format!("{w}wear{z}"))))
                            .filter(|x| *x > 0.0)
                            .fold(None, |m: Option<f32>, x| Some(m.map_or(x, |m| m.min(x)))),
                        ahead_idx,
                        // I3: chi è davanti o dietro in classifica è in corsia box (undercut e overcut)
                        ahead_pit: ahead_idx >= 0 && s.get_at("CarIdxOnPitRoad", ahead_idx as usize).map(|v| v.as_bool()).unwrap_or(false),
                        behind_pit: behind_idx >= 0 && s.get_at("CarIdxOnPitRoad", behind_idx as usize).map(|v| v.as_bool()).unwrap_or(false),
                        behind_idx,
                        my_secs: rival_sec.avg(me),
                        ahead_secs: rival_sec.avg(ahead_idx),
                        behind_secs: rival_sec.avg(behind_idx),
                        repair_left: f(s, "PitRepairLeft").max(0.0),
                        opt_repair_left: f(s, "PitOptRepairLeft").max(0.0),
                        fast_repairs_left: fast_limit.map(|l| (l - s.get("PlayerCarFastRepairsUsed").map(|v| v.as_i32()).unwrap_or(0)).max(0)),
                        my_tyre_dry: (me >= 0).then(|| s.get_at("CarIdxTireCompound", me as usize).map(|v| v.as_i32())).flatten().filter(|c| *c >= 0).map(|c| c == 0),
                        field_best: (0..64).filter_map(|i| s.get_at("CarIdxBestLapTime", i).map(|v| v.as_f64() as f32)).filter(|x| *x > 0.0).reduce(f32::min),
                        mates,
                        mate_gap,
                        mate_pos,
                        mate_num,
                        track_temp: s.get("TrackTempCrew").or_else(|| s.get("TrackTemp")).map(|v| v.as_f64() as f32),
                        air_temp: s.get("AirTemp").map(|v| v.as_f64() as f32),
                        forecast: (session == "Race" && st.position > 0 && me >= 0)
                            .then(|| {
                                let my_pace = pit_learn.pace(me as usize)?.0;
                                let per = if fuel_per_lap.is_empty() { None } else { Some(fuel_per_lap.iter().sum::<f32>() / fuel_per_lap.len() as f32) };
                                let remain = laps_remain.map(|r| r as f32).or_else(|| time_remain.map(|t| (t as f32 / my_pace).ceil() + 1.0))?;
                                let tank = irsdk::yaml_value(&cur_yaml, "DriverCarFuelMaxLtr", None).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
                                let need = per.map(|p| (remain + 0.3) * p - st.fuel_l).unwrap_or(0.0);
                                let my_left = if need > 0.0 && tank > 0.0 { (need / tank).ceil() as i32 } else { 0 };
                                let loss = pit_learn.loss().unwrap_or(25.0);
                                let my_stops = pit_learn.stops(me as usize).unwrap_or(0);
                                let cars: Vec<(f32, Option<f32>, i32)> = field.iter().map(|(i, f2)| (*f2, pit_learn.pace(*i).map(|p| p.0), pit_learn.stops(*i).unwrap_or(0))).collect();
                                let pos = strategia::predict((my_f2_all, my_pace, my_stops), &cars, remain, my_left, loss, 0.0);
                                let better = strategia::predict((my_f2_all, my_pace, my_stops), &cars, remain, my_left, loss, 0.3);
                                Some((pos, better))
                            })
                            .flatten(),
                        my_f2: my_f2_all,
                        my_pace: if me >= 0 { pit_learn.pace(me as usize).map(|p| p.0).unwrap_or(0.0) } else { 0.0 },
                        field: if session == "Race" { field.iter().map(|(i, f2)| (*f2, pit_learn.pace(*i).map(|p| p.0), pit_learn.stops(*i).unwrap_or(0))).collect() } else { vec![] },
                        team_event: shared.live_event.lock().unwrap().is_some(),
                        off_track: s.get("PlayerTrackSurface").map(|v| v.as_i32()).unwrap_or(-1) == 0,
                        // «TrackPitSpeedLimit: 80.00 kph»; EngineWarnings 0x10 = limitatore acceso
                        pit_limit_kmh: irsdk::yaml_value(&cur_yaml, "TrackPitSpeedLimit", None).and_then(|v| v.split_whitespace().next().and_then(|n| n.parse::<f32>().ok())),
                        limiter_on: s.get("EngineWarnings").map(|v| v.as_i32() & 0x10 != 0).unwrap_or(false),
                        tyre_gap: (session == "Race" && me >= 0)
                            .then(|| {
                                // F13: confronto tra chi ha gomme diverse dalle tue (ultimo giro buono)
                                let mut comp = |i: usize| s.get_at("CarIdxTireCompound", i).map(|v| v.as_i32()).unwrap_or(-1);
                                let mine = comp(me as usize);
                                if mine < 0 {
                                    return None;
                                }
                                let (mut same, mut diff) = (vec![], vec![]);
                                for (i, _) in &field {
                                    let (c, l) = (comp(*i), pit_learn.last_lap(*i));
                                    if let (true, Some(l)) = (c >= 0, l) {
                                        if c == mine { same.push(l) } else { diff.push(l) }
                                    }
                                }
                                if let Some(l) = pit_learn.last_lap(me as usize) {
                                    same.push(l);
                                }
                                if same.len() < 2 || diff.len() < 2 {
                                    return None;
                                }
                                let avg = |v: &Vec<f32>| v.iter().sum::<f32>() / v.len() as f32;
                                Some((avg(&same) - avg(&diff), mine == 0))
                            })
                            .flatten(),
                        rejoin: (session == "Race" && st.position > 0).then(|| {
                            let (loss, learned) = pit_learn.loss().map(|l| (l, true)).unwrap_or((25.0, false));
                            *overlay::PIT_LOSS.lock().unwrap() = Some(loss);
                            let (pos, ahead, behind) = strategia::rejoin(my_f2_all, loss, &others);
                            engineer::Rejoin { pos, ahead, behind, loss, learned }
                        }),
                        faster_behind,
                        near_ahead_s,
                        near_behind_s,
                        tank_l: irsdk::yaml_value(&cur_yaml, "DriverCarFuelMaxLtr", None).and_then(|v| v.parse::<f32>().ok()).map(|m| m * irsdk::yaml_value(&cur_yaml, "DriverCarMaxFuelPct", None).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0)).filter(|t| *t > 0.0),
                        ahead_num: if ahead_idx >= 0 { overlay::car_brief(ahead_idx as usize).map(|c| c.0).unwrap_or_default() } else { String::new() },
                        behind_num: if behind_idx >= 0 { overlay::car_brief(behind_idx as usize).map(|c| c.0).unwrap_or_default() } else { String::new() },
                        ahead_pace: if ahead_idx >= 0 { pit_learn.pace(ahead_idx as usize) } else { None },
                        behind_pace: if behind_idx >= 0 { pit_learn.pace(behind_idx as usize) } else { None },
                        ahead_stops: if ahead_idx >= 0 && session == "Race" { pit_learn.stops(ahead_idx as usize) } else { None },
                        behind_stops: if behind_idx >= 0 && session == "Race" { pit_learn.stops(behind_idx as usize) } else { None },
                        my_stops: if me >= 0 && session == "Race" { pit_learn.stops(me as usize) } else { None },
                        wetness: s.get("TrackWetness").map(|v| v.as_i32()).unwrap_or(0),
                        declared_wet: s.get("WeatherDeclaredWet").map(|v| v.as_bool()).unwrap_or(false),
                        leader: leader.clone(),
                        lapped: lapped.clone(),
                        team,
                    };
                    let settings = shared.engineer.lock().unwrap().clone();
                    eng.update(&tele, &settings);
                    // 25/12/2026 · nel registro della gara anche le frasi dette, con posizione e distacchi di quel momento
                    let said = eng.take_spoken();
                    if session == "Race" && tele.session_state >= 4 && !said.is_empty() {
                        if let Ok(dir) = app.path().app_config_dir() {
                            let near = |i: i32, g: Option<f32>| serde_json::json!([i, g.map(|g| (g as f64 * 100.0).round() / 100.0)]);
                            for (text, waited) in said {
                                overlay::log_voice(&dir, serde_json::json!({
                                    "t": (now_t * 10.0).round() / 10.0, "voce": text, "attesa": (waited as f64 * 10.0).round() / 10.0,
                                    "pos": tele.position, "davanti": near(tele.ahead_idx, tele.gap_ahead), "dietro": near(tele.behind_idx, tele.gap_behind),
                                }));
                            }
                        }
                    }
                    // scheda Cruscotto: distacchi, giri e tempo che restano, limite incidenti, temperature
                    {
                        let mut d = shared.dash.lock().unwrap();
                        d.gap_ahead = tele.gap_ahead;
                        d.gap_behind = tele.gap_behind;
                        d.laps_togo = tele.laps_remain;
                        d.time_remain = tele.time_remain;
                        d.inc_limit = tele.inc_limit;
                        d.track_temp = tele.track_temp;
                        d.air_temp = tele.air_temp;
                    }
                    // comando rapido: risposta subito, anche con l'ingegnere spento
                    let ask = ASK.lock().unwrap().take();
                    // I4 · «e poi?»: si continua dall'ultimo argomento chiesto
                    let ask = ask.map(|w| if w == "seguito" { follow_up(&LAST_TOPIC.lock().unwrap()) } else { w });
                    if let Some(w) = ask.as_ref().filter(|w| w.as_str() != "ripeti" && !w.contains("piano_") && !w.contains("_piano")) {
                        *LAST_TOPIC.lock().unwrap() = w.clone();
                    }
                    if let Some(what) = ask {
                        let text = match what.as_str() {
                            // I5 · consiglio per la sosta
                            "consiglio_box" => engineer::pit_advice(&tele, eng.tyre_drop(), settings.auto_pit_margin).unwrap_or_else(|| match tele.fuel_per_lap {
                                Some(p) if p > 0.05 => "Non serve fermarsi: la benzina basta fino alla fine".into(),
                                _ => "Il consumo lo so dopo un paio di giri".into(),
                            }),
                            // 29 · piani di sosta: chiederli e cambiarli
                            "strategia" => eng.piani.text(&tele),
                            "piano_uno" | "piano_due" | "cambia_piano" => match eng.piani.scegli(&tele, &what) {
                                (x, true) => frasi::ricevuto(&x),
                                (x, false) => x,
                            },
                            "prendere" => eng.catch_answer(&tele),
                            "davanti" => eng.rival_text(&tele, true),
                            "dietro" => eng.rival_text(&tele, false),
                            "ripeti" => eng.last_text(),
                            // F29 · margine su chi segue; F31 · sosta prevista
                            "margine" => engineer::manage_text(&tele, None).unwrap_or_else(|| "Non hai margine per rallentare".into()),
                            "sosta" => engineer::stop_text(&tele).unwrap_or_else(|| "La sosta la calcolo in gara".into()),
                            // F12 · previsione dell'arrivo
                            // idea 18 (3/12/2026): riassunto della gara a richiesta
                            "riassunto" => engineer::summary_text(&tele, eng.tyre_drop()),
                            "previsione" => engineer::forecast_text(&tele).unwrap_or_else(|| "La previsione la faccio in gara, dopo qualche giro".into()),
                            // F17 · gomme
                            "gomme" => match eng.tyre_drop() {
                                Some((d, n)) if d >= 0.2 => format!("Gomme: dopo {n} giri sei {} decimi più lento di inizio stint", (d * 10.0).round() as i32),
                                Some((_, n)) => format!("Gomme ancora buone dopo {n} giri"),
                                None => "Per le gomme servono almeno 6 giri dello stint".into(),
                            },
                            // D7 · risparmio benzina
                            "risparmio" => engineer::Engineer::save_text(&tele).unwrap_or_else(|| "Il consumo lo so dopo un paio di giri".into()),
                            "coach" => coach::LAST.lock().unwrap().clone().unwrap_or_else(|| "Nessun consiglio per ora: fai qualche giro pulito in prova".into()),
                            _ => engineer::answer(&tele, &what),
                        };
                        if !text.is_empty() {
                            eng.apply(&settings);
                            eng.say_now(&text);
                        }
                    }
                    // F1 · contagiri delle battaglie (in gara, con un'auto entro un secondo davanti o dietro)
                    if session == "Race" {
                        let rival = if tele.gap_ahead.is_some_and(|g| g < 1.0) { tele.ahead_idx } else if tele.gap_behind.is_some_and(|g| g < 1.0) { tele.behind_idx } else { -1 };
                        let zones: Vec<(f64, f64)> = coach::current_plan().map(|p| p.zones.iter().map(|z| (z.s, z.e)).collect()).unwrap_or_default();
                        let pct = |s: &mut irsdk::Irsdk, i: i32| if i >= 0 { s.get_at("CarIdxLapDistPct", i as usize).map(|v| v.as_f64()).unwrap_or(-1.0) } else { -1.0 };
                        let (mp, rp) = (pct(s, me), pct(s, rival));
                        let num = if rival >= 0 { overlay::car_brief(rival as usize).map(|c| c.0).unwrap_or_default() } else { String::new() };
                        let st_t = s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0);
                        if let Some(text) = battle.update(if rp >= 0.0 { rival } else { -1 }, &num, mp, rp, st_t, &zones, tele.lap_completed) {
                            eng.battle_tip(text);
                        }
                        // difesa: l'auto dietro, quando non è già lei la battaglia seguita sopra
                        let chaser = if tele.gap_behind.is_some_and(|g| g < 1.0) && tele.behind_idx != rival { tele.behind_idx } else { -1 };
                        let cp = pct(s, chaser);
                        let cnum = if chaser >= 0 { overlay::car_brief(chaser as usize).map(|c| c.0).unwrap_or_default() } else { String::new() };
                        if let Some(text) = defense.update(if cp >= 0.0 { chaser } else { -1 }, &cnum, mp, cp, st_t, &zones, tele.lap_completed) {
                            eng.battle_tip(text);
                        }
                    }
                    // P13: dati per l'overlay «Stratega», una volta al secondo
                    if tick % 20 == 0 {
                        overlay::push_stratega(&app, eng.view(&tele));
                    }
                    // P12: consiglio del coach dopo un tuo giro pulito (fuori gara)
                    let tip = coach::OUT.lock().unwrap().take();
                    if let Some(text) = tip {
                        if settings.coach && settings.enabled {
                            if tele.session == "Race" {
                                eng.race_tip(text, &tele, &settings);
                            } else {
                                eng.coach_tip(text);
                            }
                        }
                    }
                    // P5: pit wall dal vivo ogni 2 secondi (acceso a mano, o in automatico nelle gare del calendario)
                    let manual = *shared.live_manual.lock().unwrap();
                    let auto = !load_config_cached(&app, tick).pitwall_auto_off;
                    let event = shared.live_event.lock().unwrap().clone();
                    let on = manual || (auto && event.is_some());
                    // F24 · telemetria dal vivo per il box: 10 punti al secondo
                    if on && tick % 2 == 0 {
                        tracker.sample(f(s, "Throttle"), f(s, "Brake"), st.speed_kmh as f32, st.gear);
                    }
                    // I11 · gara a squadre e guida un compagno: i suoi dati li manda il suo PC; qui si chiedono solo il piano dei
                    // turni e la sua benzina, ogni 20 secondi (prima chi aspettava scriveva sopra i dati di chi guidava)
                    let waiting = tele.team.as_ref().is_some_and(|x| !x.me);
                    if waiting {
                        if on && tick % 400 == 0 {
                            live_watch(&app, serde_json::json!({ "watch": true, "manual": manual, "auto": auto, "subsession": subsession.parse::<i64>().unwrap_or(0), "carIdx": tracker.car_idx, "session": session }));
                        }
                    } else if tick % 40 == 0 {
                        if on {
                            let fpl = if fuel_per_lap.is_empty() { None } else { Some(fuel_per_lap.iter().sum::<f32>() / fuel_per_lap.len() as f32) };
                            let mut data = tracker.snapshot(s, st.position, st.lap, st.fuel_l, fpl, st.incidents, cars, &race_now);
                            tracker.clear_trace();
                            let stops = laprec.as_ref().map(|r| r.stops()).unwrap_or_default();
                            data["field"] = wall.snapshot(s, tracker.car_idx.max(0) as usize, &session, &stops);
                            let body = serde_json::json!({
                                "manual": manual, "auto": auto, "subsession": subsession.parse::<i64>().unwrap_or(0),
                                "carIdx": tracker.car_idx, "session": session, "track": track, "car": car, "carNumber": tracker.car_number, "data": data,
                            });
                            live_send(&app, shared.clone(), body);
                        } else if auto && tick % 6000 == 0 {
                            // ogni 5 minuti si richiede (una gara del calendario può iniziare più tardi)
                            live_probe(&app, shared.clone(), subsession.parse().unwrap_or(0), session.clone());
                        }
                    }
                    {
                        let mut li = shared.live_info.lock().unwrap();
                        li.on = on;
                        li.manual = manual;
                        li.auto = auto;
                        if !on {
                            li.text = if auto { "Si accende da solo nelle gare del calendario".into() } else { "Spento".into() };
                        } else if li.text.is_empty() || li.text.starts_with("Si accende") || li.text == "Spento" {
                            li.text = format!("In diretta · {}", event.clone().unwrap_or_else(|| "acceso a mano".into()));
                        }
                    }
                    // P6: momenti salienti (solo in gara); con la classifica ufficiale si mandano al sito (al massimo ogni 10 s)
                    if in_race {
                        detector.update(s, &race_now);
                        pit_learn.update(s);
                    }
                    // F32 · box automatico: all'entrata in corsia box, in gara, benzina e gomme in iRacing
                    if tele.on_pit_road && !was_pit_road && session == "Race" && settings.auto_pit && tele.on_track {
                        let mut parts = vec![];
                        if let Some(l) = engineer::pit_fuel(&tele, settings.auto_pit_margin) {
                            if l >= 1.0 {
                                clips::broadcast(9, 2, l as isize); // irsdk_PitCommand_Fuel, litri
                                parts.push(format!("{} litri", l as i32));
                            } else {
                                clips::broadcast(9, 11, 0); // niente benzina
                                parts.push("niente benzina".to_string());
                            }
                        }
                        match settings.auto_pit_tyres.as_str() {
                            "tutte" => {
                                for c in 3..=6 {
                                    clips::broadcast(9, c, 0); // LF, RF, LR, RR alla pressione attuale
                                }
                                parts.push("4 gomme".into());
                            }
                            "nessuna" => {
                                clips::broadcast(9, 7, 0); // nessun cambio gomme
                                parts.push("niente gomme".into());
                            }
                            _ => {}
                        }
                        if !parts.is_empty() {
                            say_text(&format!("Box preparato: {}", parts.join(" e ")));
                            site_log(load_config(&app).token, format!("box automatico: {}", parts.join(", ")));
                        }
                    }
                    was_pit_road = tele.on_pit_road;
                    // F27 · riepilogo a voce quando esci dalla pista (garage o fine sessione)
                    if was_on_track && !tele.on_track {
                        // idea 41 (3/12/2026): la sessione appena finita resta nella scheda In pista
                        if let Some((laps, clean, best, sd)) = allenamento::snapshot() {
                            let v = serde_json::json!({
                                "at": chrono_now(), "track": st.track, "car": st.car, "session": st.session,
                                "laps": laps, "clean": clean, "best": best, "sd": sd,
                                "coach": coach::LAST.lock().unwrap().clone(),
                            });
                            save_last_session(&app, &v);
                        }
                        if settings.enabled {
                            if let Some(text) = allenamento::summary() {
                                say_text(&text);
                            }
                        } else {
                            let _ = allenamento::summary();
                        }
                    }
                    was_on_track = tele.on_track;
                    // F15 · replay commentato: con il replay di iRacing che va e la tua auto inquadrata
                    if coach::COMMENT.load(std::sync::atomic::Ordering::Relaxed) && me >= 0 {
                        let playing = s.get("IsReplayPlaying").map(|v| v.as_bool()).unwrap_or(false);
                        let cam = s.get("CamCarIdx").map(|v| v.as_i32()).unwrap_or(-1);
                        if playing && cam == me {
                            let lap = s.get_at("CarIdxLap", me as usize).map(|v| v.as_i32()).unwrap_or(-1);
                            let pct = s.get_at("CarIdxLapDistPct", me as usize).map(|v| v.as_f64()).unwrap_or(-1.0);
                            if lap != comment.0 && lap > 0 {
                                let laps = coach::MY_LAPS.lock().unwrap().1.clone();
                                let best = laps.values().map(|x| x.0).fold(f64::MAX, f64::min);
                                let plan = coach::current_plan();
                                comment = (lap, vec![], 0, pct);
                                match (laps.get(&lap), plan) {
                                    (Some((secs, l)), Some(p)) => {
                                        let same = (p.lap.t.last().copied().unwrap_or(0.0) - secs).abs() < 0.001;
                                        let head = if same { format!("Giro {lap}: il tuo migliore") } else { format!("Giro {lap}: {}", lap_words(*secs, best)) };
                                        say_text(&head);
                                        if !same {
                                            comment.1 = coach::corner_lines(l, &p.lap);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            // all'uscita di ogni curva, la sua frase
                            while comment.2 < comment.1.len() && pct >= comment.1[comment.2].0 && comment.3 < comment.1[comment.2].0 {
                                say_text(&comment.1[comment.2].1.clone());
                                comment.2 += 1;
                            }
                            comment.3 = pct;
                        }
                    }
                    // V3 · «segna questo momento»
                    if MARK.swap(false, std::sync::atomic::Ordering::Relaxed) {
                        if session == "Race" {
                            detector.mark(s);
                        } else {
                            marks.moments.push(detector.mark_moment(s));
                            keep_moments(&app, &shared, &marks);
                        }
                        say_text("Momento segnato");
                    }
                    if official && detector.dirty && moments_sent_at.map(|t| t.elapsed().as_secs() >= 10).unwrap_or(true) {
                        detector.dirty = false;
                        moments_sent_at = Some(std::time::Instant::now());
                        send_moments(&app, shared.clone(), detector.race.clone(), true);
                    }
                    // I6 · messaggi preparati dal team sul sito: si dicono all'inizio del giro scelto, solo in gara
                    if tele.session == "Race" && tele.session_state == 4 {
                        for (who, text) in planned_due(tele.lap_completed) {
                            shared.radio.lock().unwrap().push(format!("Dal muretto, {who}: {text}"));
                        }
                    }
                    let radio: Vec<String> = shared.radio.lock().unwrap().drain(..).collect();
                    for r in radio {
                        eng.radio(r);
                    }
                } else {
                    close = true;
                }
            }
            if close {
                // iRacing chiuso: si riapre la memoria al prossimo giro
                sdk = None;
                info_rev = -1;
                if detector.race.subsession != 0 {
                    site_log(load_config(&app).token, format!("iRacing chiuso durante/dopo la gara: {} momenti trovati · {}", detector.race.moments.len(), detector.diag()));
                    detector.race.subsession = 0;
                }
                if detector.dirty {
                    detector.dirty = false;
                    send_moments(&app, shared.clone(), detector.race.clone(), true);
                }
                live_key.clear();
                diario.closed(&app);
                if let Some(mut r) = laprec.take() {
                    if let Some(body) = r.take_body(true) {
                        send_session(&app, body);
                        site_log(load_config(&app).token, format!("sessione chiusa: {} giri mandati ad Analisi", r.lap_count()));
                    }
                }
                if let Some((key, yaml, num)) = pending.take() {
                    if sent.insert(key) {
                        send_results(&app, shared.clone(), yaml, num, false);
                    }
                }
                fuel_per_lap.clear();
                fuel_at_lap = None;
            }
            // Cambi di collegamento: icona e registro
            if st.iracing != was_connected {
                was_connected = st.iracing;
                if let Some(t) = shared.tray.lock().unwrap().as_ref() {
                    let bytes = if st.iracing { TRAY_ON } else { TRAY_IDLE };
                    if let Ok(img) = Image::from_bytes(bytes) {
                        let _ = t.set_icon(Some(img));
                    }
                    let _ = t.set_tooltip(Some(if st.iracing { "Rare Pit Wall · collegato a iRacing" } else { "Rare Pit Wall · in attesa di iRacing" }));
                }
                let token = load_config(&app).token;
                site_log(token, if st.iracing { format!("collegato a iRacing · {} · {} · {}", st.track, st.car, st.session) } else { "iRacing chiuso".into() });
            }
            if !st.iracing {
                *shared.dash.lock().unwrap() = dash::Dash::default();
            }
            // La finestrella si aggiorna due volte al secondo; il cruscotto 20 volte al secondo
            // P4: prova della voce dalla finestrella
            let test = shared.say.lock().unwrap().take().or_else(|| SAY_TEXT.lock().unwrap().take());
            if let Some(text) = test {
                let settings = shared.engineer.lock().unwrap().clone();
                eng.apply(&settings);
                eng.say_now(&text);
            }
            tick = tick.wrapping_add(1);
            if tick % 10 == 0 {
                st.result = shared.result.lock().unwrap().clone();
                st.live = shared.live_info.lock().unwrap().clone();
                let changed = *shared.status.lock().unwrap() != st;
                if changed {
                    *shared.status.lock().unwrap() = st.clone();
                    let _ = app.emit("status", st);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
}

// ——— Comandi chiamati dalla finestra ———
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppState {
    paired: bool,
    driver: Option<String>,
    version: String,
    status: Status,
    dash_url: Option<String>,
    dash_qr: Option<String>,
    live_auto: bool,
}

#[tauri::command]
fn get_state(app: AppHandle, shared: tauri::State<Arc<Shared>>) -> AppState {
    let c = load_config(&app);
    let dash_url = shared.dash_url.lock().unwrap().clone();
    let dash_qr = dash_url.as_deref().map(dash::qr_svg);
    AppState { paired: c.token.is_some(), driver: c.driver, version: VERSION.into(), status: shared.status.lock().unwrap().clone(), dash_url, dash_qr, live_auto: !c.pitwall_auto_off }
}

// ——— P4: ingegnere a voce ———
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineerState {
    settings: engineer::Settings,
    voices: Vec<engineer::VoiceInfo>,
    voice_status: voice::VoiceStatus,
}

#[tauri::command]
fn get_engineer(shared: tauri::State<Arc<Shared>>) -> EngineerState {
    EngineerState {
        settings: shared.engineer.lock().unwrap().clone(),
        voices: shared.voices.lock().unwrap().clone(),
        voice_status: shared.voice_status.lock().unwrap().clone(),
    }
}

/// Cartella dove si scarica la voce Serena (dati del programma, non serve ripeterlo agli aggiornamenti)
fn voice_dir(app: &AppHandle) -> std::path::PathBuf {
    app.path().app_local_data_dir().unwrap_or_else(|_| std::env::temp_dir()).join("voce")
}

/// Scarica la voce Serena in sottofondo (una volta sola); intanto parla la voce di Windows
fn install_serena(app: &AppHandle, shared: &Arc<Shared>) {
    let dir = voice_dir(app);
    if voice::installed(&dir) {
        *shared.voice_status.lock().unwrap() = voice::VoiceStatus { state: "pronta".into(), percent: 100, message: "Voce Serena pronta".into() };
        return;
    }
    if shared.voice_status.lock().unwrap().state == "scarico" {
        return;
    }
    let status = shared.voice_status.clone();
    let token = load_config(app).token;
    tauri::async_runtime::spawn(async move {
        match voice::install(dir, status.clone()).await {
            Ok(()) => site_log(token, "voce Serena scaricata".into()),
            Err(e) => {
                site_log(token, format!("voce Serena non scaricata: {e}"));
                *status.lock().unwrap() = voice::VoiceStatus { state: "errore".into(), percent: 0, message: format!("Voce Serena non scaricata ({e}). Riprova più tardi.") };
            }
        }
    });
}

/// P6 · momenti dell'ultima gara (dalla memoria o dal file sul PC)
#[tauri::command]
fn get_moments(app: AppHandle, shared: tauri::State<Arc<Shared>>) -> Option<moments::RaceMoments> {
    if let Some(m) = shared.last_moments.lock().unwrap().clone() {
        return Some(m);
    }
    moments_path(&app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok())
}

/// P6 · «Vai al momento» nel replay di iRacing
#[tauri::command]
fn jump_to_moment(session_num: i32, t: f64, car_number: String) {
    moments::jump_to(session_num, t, &car_number);
}

/// P6b · clip video dei momenti scelti (registrazione integrata di iRacing, dal replay)
#[tauri::command]
fn export_clips(session_num: i32, jobs: Vec<clips::ClipJob>, camera: String) {
    clips::export(session_num, jobs, camera);
}

#[tauri::command]
fn clip_status() -> clips::ClipStatus {
    clips::status()
}

#[tauri::command]
fn cancel_clips() {
    clips::cancel();
}

/// P6b · clip già registrate (momento → file)
#[tauri::command]
fn clip_files() -> std::collections::BTreeMap<String, String> {
    clips::files()
}

/// F8 · highlight 9:16 dalle clip dei momenti scelti (grafiche disegnate dalla finestra)
#[tauri::command]
async fn make_highlight(keys: Vec<String>, images: Vec<String>, mode: String, name: String) -> Result<String, String> {
    clips::highlight(keys, images, mode, name).await
}

/// P6b · manda la clip di un momento su Discord (webhook del canale, impostato sul sito)
#[tauri::command]
async fn send_clip(app: AppHandle, key: String, text: String) -> Result<String, String> {
    let token = load_config(&app).token.ok_or("PC non collegato al sito")?;
    let v: serde_json::Value = http().get(format!("{SITE}/api/pitwall/me")).bearer_auth(token).send().await.map_err(|_| "Sito non raggiungibile".to_string())?.json().await.unwrap_or_default();
    let webhook = v["clipsWebhook"].as_str().filter(|s| s.starts_with("https://")).ok_or("Il canale Discord per le clip non è ancora impostato sul sito.")?.to_string();
    clips::send_to_discord(key, text, webhook).await
}

/// Apre la cartella dei video di iRacing
#[tauri::command]
fn open_videos() {
    if let Some(dir) = clips::videos_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
}

/// Mostra in Esplora file il registro dell'ultima gara (ordine della Classifica accanto a quello di iRacing)
#[tauri::command]
fn open_race_log(app: AppHandle) -> Result<(), String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let file = dir.join("registro-gara.jsonl");
    if !file.exists() {
        return Err("Non c'è ancora un registro: si crea in gara, con la Classifica o il Relativo aperti.".into());
    }
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", file.display())).spawn();
    Ok(())
}

/// P5 · pit wall acceso/spento a mano (vale fino alla chiusura del programma)
#[tauri::command]
fn set_live_manual(shared: tauri::State<Arc<Shared>>, on: bool) {
    *shared.live_manual.lock().unwrap() = on;
}

/// P5 · accensione automatica nelle gare del calendario (salvata sul PC)
#[tauri::command]
fn set_live_auto(app: AppHandle, on: bool) {
    let mut c = load_config(&app);
    c.pitwall_auto_off = !on;
    save_config(&app, &c);
    CONFIG_CACHE.lock().unwrap().take();
}

/// Impostazioni lette dal disco al massimo una volta al secondo (la lettura di iRacing gira 20 volte al secondo)
static CONFIG_CACHE: Mutex<Option<(u32, Config)>> = Mutex::new(None);
fn load_config_cached(app: &AppHandle, tick: u32) -> Config {
    let mut cache = CONFIG_CACHE.lock().unwrap();
    if let Some((t, c)) = cache.as_ref() {
        if tick.wrapping_sub(*t) < 20 {
            return c.clone();
        }
    }
    let c = load_config(app);
    *cache = Some((tick, c.clone()));
    c
}

#[tauri::command]
fn install_voice(app: AppHandle, shared: tauri::State<Arc<Shared>>) {
    install_serena(&app, shared.inner());
}

/// Dispositivi audio di uscita (scheda Voce)
#[tauri::command]
fn audio_outputs() -> Vec<String> {
    voice::output_devices()
}

#[tauri::command]
fn set_engineer(app: AppHandle, shared: tauri::State<Arc<Shared>>, settings: engineer::Settings) {
    apply_engineer(&app, shared.inner(), settings);
    push_settings(&app);
}

// ——— Impostazioni dal sito (bozza approvata il 29/11/2026) ———
// Il programma manda al sito overlay accesi e impostazioni di Serena quando cambiano; ogni minuto guarda se sul sito
// sono state cambiate (o copiate da un compagno) e le applica. Restano solo sul PC: posizioni e grandezza degli overlay,
// voce, uscita audio, microfono e tasti.

/// Le impostazioni da condividere con il sito
fn shared_settings(app: &AppHandle) -> serde_json::Value {
    let mut e = serde_json::to_value(load_config(app).engineer).unwrap_or_default();
    if let Some(o) = e.as_object_mut() {
        o.remove("voice");
        o.remove("outDevice");
    }
    serde_json::json!({ "engineer": e, "overlay": overlay::shared_items() })
}

/// Manda al sito le impostazioni del PC (dopo una modifica fatta qui)
pub(crate) fn push_settings(app: &AppHandle) {
    let Some(token) = load_config(app).token else { return };
    let body = serde_json::json!({ "settings": shared_settings(app) });
    tauri::async_runtime::spawn(async move {
        let _ = http().post(format!("{SITE}/api/pitwall/settings")).bearer_auth(token).timeout(Duration::from_secs(30)).json(&body).send().await;
    });
}

// ——— C4 · Riferimento della settimana da file (11/12/2026): un admin manda al sito il giro caricato da CSV ———
#[tauri::command]
async fn week_ref_share(app: AppHandle, series: String) -> Result<String, String> {
    let token = load_config(&app).token.ok_or("Collega prima il programma al sito")?;
    let (label, lap) = reffile::FILE_REF.lock().unwrap().clone().ok_or("Carica prima un giro da file")?;
    let key = coach::CUR.lock().unwrap().clone();
    let (track, car) = key.split_once('-').ok_or("Entra prima in pista con l'auto e la pista di questo giro")?;
    let body = serde_json::json!({ "track": track.parse::<i64>().unwrap_or(0), "car": car.parse::<i64>().unwrap_or(0), "series": series.trim(), "label": label, "lapTimeMs": (lap.t.last().copied().unwrap_or(0.0) * 1000.0).round(), "data": lap.to_json() });
    let r = http().post(format!("{SITE}/api/pitwall/weekly-ref")).bearer_auth(token).timeout(Duration::from_secs(30)).json(&body).send().await.map_err(|_| "Sito non raggiungibile".to_string())?;
    if !r.status().is_success() {
        let v: serde_json::Value = r.json().await.unwrap_or_default();
        return Err(v["error"].as_str().unwrap_or("Non salvato").to_string());
    }
    Ok("✓ Riferimento della settimana salvato sul sito per questa pista e auto".into())
}

// ——— C2 · Disposizioni degli overlay condivise col team (11/12/2026) ———

/// «Condividi col team»: il preset in uso va sul sito (stesso nome = si aggiorna)
#[tauri::command]
async fn layout_share(app: AppHandle) -> Result<String, String> {
    let token = load_config(&app).token.ok_or("Collega prima il programma al sito")?;
    let (name, cat, data) = overlay::layout_export(&app).ok_or("Nessun preset in uso")?;
    let body = serde_json::json!({ "name": name, "cat": cat, "data": data });
    let r = http().post(format!("{SITE}/api/pitwall/layouts")).bearer_auth(token).timeout(Duration::from_secs(30)).json(&body).send().await.map_err(|_| "Sito non raggiungibile".to_string())?;
    if !r.status().is_success() {
        let v: serde_json::Value = r.json().await.unwrap_or_default();
        return Err(v["error"].as_str().unwrap_or("Non condivisa").to_string());
    }
    Ok(name)
}

/// Elenco delle disposizioni del team
#[tauri::command]
async fn layouts_team(app: AppHandle) -> Result<serde_json::Value, String> {
    let token = load_config(&app).token.ok_or("Collega prima il programma al sito")?;
    let r = http().get(format!("{SITE}/api/pitwall/layouts")).bearer_auth(token).timeout(Duration::from_secs(30)).send().await.map_err(|_| "Sito non raggiungibile".to_string())?;
    let v: serde_json::Value = r.json().await.map_err(|_| "Risposta non valida".to_string())?;
    Ok(v["layouts"].clone())
}

async fn take_layout(app: &AppHandle, id: &str, into_active: bool) -> Result<String, String> {
    let token = load_config(app).token.ok_or("Collega prima il programma al sito")?;
    let r = http().get(format!("{SITE}/api/pitwall/layouts?id={id}")).bearer_auth(token).timeout(Duration::from_secs(30)).send().await.map_err(|_| "Sito non raggiungibile".to_string())?;
    let v: serde_json::Value = r.json().await.map_err(|_| "Risposta non valida".to_string())?;
    if let Some(e) = v["error"].as_str() {
        return Err(e.to_string());
    }
    let name = v["name"].as_str().unwrap_or_default();
    let author = v["author_name"].as_str().unwrap_or_default();
    let full = if author.is_empty() { name.to_string() } else { format!("{name} · {}", author.split_whitespace().next().unwrap_or(author)) };
    overlay::layout_import(app, &full, v["cat"].as_str().unwrap_or("gt"), &v["data"], into_active)
}

/// «Copia da… → dal team»: la disposizione nel preset in uso
#[tauri::command]
async fn layout_take(app: AppHandle, id: String) -> Result<String, String> {
    take_layout(&app, &id, true).await
}

/// Controllo ogni minuto: se sul sito c'è una modifica più nuova, si applica qui
fn settings_watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(60));
        let c = load_config(&app);
        let Some(token) = c.token.clone() else { continue };
        let got = tauri::async_runtime::block_on(async {
            let r = http().get(format!("{SITE}/api/pitwall/settings")).bearer_auth(token).timeout(Duration::from_secs(30)).send().await.ok()?;
            r.json::<serde_json::Value>().await.ok()
        });
        let Some(v) = got else { continue };
        // niente sul sito: si mandano quelle del PC
        if v.get("settings").map_or(true, |s| s.is_null()) {
            push_settings(&app);
            continue;
        }
        let at = v["updatedAt"].as_str().unwrap_or_default().to_string();
        if v["updatedFrom"].as_str() != Some("site") || at.is_empty() || at == c.site_settings_at {
            continue;
        }
        let s = &v["settings"];
        // C2: «Usa» dal sito → la disposizione diventa un preset nuovo
        if let (Some(id), Some(rat)) = (s["layoutRequest"]["id"].as_str(), s["layoutRequest"]["at"].as_str()) {
            if rat != c.layout_req_at {
                let res = tauri::async_runtime::block_on(take_layout(&app, id, false));
                let mut c3 = load_config(&app);
                c3.layout_req_at = rat.to_string();
                save_config(&app, &c3);
                match res {
                    Ok(n) => {
                        let _ = app.emit("presets-changed", ());
                        site_log(c3.token.clone(), format!("disposizione del team presa dal sito: {n}"));
                    }
                    Err(e) => site_log(c3.token.clone(), format!("disposizione del team non presa: {e}")),
                }
            }
        }
        if let Some(e) = s.get("engineer").filter(|e| e.is_object()) {
            let mut merged = serde_json::to_value(&c.engineer).unwrap_or_default();
            if let (Some(m), Some(n)) = (merged.as_object_mut(), e.as_object()) {
                for (k, x) in n {
                    if k != "voice" && k != "outDevice" {
                        m.insert(k.clone(), x.clone());
                    }
                }
            }
            if let Ok(settings) = serde_json::from_value::<engineer::Settings>(merged) {
                let shared = app.state::<Arc<Shared>>();
                apply_engineer(&app, shared.inner(), settings);
            }
        }
        if let Some(o) = s.get("overlay").filter(|o| o.is_object()) {
            overlay::apply_shared_items(&app, o);
        }
        let mut c2 = load_config(&app);
        c2.site_settings_at = at;
        save_config(&app, &c2);
        // la finestra si ricarica per mostrare le impostazioni nuove
        let _ = app.emit("settings-from-site", ());
        site_log(c2.token.clone(), "impostazioni cambiate dal sito: applicate".into());
    });
}

/// Tasto «Cambia profilo» (2/12/2026): Gara (solo cose importanti) ↔ Allenamento (tutto), come i pulsanti della scheda Voce
pub fn toggle_profile(app: &AppHandle) {
    let shared = app.state::<Arc<Shared>>().inner().clone();
    let mut s = shared.engineer.lock().unwrap().clone();
    let to_race = s.gaps || s.coach || s.beep;
    s.enabled = true;
    s.laptime = true;
    s.fuel = true;
    s.flags = true;
    s.race = true;
    s.strategy = true;
    s.gaps = !to_race;
    s.coach = !to_race;
    s.beep = !to_race;
    if to_race {
        s.discover = false;
    }
    apply_engineer(app, &shared, s);
    push_settings(app);
    let _ = app.emit("engineer-changed", ());
    say_text(if to_race { "Profilo gara: solo le cose importanti" } else { "Profilo allenamento: ti dico tutto" });
}

fn apply_engineer(app: &AppHandle, shared: &Arc<Shared>, settings: engineer::Settings) {
    *shared.engineer.lock().unwrap() = settings.clone();
    *coach::PREF.lock().unwrap() = settings.coach_ref.clone();
    *coach::FOCUS.lock().unwrap() = settings.focus.clone();
    coach::DISCOVER.store(settings.discover, std::sync::atomic::Ordering::Relaxed);
    coach::RALLY.store(settings.rally, std::sync::atomic::Ordering::Relaxed); coach::CHAIN.store(settings.chain, std::sync::atomic::Ordering::Relaxed); pitlane::VOICE.store(settings.enabled && settings.pit_analysis, std::sync::atomic::Ordering::Relaxed); simhub::ON.store(settings.simhub, std::sync::atomic::Ordering::Relaxed);
    handling::ON.store(settings.handling, std::sync::atomic::Ordering::Relaxed);
    handling::ONLY_REPEATED.store(settings.handling_rep, std::sync::atomic::Ordering::Relaxed);
    *voice::OUT_DEVICE.lock().unwrap() = settings.out_device.clone();
    *coach::BEEP.lock().unwrap() = (settings.beep, [settings.beep_practice, settings.beep_quali, settings.beep_race], settings.volume as f32 / 100.0);
    let mut c = load_config(app);
    let wants_serena = settings.enabled && matches!(settings.voice.as_deref(), None | Some(voice::SERENA));
    c.engineer = settings;
    save_config(app, &c);
    if wants_serena {
        install_serena(app, shared);
    }
}

// ——— Idee per l'allenamento: obiettivo, curva per la frenata, classifica del team ———
#[tauri::command]
fn goal_state() -> allenamento::GoalState {
    allenamento::state()
}

#[tauri::command]
fn goal_set(goal: allenamento::Goal) {
    allenamento::set_goal(goal);
}

#[tauri::command]
fn train_set(corner: usize) {
    allenamento::TRAIN.store(corner, std::sync::atomic::Ordering::Relaxed);
}

// ——— F10 · avvio con Windows ———
#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    !load_config(&app).autostart_off
}

#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let mut c = load_config(&app);
    c.autostart_off = !on;
    save_config(&app, &c);
    let _ = if on { app.autolaunch().enable() } else { app.autolaunch().disable() };
}

// ——— F44 · copia di sicurezza delle impostazioni (in Documenti\Rare Pit Wall, senza il codice del PC) ———
fn backup_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().document_dir().ok().map(|d| d.join("Rare Pit Wall").join("impostazioni-rare-pit-wall.json"))
}

#[tauri::command]
fn settings_backup(app: AppHandle) -> Result<String, String> {
    let p = backup_path(&app).ok_or("cartella Documenti non trovata")?;
    let c = load_config(&app);
    let v = serde_json::json!({
        "versione": VERSION,
        "overlay": overlay::export_settings(),
        "comandi": controls::export_bindings(),
        "ingegnere": c.engineer,
        "microfono": c.mic,
        "frasi": ascolto::custom(),
        "pitwallAutomatico": !c.pitwall_auto_off,
        "cruscotto": load_dash_config(&app),
    });
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
fn settings_restore(app: AppHandle, shared: tauri::State<Arc<Shared>>, text: Option<String>) -> Result<String, String> {
    // `text`: file scelto dal pilota (copia di un altro PC); senza, la copia in Documenti
    let text = match text {
        Some(t) => t,
        None => {
            let p = backup_path(&app).ok_or("cartella Documenti non trovata")?;
            std::fs::read_to_string(&p).map_err(|_| format!("Nessuna copia in {}", p.to_string_lossy()))?
        }
    };
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|_| "Questo file non è una copia di Rare Pit Wall".to_string())?;
    if v.get("versione").is_none() || v.get("overlay").is_none() {
        return Err("Questo file non è una copia di Rare Pit Wall".into());
    }
    if let Some(d) = v.get("cruscotto").filter(|d| !d.is_null()) {
        let _ = dash_config_set(app.clone(), d.clone());
    }
    if let Some(o) = v.get("overlay") {
        overlay::import_settings(&app, o.clone());
    }
    if let Some(b) = v.get("comandi") {
        controls::import_bindings(&app, b.clone());
    }
    if let Some(f) = v.get("frasi").and_then(|f| serde_json::from_value::<Vec<(String, String)>>(f.clone()).ok()) {
        let _ = save_custom_phrases(&app, f);
    }
    let mut c = load_config(&app);
    if let Some(e) = v.get("ingegnere").and_then(|e| serde_json::from_value::<engineer::Settings>(e.clone()).ok()) {
        *shared.engineer.lock().unwrap() = e.clone();
        *coach::PREF.lock().unwrap() = e.coach_ref.clone();
        *coach::FOCUS.lock().unwrap() = e.focus.clone();
        coach::DISCOVER.store(e.discover, std::sync::atomic::Ordering::Relaxed);
        coach::RALLY.store(e.rally, std::sync::atomic::Ordering::Relaxed); coach::CHAIN.store(e.chain, std::sync::atomic::Ordering::Relaxed); pitlane::VOICE.store(e.enabled && e.pit_analysis, std::sync::atomic::Ordering::Relaxed); simhub::ON.store(e.simhub, std::sync::atomic::Ordering::Relaxed);
        handling::ON.store(e.handling, std::sync::atomic::Ordering::Relaxed);
        handling::ONLY_REPEATED.store(e.handling_rep, std::sync::atomic::Ordering::Relaxed);
        *voice::OUT_DEVICE.lock().unwrap() = e.out_device.clone();
        c.engineer = e;
    }
    if let Some(m) = v.get("microfono").and_then(|m| m.as_str()) {
        c.mic = m.to_string();
        ascolto::set_mic(m.to_string());
    }
    if let Some(a) = v.get("pitwallAutomatico").and_then(|a| a.as_bool()) {
        c.pitwall_auto_off = !a;
    }
    save_config(&app, &c);
    CONFIG_CACHE.lock().unwrap().take();
    Ok(format!("Impostazioni ripristinate dalla copia del {}", v["versione"].as_str().map(|x| format!("programma {x}")).unwrap_or_default()))
}

// ——— P9 · comandi a voce ———
#[tauri::command]
fn listen_state() -> ascolto::ListenState {
    ascolto::state()
}

#[tauri::command]
async fn listen_install() -> Result<(), String> {
    ascolto::install().await
}

#[tauri::command]
fn listen_set_mic(app: AppHandle, mic: String) {
    let mut c = load_config(&app);
    c.mic = mic.clone();
    save_config(&app, &c);
    ascolto::set_mic(mic);
}

/// Prova dello spotter (2/12/2026): la scheda Voce manda le frasi una alla volta
#[tauri::command]
fn say_phrase(shared: tauri::State<Arc<Shared>>, text: String) {
    *shared.say.lock().unwrap() = Some(text.chars().take(120).collect());
}

#[tauri::command]
fn test_voice(shared: tauri::State<Arc<Shared>>) {
    // I1: la prova fa sentire il carattere scelto (calmo o secco)
    let secco = shared.engineer.lock().unwrap().style == "secco";
    let text = if secco { "P5. Davanti 1 e 2, recuperi 3 decimi. Box box." } else { "Ciao, sono il tuo ingegnere. Sei P5, davanti a 1 e 2: recuperi 3 decimi a giro. Box questo giro per la benzina." };
    *shared.say.lock().unwrap() = Some(text.into());
}

/// Abbina il PC all'account con il codice di 6 caratteri del Profilo
#[tauri::command]
async fn pair(app: AppHandle, code: String) -> Result<String, String> {
    let device = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into());
    let res = http()
        .post(format!("{SITE}/api/pitwall/pair"))
        .json(&serde_json::json!({ "code": code.trim().to_uppercase(), "device": device }))
        .send()
        .await
        .map_err(|_| "Non riesco a raggiungere il sito: controlla la connessione.".to_string())?;
    let ok = res.status().is_success();
    let body: serde_json::Value = res.json().await.unwrap_or_default();
    if !ok {
        return Err(body["error"].as_str().unwrap_or("Codice non valido").to_string());
    }
    let token = body["token"].as_str().ok_or("Risposta non valida dal sito")?.to_string();
    let driver = body["driver"].as_str().unwrap_or("").to_string();
    let mut c = load_config(&app);
    c.token = Some(token.clone());
    c.driver = Some(driver.clone());
    save_config(&app, &c);
    *DRIVER_FIRST.lock().unwrap() = driver.split_whitespace().next().unwrap_or("").to_string();
    site_log(Some(token), format!("abbinato (versione {VERSION})"));
    Ok(driver)
}

/// Scollega questo PC (si potrà riabbinare con un nuovo codice)
#[tauri::command]
fn unpair(app: AppHandle) {
    clear_pairing(&app);
}

/// Controlla che l'abbinamento sia ancora valido (se il PC è stato scollegato dal sito, si torna all'abbinamento)
#[tauri::command]
async fn check_pairing(app: AppHandle) -> bool {
    let Some(token) = load_config(&app).token else { return false };
    let res = http().get(format!("{SITE}/api/pitwall/me")).bearer_auth(token).send().await;
    match res {
        Ok(r) if r.status() == reqwest::StatusCode::UNAUTHORIZED => {
            clear_pairing(&app);
            false
        }
        _ => true, // senza internet si resta abbinati
    }
}

/// I6 · messaggi preparati dal team (id, giro, autore, testo) e quelli già detti
static PLANNED: Mutex<Vec<(String, i32, String, String)>> = Mutex::new(Vec::new());
static PLANNED_SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Messaggi preparati da dire adesso: il giro N comincia quando ne hai completati N-1.
/// Quelli passati da più di 2 giri (programma aperto a gara iniziata) si saltano senza dirli.
fn planned_due(lap_completed: i32) -> Vec<(String, String)> {
    let list = PLANNED.lock().unwrap().clone();
    let mut said = PLANNED_SAID.lock().unwrap();
    let mut out = vec![];
    for (id, lap, who, text) in list {
        if said.contains(&id) || lap_completed < lap - 1 {
            continue;
        }
        said.push(id);
        if lap_completed <= lap + 1 {
            out.push((who, text));
        }
    }
    out
}

/// I9 (21/12/2026) · impostazioni di Serena cambiate a voce: si salvano come dalla scheda Voce.
/// Restituisce la conferma da dire, None se l'azione non è un'impostazione.
pub fn voice_setting(app: &AppHandle, action: &str) -> Option<String> {
    let mut e = load_config(app).engineer;
    let text = setting_change(&mut e, action)?;
    let shared = app.state::<Arc<Shared>>().inner().clone();
    apply_engineer(app, &shared, e);
    push_settings(app);
    let _ = app.emit("engineer-changed", ());
    Some(text)
}

/// Il cambio vero e proprio (senza il programma intorno, per i test)
fn setting_change(e: &mut engineer::Settings, action: &str) -> Option<String> {
    Some(match action {
        "set_no_tempi" => {
            e.laptime = false;
            "Non ti dico più i tempi sul giro".into()
        }
        "set_si_tempi" => {
            e.laptime = true;
            "Ti dico di nuovo i tempi sul giro".into()
        }
        "set_no_distacchi" => {
            e.gaps = false;
            "Non ti dico più i distacchi".into()
        }
        "set_si_distacchi" => {
            e.gaps = true;
            "Ti dico di nuovo i distacchi".into()
        }
        "set_poche" => {
            e.info = 1;
            "Ti dico solo le cose importanti".into()
        }
        "set_normali" => {
            e.info = 2;
            "Torno a parlare come prima".into()
        }
        "set_tante" => {
            e.info = 3;
            "Ti do più informazioni".into()
        }
        "set_volume_su" => {
            e.volume = (e.volume + 15).min(100);
            format!("Volume al {}", e.volume)
        }
        "set_volume_giu" => {
            e.volume = e.volume.saturating_sub(15).max(20);
            format!("Volume al {}", e.volume)
        }
        "set_secco" => {
            e.style = "secco".into();
            "Parlo corto, come in F1".into()
        }
        "set_calmo" => {
            e.style = "calmo".into();
            "Torno a parlare con calma".into()
        }
        "set_sempre" => {
            e.straights = false;
            "Ti parlo subito, anche in curva".into()
        }
        "set_rettilinei" => {
            e.straights = true;
            "Ti parlo sui rettilinei".into()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod impostazioni_a_voce {
    use super::*;
    #[test]
    fn cambia() {
        let mut e = engineer::Settings::default();
        assert_eq!(setting_change(&mut e, "set_no_tempi").unwrap(), "Non ti dico più i tempi sul giro");
        assert!(!e.laptime);
        e.volume = 95;
        assert_eq!(setting_change(&mut e, "set_volume_su").unwrap(), "Volume al 100");
        setting_change(&mut e, "set_poche");
        assert_eq!(e.info, 1);
        assert!(setting_change(&mut e, "benzina").is_none());
    }
}

/// I4 · ultimo argomento chiesto a Serena (per «e poi?»)
static LAST_TOPIC: Mutex<String> = Mutex::new(String::new());

/// I4 · «e poi?»: l'argomento che viene naturale dopo quello appena chiesto
fn follow_up(last: &str) -> String {
    match last {
        "benzina" => "consiglio_box",
        "consiglio_box" => "sosta",
        "risparmio" => "sosta",
        "distacchi" => "dietro",
        "dietro" => "passo",
        "davanti" => "dietro",
        "prendere" => "settori",
        "settori" => "dietro",
        "incidenti" => "posizione",
        "primo" => "distacchi",
        "doppiati" => "primo",
        "cambio" => "benzina",
        "box_compagni" => "compagno",
        "compagno" => "box_compagni",
        "posizione" => "previsione",
        "previsione" => "margine",
        "tempi" => "coach",
        "gomme" => "sosta",
        "sosta" => "box",
        "passo" => "soste",
        _ => "riassunto",
    }
    .to_string()
}

/// Ultimo controllo degli aggiornamenti (per non ripeterlo a ogni apertura della finestra)
static LAST_UPDATE_CHECK: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// Controlla su GitHub se c'è una versione nuova e la installa (mai mentre iRacing è aperto).
/// `manual`: chiesto dal menu dell'icona → il risultato si vede nella finestrella.
async fn check_update(app: AppHandle, shared: Arc<Shared>, manual: bool) {
    use tauri_plugin_updater::UpdaterExt;
    *LAST_UPDATE_CHECK.lock().unwrap() = Some(std::time::Instant::now());
    let tell = |m: &str| {
        if manual {
            *shared.result.lock().unwrap() = Some(m.to_string());
        }
    };
    if shared.status.lock().unwrap().iracing {
        tell("Aggiornamenti: chiudi iRacing e riprova");
        return;
    }
    // Canale beta: si guarda l'ultima release pubblicata, anche se è una versione di prova
    let beta = load_config(&app).beta;
    let updater = if beta {
        match beta_endpoint().await {
            Some(url) => app.updater_builder().endpoints(vec![url]).and_then(|b| b.build()),
            None => app.updater(),
        }
    } else {
        app.updater()
    };
    let Ok(updater) = updater else { return };
    match updater.check().await {
        Ok(Some(update)) => {
            tell(&format!("Installo la versione {}…", update.version));
            site_log(load_config(&app).token, format!("aggiornamento {VERSION} → {}", update.version));
            if update.download_and_install(|_, _| {}, || {}).await.is_ok() {
                app.restart();
            }
        }
        Ok(None) => tell(&format!("✓ Hai già l'ultima versione ({VERSION})")),
        Err(e) => {
            tell("Aggiornamenti: GitHub non raggiungibile, riprova più tardi");
            site_log(load_config(&app).token, format!("controllo aggiornamenti non riuscito: {e}"));
        }
    }
}

/// Canale beta: latest.json della versione più alta, normale o di prova (23/12/2026: prima era l'ultima uscita, e una
/// correzione della versione per tutti, uscita dopo, nascondeva la beta)
async fn beta_endpoint() -> Option<tauri::Url> {
    let list: serde_json::Value = http()
        .get("https://api.github.com/repos/gianlugiampu/rare-pit-wall/releases?per_page=30")
        .header("User-Agent", "rare-pit-wall")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    beta_url(&list)
}

fn beta_url(list: &serde_json::Value) -> Option<tauri::Url> {
    let file = |r: &serde_json::Value| r["assets"].as_array()?.iter().find(|a| a["name"] == "latest.json")?["browser_download_url"].as_str().map(str::to_string);
    list.as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(true))
        .filter_map(|r| Some((version_key(r["tag_name"].as_str()?)?, file(r)?)))
        .max_by_key(|(v, _)| *v)?
        .1
        .parse()
        .ok()
}

/// «v0.75.0-beta.16» → (0, 75, 0, 16); la versione definitiva viene dopo tutte le sue beta
fn version_key(tag: &str) -> Option<(u32, u32, u32, u32)> {
    let (base, beta) = match tag.trim_start_matches('v').split_once("-beta.") {
        Some((b, n)) => (b, n.parse().ok()?),
        None => (tag.trim_start_matches('v'), u32::MAX),
    };
    let mut n = base.split('.').map(|x| x.parse().ok());
    Some((n.next()??, n.next()??, n.next()??, beta))
}

#[tauri::command]
fn get_beta(app: AppHandle) -> bool {
    load_config(&app).beta
}

/// Accende o spegne il canale beta e controlla subito gli aggiornamenti
#[tauri::command]
fn set_beta(app: AppHandle, on: bool) {
    let mut c = load_config(&app);
    c.beta = on;
    save_config(&app, &c);
    check_update_soon(&app, true);
}

/// Aggiornamenti automatici: all'avvio, ogni 6 ore e quando si apre la finestra (al massimo ogni 10 minuti)
fn start_updater(app: AppHandle, shared: Arc<Shared>) {
    tauri::async_runtime::spawn(async move {
        tokio_sleep(Duration::from_secs(20)).await;
        loop {
            check_update(app.clone(), shared.clone(), false).await;
            tokio_sleep(Duration::from_secs(6 * 3600)).await;
        }
    });
}

fn check_update_soon(app: &AppHandle, manual: bool) {
    let recent = LAST_UPDATE_CHECK.lock().unwrap().map(|t| t.elapsed() < Duration::from_secs(600)).unwrap_or(false);
    if recent && !manual {
        return;
    }
    let shared = app.state::<Arc<Shared>>().inner().clone();
    tauri::async_runtime::spawn(check_update(app.clone(), shared, manual));
}

/// La stessa gara rifatta partire: il tempo della sessione torna quasi a zero (non nei replay, dove si va avanti e indietro)
fn restarted(before: f64, now: f64, replay: bool) -> bool {
    !replay && now < 60.0 && before - now > 5.0
}

async fn tokio_sleep(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    check_update_soon(app, false);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared = Arc::new(Shared { status: Mutex::new(Status::default()), tray: Mutex::new(None), result: Mutex::new(None), dash: Default::default(), dash_url: Mutex::new(None), engineer: Default::default(), voices: Default::default(), say: Mutex::new(None), voice_status: Default::default(), live_manual: Mutex::new(false), live_event: Mutex::new(None), live_info: Default::default(), radio: Default::default(), team_ids: Default::default(), last_moments: Mutex::new(None) });
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_window(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--nascosto"])))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![assetto::assetto_state, assetto::assetto_add, assetto::assetto_remove, assetto::assetto_try, assetto::assetto_answer, assetto::assetto_start, assetto::assetto_team, assetto::assetto_garage, diagnosi::diagnosi_auto, diagnosi::diagnosi_clean, diagnosi::diagnosi_files, diagnosi::diagnosi_sweep, get_state, pair, unpair, check_pairing, get_engineer, set_engineer, get_beta, set_beta, test_voice, say_phrase, last_session, dash_config_get, dash_config_set, dash_config_default, guide_voice, guide_open, voice_custom_get, voice_custom_add, voice_custom_remove, install_voice, set_live_manual, set_live_auto, get_moments, jump_to_moment, export_clips, clip_status, cancel_clips, open_videos,
            open_race_log, clip_files, send_clip, make_highlight,
            regia::regia_info, overlay::overlay_state, overlay::overlay_save, overlay::overlay_edit, overlay::overlay_set_scale, overlay::presets_get, overlay::preset_copy_from, overlay::preset_use, overlay::preset_new, overlay::preset_rename, overlay::preset_fav, overlay::preset_delete, overlay::preset_save, overlay::preset_set_bg, overlay::preset_bg, simhub::simhub_status, simhub::simhub_install_dashboards, simhub::simhub_save_dashboards, layout_share, layouts_team, layout_take, week_ref_share, overlay::sposta_close, overlay::overlay_list, overlay::overlay_toggle, overlay::overlay_snap, overlay::overlay_select, overlay::overlay_context, overlay::overlay_set_item, overlay::popup_close, audio_outputs, overlay::overlay_reset, overlay::overlay_open_settings, overlay::overlay_hello, overlay::overlay_drivers, overlay::overlay_map, overlay::overlay_map_dir, overlay::overlay_say, spotter::spotter_view, spotter::spotter_send, spotter::spotter_open, overlay::overlay_coach_ref, reffile::coach_ref_file, reffile::coach_ref_file_name,
            listen_state, listen_install, listen_set_mic, get_autostart, set_autostart, settings_backup, settings_restore, goal_state, goal_set, train_set, set_commentary, report_error, send_bug,
            controls::controls_state, controls::controls_assign_button, controls::controls_set_key, controls::controls_clear_button, controls::controls_test])
        .setup(move |app| {
            if let Ok(d) = app.path().app_config_dir() {
                memoria::init(d);
            }
            // Parte con Windows (si può togliere da Impostazioni → App → Avvio)
            {
                use tauri_plugin_autostart::ManagerExt;
                // F10: di base parte con Windows (nascosto vicino all'orologio); il pilota lo può spegnere
                if load_config(app.handle()).autostart_off {
                    let _ = app.autolaunch().disable();
                } else {
                    let _ = app.autolaunch().enable();
                }
            }
            // Icona vicino all'orologio con menu
            let open = MenuItem::with_id(app, "open", "Apri Rare Pit Wall", true, None::<&str>)?;
            let ov = MenuItem::with_id(app, "overlay", "Overlay in gioco…", true, None::<&str>)?;
            let ov_edit = MenuItem::with_id(app, "overlay-edit", "Sposta / blocca overlay (Ctrl+Maiusc+M)", true, None::<&str>)?;
            let update = MenuItem::with_id(app, "update", "Cerca aggiornamenti", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Esci", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &ov, &ov_edit, &update, &quit])?;
            let tray = TrayIconBuilder::with_id("main")
                .icon(Image::from_bytes(TRAY_IDLE)?)
                .tooltip("Rare Pit Wall · in attesa di iRacing")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show_window(app),
                    "update" => {
                        show_window(app);
                        check_update_soon(app, true);
                    }
                    "overlay" => overlay::open_settings(app),
                    "overlay-edit" => overlay::toggle_edit(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        show_window(t.app_handle());
                    }
                })
                .build(app)?;
            *shared.tray.lock().unwrap() = Some(tray);
            // Avviato con Windows: resta solo l'icona vicino all'orologio
            if std::env::args().any(|a| a == "--nascosto") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            let _ = APP.set(app.handle().clone());
            // stabilità: errori in un file e nel registro del sito
            install_crash_log(app.handle());
            // impostazioni dal sito: controllo ogni minuto
            settings_watch(app.handle().clone());
            // S1: diario dell'assetto
            assetto::init(app.handle());
            diagnosi::init(app.handle());
            // P9: comandi a voce (Vosk, scaricato la prima volta nella cartella della voce)
            ascolto::init(voice_dir(app.handle()), load_config(app.handle()).mic);
            load_custom_phrases(app.handle());
            // P4: impostazioni dell'ingegnere salvate sul PC
            let eng_settings = load_config(app.handle()).engineer;
            // voce Serena: si scarica da sola la prima volta (se l'ingegnere è acceso e Serena è la voce scelta)
            if eng_settings.enabled && matches!(eng_settings.voice.as_deref(), None | Some(voice::SERENA)) {
                install_serena(app.handle(), &shared);
            } else if voice::installed(&voice_dir(app.handle())) {
                *shared.voice_status.lock().unwrap() = voice::VoiceStatus { state: "pronta".into(), percent: 100, message: "Voce Serena pronta".into() };
            }
            *coach::PREF.lock().unwrap() = eng_settings.coach_ref.clone();
            *coach::FOCUS.lock().unwrap() = eng_settings.focus.clone();
            coach::DISCOVER.store(eng_settings.discover, std::sync::atomic::Ordering::Relaxed);
            coach::RALLY.store(eng_settings.rally, std::sync::atomic::Ordering::Relaxed); coach::CHAIN.store(eng_settings.chain, std::sync::atomic::Ordering::Relaxed); pitlane::VOICE.store(eng_settings.enabled && eng_settings.pit_analysis, std::sync::atomic::Ordering::Relaxed); simhub::ON.store(eng_settings.simhub, std::sync::atomic::Ordering::Relaxed);
            handling::ON.store(eng_settings.handling, std::sync::atomic::Ordering::Relaxed);
            handling::ONLY_REPEATED.store(eng_settings.handling_rep, std::sync::atomic::Ordering::Relaxed);
            *voice::OUT_DEVICE.lock().unwrap() = eng_settings.out_device.clone();
            *coach::BEEP.lock().unwrap() = (eng_settings.beep, [eng_settings.beep_practice, eng_settings.beep_quali, eng_settings.beep_race], eng_settings.volume as f32 / 100.0);
            *shared.engineer.lock().unwrap() = eng_settings;
            // P6b: cartella dati per l'elenco delle clip e ffmpeg
            if let Ok(d) = app.path().app_local_data_dir() {
                clips::set_data_dir(d);
            }
            // P3: cruscotto sul telefono (mini sito sulla rete di casa) e sua configurazione (scheda Cruscotto)
            dash::set_config(load_dash_config(app.handle()));
            *shared.dash_url.lock().unwrap() = dash::start(shared.dash.clone());
            // P8.5: porta del mini sito per gli indirizzi delle grafiche OBS
            if let Some(port) = shared.dash_url.lock().unwrap().as_deref().and_then(|u| u.rsplit(':').next()).and_then(|p| p.parse().ok()) {
                overlay::set_obs_port(port);
            }
            regia::init(app.handle());
            start_reader(app.handle().clone(), shared.clone());
            // P8: overlay in gioco, con i tasti rapidi Ctrl+Maiusc+O (mostra/nascondi) e Ctrl+Maiusc+M (sposta/blocca)
            overlay::init(app.handle());
            {
                use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
                let (toggle, edit) = overlay::shortcuts();
                app.handle().plugin(
                    tauri_plugin_global_shortcut::Builder::new()
                        .with_handler(move |app, sc, ev| {
                            if ev.state() == ShortcutState::Released {
                                controls::on_shortcut_released(app, sc);
                            } else if ev.state() == ShortcutState::Pressed {
                                if *sc == toggle {
                                    overlay::toggle_hidden(app);
                                } else if *sc == edit {
                                    overlay::toggle_edit(app);
                                } else {
                                    controls::on_shortcut(app, sc);
                                }
                            }
                        })
                        .build(),
                )?;
                // comandi rapidi assegnati dal pilota (tastiera e tasti del volante)
                controls::init(app.handle());
                for sc in [toggle, edit] {
                    if let Err(e) = app.global_shortcut().register(sc) {
                        site_log(load_config(app.handle()).token, format!("tasto rapido degli overlay non registrato: {e}"));
                    }
                }
            }
            start_updater(app.handle().clone(), shared.clone());
            Ok(())
        })
        .on_window_event(|w, e| {
            // Chiudere la finestra la nasconde: il programma resta vicino all'orologio
            // (solo la finestrella principale: le altre si chiudono davvero)
            if let WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "main" {
                    api.prevent_close();
                    let _ = w.hide();
                    // overlay in «sposta»: chiudendo la finestra si bloccano e si salvano le posizioni
                    overlay::on_settings_closed(w.app_handle());
                }
            }
            if let WindowEvent::Destroyed = e {
                if w.label() == overlay::SETTINGS_LABEL {
                    overlay::on_settings_closed(w.app_handle());
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("errore all'avvio di Rare Pit Wall");
}

#[cfg(test)]
mod pagina_coach {
    #[test]
    fn arriva_una_volta_nei_cruscotti_salvati() {
        let old = serde_json::json!({ "gt": { "pages": [{ "name": "Mia", "slots": [] }] }, "formula": { "pages": [] } });
        let v = super::add_coach_page(old);
        assert_eq!(v["gt"]["pages"].as_array().unwrap().len(), 2);
        assert_eq!(v["gt"]["pages"][1]["coach"], true);
        assert_eq!(v["formula"]["pages"].as_array().unwrap().len(), 1);
        // la seconda volta non cambia niente (anche se il pilota l'ha tolta)
        let mut again = v.clone();
        again["gt"]["pages"].as_array_mut().unwrap().pop();
        assert_eq!(super::add_coach_page(again)["gt"]["pages"].as_array().unwrap().len(), 1);
    }
}

#[cfg(test)]
mod canale_beta {
    #[test]
    fn prende_la_versione_piu_alta_non_in_bozza() {
        let list = serde_json::json!([
            { "draft": true, "tag_name": "v0.76.0", "assets": [{ "name": "latest.json", "browser_download_url": "https://x/bozza/latest.json" }] },
            { "draft": false, "prerelease": true, "tag_name": "v0.75.0-beta.1", "assets": [{ "name": "a.exe", "browser_download_url": "https://x/a.exe" }, { "name": "latest.json", "browser_download_url": "https://x/v0.75.0-beta.1/latest.json" }] },
            { "draft": false, "tag_name": "v0.74.0", "assets": [{ "name": "latest.json", "browser_download_url": "https://x/v0.74.0/latest.json" }] }
        ]);
        assert_eq!(super::beta_url(&list).unwrap().as_str(), "https://x/v0.75.0-beta.1/latest.json");
        assert!(super::beta_url(&serde_json::json!([])).is_none());
    }
}

#[cfg(test)]
mod messaggi_preparati {
    use super::*;
    /// Una correzione per tutti uscita dopo la beta non la nasconde; la versione definitiva sì
    #[test]
    fn beta_la_versione_piu_alta() {
        let rel = |t: &str| serde_json::json!({ "draft": false, "tag_name": t, "assets": [{ "name": "latest.json", "browser_download_url": format!("https://x.it/{t}/latest.json") }] });
        let pick = |l: Vec<serde_json::Value>| beta_url(&serde_json::Value::Array(l)).unwrap().to_string();
        assert_eq!(pick(vec![rel("v0.74.1"), rel("v0.75.0-beta.16"), rel("v0.75.0-beta.9")]), "https://x.it/v0.75.0-beta.16/latest.json");
        assert_eq!(pick(vec![rel("v0.75.0-beta.16"), rel("v0.75.0")]), "https://x.it/v0.75.0/latest.json");
        let mut vuota = rel("v0.76.0-beta.1");
        vuota["assets"] = serde_json::json!([]);
        assert_eq!(pick(vec![vuota, rel("v0.75.0")]), "https://x.it/v0.75.0/latest.json", "release ancora senza file");
    }

    #[test]
    fn al_giro_giusto() {
        *PLANNED.lock().unwrap() = vec![("a".into(), 5, "Gianluca".into(), "gestisci le gomme".into()), ("b".into(), 2, "Box".into(), "vecchio".into()), ("c".into(), 1, "Box".into(), "troppo vecchio".into())];
        PLANNED_SAID.lock().unwrap().clear();
        // giro 4 in corso (3 completati): «b» del giro 2 si dice ancora, «c» del giro 1 si salta
        assert_eq!(planned_due(3), vec![("Box".to_string(), "vecchio".to_string())]);
        assert!(planned_due(3).is_empty());
        assert_eq!(planned_due(4), vec![("Gianluca".to_string(), "gestisci le gomme".to_string())]);
        assert!(planned_due(5).is_empty(), "già detto");
    }
}

#[cfg(test)]
mod gara_ripartita {
    #[test]
    fn solo_se_torna_a_zero() {
        assert!(super::restarted(396.5, 0.0, false));
        assert!(super::restarted(108.3, 54.3, false));
        assert!(!super::restarted(100.0, 100.05, false));
        assert!(!super::restarted(400.0, 0.0, true), "replay");
        assert!(!super::restarted(1500.0, 900.0, false));
    }
}
