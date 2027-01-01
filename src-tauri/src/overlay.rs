//! P8 · Overlay Rare: finestrelle trasparenti sopra iRacing (delta, benzina, pedali, sessione…).
//!
//! - Ogni overlay è una finestra senza bordi, trasparente, sempre in primo piano, fuori dalla barra delle applicazioni,
//!   che **non prende mai il controllo della tastiera** (iRacing resta in primo piano) e lascia passare i clic.
//! - «Sposta overlay» (tasto Ctrl+Maiusc+M o dalle impostazioni): gli overlay diventano trascinabili; quando si
//!   blocca, le posizioni si salvano per la combinazione di monitor attuale (singolo, ultrawide, triplo…).
//! - Ctrl+Maiusc+O li nasconde/mostra al volo.
//! - Un secondo lettore di iRacing, a 60 Hz e solo quando c'è almeno un overlay aperto, manda i dati alle finestre.
//! - Le impostazioni (accesi/spenti, trasparenza, grandezza, informazioni da mostrare) sono in `overlay.json`.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, EventTarget, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::irsdk;

#[path = "muretto.rs"]
pub mod muretto;

/// Finestre degli overlay. `item`: l'overlay nelle impostazioni (il radar ha due finestre, una per lato);
/// `pos`: centro orizzontale e lato alto, in frazioni del monitor principale (posizione di partenza);
/// `on`: acceso di base; `edge`: -1/1 = striscia fissa al bordo sinistro/destro del monitor principale (radar a luci).
pub struct Kind {
    pub id: &'static str,
    pub item: &'static str,
    pub name: &'static str,
    size: (f64, f64),
    pos: (f64, f64),
    on: bool,
    edge: i8,
}

const fn kind(id: &'static str, name: &'static str, size: (f64, f64), pos: (f64, f64)) -> Kind {
    Kind { id, item: id, name, size, pos, on: true, edge: 0 }
}

pub const KINDS: &[Kind] = &[
    kind("relative", "Relative", (330.0, 180.0), (0.16, 0.08)),
    kind("classifica", "Classifica", (470.0, 260.0), (0.84, 0.08)),
    kind("delta", "Delta", (300.0, 52.0), (0.5, 0.05)),
    // Tempi in colonna come la blackbox di iRacing (richiesta di Gianluca del 2/12/2026), spento di base
    Kind { on: false, ..kind("tempi", "Tempi", (190.0, 200.0), (0.9, 0.42)) },
    Kind { on: false, ..kind("benzinamini", "Benzina mini", (120.0, 64.0), (0.94, 0.7)) },
    Kind { on: false, ..kind("countdown", "Tempo che resta", (150.0, 64.0), (0.5, 0.12)) },
    // cartello del box (idea 26, 3/12/2026), spento di base
    Kind { on: false, ..kind("cartello", "Cartello del box", (300.0, 70.0), (0.5, 0.3)) },
    kind("sessione", "Sessione", (350.0, 26.0), (0.5, 0.14)),
    kind("benzina", "Benzina", (190.0, 130.0), (0.88, 0.66)),
    // modalità spotter (22/12/2026): si vede solo mentre segui un compagno
    kind("segui", "Spotter: chi segui", (250.0, 70.0), (0.5, 0.05)),
    kind("pedali", "Pedali", (340.0, 74.0), (0.66, 0.86)),
    kind("mappa", "Mappa", (230.0, 170.0), (0.1, 0.55)),
    // Coach in overlay (bozza v1 approvata il 25/11/2026), spenti di base
    Kind { on: false, ..kind("frenata", "Frenata", (320.0, 72.0), (0.5, 0.62)) },
    Kind { on: false, ..kind("tracce", "Gas e freno", (340.0, 100.0), (0.3, 0.86)) },
    // P10: Bandiere grandi senza scritte (bozza v3 approvata il 25/11/2026), spento di base
    Kind { on: false, ..kind("bandiere", "Bandiere", (120.0, 90.0), (0.5, 0.22)) },
    // P13: Stratega (bozza v1 approvata il 25/11/2026), spento di base: si accende dalla scheda Overlay
    Kind { on: false, ..kind("stratega", "Stratega", (330.0, 150.0), (0.84, 0.42)) },
    // 29: i due piani di sosta in un overlay a parte (bozza B del 22/12/2026), spento di base
    Kind { on: false, ..kind("strategia", "Strategia", (340.0, 180.0), (0.84, 0.58)) },
    // Meteo e pista (idea scelta il 26/11/2026), spento di base
    // Meteo in colonna di base, o in striscia orizzontale come la foto di Gianluca (scelta del 2/12/2026)
    Kind { on: false, ..kind("meteo", "Meteo e pista", (130.0, 170.0), (0.93, 0.22)) },
    // Giro lanciato e Incidenti (idee scelte da Gianluca il 2/12/2026), spenti di base
    Kind { on: false, ..kind("lanciato", "Giro lanciato", (260.0, 92.0), (0.5, 0.26)) },
    Kind { on: false, ..kind("incidenti", "Incidenti", (170.0, 70.0), (0.12, 0.2)) },
    Kind { on: false, ..kind("curva", "Prossima curva", (220.0, 96.0), (0.5, 0.72)) },
    Kind { on: false, ..kind("bias", "Ripartizione di frenata", (180.0, 70.0), (0.5, 0.4)) },
    Kind { on: false, ..kind("deltabar", "Barra del delta", (900.0, 12.0), (0.5, 0.01)) },
    // B2 (idee RaceLab, bozze approvate da Gianluca l'8/12/2026), spenti di base
    Kind { on: false, ..kind("forzag", "Forza G", (190.0, 230.0), (0.78, 0.6)) },
    Kind { on: false, ..kind("grafico", "Grafico dei tempi", (360.0, 200.0), (0.2, 0.62)) },
    Kind { on: false, ..kind("linea", "Pista in linea", (560.0, 58.0), (0.5, 0.92)) },
    Kind { on: false, ..kind("arriva", "Avviso di chi arriva", (320.0, 54.0), (0.5, 0.78)) },
    // B3 (idee RaceLab, bozze approvate da Gianluca l'8/12/2026), spenti di base
    Kind { on: false, ..kind("aibox", "Aiuto ai box", (300.0, 230.0), (0.5, 0.5)) },
    Kind { on: false, ..kind("distacchi", "Andamento dei distacchi", (360.0, 210.0), (0.84, 0.5)) },
    Kind { on: false, ..kind("direzione", "Direzione gara", (330.0, 150.0), (0.5, 0.2)) },
    Kind { on: false, ..kind("deltagiro", "Delta lungo il giro", (400.0, 170.0), (0.5, 0.7)) },
    Kind { on: false, ..kind("velcurve", "Velocità in curva", (330.0, 190.0), (0.16, 0.5)) },
    // novità del 10/12/2026 (bozze approvate da Gianluca), spente di base
    Kind { on: false, ..kind("luci", "Luci di cambiata", (340.0, 80.0), (0.5, 0.08)) },
    Kind { on: false, ..kind("dato", "Dato a scelta 1", (150.0, 60.0), (0.1, 0.62)) },
    Kind { on: false, ..kind("dato2", "Dato a scelta 2", (150.0, 60.0), (0.1, 0.7)) },
    Kind { on: false, ..kind("dato3", "Dato a scelta 3", (150.0, 60.0), (0.1, 0.78)) },
    Kind { on: false, ..kind("giroveloce", "Avviso giro più veloce", (320.0, 54.0), (0.5, 0.14)) },
    Kind { on: false, ..kind("testa", "Testa a testa", (320.0, 150.0), (0.84, 0.3)) },
    // C5 (11/12/2026): ingresso, corsia e uscita della sosta confrontati con il tuo meglio
    Kind { on: false, ..kind("sosta", "Ingresso e uscita box", (340.0, 170.0), (0.5, 0.3)) },
    // S1 (29/12/2026): commenti sull'assetto quando sei fermo ai box (bozza approvata), spento di base
    Kind { on: false, ..kind("assetto", "Com'è l'auto?", (360.0, 230.0), (0.5, 0.6)) },
    // 1/1/2027: una regolazione alla volta sopra il garage. Si apre solo dal tasto della scheda Assetto
    Kind { on: false, ..kind("garage", "Da cambiare nel garage", (340.0, 190.0), (0.86, 0.1)) },
    // C6 (11/12/2026): in quale curva ti prende la classe più veloce, o prendi un doppiato
    Kind { on: false, ..kind("incontro", "Dove ti raggiungono", (360.0, 90.0), (0.5, 0.84)) },
    // P8.4: box del pit wall (spento di base, compare solo quando arriva un messaggio) e radar a luci
    Kind { on: false, ..kind("box", "Box del pit wall", (330.0, 34.0), (0.16, 0.34)) },
    // radar a barre: due barre ai lati della tua auto, spostabili e ridimensionabili (scelta di Gianluca del 24/11/2026)
    Kind { item: "radar", ..kind("radar-barre", "Radar", (220.0, 250.0), (0.5, 0.32)) },
    Kind { item: "radar", edge: -1, ..kind("radar-sx", "Radar a luci", (45.0, 400.0), (0.0, 0.0)) },
    Kind { item: "radar", edge: 1, ..kind("radar-dx", "Radar a luci", (45.0, 400.0), (0.0, 0.0)) },
];

/// Overlay delle impostazioni (senza ripetere il radar)
fn items() -> Vec<&'static str> {
    let mut v: Vec<&str> = KINDS.iter().map(|k| k.item).collect();
    v.dedup();
    v
}

pub const SETTINGS_LABEL: &str = "overlay-impostazioni";

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub on: bool,
    /// Opacità dello sfondo (0–100)
    pub opacity: u8,
    /// Grandezza in percento (60–200)
    pub scale: u16,
    /// Informazioni da mostrare e altre scelte dell'overlay (le decide la pagina dell'overlay)
    pub opts: serde_json::Value,
}

impl Default for Item {
    fn default() -> Self {
        Item { on: true, opacity: 86, scale: 100, opts: serde_json::json!({}) }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Interruttore generale: spento di base (chi aggiorna il programma non si trova finestre a sorpresa)
    pub enabled: bool,
    /// Quando si vedono: "pista" (solo in macchina), "iracing" (con iRacing aperto, anche replay) o "sempre"
    pub show: String,
    pub items: BTreeMap<String, Item>,
    /// Posizioni salvate: combinazione di monitor → overlay → [x, y] in pixel dello schermo
    pub layouts: BTreeMap<String, BTreeMap<String, [i32; 2]>>,
    /// F11 · modalità streaming: Stratega, Benzina e Box non finiscono nella diretta (il pilota li vede)
    pub stream: bool,
    /// F43 · modalità leggera: overlay aggiornati 20 volte al secondo e senza animazioni (PC meno potenti)
    pub light: bool,
    /// F10 · ricorda quali overlay sono accesi per ogni auto e li riaccende quando sali su quell'auto
    pub per_car: bool,
    pub cars: BTreeMap<String, BTreeMap<String, bool>>,
    /// Layout per tipo di sessione (idea scelta il 26/11/2026): overlay accesi diversi in prova, qualifica e gara.
    /// Si salvano in `cars` con la chiave «auto|tipo» (auto vuota se non si ricordano anche per auto).
    pub per_session: bool,
    /// F39 · regia automatica: da spettatore o nel replay, l'inquadratura va sulla battaglia più vicina
    pub director: bool,
    /// modalità spotter (22/12/2026): da spettatore gli overlay seguono da soli un compagno
    pub spotter: bool,
    /// F21 · modalità notte degli overlay: "auto" (quando in iRacing è notte), "sempre", "mai"
    pub night: String,
    /// aspetto (2/12/2026): "rare" (viola) o "neutro" (grigio)
    #[serde(default = "theme_rare")]
    pub theme: String,
    /// Preset con nome (3/12/2026): overlay accesi, grandezze e posizioni, per GT o Formula; il preferito di ogni
    /// categoria si usa da solo in iRacing
    pub presets: Vec<Preset>,
    /// preset in uso (nome)
    pub active_preset: String,
    /// B1 (8/12/2026, idea 16): soprannomi dei piloti negli overlay (nome iRacing → soprannome)
    pub nicks: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    /// "gt" o "formula"
    pub cat: String,
    /// preferito della sua categoria
    pub fav: bool,
    pub items: BTreeMap<String, Item>,
    pub layouts: BTreeMap<String, BTreeMap<String, [i32; 2]>>,
    /// foto di sfondo scelta dal pilota (nome del file nella cartella dei preset), vuoto = foto Rare della categoria
    pub bg: String,
    /// idea 43 (3/12/2026): impostazioni di Serena di questo preset (frasi accese, profilo…); vuote = non cambiano
    pub engineer: Option<serde_json::Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: false, show: "pista".into(), items: BTreeMap::new(), layouts: BTreeMap::new(), stream: false, light: false, per_car: true, cars: BTreeMap::new(), per_session: false, director: false, spotter: true, night: "auto".into(), theme: "rare".into(), presets: Vec::new(), active_preset: String::new(), nicks: BTreeMap::new() }
    }
}

/// Tipo della sessione in corso (per i bip del Coach)
static STATE_SESSION: Mutex<String> = Mutex::new(String::new());

/// F10 · auto su cui sei adesso (nome di iRacing)
static CUR_CAR: Mutex<String> = Mutex::new(String::new());

/// F10 · cambiata auto: si riaccendono gli overlay che avevi con quell'auto
/// Tipo di sessione per i layout: "prova", "qualifica" o "gara"
fn session_kind(session: &str) -> &'static str {
    if session == "Race" {
        "gara"
    } else if session.contains("Qualify") {
        "qualifica"
    } else {
        "prova"
    }
}

/// Chiave degli overlay ricordati: per auto, per tipo di sessione, o tutte e due
fn layout_key(s: &Settings, car: &str, session: &str) -> Option<String> {
    if s.per_session && !session.is_empty() {
        Some(format!("{}|{}", if s.per_car { car } else { "" }, session_kind(session)))
    } else if s.per_car && !car.is_empty() {
        Some(car.to_string())
    } else {
        None
    }
}

/// Categoria dell'auto per i preset: "formula" per monoposto e formula, "gt" per tutte le altre
pub fn car_category(category: &str, car: &str) -> &'static str {
    if category.to_lowercase().contains("formula") {
        return "formula";
    }
    let c = car.to_lowercase();
    const F: [&str; 22] = [
        "formula", "f4", "f3", "f2", "dallara", "indy", "ir-18", "ir18", "skip barber", "ray ff", "pm-18", "usf", "lights",
        "super formula", "sf23", "sf19", "lotus 49", "lotus 79", "williams", "mclaren mp4", "mercedes w", "red bull",
    ];
    if F.iter().any(|k| c.contains(k)) || c.starts_with("ferrari sf") {
        "formula"
    } else {
        "gt"
    }
}

/// Alla prima volta: due preset, «GT3» e «Formula», con la disposizione attuale, tutti e due preferiti
fn ensure_presets(s: &mut Settings) {
    if s.presets.is_empty() {
        for (name, cat) in [("GT3", "gt"), ("Formula", "formula")] {
            s.presets.push(Preset { name: name.into(), cat: cat.into(), fav: true, items: s.items.clone(), layouts: s.layouts.clone(), bg: String::new(), engineer: None });
        }
        s.active_preset = "GT3".into();
    }
}

/// Usa un preset: overlay accesi, grandezze e posizioni; sposta subito le finestre aperte
fn load_preset(app: &AppHandle, name: &str) {
    let key = monitor_key(app);
    let serena: Option<serde_json::Value>;
    let s = {
        let mut st = STATE.lock().unwrap();
        ensure_presets(&mut st.settings);
        let Some(p) = st.settings.presets.iter().find(|p| p.name == name).cloned() else { return };
        st.settings.items = p.items.clone();
        serena = p.engineer.clone();
        if let Some(l) = p.layouts.get(&key) {
            st.settings.layouts.insert(key.clone(), l.clone());
        }
        st.settings.active_preset = p.name.clone();
        st.settings.clone()
    };
    save(app, &s);
    sync(app);
    for k in KINDS.iter().filter(|k| k.edge == 0) {
        if let Some(w) = app.get_webview_window(&label(k.id)) {
            let (x, y) = position_for(app, k, &s);
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
    }
    // Serena del preset (idea 43)
    if let Some(v) = serena {
        crate::set_engineer_value(app, &v);
    }
    let _ = app.emit("presets-changed", ());
}

/// Salva nel preset in uso quello che c'è adesso (overlay accesi, grandezze, posizioni)
fn store_active_preset(app: &AppHandle) {
    let key = monitor_key(app);
    let serena = crate::engineer_value(app);
    let s = {
        let mut st = STATE.lock().unwrap();
        ensure_presets(&mut st.settings);
        let items = st.settings.items.clone();
        let layout = st.settings.layouts.get(&key).cloned();
        let active = st.settings.active_preset.clone();
        if let Some(p) = st.settings.presets.iter_mut().find(|p| p.name == active) {
            p.items = items;
            p.engineer = Some(serena);
            if let Some(l) = layout {
                p.layouts.insert(key.clone(), l);
            }
        }
        st.settings.clone()
    };
    save(app, &s);
}

// ——— C2 · Disposizioni condivise col team (11/12/2026) ———
// Le posizioni viaggiano in proporzione al monitor principale, così si adattano allo schermo di chi le prende.

/// Il preset in uso pronto da condividere: nome, categoria e dati (overlay, impostazioni, posizioni in proporzione)
pub fn layout_export(app: &AppHandle) -> Option<(String, String, serde_json::Value)> {
    remember_positions(app);
    store_active_preset(app);
    let key = monitor_key(app);
    let m = app.primary_monitor().ok().flatten()?;
    let (p, sz) = (m.position(), m.size());
    let st = STATE.lock().unwrap();
    let pr = st.settings.presets.iter().find(|x| x.name == st.settings.active_preset)?.clone();
    let mut pos = serde_json::Map::new();
    if let Some(l) = pr.layouts.get(&key) {
        for (id, [x, y]) in l {
            let fx = (x - p.x) as f64 / sz.width.max(1) as f64;
            let fy = (y - p.y) as f64 / sz.height.max(1) as f64;
            pos.insert(id.clone(), serde_json::json!([(fx * 10000.0).round() / 10000.0, (fy * 10000.0).round() / 10000.0]));
        }
    }
    Some((pr.name, pr.cat, serde_json::json!({ "items": pr.items, "pos": pos, "w": sz.width, "h": sz.height })))
}

/// Prende una disposizione del team: nel preset in uso («Copia da… → dal team») o come preset nuovo («Usa» dal sito)
pub fn layout_import(app: &AppHandle, name: &str, cat: &str, data: &serde_json::Value, into_active: bool) -> Result<String, String> {
    let items: BTreeMap<String, Item> = serde_json::from_value(data["items"].clone()).map_err(|_| "Disposizione non valida".to_string())?;
    let key = monitor_key(app);
    let m = app.primary_monitor().ok().flatten().ok_or("Monitor non trovato")?;
    let (p, sz) = (m.position(), m.size());
    let mut l: BTreeMap<String, [i32; 2]> = BTreeMap::new();
    if let Some(o) = data["pos"].as_object() {
        for (id, v) in o {
            if let (Some(fx), Some(fy)) = (v[0].as_f64(), v[1].as_f64()) {
                l.insert(id.clone(), [p.x + (fx * sz.width as f64).round() as i32, p.y + (fy * sz.height as f64).round() as i32]);
            }
        }
    }
    store_active_preset(app);
    let target = {
        let mut st = STATE.lock().unwrap();
        ensure_presets(&mut st.settings);
        if into_active {
            let active = st.settings.active_preset.clone();
            let dst = st.settings.presets.iter_mut().find(|x| x.name == active).ok_or("Nessun preset in uso")?;
            dst.items = items;
            dst.layouts.insert(key, l);
            active
        } else {
            let base: String = name.trim().chars().take(30).collect();
            let base = if base.is_empty() { "Dal team".to_string() } else { base };
            let mut n = base.clone();
            let mut i = 2;
            while st.settings.presets.iter().any(|x| x.name.eq_ignore_ascii_case(&n)) {
                n = format!("{} {i}", base.chars().take(27).collect::<String>());
                i += 1;
            }
            let mut layouts = BTreeMap::new();
            layouts.insert(key, l);
            let cat = if cat == "formula" { "formula" } else { "gt" };
            st.settings.presets.push(Preset { name: n.clone(), cat: cat.into(), fav: false, items, layouts, bg: String::new(), engineer: None });
            n
        }
    };
    load_preset(app, &target);
    Ok(target)
}

/// In iRacing: cambiata categoria d'auto → il preferito di quella categoria
static CUR_CAT: Mutex<String> = Mutex::new(String::new());
/// Categoria dell'auto in uso ("gt" o "formula"), anche per il cruscotto sul telefono
pub fn current_cat() -> String {
    let c = CUR_CAT.lock().unwrap().clone();
    if c.is_empty() { "gt".into() } else { c }
}
fn apply_favorite(app: &AppHandle, cat: &str) {
    if *CUR_CAT.lock().unwrap() == cat {
        return;
    }
    *CUR_CAT.lock().unwrap() = cat.to_string();
    let name = {
        let mut st = STATE.lock().unwrap();
        ensure_presets(&mut st.settings);
        st.settings.presets.iter().find(|p| p.cat == cat && p.fav).map(|p| p.name.clone())
    };
    if let Some(n) = name {
        load_preset(app, &n);
    }
}

/// Riaccende gli overlay ricordati per l'auto e/o il tipo di sessione in corso
fn apply_layout(app: &AppHandle) {
    let car = CUR_CAR.lock().unwrap().clone();
    let session = STATE_SESSION.lock().unwrap().clone();
    let changed = {
        let mut st = STATE.lock().unwrap();
        let Some(key) = layout_key(&st.settings, &car, &session) else { return };
        let Some(saved) = st.settings.cars.get(&key).cloned() else { return };
        let mut changed = false;
        for (id, on) in saved {
            let mut it = st.settings.item(&id);
            if it.on != on {
                it.on = on;
                st.settings.items.insert(id, it);
                changed = true;
            }
        }
        changed.then(|| st.settings.clone())
    };
    if let Some(s) = changed {
        save(app, &s);
        sync(app);
    }
}

/// F11 · la finestra non compare nelle catture dello schermo (OBS, Discord…), ma sul monitor sì
#[cfg(windows)]
fn exclude_capture(w: &WebviewWindow, on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
    let Ok(h) = w.hwnd() else { return };
    unsafe {
        SetWindowDisplayAffinity(h.0 as windows_sys::Win32::Foundation::HWND, if on { 0x11 } else { 0 });
    }
}
#[cfg(not(windows))]
fn exclude_capture(_w: &WebviewWindow, _on: bool) {}

/// F39 · regia automatica: la battaglia da inquadrare (auto che insegue), o None.
/// `cars`: (indice, posizione, tempo dietro al leader, ai box, del team). Si preferiscono le battaglie con il team.
pub fn director_pick(cars: &[(usize, i32, f32, bool, bool)]) -> Option<usize> {
    let mut v: Vec<&(usize, i32, f32, bool, bool)> = cars.iter().filter(|c| c.1 > 0 && !c.3).collect();
    v.sort_by_key(|c| c.1);
    let mut best: Option<(f32, usize)> = None;
    for w in v.windows(2) {
        let (a, b) = (w[0], w[1]);
        let gap = b.2 - a.2;
        if !(0.0..1.5).contains(&gap) {
            continue;
        }
        let score = gap - if a.4 || b.4 { 0.7 } else { 0.0 };
        if best.map_or(true, |(s, _)| score < s) {
            best = Some((score, b.0));
        }
    }
    best.map(|(_, i)| i)
}

/// F39 · cambia l'auto inquadrata (iRacing, telecamera attuale)
#[cfg(windows)]
fn camera_on(number: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{RegisterWindowMessageW, SendNotifyMessageW, HWND_BROADCAST};
    let name: Vec<u16> = "IRSDK_BROADCASTMSG\0".encode_utf16().collect();
    let Ok(num) = number.trim().parse::<i32>() else { return };
    unsafe {
        let msg = RegisterWindowMessageW(name.as_ptr());
        if msg != 0 {
            SendNotifyMessageW(HWND_BROADCAST, msg, ((1u32 & 0xffff) | ((num as u32 & 0xffff) << 16)) as usize, 0);
        }
    }
}
#[cfg(not(windows))]
fn camera_on(_number: &str) {}

/// F11 · overlay con informazioni del team, nascosti alla diretta in modalità streaming
const STREAM_HIDE: &[&str] = &["stratega", "strategia", "benzina", "box", "assetto", "garage"];

impl Settings {
    fn item(&self, id: &str) -> Item {
        let on = KINDS.iter().find(|k| k.item == id).map(|k| k.on).unwrap_or(true);
        self.items.get(id).cloned().unwrap_or(Item { on, ..Default::default() })
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Game {
    iracing: bool,
    on_track: bool,
    /// si sta seguendo un compagno (modalità spotter)
    spot: bool,
}

#[derive(Default)]
struct State {
    settings: Settings,
    edit: bool,
    /// in «Sposta» si muove solo l'overlay selezionato (3/12/2026); gli altri restano come in gara
    sel: String,
    /// nascosti con il tasto rapido
    hidden: bool,
    game: Game,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn settings_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("overlay.json"))
}

fn save(app: &AppHandle, s: &Settings) {
    if let Some(p) = settings_path(app) {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, serde_json::to_string_pretty(s).unwrap_or_default());
    }
}

/// Combinazione dei monitor collegati (es. "2560x1440@0,0+1920x1080@2560,0"): le posizioni si salvano per ognuna
fn monitor_key(app: &AppHandle) -> String {
    let mut mons: Vec<(i32, i32, u32, u32)> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| (m.position().x, m.position().y, m.size().width, m.size().height))
        .collect();
    mons.sort();
    mons.iter().map(|(x, y, w, h)| format!("{w}x{h}@{x},{y}")).collect::<Vec<_>>().join("+")
}

/// Il punto è dentro uno dei monitor? (se un monitor è stato staccato, l'overlay torna alla posizione di partenza)
pub fn on_some_monitor(app: &AppHandle, x: i32, y: i32) -> bool {
    app.available_monitors().unwrap_or_default().iter().any(|m| {
        let (p, s) = (m.position(), m.size());
        x >= p.x && y >= p.y && x < p.x + s.width as i32 - 20 && y < p.y + s.height as i32 - 20
    })
}

/// Posizione dell'overlay: quella salvata per questi monitor, altrimenti quella di partenza sul monitor principale
fn position_for(app: &AppHandle, k: &Kind, s: &Settings) -> (i32, i32) {
    if let Some([x, y]) = s.layouts.get(&monitor_key(app)).and_then(|l| l.get(k.id)) {
        if on_some_monitor(app, *x, *y) {
            return (*x, *y);
        }
    }
    let Some(m) = app.primary_monitor().ok().flatten() else { return (100, 100) };
    let (p, sz, f) = (m.position(), m.size(), m.scale_factor());
    let scale = s.item(k.item).scale as f64 / 100.0;
    let w = k.size.0 * f * scale;
    (p.x + (sz.width as f64 * k.pos.0 - w / 2.0) as i32, p.y + (sz.height as f64 * k.pos.1) as i32)
}

/// Radar a luci: striscia alta come il monitor principale, larga quanto scelto, al bordo sinistro o destro (pixel dello schermo)
fn edge_rect(app: &AppHandle, k: &Kind, s: &Settings) -> (i32, i32, u32, u32) {
    let Some(m) = app.primary_monitor().ok().flatten() else { return (0, 0, 45, 400) };
    let (p, sz, f) = (m.position(), m.size(), m.scale_factor());
    let width = s.item(k.item).opts.get("width").and_then(|v| v.as_f64()).unwrap_or(45.0).clamp(10.0, 300.0);
    let w = (width * f).round() as u32;
    let x = if k.edge < 0 { p.x } else { p.x + sz.width as i32 - w as i32 };
    (x, p.y, w, sz.height)
}

fn label(id: &str) -> String {
    format!("ov-{id}")
}

/// Clic che passano attraverso l'overlay (bloccato) o che lo prendono (modalità «sposta»).
/// Fatto direttamente con Windows: così la finestra non viene mai attivata e iRacing non perde la tastiera.
#[cfg(windows)]
fn click_through(w: &WebviewWindow, on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let Ok(h) = w.hwnd() else { return };
    let hwnd = h.0 as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let base = ex | (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize;
        let new = if on { base | (WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize } else { base & !(WS_EX_TRANSPARENT as isize) };
        if new != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
            SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }
}
#[cfg(not(windows))]
fn click_through(_w: &WebviewWindow, _on: bool) {}

/// Apre, chiude e aggiorna le finestre degli overlay secondo impostazioni, iRacing e tasto rapido
pub fn sync(app: &AppHandle) {
    let (settings, edit, show, spot) = {
        let st = STATE.lock().unwrap();
        let s = &st.settings;
        let when = match s.show.as_str() {
            "sempre" => true,
            "iracing" => st.game.iracing,
            _ => st.game.on_track || st.game.spot,
        };
        (s.clone(), st.edit, s.enabled && (st.edit || (!st.hidden && when)), st.game.spot && !st.edit)
    };
    for k in KINDS {
        let mut want = show && settings.item(k.item).on;
        // seguendo un compagno restano solo gli overlay che parlano di lui
        want = want && (!spot || crate::spotter::ITEMS.contains(&k.item)) && (k.item != "segui" || spot || edit);
        // nel garage non si è in pista: lo apre il tasto della scheda Assetto, anche con gli altri overlay spenti
        if k.item == "garage" {
            want = crate::garage::is_open() || (edit && want);
        }
        // radar: barre, luci ai bordi o tutte e due (di base le barre)
        if k.item == "radar" {
            let style = settings.item("radar").opts.get("style").and_then(|v| v.as_str()).unwrap_or("barre").to_string();
            let bars = k.edge == 0;
            want = want && (style == "entrambe" || (bars && style == "barre") || (!bars && style == "luci"));
        }
        let existing = app.get_webview_window(&label(k.id));
        // il radar non si sposta: resta sempre trasparente ai clic, al bordo dello schermo
        let fixed = k.edge != 0;
        match (want, existing) {
            (true, Some(w)) => {
                click_through(&w, !edit || fixed);
                exclude_capture(&w, settings.stream && STREAM_HIDE.contains(&k.id));
                if fixed {
                    let (x, y, ww, hh) = edge_rect(app, k, &settings);
                    let _ = w.set_size(tauri::PhysicalSize::new(ww, hh));
                    let _ = w.set_position(PhysicalPosition::new(x, y));
                }
            }
            (true, None) => {
                let f = app.primary_monitor().ok().flatten().map(|m| m.scale_factor()).unwrap_or(1.0);
                let scale = settings.item(k.item).scale as f64 / 100.0;
                let (x, y, size) = if fixed {
                    let (x, y, ww, hh) = edge_rect(app, k, &settings);
                    (x, y, (ww as f64 / f, hh as f64 / f))
                } else {
                    let (x, y) = position_for(app, k, &settings);
                    (x, y, (k.size.0 * scale, k.size.1 * scale))
                };
                let built = WebviewWindowBuilder::new(app, label(k.id), WebviewUrl::App("overlay.html".into()))
                    .title(format!("Rare · {}", k.name))
                    .transparent(true)
                    .decorations(false)
                    .shadow(false)
                    .resizable(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .focused(false)
                    .focusable(false)
                    .inner_size(size.0, size.1)
                    // senza minimo: Windows altrimenti allarga le finestre strette (radar) a 136 pixel
                    .min_inner_size(1.0, 1.0)
                    .position(x as f64 / f, y as f64 / f)
                    .build();
                if let Ok(w) = built {
                    if fixed {
                        // alla creazione Windows impone 136 pixel di larghezza minima: si rimette la misura giusta
                        let (_, _, ww, hh) = edge_rect(app, k, &settings);
                        let _ = w.set_size(tauri::PhysicalSize::new(ww, hh));
                    }
                    let _ = w.set_position(PhysicalPosition::new(x, y));
                    click_through(&w, !edit || fixed);
                    exclude_capture(&w, settings.stream && STREAM_HIDE.contains(&k.id));
                }
            }
            (false, Some(w)) => {
                let _ = w.destroy();
            }
            (false, None) => {}
        }
    }
    let _ = app.emit_filter("ov-config", config_payload(&settings, edit), is_overlay_target);
}

pub fn is_overlay_target(t: &EventTarget) -> bool {
    match t {
        EventTarget::WebviewWindow { label } | EventTarget::Webview { label } | EventTarget::Window { label } => {
            label.starts_with("ov-") || label == SETTINGS_LABEL || label == "main"
        }
        _ => false,
    }
}

fn config_payload(s: &Settings, edit: bool) -> serde_json::Value {
    let sel = STATE.try_lock().map(|st| st.sel.clone()).unwrap_or_default();
    serde_json::json!({ "edit": edit, "sel": sel, "light": s.light, "night": s.night, "theme": s.theme, "nicks": s.nicks, "items": items().into_iter().map(|id| (id, s.item(id))).collect::<BTreeMap<_, _>>() })
}

/// Salva le posizioni degli overlay aperti per la combinazione di monitor attuale
fn remember_positions(app: &AppHandle) {
    let key = monitor_key(app);
    let mut st = STATE.lock().unwrap();
    for k in KINDS.iter().filter(|k| k.edge == 0) {
        if let Some(w) = app.get_webview_window(&label(k.id)) {
            if let Ok(p) = w.outer_position() {
                st.settings.layouts.entry(key.clone()).or_default().insert(k.id.into(), [p.x, p.y]);
            }
        }
    }
    let s = st.settings.clone();
    drop(st);
    save(app, &s);
}

/// Modalità «sposta»: gli overlay si possono trascinare; uscendo si salvano le posizioni
pub fn set_edit(app: &AppHandle, on: bool) {
    let was = STATE.lock().unwrap().edit;
    if was && !on {
        remember_positions(app);
        store_active_preset(app);
    }
    {
        let mut st = STATE.lock().unwrap();
        st.edit = on;
        st.sel.clear();
    }
    sync(app);
    // fuori da iRacing (3/12/2026): dietro gli overlay la foto di riferimento e la barra dei preset
    let iracing = STATE.lock().unwrap().game.iracing;
    let bg = app.get_webview_window(SPOSTA_LABEL);
    if on && !iracing && bg.is_none() {
        open_sposta(app);
    } else if !on {
        if let Some(w) = bg {
            let _ = w.destroy();
        }
        if let Some(w) = app.get_webview_window(POPUP_LABEL) {
            let _ = w.destroy();
        }
        let _ = app.emit_filter("snap-guides", serde_json::json!([]), is_overlay_target);
    }
}

const SPOSTA_LABEL: &str = "ov-sposta";

/// Finestra a tutto schermo dietro gli overlay (non sempre in primo piano: gli overlay restano sopra)
fn open_sposta(app: &AppHandle) {
    let Some(m) = app.primary_monitor().ok().flatten() else { return };
    let (p, sz, f) = (m.position(), m.size(), m.scale_factor());
    let built = WebviewWindowBuilder::new(app, SPOSTA_LABEL, WebviewUrl::App("sposta.html".into()))
        .title("Rare · Sposta gli overlay")
        .decorations(false)
        .resizable(false)
        .skip_taskbar(false)
        .always_on_top(false)
        .inner_size(sz.width as f64 / f, sz.height as f64 / f)
        .position(p.x as f64 / f, p.y as f64 / f)
        .build();
    if let Ok(w) = built {
        let _ = w.set_position(PhysicalPosition::new(p.x, p.y));
        let _ = w.set_size(tauri::PhysicalSize::new(sz.width, sz.height));
    }
}

// ——— Preset: comandi per la finestra di «Sposta» ———
// Tutti asincroni (blocco segnalato da Gianluca il 3/12/2026): un comando normale gira sul filo principale di Windows,
// e aprire o chiudere finestre da lì (anche quella che ha chiamato il comando) blocca il programma.

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetInfo {
    name: String,
    cat: String,
    fav: bool,
    custom_bg: bool,
}

fn preset_dir(app: &AppHandle) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("preset-sfondi"))
}

#[tauri::command]
pub async fn presets_get(app: AppHandle) -> serde_json::Value {
    let s = {
        let mut st = STATE.lock().unwrap();
        ensure_presets(&mut st.settings);
        st.settings.clone()
    };
    save(&app, &s);
    let list: Vec<PresetInfo> = s.presets.iter().map(|p| PresetInfo { name: p.name.clone(), cat: p.cat.clone(), fav: p.fav, custom_bg: !p.bg.is_empty() }).collect();
    serde_json::json!({ "presets": list, "active": s.active_preset })
}

#[tauri::command]
pub async fn preset_use(app: AppHandle, name: String) {
    store_active_preset(&app);
    load_preset(&app, &name);
}

/// Nuovo preset: copia di quello che c'è adesso, nella categoria scelta
#[tauri::command]
pub async fn preset_new(app: AppHandle, name: String, cat: String) -> Result<(), String> {
    let name = name.trim().chars().take(30).collect::<String>();
    if name.is_empty() {
        return Err("Scrivi un nome".into());
    }
    store_active_preset(&app);
    let s = {
        let mut st = STATE.lock().unwrap();
        if st.settings.presets.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
            return Err("Esiste già un preset con questo nome".into());
        }
        let cat = if cat == "formula" { "formula" } else { "gt" };
        let has_fav = st.settings.presets.iter().any(|p| p.cat == cat && p.fav);
        let items = st.settings.items.clone();
        let layouts = st.settings.layouts.clone();
        st.settings.presets.push(Preset { name: name.clone(), cat: cat.into(), fav: !has_fav, items, layouts, bg: String::new(), engineer: None });
        st.settings.active_preset = name;
        st.settings.clone()
    };
    save(&app, &s);
    let _ = app.emit("presets-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn preset_rename(app: AppHandle, name: String, to: String) -> Result<(), String> {
    let to = to.trim().chars().take(30).collect::<String>();
    if to.is_empty() {
        return Err("Scrivi un nome".into());
    }
    let s = {
        let mut st = STATE.lock().unwrap();
        if st.settings.presets.iter().any(|p| p.name.eq_ignore_ascii_case(&to) && p.name != name) {
            return Err("Esiste già un preset con questo nome".into());
        }
        if let Some(p) = st.settings.presets.iter_mut().find(|p| p.name == name) {
            p.name = to.clone();
        }
        if st.settings.active_preset == name {
            st.settings.active_preset = to;
        }
        st.settings.clone()
    };
    save(&app, &s);
    let _ = app.emit("presets-changed", ());
    Ok(())
}

/// Preferito della sua categoria (gli altri della stessa categoria non lo sono più)
#[tauri::command]
pub async fn preset_fav(app: AppHandle, name: String) {
    let s = {
        let mut st = STATE.lock().unwrap();
        let cat = st.settings.presets.iter().find(|p| p.name == name).map(|p| p.cat.clone()).unwrap_or_default();
        for p in st.settings.presets.iter_mut().filter(|p| p.cat == cat) {
            p.fav = p.name == name;
        }
        st.settings.clone()
    };
    save(&app, &s);
    let _ = app.emit("presets-changed", ());
}

/// Elimina un preset (non l'ultimo); se era il preferito, lo diventa un altro della stessa categoria
#[tauri::command]
pub async fn preset_delete(app: AppHandle, name: String) -> Result<(), String> {
    let (s, next) = {
        let mut st = STATE.lock().unwrap();
        if st.settings.presets.len() <= 1 {
            return Err("Serve almeno un preset".into());
        }
        let Some(i) = st.settings.presets.iter().position(|p| p.name == name) else { return Err("Preset non trovato".into()) };
        let gone = st.settings.presets.remove(i);
        if gone.fav {
            if let Some(p) = st.settings.presets.iter_mut().find(|p| p.cat == gone.cat) {
                p.fav = true;
            }
        }
        let next = (st.settings.active_preset == name).then(|| st.settings.presets[0].name.clone());
        (st.settings.clone(), next)
    };
    save(&app, &s);
    if let Some(dir) = preset_dir(&app) {
        let _ = std::fs::remove_file(dir.join(format!("{}.img", sanitize(&name))));
    }
    if let Some(n) = next {
        load_preset(&app, &n);
    }
    let _ = app.emit("presets-changed", ());
    Ok(())
}

/// «Copia da…» (richiesta di Gianluca del 3/12/2026): overlay accesi, grandezze e posizioni di un altro preset
/// nel preset in uso (foto di sfondo, Serena e preferito restano), e si vedono subito
#[tauri::command]
pub async fn preset_copy_from(app: AppHandle, from: String) -> Result<(), String> {
    let active = {
        let mut st = STATE.lock().unwrap();
        let src = st.settings.presets.iter().find(|p| p.name == from).cloned().ok_or("Preset non trovato")?;
        let active = st.settings.active_preset.clone();
        if active == from {
            return Err("È già il preset in uso".into());
        }
        let dst = st.settings.presets.iter_mut().find(|p| p.name == active).ok_or("Nessun preset in uso")?;
        dst.items = src.items;
        dst.layouts = src.layouts;
        active
    };
    load_preset(&app, &active);
    Ok(())
}

/// Salva nel preset in uso la disposizione di adesso (pulsante «Salva»)
#[tauri::command]
pub async fn preset_save(app: AppHandle) {
    remember_positions(&app);
    store_active_preset(&app);
    let _ = app.emit("presets-changed", ());
}

fn sanitize(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// «Usa una tua foto»: la foto (data URL) diventa lo sfondo del preset
#[tauri::command]
pub async fn preset_set_bg(app: AppHandle, name: String, data_url: String) -> Result<(), String> {
    if data_url.len() > 20_000_000 {
        return Err("Foto troppo grande".into());
    }
    let dir = preset_dir(&app).ok_or("cartella non trovata")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = format!("{}.img", sanitize(&name));
    std::fs::write(dir.join(&file), data_url.as_bytes()).map_err(|e| e.to_string())?;
    let s = {
        let mut st = STATE.lock().unwrap();
        if let Some(p) = st.settings.presets.iter_mut().find(|p| p.name == name) {
            p.bg = file;
        }
        st.settings.clone()
    };
    save(&app, &s);
    let _ = app.emit("presets-changed", ());
    Ok(())
}

/// Foto di sfondo del preset scelta dal pilota (data URL), se c'è
#[tauri::command]
pub async fn preset_bg(app: AppHandle, name: String) -> Option<String> {
    let file = STATE.lock().unwrap().settings.presets.iter().find(|p| p.name == name).map(|p| p.bg.clone()).filter(|b| !b.is_empty())?;
    std::fs::read_to_string(preset_dir(&app)?.join(file)).ok()
}

/// «Sposta»: clic su un overlay → diventa quello da spostare
#[tauri::command]
pub async fn overlay_select(app: AppHandle, id: String) {
    let s = {
        let mut st = STATE.lock().unwrap();
        st.sel = id;
        st.settings.clone()
    };
    let edit = STATE.lock().unwrap().edit;
    let _ = app.emit_filter("ov-config", config_payload(&s, edit), is_overlay_target);
}

/// Tasto destro su un overlay in «Sposta» (richiesta di Gianluca del 3/12/2026): un popup con le impostazioni di
/// quell'overlay, sempre in primo piano accanto all'overlay (con la foto di riferimento e in iRacing)
const POPUP_LABEL: &str = "ov-pannello";
#[tauri::command]
pub async fn overlay_context(app: AppHandle, id: String, win: String) {
    STATE.lock().unwrap().sel = id.clone();
    if let Some(old) = app.get_webview_window(POPUP_LABEL) {
        let _ = old.destroy();
    }
    // posizione: a destra dell'overlay se c'è spazio, altrimenti a sinistra
    let ov = app.get_webview_window(&label(&win));
    let rect = ov.as_ref().and_then(|w| Some((w.outer_position().ok()?, w.outer_size().ok()?)));
    let mon = ov.as_ref().and_then(|w| w.current_monitor().ok().flatten()).or_else(|| app.primary_monitor().ok().flatten());
    let f = mon.as_ref().map(|m| m.scale_factor()).unwrap_or(1.0);
    let (mx, my, mw, mh) = mon.as_ref().map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).unwrap_or((0, 0, 1920, 1080));
    let pw = (290.0 * f) as i32;
    let ph = (420.0 * f) as i32;
    let (x, y) = match rect {
        Some((p, s)) => {
            let right = p.x + s.width as i32 + (10.0 * f) as i32;
            let x = if right + pw <= mx + mw { right } else { (p.x - pw - (10.0 * f) as i32).max(mx) };
            (x, p.y.clamp(my, (my + mh - ph).max(my)))
        }
        None => (mx + 100, my + 100),
    };
    let built = WebviewWindowBuilder::new(&app, POPUP_LABEL, WebviewUrl::App(format!("pannello.html?id={id}").into()))
        .title("Rare · Impostazioni dell'overlay")
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .inner_size(290.0, 420.0)
        .position(x as f64 / f, y as f64 / f)
        .build();
    if let Ok(w) = built {
        let _ = w.set_position(PhysicalPosition::new(x, y));
        let _ = w.set_focus();
    }
    let (s, edit) = {
        let st = STATE.lock().unwrap();
        (st.settings.clone(), st.edit)
    };
    let _ = app.emit_filter("ov-config", config_payload(&s, edit), is_overlay_target);
}

/// Chiude il popup del tasto destro
#[tauri::command]
pub async fn popup_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window(POPUP_LABEL) {
        let _ = w.destroy();
    }
}

/// Un overlay cambiato dal pannello del tasto destro
#[tauri::command]
pub async fn overlay_set_item(app: AppHandle, id: String, item: Item) {
    let s = {
        let mut st = STATE.lock().unwrap();
        st.settings.items.insert(id, item);
        st.settings.clone()
    };
    save(&app, &s);
    crate::push_settings(&app);
    sync(&app);
}

/// «Sposta» (0.56): la lista degli overlay con acceso/spento, per aggiungerne uno senza tornare alla scheda Overlay
#[tauri::command]
pub fn overlay_list() -> Vec<serde_json::Value> {
    let st = STATE.lock().unwrap();
    items()
        .into_iter()
        .map(|id| {
            let name = KINDS.iter().find(|k| k.item == id).map(|k| k.name).unwrap_or(id);
            serde_json::json!({ "id": id, "name": name, "on": st.settings.item(id).on })
        })
        .collect()
}

/// S1 · overlay acceso (con l'interruttore generale) e finestra aperta adesso
pub fn item_on(id: &str) -> bool {
    let st = STATE.lock().unwrap();
    st.settings.enabled && st.settings.item(id).on
}
pub fn is_open(app: &AppHandle, id: &str) -> bool {
    app.get_webview_window(&label(id)).is_some()
}

/// «Sposta» (0.56): accende o spegne un overlay; la finestra si apre (o chiude) subito
#[tauri::command]
pub async fn overlay_toggle(app: AppHandle, id: String, on: bool) {
    let s = {
        let mut st = STATE.lock().unwrap();
        let mut it = st.settings.item(&id);
        it.on = on;
        st.settings.items.insert(id, it);
        // come nella scheda Overlay: gli accesi si ricordano per l'auto e/o la sessione in uso
        let car = CUR_CAR.lock().unwrap().clone();
        let session = STATE_SESSION.lock().unwrap().clone();
        if let Some(key) = layout_key(&st.settings, &car, &session) {
            let map = items_on(&st.settings);
            st.settings.cars.insert(key, map);
        }
        st.settings.clone()
    };
    save(&app, &s);
    crate::push_settings(&app);
    sync(&app);
}

#[tauri::command]
pub async fn sposta_close(app: AppHandle) {
    set_edit(&app, false);
}

// ——— Snap (3/12/2026): bordi dello schermo, altri overlay, centro; mai fuori dallo schermo ———

/// Posizione agganciata per un rettangolo, con le linee da disegnare: (x, y, linee [x1, y1, x2, y2])
pub fn snap_rect(r: (i32, i32, i32, i32), mon: (i32, i32, i32, i32), others: &[(i32, i32, i32, i32)], th: i32) -> (i32, i32, Vec<[i32; 4]>) {
    let (mut x, mut y, w, h) = r;
    let (mx, my, mw, mh) = mon;
    let mut lines = Vec::new();
    // orizzontale: (dove va x, linea verticale a)
    let mut best_x: Option<(i32, i32, i32)> = None; // (distanza, nuova x, linea)
    let mut try_x = |nx: i32, line: i32| {
        let d = (nx - x).abs();
        if d <= th && best_x.map_or(true, |b| d < b.0) {
            best_x = Some((d, nx, line));
        }
    };
    try_x(mx, mx);
    try_x(mx + mw - w, mx + mw);
    try_x(mx + mw / 2 - w / 2, mx + mw / 2);
    for &(ox, _, ow, _) in others {
        try_x(ox, ox);
        try_x(ox + ow, ox + ow);
        try_x(ox - w, ox);
        try_x(ox + ow - w, ox + ow);
    }
    let mut best_y: Option<(i32, i32, i32)> = None;
    let mut try_y = |ny: i32, line: i32| {
        let d = (ny - y).abs();
        if d <= th && best_y.map_or(true, |b| d < b.0) {
            best_y = Some((d, ny, line));
        }
    };
    try_y(my, my);
    try_y(my + mh - h, my + mh);
    for &(_, oy, _, oh) in others {
        try_y(oy, oy);
        try_y(oy + oh, oy + oh);
        try_y(oy - h, oy);
        try_y(oy + oh - h, oy + oh);
    }
    if let Some((_, nx, line)) = best_x {
        x = nx;
        lines.push([line, my, line, my + mh]);
    }
    if let Some((_, ny, line)) = best_y {
        y = ny;
        lines.push([mx, line, mx + mw, line]);
    }
    // dentro lo schermo
    x = x.clamp(mx, (mx + mw - w).max(mx));
    y = y.clamp(my, (my + mh - h).max(my));
    (x, y, lines)
}

/// Mentre sposti (apply = false) manda le linee alla finestra di «Sposta»; quando lasci (apply = true) aggancia
#[tauri::command]
pub async fn overlay_snap(app: AppHandle, id: String, apply: bool) {
    let Some(w) = app.get_webview_window(&label(&id)) else { return };
    let (Ok(p), Ok(sz)) = (w.outer_position(), w.outer_size()) else { return };
    let r = (p.x, p.y, sz.width as i32, sz.height as i32);
    let (cx, cy) = (r.0 + r.2 / 2, r.1 + r.3 / 2);
    let mons = app.available_monitors().unwrap_or_default();
    let Some(m) = mons
        .iter()
        .find(|m| {
            let (mp, ms) = (m.position(), m.size());
            cx >= mp.x && cy >= mp.y && cx < mp.x + ms.width as i32 && cy < mp.y + ms.height as i32
        })
        .or_else(|| mons.first())
    else {
        return;
    };
    let mon = (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32);
    let f = m.scale_factor();
    let others: Vec<(i32, i32, i32, i32)> = KINDS
        .iter()
        .filter(|k| k.edge == 0 && k.id != id)
        .filter_map(|k| app.get_webview_window(&label(k.id)))
        .filter_map(|o| Some((o.outer_position().ok()?, o.outer_size().ok()?)))
        .map(|(op, os)| (op.x, op.y, os.width as i32, os.height as i32))
        .collect();
    let (x, y, lines) = snap_rect(r, mon, &others, (15.0 * f).round() as i32);
    if apply {
        if (x, y) != (r.0, r.1) {
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        let _ = app.emit_filter("snap-guides", serde_json::json!([]), is_overlay_target);
    } else {
        // linee in pixel della finestra di «Sposta» (monitor principale, unità logiche)
        let prim = app.primary_monitor().ok().flatten();
        let (px, py, pf) = prim.map(|m| (m.position().x, m.position().y, m.scale_factor())).unwrap_or((0, 0, 1.0));
        let l: Vec<[f64; 4]> = lines.iter().map(|l| [(l[0] - px) as f64 / pf, (l[1] - py) as f64 / pf, (l[2] - px) as f64 / pf, (l[3] - py) as f64 / pf]).collect();
        let _ = app.emit_filter("snap-guides", serde_json::json!(l), is_overlay_target);
    }
}

#[cfg(test)]
mod snap_test {
    #[test]
    fn aggancia() {
        let mon = (0, 0, 1920, 1080);
        // vicino al bordo sinistro: si attacca
        assert_eq!(super::snap_rect((10, 300, 200, 100), mon, &[], 15).0, 0);
        // vicino al centro: si centra
        assert_eq!(super::snap_rect((855, 300, 200, 100), mon, &[], 15).0, 860);
        // sotto un altro overlay, allineato a sinistra
        let (x, y, _) = super::snap_rect((506, 212, 200, 100), mon, &[(500, 100, 300, 100)], 15);
        assert_eq!((x, y), (500, 200));
        // fuori dallo schermo: torna dentro
        let (x, y, _) = super::snap_rect((1800, 1050, 200, 100), mon, &[], 15);
        assert_eq!((x, y), (1720, 980));
    }
}

pub fn toggle_edit(app: &AppHandle) {
    let on = !STATE.lock().unwrap().edit;
    set_edit(app, on);
}

/// Nome del riferimento del delta, come lo dice Serena
pub fn delta_name(which: &str) -> &'static str {
    match which {
        "session" => "Delta sul migliore della sessione",
        "last" => "Delta sul tuo ultimo giro",
        "mate" => "Delta sul compagno più veloce",
        "alltime" => "Delta sul tuo migliore di sempre",
        _ => "Delta sul tuo migliore pulito della sessione",
    }
}

/// Regia automatica accesa?
pub fn director() -> bool {
    STATE.lock().unwrap().settings.director
}

/// 35 · la regia accende o spegne l'inquadratura automatica
pub fn set_director(app: Option<&AppHandle>, on: bool) {
    if on {
        DIR_RESET.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let s = {
        let mut st = STATE.lock().unwrap();
        if st.settings.director == on {
            return;
        }
        st.settings.director = on;
        st.settings.clone()
    };
    if let Some(app) = app {
        save(app, &s);
        let _ = app.emit("director-changed", on);
        crate::push_settings(app);
    }
}
/// riaccesa dalla regia: riparte anche se lo spotter (tasto View) l'aveva fermata
static DIR_RESET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Riferimento del delta scelto (comando rapido o a voce): best, session, last, mate, alltime
pub fn set_delta(app: &AppHandle, which: &str) {
    let s = {
        let mut st = STATE.lock().unwrap();
        let mut it = st.settings.item("delta");
        if !it.opts.is_object() {
            it.opts = serde_json::json!({});
        }
        it.opts["reference"] = serde_json::json!(which);
        st.settings.items.insert("delta".into(), it);
        st.settings.clone()
    };
    save(app, &s);
    sync(app);
    crate::push_settings(app);
    // lo dice anche la voce, così si sa cosa si sta guardando senza staccare gli occhi dalla pista
    *crate::ASK.lock().unwrap() = None;
    crate::say_text(&crate::frasi::ricevuto(delta_name(which)));
}

/// Comando rapido: riferimento del delta a giro (tuo migliore → sessione → ultimo giro → compagno → migliore di sempre)
pub fn cycle_delta(app: &AppHandle) {
    let cur = STATE.lock().unwrap().settings.item("delta").opts.get("reference").and_then(|v| v.as_str()).unwrap_or("best").to_string();
    let next = match cur.as_str() {
        "best" => "session",
        "session" => "last",
        "last" => "mate",
        "mate" => "alltime",
        _ => "best",
    };
    set_delta(app, next);
}

pub fn toggle_hidden(app: &AppHandle) {
    {
        let mut st = STATE.lock().unwrap();
        st.hidden = !st.hidden;
    }
    sync(app);
}

// ——— Dati per gli overlay ———

/// Dati veloci (60 volte al secondo): delta, pedali, marcia
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Fast {
    connected: bool,
    on_track: bool,
    throttle: f32,
    brake: f32,
    clutch: f32,
    steer: f32,
    steer_max: f32,
    gear: i32,
    speed_kmh: f32,
    rpm: f32,
    lap_pct: f32,
    lap_cur: f32,
    /// delta sul tuo migliore, sul migliore della sessione, sull'ultimo giro
    delta_best: Option<f32>,
    delta_session: Option<f32>,
    delta_last: Option<f32>,
    /// F21 · in iRacing è notte (sole sotto l'orizzonte)
    night: bool,
    /// Coach in overlay: curve, prossima frenata, totale sul riferimento
    coach: Option<crate::coach::View>,
    /// P11: delta sul giro del compagno più veloce (stessa pista e auto), il suo tempo e il nome
    delta_mate: Option<f32>,
    mate_lap: Option<f32>,
    /// delta sul tuo giro migliore di sempre (dal sito)
    delta_alltime: Option<f32>,
    /// delta sul tuo giro pulito più veloce della sessione e il suo tempo (riferimento «tuo migliore»)
    delta_clean: Option<f32>,
    clean_lap: Option<f32>,
    alltime_lap: Option<f32>,
    mate_name: Option<String>,
    /// CarLeftRight: 2 auto a sinistra, 3 a destra, 4 ai due lati, 5 due a sinistra, 6 due a destra
    car_lr: i32,
    /// P8.5: auto inquadrata dalla telecamera di iRacing (le grafiche per la diretta seguono lei)
    cam: i32,
    /// P8.6: direzione dell'auto (per capire il verso del disegno di iRacing)
    yaw: f32,
    /// B1 (8/12/2026): ABS in azione (traccia del freno) e auto in garage (overlay «solo in garage»)
    abs: bool,
    in_garage: bool,
    /// B2 (8/12/2026): forza G laterale e longitudinale (overlay Forza G)
    lat_g: f32,
    long_g: f32,
    /// B3 (8/12/2026): nella corsia box (overlay Aiuto ai box)
    on_pit_road: bool,
    /// R4 (10/12/2026): giri del motore per le luci di cambiata (prima luce, cambiata, lampeggio)
    sl_first: f32,
    sl_shift: f32,
    sl_blink: f32,
}

/// Dati lenti (4 volte al secondo): giri, tempi, benzina, sessione
#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct Slow {
    session: String,
    lap: i32,
    laps_remain: Option<i32>,
    time_remain: Option<f64>,
    last_lap: Option<f32>,
    best_lap: Option<f32>,
    session_best: Option<f32>,
    fuel: f32,
    fuel_max: Option<f32>,
    fuel_avg: Option<f32>,
    fuel_last: Option<f32>,
    /// B1 (8/12/2026): consumo degli ultimi giri senza safety car (fino a 20, dal più vecchio), per la media a scelta
    fuel_hist: Vec<f32>,
    incidents: i32,
    /// ripartizione di frenata (dcBrakeBias), solo per le auto che la regolano dall'abitacolo
    brake_bias: Option<f32>,
    inc_limit: Option<i32>,
    track_temp: Option<f32>,
    air_temp: Option<f32>,
    /// meteo: bagnato della pista (0–7 di iRacing), pioggia (0–1), cielo (0–3), vento (m/s e direzione in radianti), umidità (0–1)
    wetness: i32,
    declared_wet: bool,
    precip: Option<f32>,
    skies: i32,
    wind_vel: Option<f32>,
    wind_dir: Option<f32>,
    humidity: Option<f32>,
    /// uso della pista (gommatura) della sessione, come lo scrive iRacing («moderate usage»…)
    track_usage: String,
    flags: u32,
    sectors: Vec<f32>,
    /// P8.3: stato della sessione (4 = gara in corso), giri totali, la tua auto, versione dell'elenco piloti
    session_state: i32,
    laps_total: Option<i32>,
    me: i32,
    drivers_rev: i32,
    /// P8.6: versione della mappa della pista e avanzamento del giro che la sta disegnando
    map_rev: i32,
    map_progress: Option<f32>,
    /// lunghezza della pista in metri (radar a barre)
    track_len_m: Option<f32>,
    /// M4 (4/12/2026): secondi persi con una sosta (imparati dalle soste viste, altrimenti stima), per la Mappa
    pit_loss: Option<f32>,
    /// B3 (8/12/2026): piazzola box (frazione del giro) e limite di velocità in corsia, per l'Aiuto ai box
    pit_stall_pct: Option<f32>,
    pit_limit_kmh: Option<f32>,
    /// gomme: temperatura esterno/centro/interno (°C) e usura (0–1) di ant. sx, ant. dx, post. sx, post. dx
    tyre_temp: Vec<[f32; 3]>,
    tyre_wear: Vec<[f32; 3]>,
    /// R5: valori di iRacing per «Dato a scelta» (nome della variabile → valore)
    data: BTreeMap<String, f32>,
    /// C5: ultima sosta divisa in ingresso, corsia e uscita, con il tuo meglio della sessione
    pit_report: Option<crate::pitlane::Report>,
    /// modalità spotter: chi si segue e i compagni in sessione (assente = dati tuoi)
    spot: Option<crate::spotter::View>,
}

/// R5 · variabili di iRacing che si possono scegliere nell'overlay «Dato a scelta»
const DATA_VARS: &[&str] = &[
    "WaterTemp", "OilTemp", "OilPress", "FuelPress", "Voltage", "ManifoldPress", "FuelLevel", "FuelUsePerHour",
    "dcBrakeBias", "dcTractionControl", "dcTractionControl2", "dcABS", "dcAntiRollFront", "dcAntiRollRear", "dcEnginePower",
    "dcFuelMixture", "dcThrottleShape", "dcWeightJackerRight", "TrackTempCrew", "AirTemp", "RelativeHumidity",
    "LFtempCM", "RFtempCM", "LRtempCM", "RRtempCM", "LFwearM", "RFwearM", "LRwearM", "RRwearM",
    "LFcoldPressure", "RFcoldPressure", "LRcoldPressure", "RRcoldPressure", "PlayerCarMyIncidentCount",
];

/// M4 · secondi persi con una sosta, dal calcolo del rientro dello Stratega (thread di Serena)
pub static PIT_LOSS: Mutex<Option<f32>> = Mutex::new(None);

/// P8.3 · un'auto in pista (30-60 volte al secondo dal 10/12/2026, solo con gli overlay delle auto aperti)
#[derive(Serialize, Default)]
struct Car {
    i: usize,
    pos: i32,
    cpos: i32,
    lap: i32,
    lapc: i32,
    pct: f32,
    est: f32,
    f2: f32,
    last: f32,
    best: f32,
    pit: bool,
    /// -1 = non in pista (garage, disconnesso)
    surf: i32,
    /// ultimo giro sporco (uscita di pista): tempo cronometrato dal programma, iRacing non lo dà (4/12/2026)
    dirty: bool,
    /// R0 (10/12/2026), dal nostro cronometro (timing.rs): avanzamento nella gara (giri + % del giro), distacco dal primo
    /// della classe e dall'auto davanti nella classe (None = doppiata, si mostrano i giri), distacco sulla pista da te
    /// (positivo = davanti), uscite di pista, giri dall'ultima sosta, mescola delle gomme (-1 = non si sa)
    prog: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    gap: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    int: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rel: Option<f32>,
    offs: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    stint: Option<i32>,
    tyre: i32,
    /// R1 · Testa a testa: settori dell'ultimo giro e media degli ultimi 3 (solo con quell'overlay aperto)
    #[serde(skip_serializing_if = "Option::is_none")]
    sec: Option<Vec<f32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sec3: Option<Vec<f32>>,
}

/// Cronometro dei giri di ogni auto (richiesta di Gianluca del 4/12/2026: in Classifica e Relative mancavano i giri
/// sporchi, perché iRacing non dà il tempo dei giri con un'uscita di pista). Il passaggio sul traguardo si calcola
/// tra due letture con la % del giro, così il tempo è preciso anche leggendo 10 volte al secondo.
#[derive(Default, Clone)]
struct LapClock {
    prev_pct: f32,
    prev_t: f64,
    start: Option<f64>,
    /// uscita di pista nel giro in corso
    off: bool,
    /// ultimo giro: (tempo, sporco, quando è finito, ultimo giro di iRacing in quel momento)
    done: Option<(f32, bool, f64, f32)>,
}

impl LapClock {
    /// Un passo: `t` = SessionTime, `surf` = CarIdxTrackSurface, `ir_last` = CarIdxLastLapTime.
    /// Restituisce l'ultimo giro da mostrare e se è sporco (None = va bene quello di iRacing)
    fn step(&mut self, t: f64, pct: f32, surf: i32, ir_last: f32) -> Option<(f32, bool)> {
        if surf == 0 {
            self.off = true;
        }
        if surf < 0 || pct < 0.0 || t < self.prev_t {
            // fuori dal mondo (garage) o sessione ricominciata: si riparte dal prossimo traguardo
            self.start = None;
        } else if self.prev_pct > 0.9 && pct < 0.1 && t - self.prev_t < 2.0 {
            let span = (pct + 1.0 - self.prev_pct).max(1e-6) as f64;
            let cross = self.prev_t + (t - self.prev_t) * ((1.0 - self.prev_pct) as f64 / span);
            if let Some(st) = self.start {
                let lap = (cross - st) as f32;
                if (20.0..1200.0).contains(&lap) {
                    self.done = Some((lap, self.off, t, ir_last));
                }
            }
            self.start = Some(cross);
            self.off = false;
        }
        self.prev_pct = pct;
        self.prev_t = t;
        let (lap, off, at, ir_then) = self.done?;
        let ir_new = ir_last > 0.0 && (ir_last - ir_then).abs() > 0.001;
        if ir_new {
            // iRacing ha il tempo di questo giro: si usa il suo, rosso se c'è stata un'uscita
            return off.then_some((ir_last, true));
        }
        // dopo 2,5 secondi iRacing non l'ha dato: giro non valido, si mostra quello cronometrato
        (t - at > 2.5).then_some((lap, true))
    }
}

/// Scrivono nel registro due parti del programma (Classifica e ingegnere): una alla volta
static LOG_FILE: Mutex<()> = Mutex::new(());

/// Una frase dell'ingegnere nel registro della gara, se il registro c'è già
pub fn log_voice(dir: &std::path::Path, line: serde_json::Value) {
    use std::io::Write;
    let _one = LOG_FILE.lock().unwrap();
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(dir.join("registro-gara.jsonl")) {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// Registro della gara (12/12/2026, Classifica con posizioni strane in gara): ogni 5 secondi, in
/// `registro-gara.jsonl` nella cartella del programma, l'ordine del programma accanto a quello di iRacing.
/// Una gara per file: all'inizio di una nuova gara il registro di prima diventa `registro-gara-precedente.jsonl`.
#[derive(Default)]
struct RaceLog {
    session: Option<i32>,
    last_t: f64,
}

impl RaceLog {
    fn step(&mut self, dir: &std::path::Path, session: i32, t: f64, me: i32, state: i32, cars: &[Car], ir: &[(i32, i32)]) {
        use std::io::Write;
        let path = dir.join("registro-gara.jsonl");
        let new_race = self.session != Some(session);
        if !new_race && t - self.last_t < 5.0 && t >= self.last_t {
            return;
        }
        let _one = LOG_FILE.lock().unwrap();
        let mut head = String::new();
        if new_race {
            self.session = Some(session);
            if path.exists() {
                let _ = std::fs::rename(&path, dir.join("registro-gara-precedente.jsonl"));
            }
            let d = DRIVERS.lock().unwrap();
            let list: Vec<_> = d.list.iter().map(|x| serde_json::json!([x.idx, x.number, x.full, x.class_name])).collect();
            head = serde_json::json!({ "registro": 1, "pista": d.track, "sessione": session, "piloti": list }).to_string() + "\n";
        }
        self.last_t = t;
        // per auto: [auto, pos. programma, classe programma, pos. iRacing, classe iRacing, CarIdxLap, giri finiti, punto del giro, avanzamento, superficie, box]
        let rows: Vec<_> = cars
            .iter()
            .zip(ir)
            .map(|(c, &(p, cp))| serde_json::json!([c.i, c.pos, c.cpos, p, cp, c.lap, c.lapc, (c.pct * 1000.0).round() / 1000.0, (c.prog * 1000.0).round() / 1000.0, c.surf, c.pit]))
            .collect();
        let line = serde_json::json!({ "t": (t * 10.0).round() / 10.0, "io": me, "stato": state, "auto": rows }).to_string();
        let _ = std::fs::create_dir_all(dir);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = f.write_all(format!("{head}{line}\n").as_bytes());
        }
    }
}

/// R0 (10/12/2026) · ordine dal vivo e distacchi dal nostro cronometro.
/// In gara, mentre si corre, la posizione è quella sulla pista (giri + punto del giro) e cambia nel momento del sorpasso;
/// iRacing la aggiorna solo quando un'auto passa sul traguardo. Prima del via vale la griglia, dopo la bandiera a
/// scacchi l'ordine ufficiale (chi arriva prima resta davanti anche se poi rallenta).
fn live_order(cars: &mut [Car], timing: &crate::timing::Timing, slow: &Slow) {
    let race = slow.session == "Race";
    let racing = race && slow.session_state == 4;
    let d = DRIVERS.lock().unwrap();
    let class_of: HashMap<usize, i32> = d.list.iter().map(|x| (x.idx, x.class_id)).collect();
    if racing {
        let mut order: Vec<usize> = (0..cars.len()).collect();
        order.sort_by(|&a, &b| {
            let (ca, cb) = (&cars[a], &cars[b]);
            match (ca.prog >= 0.0, cb.prog >= 0.0) {
                (true, true) => cb.prog.partial_cmp(&ca.prog).unwrap_or(std::cmp::Ordering::Equal),
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => (if ca.pos > 0 { ca.pos } else { 999 }).cmp(&(if cb.pos > 0 { cb.pos } else { 999 })),
            }
        });
        let mut per_class: HashMap<i32, i32> = HashMap::new();
        for (k, &ix) in order.iter().enumerate() {
            let c = &mut cars[ix];
            c.pos = k as i32 + 1;
            let n = per_class.entry(class_of.get(&c.i).copied().unwrap_or(0)).or_default();
            *n += 1;
            c.cpos = *n;
        }
    } else if race && slow.session_state < 4 {
        // prima del via: la griglia (iRacing dà 0)
        for c in cars.iter_mut() {
            if let Some(&(p, cp)) = d.start.get(&c.i) {
                if c.pos <= 0 {
                    c.pos = p;
                }
                if c.cpos <= 0 {
                    c.cpos = cp;
                }
            }
        }
    }
    // C7: con le classi della lega, fuori dalla gara lanciata la posizione di classe si rifà dall'ordine generale
    if !racing && LEAGUE_ON.load(std::sync::atomic::Ordering::Relaxed) {
        let mut order: Vec<usize> = (0..cars.len()).filter(|&k| cars[k].pos > 0).collect();
        order.sort_by_key(|&k| cars[k].pos);
        let mut per_class: HashMap<i32, i32> = HashMap::new();
        for k in order {
            let n = per_class.entry(class_of.get(&cars[k].i).copied().unwrap_or(0)).or_default();
            *n += 1;
            cars[k].cpos = *n;
        }
    }
    // distacchi (solo in gara, dal via): dal primo della classe e dall'auto davanti nella classe
    if race && slow.session_state >= 4 {
        let mut by_class: HashMap<i32, Vec<usize>> = HashMap::new();
        for (k, c) in cars.iter().enumerate() {
            if c.cpos > 0 {
                by_class.entry(class_of.get(&c.i).copied().unwrap_or(0)).or_default().push(k);
            }
        }
        let overall = cars.iter().filter(|c| c.pos > 0).min_by_key(|c| c.pos).map(|c| (c.i, c.prog));
        for list in by_class.values_mut() {
            list.sort_by_key(|&k| cars[k].cpos);
            let (li, lp) = (cars[list[0]].i, cars[list[0]].prog);
            for w in 0..list.len() {
                let k = list[w];
                let (ci, cp) = (cars[k].i, cars[k].prog);
                let behind = |a: usize, ap: f64| if cp >= 0.0 && ap - cp < 1.0 { timing.gap(a, ci) } else { None };
                cars[k].gap = if w == 0 { Some(0.0) } else { behind(li, lp) };
                if w > 0 {
                    let a = list[w - 1];
                    cars[k].int = behind(cars[a].i, cars[a].prog);
                }
            }
        }
        // F2Time di iRacing sostituito dal nostro distacco dal primo assoluto, quando c'è (Stratega, Cartello, OBS)
        if let Some((oi, op)) = overall {
            for c in cars.iter_mut() {
                if c.i == oi {
                    c.f2 = 0.0;
                } else if c.prog >= 0.0 && op - c.prog < 5.0 {
                    if let Some(g) = timing.gap(oi, c.i) {
                        c.f2 = g;
                    }
                }
            }
        }
    }
    // distacco sulla pista da te (Relative, Mappa)
    if slow.me >= 0 {
        let me = slow.me as usize;
        for c in cars.iter_mut() {
            c.rel = if c.i == me { Some(0.0) } else { timing.relative(me, c.i) };
        }
    }
}

/// P8.3 · pilota dall'elenco della sessione
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Driver {
    idx: usize,
    name: String,
    full: String,
    number: String,
    class_id: i32,
    class_name: String,
    class_color: String,
    class_lap: f32,
    lic: String,
    sr: String,
    irating: i32,
    team: String,
    flair: String,
    rare: bool,
    /// P8.5: nome dell'auto (barra del pilota nelle dirette)
    car: String,
    /// B4: numero cliente iRacing ed etichetta del team (pulito, pericoloso, veloce, attento) con la nota
    cust: i64,
    tag: String,
    note: String,
    note_by: String,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Drivers {
    rev: i32,
    list: Vec<Driver>,
    /// griglia di partenza: auto -> (posizione, posizione di classe), da 1
    start: BTreeMap<usize, (i32, i32)>,
    /// P8.5: pista (barra del pilota nelle dirette)
    track: String,
    /// R0: nomi delle mescole della tua auto (DriverTires), nell'ordine di CarIdxTireCompound
    tyres: Vec<String>,
}

static DRIVERS: LazyLock<Mutex<Drivers>> = LazyLock::new(Default::default);

/// Tempi ufficiali della sessione in corso (SessionInfo → ResultsPositions): auto -> (migliore, ultimo, posizione).
/// I tempi «CarIdx…» della telemetria partono solo da quando entri nella sessione; questi li tiene il server
/// di iRacing per tutta la sessione (segnalazione di Gianluca del 4/12/2026: la classifica non aveva i giri già fatti).
static RESULTS: LazyLock<Mutex<BTreeMap<usize, (f32, f32, i32)>>> = LazyLock::new(Default::default);

fn parse_results(yaml: &str, num: i32) -> BTreeMap<usize, (f32, f32, i32)> {
    let mut out = BTreeMap::new();
    let Some(i) = yaml.find(&format!("- SessionNum: {num}
")) else { return out };
    let rest = &yaml[i + 3..];
    let end = rest.find("- SessionNum: ").unwrap_or(rest.len());
    let block = &yaml[i..i + 3 + end];
    for r in entries(block, "ResultsPositions:", "Position") {
        let fl = |k: &str| r.get(k).and_then(|v| v.parse::<f32>().ok()).filter(|t| *t > 0.0).unwrap_or(0.0);
        let (Some(idx), Some(pos)) = (r.get("CarIdx").and_then(|v| v.parse::<usize>().ok()), r.get("Position").and_then(|v| v.parse::<i32>().ok())) else { continue };
        out.insert(idx, (fl("FastestTime"), fl("LastTime"), pos));
    }
    out
}

/// Bandiere della sessione con la blu solo quando serve davvero (segnalazione di Gianluca del 4/12/2026):
/// in gara iRacing accende a volte la blu alla partenza anche se nessuno ti sta doppiando.
/// In gara la blu resta solo se dietro di te, entro un quinto di giro, c'è in pista un'auto con almeno
/// mezzo giro in più o di una classe più veloce. Nelle altre sessioni resta com'è.
pub fn session_flags(s: &mut irsdk::Irsdk) -> u32 {
    let flags = s.get("SessionFlags").map(|v| v.as_i32() as u32).unwrap_or(0);
    if flags & 0x20 == 0 || STATE_SESSION.lock().unwrap().as_str() != "Race" {
        return flags;
    }
    if blue_is_real(s) { flags } else { flags & !0x20 }
}

fn blue_is_real(s: &mut irsdk::Irsdk) -> bool {
    let me = s.get("PlayerCarIdx").map(|v| v.as_i32()).unwrap_or(-1);
    if me < 0 {
        return true;
    }
    let me = me as usize;
    let at = |s: &mut irsdk::Irsdk, k: &str, i: usize| s.get_at(k, i).map(|v| v.as_f64()).unwrap_or(-1.0);
    let my_pct = at(s, "CarIdxLapDistPct", me);
    let my_lap = s.get_at("CarIdxLap", me).map(|v| v.as_i32()).unwrap_or(-1);
    if my_pct < 0.0 || my_lap < 0 {
        return true; // non si sa: meglio lasciarla
    }
    let my_total = my_lap as f64 + my_pct;
    let my_class = car_brief(me).map(|c| (c.1, c.2));
    for i in 0..64 {
        if i == me {
            continue;
        }
        let pct = at(s, "CarIdxLapDistPct", i);
        let Some(lap) = s.get_at("CarIdxLap", i).map(|v| v.as_i32()) else { break };
        if pct < 0.0 || lap < 0 || s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let mut behind = my_pct - pct;
        if behind < 0.0 {
            behind += 1.0;
        }
        if behind > 0.2 {
            continue;
        }
        if lap as f64 + pct - my_total > 0.5 {
            return true; // ti sta doppiando
        }
        if let (Some((mc, ml)), Some((_, c, l, _))) = (my_class, car_brief(i)) {
            if c != mc && l > 0.0 && ml > 0.0 && l < ml - 1.0 {
                return true; // classe più veloce
            }
        }
    }
    false
}

/// Numero, classe, giro stimato della classe e se è del team, per l'auto `idx`
pub fn car_brief(idx: usize) -> Option<(String, i32, f32, bool)> {
    DRIVERS.lock().unwrap().list.iter().find(|d| d.idx == idx).map(|d| (d.number.clone(), d.class_id, d.class_lap, d.rare))
}
/// I12: auto dei compagni (indice, numero, nome)
pub fn rare_cars() -> Vec<(usize, String, String)> {
    DRIVERS.lock().unwrap().list.iter().filter(|d| d.rare).map(|d| (d.idx, d.number.clone(), d.name.clone())).collect()
}
static TEAM: Mutex<Vec<i64>> = Mutex::new(Vec::new());

// ——— C7 · Classi personalizzate nelle leghe (11/12/2026) ———
/// Classi del campionato della gara di adesso (dal sito): nome, primo e ultimo numero di gara, colore
#[derive(Clone, Debug, PartialEq)]
pub struct LeagueClass {
    pub name: String,
    pub from: i32,
    pub to: i32,
    pub color: String,
}
static LEAGUE: Mutex<Vec<LeagueClass>> = Mutex::new(Vec::new());
/// classi cambiate: l'elenco dei piloti si rifà
static LEAGUE_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// classi della lega attive nella sessione in corso (sessione di lega con le classi scritte sul sito)
static LEAGUE_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_league(list: Vec<LeagueClass>) {
    let mut cur = LEAGUE.lock().unwrap();
    if *cur != list {
        *cur = list;
        LEAGUE_DIRTY.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Nelle sessioni di lega (LeagueID diverso da 0) i piloti con il numero in una classe della lega prendono quella classe
fn apply_league(yaml: &str, list: &mut [Driver]) -> bool {
    let league = LEAGUE.lock().unwrap().clone();
    let league_id: i64 = irsdk::yaml_value(yaml, "LeagueID", None).and_then(|v| v.parse().ok()).unwrap_or(0);
    if league.is_empty() || league_id <= 0 {
        return false;
    }
    let mut any = false;
    for d in list.iter_mut() {
        let Ok(n) = d.number.trim_start_matches('0').parse::<i32>().or_else(|_| d.number.parse::<i32>()) else { continue };
        if let Some((k, c)) = league.iter().enumerate().find(|(_, c)| n >= c.from && n <= c.to) {
            d.class_id = 9000 + k as i32;
            d.class_name = c.name.clone();
            d.class_color = c.color.clone();
            any = true;
        }
    }
    any
}

/// B4 · etichette del team sugli avversari (dal sito): numero cliente iRacing -> (etichetta, nota, chi l'ha scritta)
static TAGS: LazyLock<Mutex<BTreeMap<i64, (String, String, String)>>> = LazyLock::new(Default::default);
pub fn set_tags(app: &AppHandle, tags: BTreeMap<i64, (String, String, String)>) {
    let mut t = TAGS.lock().unwrap();
    if *t == tags {
        return;
    }
    *t = tags;
    drop(t);
    // gli overlay richiedono di nuovo l'elenco dei piloti
    let _ = app.emit_filter("ov-tags", (), is_overlay_target);
}
/// B4 · piloti della sessione per il sito (pagina «Avversari» → «dall'ultima gara»), senza quelli del team
pub fn field_list() -> Vec<serde_json::Value> {
    DRIVERS.lock().unwrap().list.iter().filter(|d| d.cust > 0 && !d.rare).map(|d| serde_json::json!({ "custId": d.cust, "name": d.full, "number": d.number, "car": d.car })).collect()
}
/// Elenco dei piloti con le etichette del team
fn drivers_tagged() -> Drivers {
    let mut d = DRIVERS.lock().unwrap().clone();
    let tags = TAGS.lock().unwrap();
    for x in d.list.iter_mut() {
        if let Some((tag, note, by)) = tags.get(&x.cust) {
            (x.tag, x.note, x.note_by) = (tag.clone(), note.clone(), by.clone());
        }
    }
    d
}

/// Numeri cliente iRacing dei piloti Rare (dal sito): i compagni di squadra si colorano di viola
pub fn set_team(ids: Vec<i64>) {
    *TEAM.lock().unwrap() = ids;
}

/// Voci «- Chiave: …» di una sezione del YAML (DriverInfo -> Drivers, QualifyResultsInfo -> Results)
fn entries<'a>(yaml: &'a str, section: &str, first_key: &str) -> Vec<BTreeMap<&'a str, &'a str>> {
    // la chiave seguita da «a capo» (così «Drivers:» non trova «MaxDrivers: 1»)
    let Some(i) = yaml.find(&format!("{section}
")) else { return vec![] };
    let start_indent = yaml[..i].rsplit('\n').next().map(|l| l.len()).unwrap_or(0);
    let mut out = vec![];
    let marker = format!("- {first_key}: ");
    for line in yaml[i + section.len()..].lines().skip(1) {
        let indent = line.len() - line.trim_start().len();
        if !line.trim().is_empty() && indent <= start_indent && !line.trim_start().starts_with('-') {
            break; // sezione successiva
        }
        let t = line.trim();
        let t = if let Some(rest) = t.strip_prefix("- ") {
            if t.starts_with(&marker) {
                out.push(BTreeMap::new());
            }
            rest
        } else {
            t
        };
        if let (Some(m), Some((k, v))) = (out.last_mut(), t.split_once(": ")) {
            m.insert(k, v.trim().trim_matches('"'));
        }
    }
    out
}

/// «Gianluca Giampuzzo» -> «G. Giampuzzo»
fn short_name(full: &str) -> String {
    let parts: Vec<&str> = full.split_whitespace().collect();
    match parts.as_slice() {
        [] => String::new(),
        [one] => one.to_string(),
        [first, rest @ ..] => format!("{}. {}", first.chars().next().unwrap_or(' '), rest.join(" ")),
    }
}

fn parse_drivers(yaml: &str, rev: i32) -> Drivers {
    let team = TEAM.lock().unwrap().clone();
    let mut list = vec![];
    for d in entries(yaml, "Drivers:", "CarIdx") {
        let g = |k: &str| d.get(k).copied().unwrap_or("");
        if g("CarIsPaceCar") == "1" || g("IsSpectator") == "1" {
            continue;
        }
        let Ok(idx) = g("CarIdx").parse::<usize>() else { continue };
        let full = g("UserName").to_string();
        let (lic, sr) = g("LicString").split_once(' ').map(|(l, s)| (l.to_string(), s.to_string())).unwrap_or_default();
        let color = g("CarClassColor").trim_start_matches("0x");
        let cust: i64 = g("UserID").parse().unwrap_or(-1);
        list.push(Driver {
            idx,
            name: short_name(&full),
            full,
            number: g("CarNumber").to_string(),
            class_id: g("CarClassID").parse().unwrap_or(0),
            class_name: g("CarClassShortName").to_string(),
            class_color: if color.len() == 6 { format!("#{color}") } else { String::new() },
            class_lap: g("CarClassEstLapTime").parse().unwrap_or(0.0),
            lic,
            sr: sr.chars().take(3).collect(),
            irating: g("IRating").parse().unwrap_or(0),
            team: g("TeamName").to_string(),
            flair: g("FlairName").to_string(),
            rare: cust > 0 && team.contains(&cust),
            car: g("CarScreenName").to_string(),
            cust,
            ..Default::default()
        });
    }
    let mut start = BTreeMap::new();
    for r in entries(yaml, "QualifyResultsInfo:", "Position") {
        let p = |k: &str| r.get(k).and_then(|v| v.parse::<i32>().ok());
        if let (Some(pos), Some(cpos), Some(idx)) = (p("Position"), p("ClassPosition"), p("CarIdx")) {
            start.insert(idx as usize, (pos + 1, cpos + 1));
        }
    }
    LEAGUE_ON.store(apply_league(yaml, &mut list), std::sync::atomic::Ordering::Relaxed);
    let track = irsdk::yaml_value(yaml, "TrackDisplayName", None).unwrap_or_default();
    let tyres = entries(yaml, "DriverTires:", "TireIndex").iter().map(|t| t.get("TireCompoundType").copied().unwrap_or("").to_string()).collect();
    Drivers { rev, list, start, track, tyres }
}

#[derive(Serialize)]
struct Frame<'a> {
    fast: &'a Fast,
    #[serde(skip_serializing_if = "Option::is_none")]
    slow: Option<&'a Slow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cars: Option<&'a Vec<Car>>,
}

/// Inizi dei settori della pista (SplitTimeInfo → SectorStartPct)
pub fn sectors(yaml: &str) -> Vec<f32> {
    let Some(i) = yaml.find("SplitTimeInfo:") else { return vec![] };
    yaml[i..]
        .lines()
        .skip(1)
        .take_while(|l| l.starts_with(' '))
        .filter_map(|l| l.trim().strip_prefix("SectorStartPct: ").and_then(|v| v.trim().parse().ok()))
        .collect()
}

/// Sei iscritto alla sessione come spettatore?
fn is_spectator(yaml: &str) -> bool {
    let me = irsdk::yaml_value(yaml, "DriverCarIdx", None).unwrap_or_default();
    entries(yaml, "Drivers:", "CarIdx").iter().any(|d| d.get("CarIdx").copied() == Some(me.as_str()) && d.get("IsSpectator").copied() == Some("1"))
}

/// Modalità spotter: gli stessi dati, ma dalla parte dell'auto `i` (tempi da iRacing, benzina e incidenti dal suo PC)
fn see_as(v: &mut Slow, s: &mut irsdk::Irsdk, i: usize, live: Option<crate::spotter::Live>) {
    let (r_best, r_last, _) = RESULTS.lock().unwrap().get(&i).copied().unwrap_or((0.0, 0.0, 0));
    let sec = |s: &mut irsdk::Irsdk, k: &str| s.get_at(k, i).map(|x| x.as_f64() as f32).filter(|x| *x > 0.0);
    v.me = i as i32;
    v.lap = s.get_at("CarIdxLap", i).map(|x| x.as_i32()).unwrap_or(0).max(0);
    v.last_lap = sec(s, "CarIdxLastLapTime").or(Some(r_last).filter(|x| *x > 0.0));
    v.best_lap = sec(s, "CarIdxBestLapTime").or(Some(r_best).filter(|x| *x > 0.0));
    let done = s.get_at("CarIdxLapCompleted", i).map(|x| x.as_i32()).unwrap_or(0).max(0);
    let l = live.unwrap_or_default();
    v.laps_remain = l.laps_remain.or(v.laps_total.map(|t| (t - done).max(0)));
    v.fuel = l.fuel.unwrap_or(0.0);
    v.fuel_avg = l.per_lap;
    v.fuel_last = None;
    v.fuel_hist = vec![];
    v.fuel_max = l.tank;
    v.incidents = l.incidents.unwrap_or(0);
    v.brake_bias = None;
}

/// Secondo lettore di iRacing, solo per gli overlay: 60 Hz quando ce n'è almeno uno aperto, altrimenti 4 Hz
/// (basta per sapere se si è in pista e farli comparire da soli).
fn start_reader(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sdk: Option<irsdk::Irsdk> = None;
        let mut info_rev = -1;
        // la sessione può cambiare qualche istante dopo le informazioni: si rilegge anche allora (23/12/2026)
        let mut info_num = -1;
        let mut league_bump: i32 = 0;
        let mut slow = Slow::default();
        let mut session_num = -1;
        let (mut last_lap_n, mut fuel_at_lap, mut per_lap): (i32, Option<f32>, Vec<f32>) = (-1, None, vec![]);
        // B1: giro con la safety car (escluso dalla media) e consumo dell'ultimo giro
        let (mut lap_caution, mut fuel_last_used): (bool, Option<f32>) = (false, None);
        let mut tick: u32 = 0;
        // P8.6: mappa della pista (si disegna dal primo giro pulito e si salva sul PC)
        let map_dir = app.path().app_local_data_dir().unwrap_or_else(|_| std::env::temp_dir()).join("mappe");
        *MAP_DIR.lock().unwrap() = Some(map_dir.clone());
        let mut map_key = String::new();
        let mut coach_live = crate::coach::Live::default();
        let mut pit_tracker = crate::pitlane::Tracker::default();
        // F39: regia automatica (auto inquadrata e da quando)
        let mut dir_target: Option<usize> = None;
        let mut dir_since = std::time::Instant::now() - Duration::from_secs(60);
        let mut recorder = crate::trackmap::Recorder::default();
        // cronometro dei giri di ogni auto, per i giri sporchi (4/12/2026)
        let mut clocks: std::collections::HashMap<usize, LapClock> = Default::default();
        let mut clock_session = -1;
        let mut registro = RaceLog::default();
        // R0 (10/12/2026): cronometro su 200 punti del giro per ordine dal vivo e distacchi
        let mut timing = crate::timing::Timing::default();
        // modalità spotter: compagno seguito, sessione, se guardi soltanto, e i dati visti da lui
        let mut follow = crate::spotter::Follow::default();
        let (mut sub_id, mut watching, mut mate_drives): (i64, bool, bool) = (0, false, false);
        let mut spot_view: Option<Slow> = None;
        let mut spot_fetch = std::time::Instant::now() - Duration::from_secs(60);
        loop {
            if sdk.is_none() {
                sdk = irsdk::Irsdk::open();
            }
            let mut game = Game::default();
            let mut fast = Fast::default();
            if let Some(s) = sdk.as_mut() {
                if s.connected() {
                    game.iracing = true;
                    let f = |s: &mut irsdk::Irsdk, k: &str| s.get(k).map(|v| v.as_f64() as f32).unwrap_or(0.0);
                    let ok = |s: &mut irsdk::Irsdk, k: &str| s.get(k).map(|v| v.as_bool()).unwrap_or(false);
                    game.on_track = ok(s, "IsOnTrack");
                    fast.connected = true;
                    fast.on_track = game.on_track;
                    fast.throttle = f(s, "Throttle");
                    fast.brake = f(s, "Brake");
                    // Clutch: 1 = frizione innestata (pedale su) → pedale premuto = 1 - Clutch
                    fast.clutch = 1.0 - f(s, "Clutch");
                    fast.steer = f(s, "SteeringWheelAngle");
                    fast.steer_max = f(s, "SteeringWheelAngleMax");
                    fast.gear = s.get("Gear").map(|v| v.as_i32()).unwrap_or(0);
                    fast.speed_kmh = f(s, "Speed") * 3.6;
                    fast.rpm = f(s, "RPM");
                    fast.sl_first = f(s, "PlayerCarSLFirstRPM");
                    fast.sl_shift = f(s, "PlayerCarSLShiftRPM");
                    fast.sl_blink = f(s, "PlayerCarSLBlinkRPM");
                    fast.lap_pct = f(s, "LapDistPct");
                    fast.lap_cur = f(s, "LapCurrentLapTime");
                    fast.delta_best = ok(s, "LapDeltaToBestLap_OK").then(|| f(s, "LapDeltaToBestLap"));
                    fast.delta_session = ok(s, "LapDeltaToSessionBestLap_OK").then(|| f(s, "LapDeltaToSessionBestLap"));
                    fast.delta_last = ok(s, "LapDeltaToSessionLastlLap_OK").then(|| f(s, "LapDeltaToSessionLastlLap"));
                    fast.yaw = f(s, "Yaw");
                    fast.night = s.get("SolarAltitude").map(|v| v.as_f64() < -0.05).unwrap_or(false);
                    // Coach in overlay e bip di frenata (in tutte le sessioni: overlay e bip si scelgono)
                    if let Some(plan) = crate::coach::current_plan() {
                        let sess = match STATE_SESSION.lock().unwrap().as_str() {
                            "Race" => 2,
                            x if x.contains("Qualify") => 1,
                            _ => 0,
                        };
                        fast.coach = Some(coach_live.step(&plan, fast.lap_pct, fast.lap_cur, fast.brake, fast.speed_kmh, game.on_track && !ok(s, "OnPitRoad"), sess));
                    }
                    if let Some((d, lap, name)) = crate::coach::mate_delta(fast.lap_pct, fast.lap_cur) {
                        fast.delta_mate = Some(d);
                        fast.mate_lap = Some(lap);
                        fast.mate_name = Some(name);
                    }
                    if let Some((d, lap)) = crate::coach::alltime_delta(fast.lap_pct, fast.lap_cur) {
                        fast.delta_alltime = Some(d);
                        fast.alltime_lap = Some(lap);
                    }
                    if let Some((d, lap)) = crate::coach::clean_best_delta(fast.lap_pct, fast.lap_cur) {
                        fast.delta_clean = Some(d);
                        fast.clean_lap = Some(lap);
                    }
                    fast.on_pit_road = ok(s, "OnPitRoad");
                    // C5: ingresso e uscita box
                    if game.on_track {
                        let sess_key = STATE_SESSION.lock().unwrap().clone();
                        let len = *crate::reffile::TRACK_LEN.lock().unwrap();
                        let now = s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0);
                        if let Some(r) = pit_tracker.step(&sess_key, now, fast.lap_pct, fast.brake, fast.speed_kmh, fast.on_pit_road, len) {
                            if crate::pitlane::VOICE.load(std::sync::atomic::Ordering::Relaxed) {
                                crate::say_text(&crate::pitlane::line(&r));
                            }
                        }
                    }
                    fast.lat_g = f(s, "LatAccel") / 9.81;
                    fast.long_g = f(s, "LongAccel") / 9.81;
                    fast.abs = ok(s, "BrakeABSactive");
                    fast.in_garage = ok(s, "IsInGarage");
                    fast.car_lr = s.get("CarLeftRight").map(|v| v.as_i32()).unwrap_or(0);
                    fast.cam = s.get("CamCarIdx").map(|v| v.as_i32()).unwrap_or(-1);
                    // P8.6: con la Mappa aperta e la pista non ancora disegnata, si registra il giro.
                    // M1 (4/12/2026): anche con il disegno di iRacing, finché non c'è il giro per tararlo
                    let need_lap = match MAP.lock().unwrap().as_ref() {
                        None => true,
                        Some(m) => m.svg.is_some() && m.lap.is_empty(),
                    };
                    if !map_key.is_empty() && need_lap && app.get_webview_window(&label("mappa")).is_some() {
                        let sample = crate::trackmap::Sample {
                            t: s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0),
                            pct: fast.lap_pct,
                            vx: f(s, "VelocityX"),
                            vy: f(s, "VelocityY"),
                            yaw: f(s, "Yaw"),
                            clean: game.on_track && !ok(s, "OnPitRoad") && s.get("PlayerTrackSurface").map(|v| v.as_i32()).unwrap_or(-1) == 3,
                        };
                        if let Some(points) = recorder.step(&sample) {
                            let mut cur = MAP.lock().unwrap();
                            match cur.as_mut().filter(|m| m.svg.is_some()) {
                                // M1: giro per tarare il disegno di iRacing; si manda anche al sito per il team
                                Some(m) => {
                                    m.lap = points.clone();
                                    crate::trackmap::save(&map_dir, m);
                                    share_lap(&app, &map_key, points);
                                }
                                None => {
                                    let m = crate::trackmap::TrackMap { key: map_key.clone(), points, svg: None, lap: vec![] };
                                    crate::trackmap::save(&map_dir, &m);
                                    *cur = Some(m);
                                }
                            }
                            drop(cur);
                            bump_map();
                        }
                        slow.map_progress = recorder.progress();
                    } else {
                        slow.map_progress = None;
                    }
                    slow.map_rev = MAP_REV.load(std::sync::atomic::Ordering::Relaxed);
                    slow.pit_loss = *PIT_LOSS.lock().unwrap();
                    slow.pit_report = crate::pitlane::LAST.lock().unwrap().clone();
                    let league_changed = LEAGUE_DIRTY.swap(false, std::sync::atomic::Ordering::Relaxed);
                    if league_changed {
                        league_bump += 1;
                    }
                    let num = s.get("SessionNum").map(|v| v.as_i32()).unwrap_or(0);
                    if s.session_info_update() != info_rev || num != info_num || league_changed {
                        info_rev = s.session_info_update();
                        info_num = num;
                        let yaml = s.session_info();
                        slow.session = irsdk::session_value(&yaml, num, "SessionType").unwrap_or_default();
                        slow.track_usage = irsdk::session_value(&yaml, num, "SessionTrackRubberState").unwrap_or_default();
                        let new_session = *STATE_SESSION.lock().unwrap() != slow.session;
                        *STATE_SESSION.lock().unwrap() = slow.session.clone();
                        if new_session {
                            apply_layout(&app);
                        }
                        slow.inc_limit = irsdk::yaml_value(&yaml, "IncidentLimit", None).and_then(|v| v.parse().ok());
                        let max = irsdk::yaml_value(&yaml, "DriverCarFuelMaxLtr", None).and_then(|v| v.parse::<f32>().ok());
                        let pct = irsdk::yaml_value(&yaml, "DriverCarMaxFuelPct", None).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                        slow.fuel_max = max.map(|m| m * pct).filter(|m| *m > 0.0);
                        slow.sectors = sectors(&yaml);
                        let new_sub = irsdk::yaml_value(&yaml, "SubSessionID", None).and_then(|v| v.parse().ok()).unwrap_or(0);
                        if new_sub != sub_id {
                            sub_id = new_sub;
                            crate::spotter::clear();
                        }
                        mate_drives = crate::squadra::driver_now(&yaml).is_some_and(|(_, me)| !me);
                        watching = irsdk::yaml_value(&yaml, "SimMode", None).as_deref() != Some("replay") && (mate_drives || is_spectator(&yaml));
                        *RESULTS.lock().unwrap() = parse_results(&yaml, num);
                        // «TrackLength: 7.00 km»
                        slow.track_len_m = irsdk::yaml_value(&yaml, "TrackLength", None)
                            .and_then(|v| v.split_whitespace().next().and_then(|n| n.parse::<f32>().ok()))
                            .map(|km| km * 1000.0);
                        *crate::reffile::TRACK_LEN.lock().unwrap() = slow.track_len_m.unwrap_or(0.0) as f64;
                        // B3: piazzola e limite in corsia («DriverPitTrkPct: 0.0412», «TrackPitSpeedLimit: 60.00 kph»)
                        slow.pit_stall_pct = irsdk::yaml_value(&yaml, "DriverPitTrkPct", None).and_then(|v| v.parse::<f32>().ok()).filter(|p| *p >= 0.0 && *p <= 1.0);
                        slow.pit_limit_kmh = irsdk::yaml_value(&yaml, "TrackPitSpeedLimit", None).and_then(|v| v.split_whitespace().next().and_then(|n| n.parse::<f32>().ok()));
                        slow.drivers_rev = info_rev + league_bump * 100_000;
                        *DRIVERS.lock().unwrap() = parse_drivers(&yaml, slow.drivers_rev);
                        // F10: auto del pilota (per gli overlay ricordati per auto)
                        let me: usize = irsdk::yaml_value(&yaml, "DriverCarIdx", None).and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
                        let car = DRIVERS.lock().unwrap().list.iter().find(|d| d.idx == me).map(|d| d.car.clone()).unwrap_or_default();
                        if !car.is_empty() && *CUR_CAR.lock().unwrap() != car {
                            *CUR_CAR.lock().unwrap() = car.clone();
                            // preset (3/12/2026): il preferito della categoria dell'auto, poi gli overlay ricordati per auto
                            let category = irsdk::yaml_value(&yaml, "Category", None).unwrap_or_default();
                            apply_favorite(&app, car_category(&category, &car));
                            apply_layout(&app);
                        }
                        // pista e configurazione: si carica la mappa già disegnata, se c'è
                        let key = format!(
                            "{}-{}",
                            irsdk::yaml_value(&yaml, "TrackID", None).unwrap_or_default(),
                            irsdk::yaml_value(&yaml, "TrackConfigName", None).unwrap_or_default()
                        );
                        if key != map_key {
                            map_key = key.clone();
                            *STATE_TRACK.lock().unwrap() = key.clone();
                            let local = crate::trackmap::load(&map_dir, &key);
                            let missing = local.is_none();
                            *MAP.lock().unwrap() = local;
                            bump_map();
                            recorder.reset();
                            let _ = missing;
                            // disegni ufficiali di iRacing: si scaricano (o si controlla se sono cambiati)
                            let id = irsdk::yaml_value(&yaml, "TrackID", None).unwrap_or_default();
                            let name = irsdk::yaml_value(&yaml, "TrackName", None).unwrap_or_default();
                            if let Some(base) = crate::trackmap::iracing_base(&id, &name) {
                                fetch_iracing_map(map_dir.clone(), key.clone(), base);
                            }
                            // M2: giro di taratura già fatto da un compagno (dal sito), se qui non c'è
                            fetch_team_lap(&app, map_dir.clone(), key);
                        }
                        if num != session_num {
                            session_num = num;
                            per_lap.clear();
                            fuel_at_lap = None;
                            fuel_last_used = None;
                        }
                    }
                    if tick % 15 == 0 {
                        let positive = |x: f32| (x > 0.0).then_some(x);
                        slow.lap = s.get("Lap").map(|v| v.as_i32()).unwrap_or(0);
                        slow.laps_remain = s.get("SessionLapsRemainEx").map(|v| v.as_i32()).filter(|v| *v >= 0 && *v < 32000);
                        slow.time_remain = s.get("SessionTimeRemain").map(|v| v.as_f64()).filter(|v| *v > 0.0 && *v < 86_400.0);
                        slow.last_lap = positive(f(s, "LapLastLapTime"));
                        slow.best_lap = positive(f(s, "LapBestLapTime"));
                        // migliore della sessione: il più veloce tra i migliori giri di tutte le auto
                        let mut best = f32::MAX;
                        for i in 0..64 {
                            let Some(t) = s.get_at("CarIdxBestLapTime", i) else { break };
                            let t = t.as_f64() as f32;
                            if t > 0.0 && t < best {
                                best = t;
                            }
                        }
                        // anche i giri fatti prima che tu entrassi (tempi ufficiali della sessione)
                        for (b, _, _) in RESULTS.lock().unwrap().values() {
                            if *b > 0.0 && *b < best {
                                best = *b;
                            }
                        }
                        slow.session_best = (best < f32::MAX).then_some(best);
                        slow.fuel = f(s, "FuelLevel");
                        slow.incidents = s.get("PlayerCarMyIncidentCount").map(|v| v.as_i32()).unwrap_or(0);
                        slow.brake_bias = s.get("dcBrakeBias").map(|v| v.as_f64() as f32).filter(|v| *v > 0.0);
                        slow.track_temp = s.get("TrackTempCrew").or_else(|| s.get("TrackTemp")).map(|v| v.as_f64() as f32);
                        slow.air_temp = s.get("AirTemp").map(|v| v.as_f64() as f32);
                        slow.wetness = s.get("TrackWetness").map(|v| v.as_i32()).unwrap_or(0);
                        slow.declared_wet = s.get("WeatherDeclaredWet").map(|v| v.as_bool()).unwrap_or(false);
                        slow.precip = s.get("Precipitation").map(|v| v.as_f64() as f32);
                        slow.skies = s.get("Skies").map(|v| v.as_i32()).unwrap_or(-1);
                        slow.wind_vel = s.get("WindVel").map(|v| v.as_f64() as f32);
                        slow.wind_dir = s.get("WindDir").map(|v| v.as_f64() as f32);
                        slow.humidity = s.get("RelativeHumidity").map(|v| v.as_f64() as f32);
                        slow.flags = session_flags(s);
                        // B3: gomme per l'Aiuto ai box (iRacing aggiorna questi valori quando sei ai box)
                        slow.tyre_temp = ["LF", "RF", "LR", "RR"].iter().map(|w| [f(s, &format!("{w}tempCL")), f(s, &format!("{w}tempCM")), f(s, &format!("{w}tempCR"))]).collect();
                        slow.tyre_wear = ["LF", "RF", "LR", "RR"].iter().map(|w| [f(s, &format!("{w}wearL")), f(s, &format!("{w}wearM")), f(s, &format!("{w}wearR"))]).collect();
                        // R5 (10/12/2026): valori per «Dato a scelta», solo con uno di quegli overlay aperto
                        slow.data.clear();
                        if ["dato", "dato2", "dato3"].iter().any(|id| app.get_webview_window(&label(id)).is_some()) || OBS_SEEN.lock().unwrap().is_some() {
                            for k in DATA_VARS {
                                if let Some(v) = s.get(k) {
                                    slow.data.insert(k.to_string(), v.as_f64() as f32);
                                }
                            }
                        }
                        slow.session_state = s.get("SessionState").map(|v| v.as_i32()).unwrap_or(0);
                        slow.laps_total = s.get("SessionLapsTotal").map(|v| v.as_i32()).filter(|v| *v > 0 && *v < 32000);
                        slow.me = s.get("PlayerCarIdx").map(|v| v.as_i32()).unwrap_or(-1);
                        // consumo: ultimo giro e media degli ultimi 5; i giri con la safety car (caution) non contano
                        // nella media (B1, idea 14 del 4/12/2026)
                        if slow.flags & (0x4000 | 0x8000) != 0 {
                            lap_caution = true;
                        }
                        if slow.lap != last_lap_n {
                            if let Some(prev) = fuel_at_lap {
                                let used = prev - slow.fuel;
                                if used > 0.05 && slow.lap == last_lap_n + 1 {
                                    fuel_last_used = Some(used);
                                    if !lap_caution {
                                        per_lap.push(used);
                                        if per_lap.len() > 20 {
                                            per_lap.remove(0);
                                        }
                                    }
                                }
                            }
                            fuel_at_lap = Some(slow.fuel);
                            last_lap_n = slow.lap;
                            lap_caution = slow.flags & (0x4000 | 0x8000) != 0;
                        }
                        slow.fuel_last = fuel_last_used;
                        let last5 = &per_lap[per_lap.len().saturating_sub(5)..];
                        slow.fuel_avg = (!last5.is_empty()).then(|| last5.iter().sum::<f32>() / last5.len() as f32);
                        slow.fuel_hist = per_lap.clone();
                    }
                    // modalità spotter: gli overlay si vedono dalla parte del compagno seguito
                    let (presses, pick) = crate::spotter::requests();
                    if tick % 15 == 0 || presses > 0 || pick.is_some() {
                        let wall = app.get_webview_window(crate::spotter::WALL_LABEL).is_some();
                        let mine = if watching { -1 } else { slow.me };
                        let team: Vec<crate::spotter::Mate> = DRIVERS
                            .lock()
                            .unwrap()
                            .list
                            .iter()
                            .filter(|d| (d.rare && d.idx as i32 != mine) || (mate_drives && d.idx as i32 == slow.me))
                            .map(|d| crate::spotter::Mate { idx: d.idx, number: d.number.clone(), name: d.name.clone() })
                            .collect();
                        let auto = { let st = STATE.lock().unwrap(); st.settings.spotter && !st.settings.director };
                        let input = crate::spotter::Input { connected: true, on_track: game.on_track, watching, auto, wall, cam: fast.cam };
                        let step = follow.step(input, &team, presses, pick);
                        if let Some(n) = &step.camera {
                            camera_on(n);
                        }
                        if step.nobody {
                            crate::say_text("Nessun compagno in questa sessione");
                        }
                        crate::spotter::set_now(sub_id, step.idx);
                        if (step.idx.is_some() || wall) && spot_fetch.elapsed() > Duration::from_millis(2000) {
                            spot_fetch = std::time::Instant::now();
                            crate::spotter::fetch(&app, sub_id);
                        }
                        spot_view = (step.idx.is_some() || wall).then(|| {
                            let mut v = slow.clone();
                            let pos = |s: &mut irsdk::Irsdk, i: usize| s.get_at("CarIdxPosition", i).map(|v| v.as_i32()).filter(|p| *p > 0).unwrap_or_else(|| RESULTS.lock().unwrap().get(&i).map_or(0, |r| r.2));
                            let rows = team.iter().map(|m| crate::spotter::Row { idx: m.idx, number: m.number.clone(), name: m.name.clone(), pos: pos(s, m.idx), live: crate::spotter::live_of(m.idx) }).collect();
                            v.spot = Some(crate::spotter::View { idx: step.idx.map_or(-1, |i| i as i32), team: rows, key: crate::controls::bound("view") });
                            if let Some(i) = step.idx {
                                see_as(&mut v, s, i, crate::spotter::live_of(i));
                            }
                            v
                        });
                    }
                    if let Some(i) = spot_view.as_ref().and_then(|v| v.spot.as_ref()).map(|x| x.idx).filter(|i| *i >= 0) {
                        game.spot = true;
                        fast.lap_pct = s.get_at("CarIdxLapDistPct", i as usize).map(|v| v.as_f64() as f32).unwrap_or(0.0).max(0.0);
                        fast.on_pit_road = s.get_at("CarIdxOnPitRoad", i as usize).map(|v| v.as_bool()).unwrap_or(false);
                    }
                } else {
                    sdk = None;
                    info_rev = -1;
                }
            }
            if !fast.connected {
                spot_view = None;
                follow = Default::default();
                let _ = crate::spotter::requests();
            }
            // iRacing aperto/chiuso, in pista/ai box: gli overlay compaiono e spariscono da soli
            let changed = {
                let mut st = STATE.lock().unwrap();
                let c = st.game != game;
                st.game = game;
                c
            };
            if changed {
                sync(&app);
            }
            let wall = app.get_webview_window(crate::spotter::WALL_LABEL).is_some();
            let windows = wall || KINDS.iter().any(|k| app.get_webview_window(&label(k.id)).is_some());
            // P8.5: una pagina per OBS ha chiesto i dati negli ultimi 5 secondi
            let obs = OBS_SEEN.lock().unwrap().map(|t| t.elapsed() < Duration::from_secs(5)).unwrap_or(false);
            let open = windows || obs;
            // il radar a barre vuole le auto più spesso (30 volte al secondo) per muoversi fluido
            let bars_open = app.get_webview_window(&label("radar-barre")).is_some();
            if DIR_RESET.swap(false, std::sync::atomic::Ordering::Relaxed) {
                follow.manual = false;
            }
            let director = STATE.lock().unwrap().settings.director && fast.connected && !fast.on_track && !follow.manual;
            // R0 (10/12/2026): con Relative, Classifica, Mappa e gli altri overlay delle auto il cronometro gira a ogni
            // lettura (60 al secondo); le auto si mandano 60 volte al secondo con la Mappa o il radar a barre aperti,
            // 30 negli altri casi (prima erano 10)
            let cars_win = obs || wall || ["relative", "classifica", "mappa", "stratega", "cartello", "giroveloce", "testa", "incontro"].iter().any(|id| app.get_webview_window(&label(id)).is_some());
            let want_sec = obs || app.get_webview_window(&label("testa")).is_some();
            let sec_bounds: Vec<f32> = if slow.sectors.len() >= 2 { slow.sectors.clone() } else { vec![0.0, 1.0 / 3.0, 2.0 / 3.0] };
            let smooth = bars_open || app.get_webview_window(&label("mappa")).is_some();
            // C1: con SimHub acceso servono le auto per distacchi e «chi ti raggiunge»
            let to_simhub = crate::simhub::on() && fast.connected;
            // pagina Coach del Cruscotto sul telefono: gli stessi valori
            let to_phone = crate::dash::active() && fast.connected;
            let sh = to_simhub || to_phone;
            let read_cars = cars_win || bars_open || sh || (director && tick % 60 == 0);
            let need_cars = (bars_open || cars_win) && (smooth || tick % 2 == 0) || (director && tick % 60 == 0);
            let mut cars: Vec<Car> = vec![];
            if let (true, Some(s)) = (read_cars && fast.connected, sdk.as_mut()) {
                let gi = |s: &mut irsdk::Irsdk, k: &str, i: usize| s.get_at(k, i).map(|v| v.as_i32()).unwrap_or(0);
                let gf = |s: &mut irsdk::Irsdk, k: &str, i: usize| s.get_at(k, i).map(|v| v.as_f64() as f32).unwrap_or(0.0);
                let idxs: Vec<usize> = DRIVERS.lock().unwrap().list.iter().map(|d| d.idx).collect();
                let results = RESULTS.lock().unwrap().clone();
                let now_t = s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0);
                if clock_session != session_num {
                    clock_session = session_num;
                    clocks.clear();
                    timing.reset();
                }
                for i in idxs {
                    let (r_best, r_last, r_pos) = results.get(&i).copied().unwrap_or((0.0, 0.0, 0));
                    let best = gf(s, "CarIdxBestLapTime", i);
                    let last = gf(s, "CarIdxLastLapTime", i);
                    let pos = gi(s, "CarIdxPosition", i);
                    let pct = gf(s, "CarIdxLapDistPct", i);
                    let surf = gi(s, "CarIdxTrackSurface", i);
                    let mine = clocks.entry(i).or_default().step(now_t, pct, surf, last);
                    let lap_n = gi(s, "CarIdxLap", i);
                    let pit = s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false);
                    timing.step(now_t, &crate::timing::Sample { i, lap: lap_n, pct, surf, pit });
                    let (last, dirty) = match mine {
                        Some((t, d)) => (t, d),
                        None => (if last > 0.0 { last } else { r_last }, false),
                    };
                    cars.push(Car {
                        i,
                        // posizione e tempi: se la telemetria non li ha ancora, quelli ufficiali della sessione
                        pos: if pos > 0 { pos } else { r_pos },
                        cpos: gi(s, "CarIdxClassPosition", i),
                        lap: lap_n,
                        lapc: gi(s, "CarIdxLapCompleted", i),
                        pct,
                        est: gf(s, "CarIdxEstTime", i),
                        f2: gf(s, "CarIdxF2Time", i),
                        last,
                        dirty,
                        best: match (best > 0.0, r_best > 0.0) {
                            (true, true) => best.min(r_best),
                            (true, false) => best,
                            _ => r_best,
                        },
                        pit,
                        surf,
                        prog: timing.progress(i).unwrap_or(-1.0),
                        offs: timing.offs(i),
                        stint: timing.stint(i),
                        tyre: s.get_at("CarIdxTireCompound", i).map(|v| v.as_i32()).unwrap_or(-1),
                        sec: if want_sec { timing.sectors(i, &sec_bounds, 0) } else { None },
                        sec3: if want_sec { timing.sectors3(i, &sec_bounds) } else { None },
                        ..Default::default()
                    });
                }
                let ir_pos: Vec<(i32, i32)> = cars.iter().map(|c| (c.pos, c.cpos)).collect();
                live_order(&mut cars, &timing, spot_view.as_ref().unwrap_or(&slow));
                if slow.session == "Race" && slow.session_state >= 4 {
                    if let Some(dir) = app.path().app_config_dir().ok() {
                        registro.step(&dir, session_num, now_t, slow.me, slow.session_state, &cars, &ir_pos);
                    }
                }
            }
            // 35 · inquadratura chiesta dalla regia (da spettatore o nel replay)
            if let Some(c) = crate::regia::camera(!cars.is_empty()).filter(|_| fast.connected && !fast.on_track) {
                let d = DRIVERS.lock().unwrap();
                let pick = match c {
                    crate::regia::Camera::Auto(i) => Some(i),
                    crate::regia::Camera::Battaglia => director_pick(&cars.iter().map(|c| (c.i, c.pos, c.f2, c.pit, d.list.iter().any(|x| x.idx == c.i && x.rare))).collect::<Vec<_>>()),
                };
                if let Some(x) = pick.and_then(|p| d.list.iter().find(|x| x.idx == p)) {
                    camera_on(&x.number);
                    dir_target = Some(x.idx);
                    dir_since = std::time::Instant::now();
                }
            }
            // F39 · regia automatica, una volta al secondo: battaglia più vicina, almeno 10 s su ognuna
            if director && !cars.is_empty() && tick % 60 == 0 {
                let d = DRIVERS.lock().unwrap();
                let list: Vec<(usize, i32, f32, bool, bool)> = cars.iter().map(|c| (c.i, c.pos, c.f2, c.pit, d.list.iter().any(|x| x.idx == c.i && x.rare))).collect();
                if let Some(pick) = director_pick(&list) {
                    if dir_target != Some(pick) && dir_since.elapsed() > Duration::from_secs(10) {
                        if let Some(num) = d.list.iter().find(|x| x.idx == pick).map(|x| x.number.clone()) {
                            camera_on(&num);
                            dir_target = Some(pick);
                            dir_since = std::time::Instant::now();
                        }
                    }
                }
            }
            if sh && tick % 6 == 0 {
                let v = simhub_values(&fast, &slow, &cars);
                *crate::dash::COACH.lock().unwrap() = to_phone.then(|| v.clone());
                if to_simhub {
                    crate::simhub::push(v);
                }
            } else if !sh && tick % 60 == 0 {
                *crate::dash::COACH.lock().unwrap() = None;
            }
            if windows {
                let frame = Frame { fast: &fast, slow: (tick % 15 == 0).then_some(spot_view.as_ref().unwrap_or(&slow)), cars: need_cars.then_some(&cars) };
                let _ = app.emit_filter("ov-data", &frame, is_overlay_target);
            }
            if obs {
                if tick % 2 == 0 {
                    *OBS_FAST.lock().unwrap() = serde_json::to_string(&fast).unwrap_or_default();
                }
                if need_cars {
                    *OBS_REST.lock().unwrap() = serde_json::json!({ "slow": &slow, "cars": &cars }).to_string();
                }
            }
            tick = tick.wrapping_add(1);
            let light = STATE.lock().unwrap().settings.light;
            // i bip di frenata vogliono la lettura veloce anche con gli overlay chiusi
            let beeping = fast.on_track && fast.coach.is_some() && crate::coach::BEEP.lock().unwrap().0;
            std::thread::sleep(Duration::from_millis(if !(open || beeping || director || sh) { 250 } else if light && !beeping { 50 } else { 16 }));
            if !(open || beeping || director || sh) {
                // a 4 Hz i dati lenti vanno aggiornati a ogni giro del ciclo
                tick = tick.wrapping_add(14);
            }
        }
    });
}

// ——— C1 · Valori per SimHub (12/12/2026) ———
/// passo sul giro di un'auto: l'ultimo giro se è credibile, altrimenti il migliore
fn pace_of(c: &Car) -> f32 {
    if c.last > 0.0 && (c.best <= 0.0 || c.last < c.best * 1.1) {
        c.last
    } else {
        c.best.max(0.0)
    }
}

/// curva dove cade un punto del giro, dalle curve del Coach (0 = non si sa)
fn corner_at(zones: &[(f32, f32)], pct: f32) -> i64 {
    if let Some(k) = zones.iter().position(|(s, e)| pct >= s - 0.005 && pct <= e + 0.005) {
        return k as i64 + 1;
    }
    zones.iter().position(|(s, _)| *s > pct).map(|k| k as i64 + 1).unwrap_or(if zones.is_empty() { 0 } else { 1 })
}

/// Tutti i valori per SimHub. I nomi restano sempre gli stessi: un valore che manca si manda vuoto (null).
fn simhub_values(fast: &Fast, slow: &Slow, cars: &[Car]) -> serde_json::Map<String, serde_json::Value> {
    use crate::simhub::num;
    use serde_json::{json, Value};
    let mut v = serde_json::Map::new();
    let mut put = |k: &str, x: Value| {
        v.insert(k.to_string(), x);
    };
    let text = |s: &str| if s.is_empty() { Value::Null } else { json!(s) };
    // Coach
    let coach = fast.coach.as_ref();
    let next = coach.and_then(|c| c.next.as_ref());
    put("Coach.Delta", num(coach.and_then(|c| c.total).map(f64::from), 2));
    put("Coach.DeltaBest", num(fast.delta_best.map(f64::from), 2));
    put("Coach.Corner", next.map(|n| json!(n.n)).unwrap_or(Value::Null));
    put("Coach.CornerDir", next.map(|n| text(&n.dir)).unwrap_or(Value::Null));
    put("Coach.CornerGrade", next.filter(|n| n.grade > 0).map(|n| json!(n.grade)).unwrap_or(Value::Null));
    put("Coach.CornerHow", next.map(|n| text(&n.how)).unwrap_or(Value::Null));
    put("Coach.CornerGear", next.filter(|n| n.gear > 0).map(|n| json!(n.gear)).unwrap_or(Value::Null));
    put("Coach.CornerMinSpeed", num(next.filter(|n| n.min_spd > 0.0).map(|n| n.min_spd as f64), 0));
    put("Coach.BrakeDistance", num(next.map(|n| n.dist_m as f64), 0));
    put("Coach.BrakeNow", json!(next.map(|n| n.now).unwrap_or(false)));
    put("Coach.NextCorner", next.map(|n| text(&n.then)).unwrap_or(Value::Null));
    put("Coach.Tip", text(&crate::coach::LAST.lock().unwrap().clone().unwrap_or_default()));
    // Gara: posizione, distacchi nella classe, chi ti raggiunge
    let d = DRIVERS.lock().unwrap();
    let drv = |i: usize| d.list.iter().find(|x| x.idx == i);
    let me = cars.iter().find(|c| c.i as i32 == slow.me);
    let my_class = me.and_then(|m| drv(m.i)).map(|x| x.class_id);
    let same = |c: &&Car, cp: i32| c.cpos == cp && drv(c.i).map(|x| x.class_id) == my_class;
    let ahead = me.and_then(|m| cars.iter().find(|c| same(c, m.cpos - 1)));
    let behind = me.and_then(|m| cars.iter().find(|c| same(c, m.cpos + 1)));
    put("Race.Position", me.filter(|m| m.pos > 0).map(|m| json!(m.pos)).unwrap_or(Value::Null));
    put("Race.ClassPosition", me.filter(|m| m.cpos > 0).map(|m| json!(m.cpos)).unwrap_or(Value::Null));
    put("Race.GapAhead", num(me.and_then(|m| m.int).map(f64::from), 1));
    put("Race.GapBehind", num(behind.and_then(|c| c.int).map(f64::from), 1));
    put("Race.AheadName", ahead.and_then(|c| drv(c.i)).map(|x| json!(x.name)).unwrap_or(Value::Null));
    put("Race.BehindName", behind.and_then(|c| drv(c.i)).map(|x| json!(x.name)).unwrap_or(Value::Null));
    // C6 in breve: il primo che ti prende (classe più veloce o doppiaggio), entro 3 giri
    let mut catch: Option<(f32, &Car, f32)> = None;
    if let (Some(m), Some(md)) = (me, me.and_then(|m| drv(m.i))) {
        let my_pace = pace_of(m);
        let l = if md.class_lap > 0.0 { md.class_lap } else { my_pace };
        if my_pace > 0.0 && l > 0.0 {
            for c in cars.iter().filter(|c| c.i != m.i && !c.pit && c.surf != -1 && c.lap >= 0) {
                let (Some(mut rel), Some(cd)) = (c.rel, drv(c.i)) else { continue };
                while rel > l / 2.0 {
                    rel -= l;
                }
                while rel < -l / 2.0 {
                    rel += l;
                }
                let gain = my_pace - pace_of(c);
                let lapping = c.prog >= 0.0 && m.prog >= 0.0 && c.prog - m.prog > 0.5;
                if rel >= 0.0 || pace_of(c) <= 0.0 || gain < 0.3 || !(cd.class_id != md.class_id || lapping) {
                    continue;
                }
                let laps = -rel / gain;
                if laps <= 3.0 && catch.map(|(x, _, _)| laps < x).unwrap_or(true) {
                    catch = Some((laps, c, (m.pct + laps) % 1.0));
                }
            }
        }
    }
    let zones = coach.map(|c| c.zones.clone()).unwrap_or_default();
    put("Race.CatchNumber", catch.and_then(|(_, c, _)| drv(c.i)).map(|x| json!(x.number)).unwrap_or(Value::Null));
    put("Race.CatchLaps", num(catch.map(|(l, _, _)| l as f64), 1));
    put("Race.CatchCorner", catch.map(|(_, _, p)| corner_at(&zones, p)).filter(|n| *n > 0).map(|n| json!(n)).unwrap_or(Value::Null));
    drop(d);
    // Benzina e box
    let avg = slow.fuel_avg.filter(|a| *a > 0.0);
    put("Fuel.Liters", num(fast.connected.then_some(slow.fuel as f64), 1));
    put("Fuel.PerLap", num(avg.map(f64::from), 2));
    put("Fuel.LapsLeft", num(avg.map(|a| (slow.fuel / a) as f64), 1));
    let pace = slow.last_lap.or(slow.best_lap).filter(|p| *p > 0.0);
    let laps_needed = slow.laps_remain.filter(|n| *n >= 0).map(|n| n as f32).or_else(|| slow.time_remain.zip(pace).map(|(t, p)| (t as f32 / p).ceil() + 1.0));
    put("Fuel.ToAdd", num(avg.zip(laps_needed).map(|(a, n)| ((n * a) - slow.fuel).max(0.0) as f64), 1));
    let (msg, n) = LAST_BOX.lock().unwrap().clone();
    put("Box.Message", text(&msg));
    put("Box.MessageCount", json!(n));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    put("Box.Called", json!(crate::live::CALL.lock().unwrap().map(|t| now.saturating_sub(t) < 180).unwrap_or(false)));
    put("Box.OnPitRoad", json!(fast.on_pit_road));
    // Serena
    let (said, count) = crate::simhub::serena();
    put("Serena.Text", text(&said));
    put("Serena.Count", json!(count));
    v
}

// ——— P8.5 · Grafiche per la diretta (pagine per le «sorgenti browser» di OBS) ———
// Le serve il mini sito del cruscotto (dash.rs) all'indirizzo http://localhost:<porta>/obs/<grafica>.

static OBS_SEEN: Mutex<Option<std::time::Instant>> = Mutex::new(None);
static OBS_FAST: Mutex<String> = Mutex::new(String::new());
static OBS_REST: Mutex<String> = Mutex::new(String::new());
static OBS_PORT: Mutex<u16> = Mutex::new(0);

const OBS_PAGE: &str = include_str!("../obs/index.html");
const OBS_MONTSERRAT: &[u8] = include_bytes!("../../src/assets/montserrat-latin.woff2");
const OBS_PATTERN: &[u8] = include_bytes!("../../src/assets/pattern-white.png");
const OBS_LOGO: &str = include_str!("../../src/assets/logo-white.svg");

/// Porta del mini sito (la sceglie dash.rs all'avvio): serve per gli indirizzi da copiare in OBS
pub fn set_obs_port(port: u16) {
    *OBS_PORT.lock().unwrap() = port;
}

/// Risposta del mini sito per gli indirizzi /obs/…: (tipo, contenuto)
pub fn obs_http(path: &str) -> Option<(&'static str, Vec<u8>)> {
    let rest = path.strip_prefix("/obs")?;
    Some(match rest.trim_start_matches('/') {
        "dati" => {
            *OBS_SEEN.lock().unwrap() = Some(std::time::Instant::now());
            let (f, r) = (OBS_FAST.lock().unwrap().clone(), OBS_REST.lock().unwrap().clone());
            let body = format!("{{\"fast\":{},\"rest\":{}}}", if f.is_empty() { "null" } else { &f }, if r.is_empty() { "null" } else { &r });
            ("application/json", body.into_bytes())
        }
        "piloti" => ("application/json", serde_json::to_vec(&*DRIVERS.lock().unwrap()).unwrap_or_default()),
        "montserrat.woff2" => ("font/woff2", OBS_MONTSERRAT.to_vec()),
        "pattern.png" => ("image/png", OBS_PATTERN.to_vec()),
        "logo.svg" => ("image/svg+xml", OBS_LOGO.as_bytes().to_vec()),
        _ => ("text/html; charset=utf-8", OBS_PAGE.as_bytes().to_vec()),
    })
}

/// P13 · dati dello Stratega (dall'ingegnere, una volta al secondo)
pub fn push_stratega(app: &AppHandle, v: serde_json::Value) {
    if ["stratega", "strategia"].iter().any(|id| app.get_webview_window(&label(id)).is_some()) {
        let _ = app.emit_filter("ov-stratega", v, is_overlay_target);
    }
}

/// P8.4 · messaggio del team dal pit wall: compare nel «Box del pit wall» (se acceso)
/// C1: ultimo messaggio del pit wall e quanti ne sono arrivati (per SimHub)
static LAST_BOX: Mutex<(String, i64)> = Mutex::new((String::new(), 0));

pub fn push_box(app: &AppHandle, author: &str, text: &str) {
    {
        let mut b = LAST_BOX.lock().unwrap();
        b.0 = text.chars().take(300).collect();
        b.1 += 1;
    }
    let _ = app.emit_filter("ov-box", serde_json::json!({ "author": author, "text": text }), is_overlay_target);
}

/// Overlay accesi/spenti (per ricordarli per auto)
fn items_on(s: &Settings) -> BTreeMap<String, bool> {
    items().into_iter().map(|id| (id.to_string(), s.item(id).on)).collect()
}

/// F44 · impostazioni degli overlay per la copia di sicurezza
pub fn export_settings() -> serde_json::Value {
    serde_json::to_value(&STATE.lock().unwrap().settings).unwrap_or_default()
}

/// F44 · ripristino dalla copia di sicurezza
pub fn import_settings(app: &AppHandle, v: serde_json::Value) -> bool {
    let Ok(s) = serde_json::from_value::<Settings>(v) else { return false };
    STATE.lock().unwrap().settings = s.clone();
    save(app, &s);
    sync(app);
    true
}

/// Avvio: impostazioni dal disco, tasti rapidi e lettore
pub fn init(app: &AppHandle) {
    let s: Settings = settings_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    {
        let mut st = STATE.lock().unwrap();
        st.settings = s;
    }
    start_reader(app.clone());
    // con «Sempre» gli overlay compaiono subito, senza aspettare iRacing
    let app = app.clone();
    std::thread::spawn(move || sync(&app));
}

/// Tasti rapidi: Ctrl+Maiusc+O mostra/nasconde, Ctrl+Maiusc+M sposta/blocca
pub fn shortcuts() -> (tauri_plugin_global_shortcut::Shortcut, tauri_plugin_global_shortcut::Shortcut) {
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
    (
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyO),
        Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM),
    )
}

/// Impostazioni degli overlay: dalla 0.15 sono la scheda «Overlay» della finestra unica (P15)
pub fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("show-tab", "overlay");
    }
}

/// Chiusa la finestra delle impostazioni: se gli overlay erano in «sposta», si bloccano e si salvano le posizioni
pub fn on_settings_closed(app: &AppHandle) {
    if STATE.lock().unwrap().edit {
        set_edit(app, false);
    }
}

// ——— Comandi chiamati dalle finestre ———

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayState {
    settings: Settings,
    edit: bool,
    hidden: bool,
    kinds: Vec<serde_json::Value>,
    monitors: String,
    has_layout: bool,
    /// P8.5: indirizzo base delle grafiche per OBS (vuoto se il mini sito non è partito)
    obs_base: String,
    car: String,
    /// tipo della sessione in corso ("prova", "qualifica", "gara"; vuoto senza iRacing)
    session: String,
}

#[tauri::command]
pub fn overlay_state(app: AppHandle) -> OverlayState {
    let st = STATE.lock().unwrap();
    let key = monitor_key(&app);
    OverlayState {
        settings: st.settings.clone(),
        edit: st.edit,
        hidden: st.hidden,
        kinds: items().into_iter().map(|id| serde_json::json!({ "id": id, "name": KINDS.iter().find(|k| k.item == id).map(|k| k.name).unwrap_or(id) })).collect(),
        has_layout: st.settings.layouts.contains_key(&key),
        obs_base: match *OBS_PORT.lock().unwrap() {
            0 => String::new(),
            port => format!("http://localhost:{port}/obs/"),
        },
        monitors: key,
        car: CUR_CAR.lock().unwrap().clone(),
        session: { let s = STATE_SESSION.lock().unwrap().clone(); if s.is_empty() { String::new() } else { session_kind(&s).to_string() } },
    }
}

/// Impostazioni cambiate dalla finestra delle impostazioni (async: aprire finestre da un comando sincrono blocca Windows)
/// Impostazioni dal sito (bozza approvata il 29/11/2026): overlay accesi e loro scelte (non posizioni né grandezza)
pub fn shared_items() -> serde_json::Value {
    let st = STATE.lock().unwrap();
    let items: BTreeMap<&str, serde_json::Value> = items()
        .into_iter()
        .map(|id| {
            let it = st.settings.item(id);
            (id, serde_json::json!({ "on": it.on, "opts": it.opts }))
        })
        .collect();
    serde_json::json!({ "enabled": st.settings.enabled, "items": items })
}

/// Applica gli overlay arrivati dal sito: acceso/spento e scelte; posizione, grandezza e sfondo restano quelli del PC
pub fn apply_shared_items(app: &AppHandle, v: &serde_json::Value) {
    let s = {
        let mut st = STATE.lock().unwrap();
        if let Some(e) = v.get("enabled").and_then(|x| x.as_bool()) {
            st.settings.enabled = e;
        }
        if let Some(map) = v.get("items").and_then(|x| x.as_object()) {
            for (id, x) in map {
                if !items().contains(&id.as_str()) {
                    continue;
                }
                let mut it = st.settings.item(id);
                if let Some(on) = x.get("on").and_then(|o| o.as_bool()) {
                    it.on = on;
                }
                if let Some(o) = x.get("opts").filter(|o| o.is_object()) {
                    it.opts = o.clone();
                }
                st.settings.items.insert(id.clone(), it);
            }
        }
        st.settings.clone()
    };
    save(app, &s);
    sync(app);
}

/// B2 (8/12/2026): l'Avviso di chi arriva lo fa dire a Serena, se il pilota lo vuole
#[tauri::command]
pub fn overlay_say(text: String) {
    crate::say_text(&text);
}

#[tauri::command]
pub async fn overlay_save(app: AppHandle, enabled: bool, show: String, items: BTreeMap<String, Item>, stream: Option<bool>, light: Option<bool>, per_car: Option<bool>, director: Option<bool>, spotter: Option<bool>, night: Option<String>, per_session: Option<bool>, theme: Option<String>, nicks: Option<BTreeMap<String, String>>) {
    let s = {
        let mut st = STATE.lock().unwrap();
        st.settings.enabled = enabled;
        st.settings.show = show;
        st.settings.items = items;
        if let Some(v) = stream {
            st.settings.stream = v;
        }
        if let Some(v) = light {
            st.settings.light = v;
        }
        if let Some(v) = per_car {
            st.settings.per_car = v;
        }
        if let Some(v) = per_session {
            st.settings.per_session = v;
        }
        if let Some(v) = director {
            st.settings.director = v;
        }
        if let Some(v) = spotter {
            st.settings.spotter = v;
        }
        if let Some(v) = night {
            st.settings.night = v;
        }
        if let Some(v) = theme {
            st.settings.theme = v;
        }
        if let Some(v) = nicks {
            st.settings.nicks = v;
        }
        // F10 e layout per sessione: gli overlay accesi si ricordano per l'auto e/o il tipo di sessione in uso
        let car = CUR_CAR.lock().unwrap().clone();
        let session = STATE_SESSION.lock().unwrap().clone();
        if let Some(key) = layout_key(&st.settings, &car, &session) {
            let map = items_on(&st.settings);
            st.settings.cars.insert(key, map);
        }
        if !enabled {
            st.edit = false;
        }
        st.settings.clone()
    };
    save(&app, &s);
    crate::push_settings(&app);
    sync(&app);
}

/// Modalità «sposta»: grandezza di un overlay cambiata trascinando l'angolo (40–300 %)
#[tauri::command]
pub fn overlay_set_scale(app: AppHandle, id: String, scale: u16) {
    let scale = scale.clamp(40, 300);
    let s = {
        let mut st = STATE.lock().unwrap();
        let mut it = st.settings.item(&id);
        it.scale = scale;
        st.settings.items.insert(id.clone(), it);
        st.settings.clone()
    };
    save(&app, &s);
    // la scheda Overlay aggiorna il cursore «Grandezza»
    let _ = app.emit("ov-scale", serde_json::json!({ "id": id, "scale": scale }));
}

/// Coach in overlay: gas e freno del riferimento (per «Gas e freno»)
#[tauri::command]
pub fn overlay_coach_ref() -> Option<serde_json::Value> {
    crate::coach::ref_traces()
}

#[tauri::command]
pub async fn overlay_edit(app: AppHandle, on: bool) {
    set_edit(&app, on);
}

/// Riporta gli overlay alle posizioni di partenza (per questa combinazione di monitor)
#[tauri::command]
pub async fn overlay_reset(app: AppHandle) {
    let key = monitor_key(&app);
    let s = {
        let mut st = STATE.lock().unwrap();
        st.settings.layouts.remove(&key);
        st.settings.clone()
    };
    save(&app, &s);
    for k in KINDS.iter().filter(|k| k.edge == 0) {
        if let Some(w) = app.get_webview_window(&label(k.id)) {
            let (x, y) = position_for(&app, k, &s);
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
    }
}

#[tauri::command]
pub async fn overlay_open_settings(app: AppHandle) {
    open_settings(&app);
}

static MAP: Mutex<Option<crate::trackmap::TrackMap>> = Mutex::new(None);
static MAP_REV: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

fn bump_map() {
    MAP_REV.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Disegni ufficiali di iRacing: si scaricano la prima volta e poi si controlla (con l'ETag) se sono cambiati.
/// Se la pista non si trova, resta la riserva: il disegno dal primo giro pulito.
/// F41 · disegni delle piste del calendario scaricati in anticipo: (TrackID, nome interno, configurazione)
pub fn prefetch_maps(list: Vec<(String, String, String)>) {
    let Some(dir) = MAP_DIR.lock().unwrap().clone() else { return };
    for (id, name, config) in list {
        let key = format!("{id}-{config}");
        if crate::trackmap::load(&dir, &key).and_then(|m| m.svg).is_some() {
            continue; // già scaricato
        }
        if let Some(base) = crate::trackmap::iracing_base(&id, &name) {
            fetch_iracing_map(dir.clone(), key, base);
        }
    }
}

fn fetch_iracing_map(dir: std::path::PathBuf, key: String, base: String) {
    tauri::async_runtime::spawn(async move {
        let saved_map = crate::trackmap::load(&dir, &key);
        let lap = saved_map.as_ref().map(|m| m.lap.clone()).unwrap_or_default();
        let saved = saved_map.and_then(|m| m.svg).filter(|s| s.base == base);
        let mut req = crate::http().get(format!("{base}active.svg"));
        if let Some(tag) = saved.as_ref().and_then(|s| s.etag.clone()) {
            req = req.header("If-None-Match", tag);
        }
        let Ok(r) = req.send().await else { return };
        if r.status() == reqwest::StatusCode::NOT_MODIFIED || !r.status().is_success() {
            return; // uguale a quello salvato, oppure pista non trovata
        }
        let etag = r.headers().get("etag").and_then(|v| v.to_str().ok()).map(String::from);
        let Ok(active) = r.text().await else { return };
        if !active.contains("<svg") {
            return;
        }
        let finish = match crate::http().get(format!("{base}start-finish.svg")).send().await {
            Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
            _ => String::new(),
        };
        // il verso già capito resta valido se il disegno è della stessa pista
        let (reversed, dir_v) = saved.map(|s| (s.reversed, s.dir_v)).unwrap_or((None, 0));
        let m = crate::trackmap::TrackMap {
            key: key.clone(),
            points: vec![],
            svg: Some(crate::trackmap::SvgMap { base, active, finish, etag, reversed, dir_v }),
            lap,
        };
        crate::trackmap::save(&dir, &m);
        if STATE_TRACK.lock().unwrap().as_str() == key {
            *MAP.lock().unwrap() = Some(m);
            bump_map();
        }
    });
}
static MAP_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// M2 (4/12/2026) · il giro di taratura va sul sito: i compagni hanno la mappa tarata (e il verso giusto) senza girare
fn share_lap(app: &AppHandle, key: &str, points: Vec<[f32; 2]>) {
    let Some(token) = crate::load_config(app).token else { return };
    let Some(id) = key.split('-').next().and_then(|x| x.parse::<i64>().ok()) else { return };
    tauri::async_runtime::spawn(async move {
        let body = serde_json::json!({ "iracingTrackId": id, "points": points });
        let _ = crate::http().post(format!("{}/api/pitwall/track-map", crate::SITE)).bearer_auth(token).json(&body).timeout(Duration::from_secs(30)).send().await;
    });
}

/// M2 · giro di taratura dal sito, se sul PC c'è il disegno di iRacing ma non ancora il giro
fn fetch_team_lap(app: &AppHandle, dir: std::path::PathBuf, key: String) {
    let Some(token) = crate::load_config(app).token else { return };
    let Some(id) = key.split('-').next().and_then(|x| x.parse::<i64>().ok()) else { return };
    tauri::async_runtime::spawn(async move {
        // il disegno di iRacing può arrivare qualche secondo dopo
        for _ in 0..6 {
            tokio_sleep(5).await;
            let has_svg = MAP.lock().unwrap().as_ref().is_some_and(|m| m.key == key && m.svg.is_some());
            if has_svg {
                break;
            }
        }
        if MAP.lock().unwrap().as_ref().map_or(true, |m| m.key != key || m.svg.is_none() || !m.lap.is_empty()) {
            return;
        }
        let Ok(r) = crate::http().get(format!("{}/api/pitwall/track-map?id={id}", crate::SITE)).bearer_auth(token).timeout(Duration::from_secs(30)).send().await else { return };
        let Ok(v) = r.json::<serde_json::Value>().await else { return };
        let Some(points) = v["points"].as_array().map(|a| a.iter().filter_map(|p| Some([p[0].as_f64()? as f32, p[1].as_f64()? as f32])).collect::<Vec<_>>()) else { return };
        if points.len() < 100 {
            return;
        }
        let mut cur = MAP.lock().unwrap();
        if let Some(m) = cur.as_mut().filter(|m| m.key == key && m.svg.is_some() && m.lap.is_empty()) {
            m.lap = points;
            crate::trackmap::save(&dir, m);
            drop(cur);
            bump_map();
        }
    });
}

async fn tokio_sleep(secs: u64) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(Duration::from_secs(secs))).await;
}

/// P8.6 · la pagina della Mappa ha capito il verso di percorrenza del disegno di iRacing: si salva per quella pista
#[tauri::command]
pub fn overlay_map_dir(reversed: bool) {
    let mut cur = MAP.lock().unwrap();
    if let Some(m) = cur.as_mut() {
        if let Some(svg) = m.svg.as_mut() {
            svg.reversed = Some(reversed);
            svg.dir_v = 2;
            if let Some(dir) = MAP_DIR.lock().unwrap().as_ref() {
                crate::trackmap::save(dir, m);
            }
        }
    }
}
static STATE_TRACK: Mutex<String> = Mutex::new(String::new());

/// P8.6 · mappa della pista attuale (None finché non è disegnata)
#[tauri::command]
pub fn overlay_map() -> Option<crate::trackmap::TrackMap> {
    MAP.lock().unwrap().clone()
}

/// P8.3 · elenco dei piloti della sessione (la pagina lo richiede quando cambia la versione)
#[tauri::command]
pub fn overlay_drivers() -> Drivers {
    drivers_tagged()
}

/// La pagina di un overlay chiede chi è e come deve apparire
#[tauri::command]
pub fn overlay_hello(window: WebviewWindow) -> serde_json::Value {
    let st = STATE.lock().unwrap();
    let win = window.label().trim_start_matches("ov-").to_string();
    let k = KINDS.iter().find(|k| k.id == win);
    serde_json::json!({
        "id": k.map(|k| k.item).unwrap_or(&win), "name": k.map(|k| k.name).unwrap_or(""), "side": k.map(|k| k.edge).unwrap_or(0),
        "config": config_payload(&st.settings, st.edit),
    })
}

#[cfg(test)]
mod tests_regia {
    use super::*;
    #[test]
    fn regia() {
        // 1–2 a 3 s, 3–4 a 0,8 s, 5–6 (team) a 1,2 s → si sceglie il team: 1,2 − 0,7 < 0,8
        let cars = vec![(0, 1, 0.0, false, false), (1, 2, 3.0, false, false), (2, 3, 10.0, false, false), (3, 4, 10.8, false, false), (4, 5, 20.0, false, true), (5, 6, 21.2, false, false)];
        assert_eq!(director_pick(&cars), Some(5));
        assert_eq!(director_pick(&cars[..4]), Some(3));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn giro_sporco_cronometrato() {
        let mut c = LapClock::default();
        // passaggio sul traguardo a t=10,05 (tra 0,95 e 0,05 in 0,1 s), giro di 90 s con un'uscita, iRacing non dà il tempo
        assert!(c.step(10.0, 0.95, 3, -1.0).is_none());
        assert!(c.step(10.1, 0.05, 3, -1.0).is_none());
        c.step(50.0, 0.45, 0, -1.0);
        c.step(100.0, 0.95, 3, -1.0);
        assert!(c.step(100.1, 0.05, 3, -1.0).is_none()); // iRacing ha ancora tempo per darlo
        let (t, dirty) = c.step(103.0, 0.08, 3, -1.0).expect("giro cronometrato");
        assert!((t - 90.0).abs() < 0.01 && dirty, "{t}");
        // giro dopo, pulito: iRacing dà il tempo e si usa il suo
        c.step(190.0, 0.95, 3, -1.0);
        c.step(190.1, 0.05, 3, -1.0);
        assert!(c.step(191.0, 0.06, 3, 89.9).is_none());
    }

    #[test]
    fn risultati_della_sessione() {
        let y = "SessionInfo:
 Sessions:
 - SessionNum: 0
   SessionType: Practice
   ResultsPositions:
   - Position: 1
     ClassPosition: 0
     CarIdx: 7
     FastestTime: 90.5
     LastTime: 91.2
   - Position: 2
     ClassPosition: 1
     CarIdx: 3
     FastestTime: -1.0000
     LastTime: 92.0
 - SessionNum: 1
   SessionType: Race
   ResultsPositions:
   - Position: 1
     CarIdx: 9
     FastestTime: 88.0
     LastTime: 88.0
WeekendInfo:
 TrackName: x
";
        let r = parse_results(y, 0);
        assert_eq!(r.len(), 2);
        assert_eq!(r[&7], (90.5, 91.2, 1));
        assert_eq!(r[&3], (0.0, 92.0, 2));
        let r = parse_results(y, 1);
        assert_eq!(r.len(), 1);
        assert_eq!(r[&9].0, 88.0);
        assert!(parse_results(y, 5).is_empty());
    }

    #[test]
    fn settori() {
        let y = "WeekendInfo:\n TrackName: x\nSplitTimeInfo:\n Sectors:\n - SectorNum: 0\n   SectorStartPct: 0.000000\n - SectorNum: 1\n   SectorStartPct: 0.345000\n - SectorNum: 2\n   SectorStartPct: 0.700000\nCarSetup:\n Foo: 1\n";
        assert_eq!(sectors(y), vec![0.0, 0.345, 0.7]);
        assert!(sectors("DriverInfo:\n").is_empty());
    }
    #[test]
    fn piloti() {
        let y = "DriverInfo:\n DriverCarIdx: 1\n Drivers:\n - CarIdx: 0\n   UserName: Pace Car\n   CarIsPaceCar: 1\n - CarIdx: 1\n   UserName: Gianluca Giampuzzo\n   UserID: 123\n   CarNumber: \"28\"\n   CarClassID: 4\n   CarClassShortName: F4\n   CarClassColor: 0xffda59\n   LicString: C 2.31\n   IRating: 1612\n   CarIsPaceCar: 0\n   IsSpectator: 0\nSplitTimeInfo:\n Sectors:\n - SectorNum: 0\nQualifyResultsInfo:\n Results:\n - Position: 0\n   ClassPosition: 0\n   CarIdx: 1\n   FastestTime: 90.1\n";
        set_team(vec![123]);
        let d = parse_drivers(y, 7);
        assert_eq!(d.list.len(), 1);
        let g = &d.list[0];
        assert_eq!((g.name.as_str(), g.number.as_str(), g.class_color.as_str(), g.lic.as_str(), g.sr.as_str(), g.irating, g.rare), ("G. Giampuzzo", "28", "#ffda59", "C", "2.3", 1612, true));
        assert_eq!(d.start.get(&1), Some(&(1, 1)));
    }
}

fn theme_rare() -> String {
    "rare".into()
}

#[cfg(test)]
mod classi_lega {
    use super::*;

    #[test]
    fn classi_per_numero_solo_in_lega() {
        set_league(vec![
            LeagueClass { name: "PRO".into(), from: 1, to: 29, color: "#9600ff".into() },
            LeagueClass { name: "AM".into(), from: 30, to: 59, color: "#3ddc84".into() },
        ]);
        let mk = |n: &str| Driver { number: n.into(), class_id: 4, class_name: "F4".into(), ..Default::default() };
        let mut list = vec![mk("7"), mk("041"), mk("88")];
        assert!(apply_league("WeekendInfo:\n LeagueID: 1234\n", &mut list));
        assert_eq!((list[0].class_name.as_str(), list[0].class_id), ("PRO", 9000));
        assert_eq!((list[1].class_name.as_str(), list[1].class_color.as_str()), ("AM", "#3ddc84"));
        assert_eq!(list[2].class_name, "F4");
        let mut off = vec![mk("7")];
        assert!(!apply_league("WeekendInfo:\n LeagueID: 0\n", &mut off));
        assert_eq!(off[0].class_name, "F4");
        set_league(vec![]);
    }
}

#[cfg(test)]
mod valori_simhub {
    use super::*;

    #[test]
    fn nomi_validi_e_sempre_presenti() {
        let v = simhub_values(&Fast::default(), &Slow::default(), &[]);
        assert!(v.len() >= 30 && v.len() <= 256);
        for k in v.keys() {
            assert!(crate::simhub::valid_name(k), "nome non valido: {k}");
        }
        assert_eq!(v["Coach.BrakeNow"], serde_json::json!(false));
        assert!(v["Race.GapAhead"].is_null());
    }

    #[test]
    fn curva_dal_punto_del_giro() {
        let z = [(0.1, 0.2), (0.5, 0.6)];
        assert_eq!(corner_at(&z, 0.15), 1);
        assert_eq!(corner_at(&z, 0.3), 2);
        assert_eq!(corner_at(&z, 0.9), 1);
        assert_eq!(corner_at(&[], 0.5), 0);
    }
}

#[cfg(test)]
mod prova_simhub {
    use super::*;

    /// Prova con SimHub aperto su questo PC: `cargo test --lib prova_simhub -- --ignored`
    #[test]
    #[ignore]
    fn manda_a_simhub_aperto() {
        crate::simhub::ON.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut v = simhub_values(&Fast::default(), &Slow::default(), &[]);
        v.insert("Coach.Delta".into(), serde_json::json!(-0.42));
        v.insert("Race.AheadName".into(), serde_json::json!("M. Rossi"));
        v.insert("Fuel.Liters".into(), serde_json::json!(41.5));
        crate::simhub::said("Prova dal Rare Pit Wall");
        v.insert("Serena.Text".into(), serde_json::json!("Prova dal Rare Pit Wall"));
        crate::simhub::push(v.clone());
        std::thread::sleep(Duration::from_secs(2));
        v.insert("Coach.Delta".into(), serde_json::json!(-0.31));
        crate::simhub::push(v);
        std::thread::sleep(Duration::from_secs(2));
        let s = crate::simhub::status();
        println!("stato: {s}");
        assert_eq!(s, "Collegato a SimHub");
        std::thread::sleep(Duration::from_secs(20));
    }
}

#[cfg(test)]
mod gara_vera {
    use super::*;

    /// Silverstone, 23/12/2026: Gianluca primo in pista, il secondo con il giro più veloce. Vale la pista.
    #[test]
    fn in_gara_conta_la_pista_non_il_giro_migliore() {
        let y = "SessionInfo:\n CurrentSessionNum: 2\n Sessions:\n - SessionNum: 0\n   SessionType: Practice\n - SessionNum: 2\n   SessionType: Race\nDriverInfo:\n DriverCarIdx: 0\n";
        let slow = Slow { session: irsdk::session_value(y, 2, "SessionType").unwrap_or_default(), session_state: 4, me: 0, ..Default::default() };
        let mut cars = vec![
            Car { i: 4, pos: 1, cpos: 1, prog: 7.40, best: 61.734, ..Default::default() },
            Car { i: 0, pos: 2, cpos: 2, prog: 7.45, best: 62.220, ..Default::default() },
        ];
        live_order(&mut cars, &crate::timing::Timing::default(), &slow);
        assert_eq!((cars[1].pos, cars[0].pos), (1, 2));
        assert_eq!(slow.session, "Race");
    }

    /// 25/12/2026: l'ingegnere riceve posizione, vicini e distacchi della Classifica, non quelli ufficiali
    #[test]
    fn ingegnere_come_la_classifica() {
        let mut tm = crate::timing::Timing::default();
        // tre auto a 60 secondi al giro; iRacing dà ancora l'ordine di prima (4, 0, 9), in pista è 0, 4, 9
        let prog = |i: usize, t: f64| t / 60.0 + match i { 0 => 0.05, 4 => 0.03, _ => 0.0 };
        for k in 60..1200 {
            let t = k as f64 * 0.1;
            for i in [0usize, 4, 9] {
                let p = prog(i, t);
                tm.step(t, &crate::timing::Sample { i, lap: p.floor() as i32, pct: p.fract() as f32, surf: 3, pit: false });
            }
        }
        let mut cars: Vec<Car> = [(4, 1), (0, 2), (9, 3)].iter().map(|&(i, pos)| Car { i, pos, cpos: pos, prog: tm.progress(i).unwrap(), ..Default::default() }).collect();
        live_order(&mut cars, &tm, &Slow { session: "Race".into(), session_state: 4, me: 4, ..Default::default() });
        let l = muretto::Live::from_cars(&cars, 4, |a, b| tm.gap(a, b));
        assert_eq!((l.pos(0), l.pos(4), l.pos(9)), (1, 2, 3));
        let (a, b) = (l.at(1).unwrap(), l.at(3).unwrap());
        assert_eq!((a.0, b.0), (0, 9));
        // 0,02 di giro = 1,2 s davanti; 0,03 = 1,8 s dietro
        assert!((a.1.gap.unwrap() - 1.2).abs() < 0.06, "{:?}", a);
        assert!((b.1.gap.unwrap() + 1.8).abs() < 0.06, "{:?}", b);
        assert!(muretto::Live::default().at(0).is_none());
    }
}

#[cfg(test)]
mod registro_gara {
    use super::*;

    #[test]
    fn una_riga_ogni_5_secondi_e_una_gara_per_file() {
        let dir = std::env::temp_dir().join(format!("rpw-registro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cars = vec![Car { i: 3, pos: 1, cpos: 1, prog: 2.5, ..Default::default() }, Car { i: 7, pos: 2, cpos: 2, prog: 2.4, ..Default::default() }];
        let ir = vec![(2, 2), (1, 1)];
        let mut log = RaceLog::default();
        for k in 0..25 {
            log.step(&dir, 2, 100.0 + k as f64 * 0.5, 3, 4, &cars, &ir);
        }
        let text = std::fs::read_to_string(dir.join("registro-gara.jsonl")).unwrap();
        // intestazione + letture a 100, 105, 110
        assert_eq!(text.lines().count(), 4, "{text}");
        let row: serde_json::Value = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
        assert_eq!(row["auto"][0], serde_json::json!([3, 1, 1, 2, 2, 0, 0, 0.0, 2.5, 0, false]));
        // nuova gara: il registro di prima si mette da parte
        log.step(&dir, 3, 10.0, 3, 4, &cars, &ir);
        assert!(dir.join("registro-gara-precedente.jsonl").exists());
        assert_eq!(std::fs::read_to_string(dir.join("registro-gara.jsonl")).unwrap().lines().count(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
