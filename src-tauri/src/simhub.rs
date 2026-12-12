//! C1 · Collegamento con SimHub (12/12/2026, scelta di Gianluca: «Installo SimHub», tutti e quattro i gruppi di dati).
//! SimHub dalla 9.13.9 accetta dati da un programma sullo stesso PC senza plugin («External properties»): si apre la
//! pipe `\\.\pipe\SimHub.ExternalProperties` e si scrive un messaggio JSON per riga,
//! `{ "app": "RarePitWall", "values": { "Coach.Delta": -0.12, ... } }`. In SimHub i valori diventano
//! `External.RarePitWall.Coach.Delta` e si usano nei cruscotti, sui volanti con schermo e nelle luci.
//! Il tipo di ogni valore lo fissa il primo valore non nullo (numero, vero/falso o testo) e non può cambiare.

use serde_json::{Map, Value};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};
use std::time::Duration;

const PIPE: &str = r"\\.\pipe\SimHub.ExternalProperties";
pub const APP_NAME: &str = "RarePitWall";

/// acceso nelle impostazioni (scheda Collegamento)
pub static ON: AtomicBool = AtomicBool::new(false);
/// SimHub collegato in questo momento (per la scritta nella scheda Collegamento)
pub static LINKED: AtomicBool = AtomicBool::new(false);
/// ultimo motivo per cui SimHub ha rifiutato un messaggio (di solito un nome non valido: non dovrebbe succedere)
static ERROR: Mutex<String> = Mutex::new(String::new());
/// valori da mandare, preparati dal lettore degli overlay 10 volte al secondo
static PENDING: Mutex<Option<Map<String, Value>>> = Mutex::new(None);
/// ultima frase di Serena e quante ne ha dette (il numero cambia anche se la frase è uguale)
static SAID: Mutex<(String, i64)> = Mutex::new((String::new(), 0));
static START: Once = Once::new();

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Frase detta da Serena: compare anche in SimHub
pub fn said(text: &str) {
    let mut s = SAID.lock().unwrap();
    s.0 = text.chars().take(300).collect();
    s.1 += 1;
}

pub fn serena() -> (String, i64) {
    SAID.lock().unwrap().clone()
}

/// Valori nuovi da mandare (si manda solo quello che è cambiato)
pub fn push(values: Map<String, Value>) {
    START.call_once(|| {
        std::thread::spawn(sender);
    });
    *PENDING.lock().unwrap() = Some(values);
}

/// Scritta per la scheda Collegamento
pub fn status() -> String {
    if !on() {
        return "Spento".into();
    }
    let err = ERROR.lock().unwrap().clone();
    if !err.is_empty() {
        return format!("SimHub ha rifiutato i dati: {err}");
    }
    if LINKED.load(Ordering::Relaxed) {
        "Collegato a SimHub".into()
    } else {
        "In attesa di SimHub (serve la versione 9.13.9 o più nuova, aperta su questo PC)".into()
    }
}

fn sender() {
    let mut pipe: Option<std::fs::File> = None;
    let mut sent: Map<String, Value> = Map::new();
    loop {
        if !on() {
            // spento: chiudendo la pipe SimHub rimette i valori a vuoto e «Connected» a falso
            pipe = None;
            sent.clear();
            LINKED.store(false, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        if pipe.is_none() {
            match std::fs::OpenOptions::new().read(true).write(true).open(PIPE) {
                Ok(f) => {
                    pipe = Some(f);
                    sent.clear(); // dopo un collegamento nuovo si manda tutto
                    LINKED.store(true, Ordering::Relaxed);
                    ERROR.lock().unwrap().clear();
                }
                Err(_) => {
                    LINKED.store(false, Ordering::Relaxed);
                    std::thread::sleep(Duration::from_secs(3));
                    continue;
                }
            }
        }
        let Some(values) = PENDING.lock().unwrap().take() else {
            std::thread::sleep(Duration::from_millis(50));
            continue;
        };
        let changed: Map<String, Value> = values.into_iter().filter(|(k, v)| sent.get(k) != Some(v)).collect();
        if changed.is_empty() {
            continue;
        }
        let line = message(&changed);
        let ok = pipe.as_mut().map(|p| p.write_all(line.as_bytes()).and_then(|_| p.flush()).is_ok()).unwrap_or(false);
        if ok {
            sent.extend(changed);
        } else {
            // SimHub chiuso, oppure ha rifiutato un messaggio: scrive il motivo e chiude la pipe
            if let Some(mut p) = pipe.take() {
                let mut buf = String::new();
                let _ = std::io::Read::read_to_string(&mut p, &mut buf);
                if let Some(e) = serde_json::from_str::<Value>(buf.trim()).ok().and_then(|v| v["error"].as_str().map(String::from)) {
                    *ERROR.lock().unwrap() = e;
                }
            }
            LINKED.store(false, Ordering::Relaxed);
            sent.clear();
            std::thread::sleep(Duration::from_secs(3));
        }
    }
}

/// Un messaggio per SimHub, su una riga
pub fn message(values: &Map<String, Value>) -> String {
    let mut s = serde_json::json!({ "app": APP_NAME, "values": values }).to_string();
    s.push('\n');
    s
}

/// Numero arrotondato (meno messaggi quando cambia poco), null se manca
pub fn num(v: Option<f64>, decimals: i32) -> Value {
    match v.filter(|x| x.is_finite()) {
        Some(x) => {
            let m = 10f64.powi(decimals);
            serde_json::json!((x * m).round() / m)
        }
        None => Value::Null,
    }
}

#[cfg(test)]
/// Nome valido per SimHub: parti separate da punti, ognuna inizia con una lettera e ha solo lettere, cifre o `_`
pub fn valid_name(name: &str) -> bool {
    name.len() <= 128
        && name.split('.').all(|p| {
            let mut c = p.chars();
            matches!(c.next(), Some(x) if x.is_ascii_alphabetic()) && c.all(|x| x.is_ascii_alphanumeric() || x == '_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messaggio_e_nomi() {
        let mut m = Map::new();
        m.insert("Coach.Delta".into(), num(Some(-0.1234), 2));
        m.insert("Race.GapAhead".into(), num(None, 1));
        assert_eq!(message(&m), "{\"app\":\"RarePitWall\",\"values\":{\"Coach.Delta\":-0.12,\"Race.GapAhead\":null}}\n");
        assert!(valid_name("Coach.BrakeNow") && valid_name("Fuel.ToAdd"));
        assert!(!valid_name("Coach.1st") && !valid_name("Gara.Distacco davanti") && !valid_name("Coach..X"));
    }
}

/// Stato del collegamento per la scheda Collegamento
#[tauri::command]
pub fn simhub_status() -> String {
    status()
}

// ——— Cruscotti pronti (12/12/2026, scelta di Gianluca: «Pulsante in Rare Pit Wall») ———
// I 6 cruscotti fatti da simhub/genera.mjs viaggiano dentro il programma: il pulsante li copia nella cartella
// DashTemplates di SimHub (la cartella la dice SimHub nel registro) e installa il carattere Good Timing
// solo per l'utente, senza permessi da amministratore.

const DASHES: [(&str, &[u8], &[u8]); 6] = [
    ("Rare Pit Wall - Rare GT", include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Rare GT/Rare Pit Wall - Rare GT.djson"), include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Rare GT/Rare Pit Wall - Rare GT.djson.metadata")),
    ("Rare Pit Wall - Rare Formula", include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Rare Formula/Rare Pit Wall - Rare Formula.djson"), include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Rare Formula/Rare Pit Wall - Rare Formula.djson.metadata")),
    ("Rare Pit Wall - Realistic GT", include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Realistic GT/Rare Pit Wall - Realistic GT.djson"), include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Realistic GT/Rare Pit Wall - Realistic GT.djson.metadata")),
    ("Rare Pit Wall - Realistic Formula", include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Realistic Formula/Rare Pit Wall - Realistic Formula.djson"), include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Realistic Formula/Rare Pit Wall - Realistic Formula.djson.metadata")),
    ("Rare Pit Wall - Simple GT", include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Simple GT/Rare Pit Wall - Simple GT.djson"), include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Simple GT/Rare Pit Wall - Simple GT.djson.metadata")),
    ("Rare Pit Wall - Simple Formula", include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Simple Formula/Rare Pit Wall - Simple Formula.djson"), include_bytes!("../../simhub/cruscotti/Rare Pit Wall - Simple Formula/Rare Pit Wall - Simple Formula.djson.metadata")),
];
const FONT: &[u8] = include_bytes!("../../simhub/good-timing-bd.otf");
const FONT_FILE: &str = "good-timing-bd.otf";

/// comando `reg` senza finestra nera
fn reg(args: &[&str]) -> Option<String> {
    let mut cmd = std::process::Command::new("reg");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// valore di testo da una riga di `reg query` («    Nome    REG_SZ    valore»)
fn reg_value(out: &str, name: &str) -> Option<String> {
    out.lines().find_map(|l| {
        let l = l.trim();
        let rest = l.strip_prefix(name)?.trim_start();
        let rest = rest.strip_prefix("REG_SZ").or_else(|| rest.strip_prefix("REG_EXPAND_SZ"))?;
        Some(rest.trim().to_string()).filter(|v| !v.is_empty())
    })
}

/// cartella di SimHub: quella scritta nel registro, se no i posti soliti
fn simhub_dir() -> Option<std::path::PathBuf> {
    let mut places = Vec::new();
    if let Some(v) = reg(&["query", r"HKCU\Software\SimHub", "/v", "InstallDirectory"]).and_then(|o| reg_value(&o, "InstallDirectory")) {
        places.push(std::path::PathBuf::from(v));
    }
    places.push(r"C:\Program Files (x86)\SimHub".into());
    places.push(r"C:\Program Files\SimHub".into());
    places.into_iter().find(|p| p.join("SimHubWPF.exe").exists() || p.join("DashTemplates").is_dir())
}

/// c'è già un file di Good Timing in questa cartella dei caratteri?
fn has_good_timing(dir: &std::path::Path) -> bool {
    std::fs::read_dir(dir).map(|it| it.flatten().any(|f| {
        let n = f.file_name().to_string_lossy().to_lowercase().replace([' ', '-', '_'], "");
        n.contains("goodtiming")
    })).unwrap_or(false)
}

/// carattere Good Timing per l'utente (come «Installa» del menu di Windows, senza amministratore)
fn install_font() -> Result<(), String> {
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "cartella dell'utente non trovata".to_string())?;
    let dir = std::path::Path::new(&local).join(r"Microsoft\Windows\Fonts");
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    if has_good_timing(&dir) || has_good_timing(&std::path::Path::new(&windir).join("Fonts")) {
        return Ok(()); // già installato
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(FONT_FILE);
    if !path.exists() {
        std::fs::write(&path, FONT).map_err(|e| e.to_string())?;
    }
    let p = path.to_string_lossy().into_owned();
    reg(&["add", r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts", "/v", "Good Timing Bold (OpenType)", "/t", "REG_SZ", "/d", &p, "/f"])
        .ok_or_else(|| "registro dei caratteri non scrivibile".to_string())?;
    Ok(())
}

/// scrive un cruscotto nella cartella DashTemplates di SimHub
fn write_dash(templates: &std::path::Path, name: &str, djson: &[u8], meta: &[u8]) -> Result<(), String> {
    let d = templates.join(name);
    std::fs::create_dir_all(&d)
        .and_then(|_| std::fs::write(d.join(format!("{name}.djson")), djson))
        .and_then(|_| std::fs::write(d.join(format!("{name}.djson.metadata")), meta))
        .map_err(|e| format!("Non riesco a scrivere nella cartella di SimHub ({}): {e}", templates.display()))
}

/// cartella dei cruscotti di SimHub
fn templates() -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let dir = simhub_dir().ok_or_else(|| "SimHub non trovato su questo PC: installalo da simhubdash.com e riprova.".to_string())?;
    Ok((dir.join("DashTemplates"), dir))
}

/// carattere Good Timing tra quelli dei cruscotti e per l'utente; torna la frase da aggiungere
fn font_setup(dir: &std::path::Path) -> String {
    let fonts = dir.join("DashFonts");
    if fonts.is_dir() {
        let _ = std::fs::write(fonts.join(FONT_FILE), FONT);
    }
    match install_font() {
        Ok(()) => " Se SimHub era aperto, chiudilo e riaprilo (per il carattere Good Timing).".into(),
        Err(e) => format!(" Il carattere Good Timing non si è installato ({e}): installalo a mano."),
    }
}

/// Copia i 6 cruscotti del team in SimHub e installa il carattere. Torna la frase da mostrare.
#[tauri::command]
pub fn simhub_install_dashboards() -> Result<String, String> {
    let (templates, dir) = templates()?;
    for (name, djson, meta) in DASHES {
        write_dash(&templates, name, djson, meta)?;
    }
    Ok(format!("Fatto: 6 cruscotti «Rare Pit Wall» in SimHub ({}).{}", templates.display(), font_setup(&dir)))
}

/// Scheda Cruscotto, «Esporta su SimHub» (12/12/2026): salva i cruscotti fatti dalle scelte del pilota.
/// Solo nomi «Rare Pit Wall - Il mio cruscotto …», così non tocca mai quelli del team né altri.
#[tauri::command]
pub fn simhub_save_dashboards(dashes: Vec<(String, String, String)>) -> Result<String, String> {
    let (templates, dir) = templates()?;
    let mut names = vec![];
    for (name, djson, meta) in &dashes {
        let ok = name.starts_with("Rare Pit Wall - Il mio cruscotto ") && !name.contains(['/', '\\', ':', '.']) && name.len() < 80;
        if !ok {
            return Err(format!("Nome non valido: {name}"));
        }
        serde_json::from_str::<Value>(djson).map_err(|_| "Cruscotto non valido".to_string())?;
        write_dash(&templates, name, djson.as_bytes(), meta.as_bytes())?;
        names.push(format!("«{name}»"));
    }
    Ok(format!("Fatto: {} in SimHub (Dash Studio).{}", names.join(" e "), font_setup(&dir)))
}

#[cfg(test)]
mod cruscotti {
    use super::*;

    /// prova vera sul PC: `cargo test --lib installa_su_questo_pc -- --ignored`
    #[test]
    #[ignore]
    fn installa_su_questo_pc() {
        println!("{}", simhub_install_dashboards().unwrap());
    }

    #[test]
    fn esporta_solo_i_propri_nomi() {
        // nomi non permessi: rifiutati prima di toccare SimHub
        for bad in ["Rare Pit Wall - Rare GT", "Rare Pit Wall - Il mio cruscotto ..\\x", "Altro"] {
            let r = simhub_save_dashboards(vec![(bad.into(), "{}".into(), "{}".into())]);
            assert!(r.is_err() && (r.as_ref().unwrap_err().starts_with("Nome non valido") || r.as_ref().unwrap_err().contains("SimHub")), "{bad}");
        }
    }

    #[test]
    fn valore_dal_registro() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\SimHub\r\n    InstallDirectory    REG_SZ    D:\\Programmi\\SimHub\r\n\r\n";
        assert_eq!(reg_value(out, "InstallDirectory").as_deref(), Some("D:\\Programmi\\SimHub"));
        assert_eq!(reg_value(out, "HttpPort"), None);
    }

    #[test]
    fn cruscotti_dentro_il_programma() {
        for (name, djson, meta) in DASHES {
            let d: serde_json::Value = serde_json::from_slice(djson).unwrap();
            assert_eq!(d["BaseWidth"], 1280, "{name}");
            assert!(serde_json::from_slice::<serde_json::Value>(meta).is_ok(), "{name}");
        }
        assert!(FONT.len() > 10_000);
    }
}
