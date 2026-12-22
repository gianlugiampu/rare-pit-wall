//! Modalità spotter (bozza approvata da Gianluca il 22/12/2026): da spettatore gli overlay sono visti dalla parte di un
//! compagno, il tasto View passa al successivo, e la «Finestra da muretto» mostra tutto insieme sul secondo schermo.
//! Classifica e Relative vengono da iRacing; benzina e incidenti dei compagni dal sito (pit wall dal vivo).

use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const WALL_LABEL: &str = "ov-muretto";

/// Overlay che hanno senso guardando un compagno (gli altri parlano della tua auto: pedali, delta, radar…)
pub const ITEMS: &[&str] = &["segui", "relative", "classifica", "benzina", "benzinamini", "sessione", "mappa", "linea", "countdown", "meteo", "bandiere", "direzione", "distacchi", "giroveloce", "testa"];

/// Un compagno che si può seguire
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mate {
    pub idx: usize,
    pub number: String,
    pub name: String,
}

/// Cosa manda il programma del compagno al sito
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub fuel: Option<f32>,
    pub per_lap: Option<f32>,
    pub tank: Option<f32>,
    pub incidents: Option<i32>,
    pub laps_remain: Option<i32>,
    /// ultimo messaggio mandato da questo PC e se è arrivato al pilota
    pub msg: Option<String>,
    pub msg_done: bool,
}

/// Riga di un compagno, per l'overlay «Stai seguendo» e la finestra da muretto
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub idx: usize,
    pub number: String,
    pub name: String,
    pub pos: i32,
    pub live: Option<Live>,
}

/// Per le pagine: chi si segue (-1 = nessuno) e i compagni in sessione
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub idx: i32,
    pub team: Vec<Row>,
    /// tasto assegnato a «View», se c'è
    pub key: String,
}

static NEXT: AtomicU32 = AtomicU32::new(0);
static PICK: Mutex<Option<usize>> = Mutex::new(None);
/// dati dei compagni dal sito: auto → dati, con l'ora in cui sono arrivati
static LIVE: Mutex<Option<(Instant, HashMap<usize, Live>)>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
/// sessione in corso e compagno seguito (per i messaggi)
static NOW: Mutex<(i64, Option<usize>)> = Mutex::new((0, None));

/// Tasto View
pub fn press() {
    NEXT.fetch_add(1, Ordering::SeqCst);
}

/// Cosa serve sapere a ogni lettura
#[derive(Clone, Copy, Default)]
pub struct Input {
    pub connected: bool,
    pub on_track: bool,
    /// sei spettatore, o nella tua auto guida un compagno
    pub watching: bool,
    /// accensione automatica (spenta con la regia automatica)
    pub auto: bool,
    pub wall: bool,
    /// auto inquadrata da iRacing
    pub cam: i32,
}

/// Chi si sta seguendo
#[derive(Default)]
pub struct Follow {
    cur: Option<usize>,
    pub manual: bool,
    cam: i32,
}

#[derive(Debug, Default, PartialEq)]
pub struct Step {
    pub idx: Option<usize>,
    /// numero dell'auto da inquadrare (dopo View o un clic)
    pub camera: Option<String>,
    /// View premuto ma nessun compagno in sessione
    pub nobody: bool,
}

impl Follow {
    /// `presses`: quante volte è stato premuto View; `pick`: compagno scelto con un clic
    pub fn step(&mut self, i: Input, team: &[Mate], presses: u32, pick: Option<usize>) -> Step {
        if !i.connected || i.on_track {
            *self = Follow { cam: i.cam, ..Default::default() };
            return Step::default();
        }
        let asked = presses > 0 || pick.is_some();
        self.manual |= asked && !team.is_empty();
        let cam_new = i.cam != self.cam;
        self.cam = i.cam;
        if !(self.manual || i.wall || (i.auto && i.watching)) || team.is_empty() {
            self.cur = None;
            return Step { nobody: asked && team.is_empty(), ..Default::default() };
        }
        let on_cam = team.iter().position(|m| m.idx as i32 == i.cam);
        let had = self.cur.and_then(|c| team.iter().position(|m| m.idx == c));
        let mut k = had.or(on_cam).unwrap_or(0);
        // inquadri un altro compagno da iRacing: si segue lui
        if let Some(c) = on_cam.filter(|_| cam_new) {
            k = c;
        }
        if presses > 0 {
            // il primo View su un compagno mai seguito resta su di lui, poi si passa al successivo
            k = (k + presses as usize - usize::from(had.is_none())) % team.len();
        }
        if let Some(p) = pick.and_then(|p| team.iter().position(|m| m.idx == p)) {
            k = p;
        }
        self.cur = Some(team[k].idx);
        Step { idx: self.cur, camera: asked.then(|| team[k].number.clone()), nobody: false }
    }
}

/// Richieste arrivate da tasti e finestre
pub fn requests() -> (u32, Option<usize>) {
    (NEXT.swap(0, Ordering::SeqCst), PICK.lock().unwrap().take())
}

/// Dati di un compagno, se sono freschi
pub fn live_of(idx: usize) -> Option<Live> {
    LIVE.lock().unwrap().as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(20)).and_then(|(_, m)| m.get(&idx).cloned())
}

pub fn clear() {
    *LIVE.lock().unwrap() = None;
}

pub fn set_now(subsession: i64, idx: Option<usize>) {
    *NOW.lock().unwrap() = (subsession, idx);
}

/// Risposta del sito: { cars: [{ carIdx, fuelL, fuelPerLap, tankL, incidents, lapsRemain, msg, msgDone }] }
fn parse(v: &serde_json::Value) -> HashMap<usize, Live> {
    let f = |x: &serde_json::Value| x.as_f64().map(|x| x as f32).filter(|x| *x >= 0.0);
    let n = |x: &serde_json::Value| x.as_i64().map(|x| x as i32);
    v["cars"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| {
                    let live = Live {
                        fuel: f(&c["fuelL"]),
                        per_lap: f(&c["fuelPerLap"]).filter(|x| *x > 0.05),
                        tank: f(&c["tankL"]).filter(|x| *x > 0.0),
                        incidents: n(&c["incidents"]),
                        laps_remain: n(&c["lapsRemain"]).filter(|x| *x >= 0),
                        msg: c["msg"].as_str().map(str::to_string),
                        msg_done: c["msgDone"].as_bool().unwrap_or(false),
                    };
                    Some((c["carIdx"].as_u64()? as usize, live))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Chiede al sito i dati dei compagni (una richiesta alla volta)
pub fn fetch(app: &AppHandle, subsession: i64) {
    if subsession <= 0 || BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(token) = crate::load_config(app).token else {
        BUSY.store(false, Ordering::SeqCst);
        return;
    };
    tauri::async_runtime::spawn(async move {
        let res = crate::http().post(format!("{}/api/pitwall/spotter", crate::SITE)).bearer_auth(token).json(&serde_json::json!({ "subsession": subsession })).send().await;
        if let Ok(r) = res {
            if r.status().is_success() {
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                *LIVE.lock().unwrap() = Some((Instant::now(), parse(&v)));
            }
        }
        BUSY.store(false, Ordering::SeqCst);
    });
}

// ——— Comandi della finestra ———

#[tauri::command]
pub fn spotter_view(idx: Option<usize>) {
    match idx {
        Some(i) => *PICK.lock().unwrap() = Some(i),
        None => press(),
    }
}

/// Messaggio al pilota seguito: lo dice la sua Serena (come i messaggi della pagina Pit wall)
#[tauri::command]
pub async fn spotter_send(app: AppHandle, idx: usize, text: String) -> Result<(), String> {
    let (subsession, _) = *NOW.lock().unwrap();
    if subsession <= 0 {
        return Err("Nessuna sessione di iRacing in corso.".into());
    }
    let token = crate::load_config(&app).token.ok_or("Questo PC non è collegato al sito.")?;
    let body = serde_json::json!({ "subsession": subsession, "carIdx": idx, "text": text });
    let r = crate::http().post(format!("{}/api/pitwall/spotter", crate::SITE)).bearer_auth(token).json(&body).send().await.map_err(|_| "Sito non raggiungibile.".to_string())?;
    if r.status().is_success() {
        return Ok(());
    }
    let v: serde_json::Value = r.json().await.unwrap_or_default();
    Err(v["error"].as_str().unwrap_or("Messaggio non inviato.").to_string())
}

fn place_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("muretto.json"))
}

/// Apre la finestra da muretto dove l'avevi lasciata
#[tauri::command]
pub async fn spotter_open(app: AppHandle) {
    if let Some(w) = app.get_webview_window(WALL_LABEL) {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(&app, WALL_LABEL, WebviewUrl::App("spotter.html".into()))
        .title("Rare Pit Wall · Muretto")
        .inner_size(1240.0, 620.0)
        .min_inner_size(520.0, 360.0)
        .build();
    let Ok(w) = built else { return };
    let saved: Option<[i32; 4]> = place_path(&app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok());
    if let Some([x, y, ww, hh]) = saved {
        // solo se quello schermo c'è ancora
        if ww > 0 && hh > 0 && crate::overlay::on_some_monitor(&app, x + 40, y + 20) {
            let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
            let _ = w.set_size(tauri::PhysicalSize::new(ww as u32, hh as u32));
        }
    }
    let win = w.clone();
    w.on_window_event(move |e| {
        if let tauri::WindowEvent::CloseRequested { .. } = e {
            // ridotta a icona Windows dà una posizione finta
            if win.is_minimized().unwrap_or(false) {
                return;
            }
            if let (Ok(p), Ok(s), Some(f)) = (win.outer_position(), win.inner_size(), place_path(win.app_handle())) {
                let _ = std::fs::write(f, serde_json::json!([p.x, p.y, s.width, s.height]).to_string());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Vec<Mate> {
        [(4, "28"), (9, "19"), (12, "64")].iter().map(|(i, n)| Mate { idx: *i, number: n.to_string(), name: String::new() }).collect()
    }
    fn spect(cam: i32) -> Input {
        Input { connected: true, watching: true, auto: true, cam, ..Default::default() }
    }

    #[test]
    fn view_gira_i_compagni() {
        let mut f = Follow::default();
        // da spettatore si parte dal compagno inquadrato, senza muovere la telecamera
        assert_eq!(f.step(spect(9), &team(), 0, None), Step { idx: Some(9), camera: None, nobody: false });
        assert_eq!(f.step(spect(9), &team(), 1, None), Step { idx: Some(12), camera: Some("64".into()), nobody: false });
        // finché iRacing non ha cambiato inquadratura si resta sul nuovo
        assert_eq!(f.step(spect(9), &team(), 0, None).idx, Some(12));
        assert_eq!(f.step(spect(12), &team(), 1, None).idx, Some(4));
        assert_eq!(f.step(spect(4), &team(), 0, Some(9)).camera.as_deref(), Some("19"));
        // inquadratura cambiata in iRacing: su un compagno si segue, su un avversario no
        assert_eq!(f.step(spect(12), &team(), 0, None).idx, Some(12));
        assert_eq!(f.step(spect(30), &team(), 0, None).idx, Some(12));
    }

    #[test]
    fn quando_si_accende() {
        let mut f = Follow::default();
        let garage = Input { connected: true, auto: true, cam: 30, ..Default::default() };
        assert_eq!(f.step(garage, &team(), 0, None).idx, None);
        // View la accende a mano sul primo compagno; in macchina si spegne
        assert_eq!(f.step(garage, &team(), 1, None).idx, Some(4));
        assert_eq!(f.step(garage, &team(), 0, None).idx, Some(4));
        assert_eq!(f.step(Input { on_track: true, ..garage }, &team(), 0, None).idx, None);
        assert_eq!(f.step(garage, &team(), 0, None).idx, None);
        // la finestra da muretto aperta la accende
        assert_eq!(f.step(Input { wall: true, ..garage }, &team(), 0, None).idx, Some(4));
        // spenta l'accensione automatica, lo spettatore resta com'è
        assert_eq!(Follow::default().step(Input { auto: false, ..spect(4) }, &team(), 0, None).idx, None);
        assert!(Follow::default().step(spect(4), &[], 1, None).nobody);
    }

    #[test]
    fn compagno_uscito() {
        let mut f = Follow::default();
        f.step(spect(12), &team(), 0, None);
        assert_eq!(f.step(spect(12), &team()[..2], 0, None).idx, Some(4));
    }

    #[test]
    fn dati_dal_sito() {
        let m = parse(&serde_json::json!({ "cars": [{ "carIdx": 9, "fuelL": 31.2, "fuelPerLap": 2.75, "tankL": null, "incidents": 7, "lapsRemain": -1, "msg": "Box", "msgDone": true }] }));
        let l = &m[&9];
        assert_eq!((l.fuel, l.per_lap, l.tank, l.incidents, l.laps_remain, l.msg_done), (Some(31.2), Some(2.75), None, Some(7), None, true));
        assert!(parse(&serde_json::json!({})).is_empty());
    }
}
