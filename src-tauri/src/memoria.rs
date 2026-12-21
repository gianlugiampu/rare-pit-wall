//! I8 (21/12/2026) · memoria della pista: le tue gare passate qui (dal sito) e le curve dove esci più spesso
//! (salvate sul PC in uscite.json, per pista).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
/// (pista iRacing, gare passate dalla più recente)
pub static PAST: Mutex<Option<(String, Vec<Past>)>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    /// «12 ottobre»
    pub date: String,
    pub pos: Option<i32>,
    /// giro migliore in gara (secondi)
    pub best: f32,
}

pub fn init(dir: PathBuf) {
    *DIR.lock().unwrap() = Some(dir);
}

/// Pista della sessione in corso (numero iRacing), dalla chiave «pista-auto» del coach
pub fn track_now() -> String {
    crate::coach::CUR.lock().unwrap().split('-').next().unwrap_or("").to_string()
}

fn file() -> Option<PathBuf> {
    DIR.lock().unwrap().as_ref().map(|d| d.join("uscite.json"))
}

fn load() -> BTreeMap<String, BTreeMap<String, u32>> {
    file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Un'uscita di pista alla curva n
pub fn add_off(track: &str, curve: usize) {
    if track.is_empty() || track == "0" {
        return;
    }
    let mut all = load();
    *all.entry(track.to_string()).or_default().entry(curve.to_string()).or_insert(0) += 1;
    if let (Some(f), Ok(s)) = (file(), serde_json::to_string(&all)) {
        let _ = std::fs::write(f, s);
    }
}

/// Curva dove esci più spesso su questa pista (almeno 3 volte)
pub fn top_off(track: &str) -> Option<(usize, u32)> {
    load().get(track)?.iter().filter_map(|(k, n)| Some((k.parse().ok()?, *n))).filter(|(_, n)| *n >= 3).max_by_key(|(_, n)| *n)
}

/// Le gare passate su questa pista (se sono quelle della pista in corso)
pub fn past(track: &str) -> Vec<Past> {
    match PAST.lock().unwrap().as_ref() {
        Some((t, v)) if t == track => v.clone(),
        _ => vec![],
    }
}

/// «L'ultima volta qui, il 12 ottobre: P5, giro migliore 1 minuto 46 e 2»
pub fn last_race_text(p: &[Past]) -> Option<String> {
    let l = p.first()?;
    let pos = l.pos.map(|x| format!("P{x}, ")).unwrap_or_default();
    Some(format!("l'ultima volta qui, il {}: {pos}giro migliore {}", l.date, crate::engineer::say_time_pub(l.best)))
}

/// Confronto del tuo passo di oggi con il tuo giro migliore in gara qui
pub fn compare_text(p: &[Past], best_today: f32) -> Option<String> {
    let old = p.iter().map(|x| x.best).filter(|b| *b > 0.0).fold(f32::MAX, f32::min);
    if old == f32::MAX || best_today <= 0.0 {
        return None;
    }
    let d = best_today - old;
    let g = crate::engineer::say_gap_pub(d.abs().max(0.1));
    Some(if d.abs() < 0.1 {
        "Sei sul tuo passo migliore in gara su questa pista".to_string()
    } else if d < 0.0 {
        format!("Sei {g} più veloce del tuo miglior giro in gara qui")
    } else {
        format!("Sei {g} più lento del tuo miglior giro in gara qui")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn testi() {
        let p = vec![Past { date: "12 ottobre".into(), pos: Some(5), best: 106.2 }, Past { date: "3 marzo".into(), pos: None, best: 105.9 }];
        assert_eq!(last_race_text(&p).unwrap(), "l'ultima volta qui, il 12 ottobre: P5, giro migliore 1 minuto 46 e 2");
        assert_eq!(compare_text(&p, 105.6).unwrap(), "Sei 3 decimi più veloce del tuo miglior giro in gara qui");
        assert!(compare_text(&[], 100.0).is_none());
    }
    #[test]
    fn uscite() {
        let d = std::env::temp_dir().join(format!("rpw-mem-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        init(d.clone());
        for _ in 0..3 {
            add_off("123", 7);
        }
        add_off("123", 2);
        assert_eq!(top_off("123"), Some((7, 3)));
        assert_eq!(top_off("999"), None);
        let _ = std::fs::remove_dir_all(d);
    }
}
