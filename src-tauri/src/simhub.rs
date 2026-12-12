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
