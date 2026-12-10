//! B3 · Giro di riferimento da file (scelta di Gianluca del 10/12/2026): un giro scaricato da Garage61 (file CSV dal loro
//! sito) diventa il riferimento del Coach, senza aspettare l'accesso alla loro API. Il formato esatto delle colonne di
//! Garage61 non è documentato: il lettore cerca le colonne per nome (anche con nomi diversi, maiuscole o «_»), capisce
//! da solo le unità (m/s o km/h, 0-1 o 0-100, gradi o radianti) e funziona anche con altri programmi che esportano CSV.

use crate::coach::Lap;
use std::sync::Mutex;

/// Il giro caricato: (nome del file, giro)
pub static FILE_REF: Mutex<Option<(String, Lap)>> = Mutex::new(None);
/// Lunghezza della pista in corso (metri), se il file non ha né distanza né coordinate
pub static TRACK_LEN: Mutex<f64> = Mutex::new(0.0);

fn norm(s: &str) -> String {
    s.trim().trim_matches('"').to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn find(head: &[String], names: &[&str]) -> Option<usize> {
    names.iter().find_map(|n| head.iter().position(|h| h == n))
}

/// Legge il CSV e lo riduce a 500 punti alla stessa distanza (come i giri registrati dal programma)
pub fn parse(text: &str, track_len: f64) -> Result<Lap, String> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    // la riga dei titoli: la prima con «speed» e una posizione nel giro
    let pos_names = ["lapdistpct", "lapdistancepct", "lapdistpercent", "trackpct", "lappct", "distpct", "lapdist", "lapdistance", "distance", "dist", "distancem"];
    let (hi, sep) = lines
        .iter()
        .take(40)
        .enumerate()
        .find_map(|(i, l)| {
            let sep = [',', ';', '\t'].into_iter().max_by_key(|c| l.matches(*c).count())?;
            let h: Vec<String> = l.split(sep).map(norm).collect();
            (h.iter().any(|x| x.starts_with("speed") || x == "velocity") && h.iter().any(|x| pos_names.contains(&x.as_str()))).then_some((i, sep))
        })
        .ok_or("Nel file non trovo le colonne della velocità e della posizione nel giro")?;
    let head: Vec<String> = lines[hi].split(sep).map(norm).collect();
    let col_pct = find(&head, &["lapdistpct", "lapdistancepct", "lapdistpercent", "trackpct", "lappct", "distpct"]);
    let col_dist = find(&head, &["lapdist", "lapdistance", "distance", "dist", "distancem"]);
    let col_time = find(&head, &["laptime", "lapcurrentlaptime", "time", "elapsedtime", "t", "sessiontime", "timestamp"]);
    let col_spd = find(&head, &["speed", "speedms", "speedkph", "speedkmh", "velocity"]).ok_or("Manca la colonna della velocità")?;
    let col_thr = find(&head, &["throttle", "thr", "gas", "throttleraw"]).ok_or("Manca la colonna del gas")?;
    let col_brk = find(&head, &["brake", "brk", "brakeraw"]).ok_or("Manca la colonna del freno")?;
    let col_gear = find(&head, &["gear"]);
    let col_str = find(&head, &["steeringwheelangle", "steer", "steering", "steeringangle"]);
    let col_lat = find(&head, &["lat", "latitude"]);
    let col_lon = find(&head, &["lon", "long", "longitude"]);
    let spd_kmh_name = head[col_spd].contains("kph") || head[col_spd].contains("kmh");

    let num = |s: &str| -> Option<f64> {
        let s = s.trim().trim_matches('"');
        let s = if sep == ';' { s.replace(',', ".") } else { s.to_string() };
        s.parse::<f64>().ok().filter(|v| v.is_finite())
    };
    struct Row {
        x: f64,
        t: Option<f64>,
        spd: f64,
        thr: f64,
        brk: f64,
        gear: f64,
        st: f64,
        ll: Option<(f64, f64)>,
    }
    let mut rows: Vec<Row> = vec![];
    for l in &lines[hi + 1..] {
        let f: Vec<&str> = l.split(sep).collect();
        let g = |c: Option<usize>| c.and_then(|c| f.get(c)).and_then(|s| num(s));
        let Some(x) = g(col_pct).or(g(col_dist)) else { continue };
        let (Some(spd), Some(thr), Some(brk)) = (g(Some(col_spd)), g(Some(col_thr)), g(Some(col_brk))) else { continue };
        rows.push(Row { x, t: g(col_time), spd, thr, brk, gear: g(col_gear).unwrap_or(0.0), st: g(col_str).unwrap_or(0.0), ll: g(col_lat).zip(g(col_lon)) });
    }
    if rows.len() < 100 {
        return Err("Nel file ci sono troppo pochi punti per un giro".into());
    }
    // posizione nel giro da 0 a 1
    let max_x = rows.iter().map(|r| r.x).fold(0.0, f64::max);
    let by_pct = col_pct.is_some();
    let div = if by_pct { if max_x > 1.5 { 100.0 } else { 1.0 } } else { max_x.max(1.0) };
    for r in rows.iter_mut() {
        r.x /= div;
    }
    // un giro solo: dal punto più vicino all'inizio, solo in avanti
    let start = rows.iter().enumerate().min_by(|a, b| a.1.x.total_cmp(&b.1.x)).map(|(i, _)| i).unwrap_or(0);
    let mut lap: Vec<Row> = vec![];
    for r in rows.into_iter().skip(start) {
        if lap.last().map_or(true, |p: &Row| r.x > p.x) {
            lap.push(r);
        }
    }
    if lap.len() < 100 || lap.last().map_or(0.0, |r| r.x) - lap[0].x < 0.9 {
        return Err("Il file non contiene un giro intero".into());
    }
    // unità
    let max_spd = lap.iter().map(|r| r.spd).fold(0.0, f64::max);
    let to_kmh = if spd_kmh_name || max_spd > 110.0 { 1.0 } else { 3.6 };
    let pedal = |m: f64| if m <= 1.01 { 100.0 } else { 1.0 };
    let k_thr = pedal(lap.iter().map(|r| r.thr).fold(0.0, f64::max));
    let k_brk = pedal(lap.iter().map(|r| r.brk).fold(0.0, f64::max));
    let st_deg = lap.iter().map(|r| r.st.abs()).fold(0.0, f64::max) > 7.0;
    // lunghezza del giro: colonna della distanza, coordinate, o la pista in corso
    let len = if !by_pct && max_x > 500.0 {
        max_x
    } else if lap.iter().all(|r| r.ll.is_some()) {
        let mut d = 0.0;
        for w in lap.windows(2) {
            let ((la1, lo1), (la2, lo2)) = (w[0].ll.unwrap(), w[1].ll.unwrap());
            let a = ((la2 - la1).to_radians() / 2.0).sin().powi(2) + la1.to_radians().cos() * la2.to_radians().cos() * ((lo2 - lo1).to_radians() / 2.0).sin().powi(2);
            d += 2.0 * 6_371_000.0 * a.sqrt().asin();
        }
        d
    } else {
        track_len
    };
    if len < 500.0 {
        return Err("Non so quanto è lunga la pista: apri iRacing sulla pista del giro e carica di nuovo il file".into());
    }
    // tempo: dalla colonna, altrimenti dalla velocità
    let mut ts: Vec<f64> = vec![0.0];
    let has_t = lap.iter().all(|r| r.t.is_some()) && lap.last().unwrap().t.unwrap() > lap[0].t.unwrap();
    for w in lap.windows(2) {
        let dt = if has_t {
            w[1].t.unwrap() - w[0].t.unwrap()
        } else {
            let v = ((w[0].spd + w[1].spd) / 2.0 * to_kmh / 3.6).max(1.0);
            (w[1].x - w[0].x) * len / v
        };
        ts.push(ts.last().unwrap() + dt.max(0.0));
    }
    let n = 500usize;
    let (mut t, mut spd, mut thr, mut brk, mut gear, mut steer) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let x0 = lap[0].x;
    let span = lap.last().unwrap().x - x0;
    let mut j = 0usize;
    for k in 0..n {
        let x = x0 + span * k as f64 / (n - 1) as f64;
        while j < lap.len() - 2 && lap[j + 1].x <= x {
            j += 1;
        }
        let (a, b) = (&lap[j], &lap[j + 1]);
        let f = if b.x > a.x { ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0) } else { 0.0 };
        let r = if f < 0.5 { a } else { b };
        t.push(((ts[j] + (ts[j + 1] - ts[j]) * f) * 1000.0).round() / 1000.0);
        spd.push((r.spd * to_kmh * 10.0).round() / 10.0);
        thr.push((r.thr * k_thr).round().clamp(0.0, 100.0));
        brk.push((r.brk * k_brk).round().clamp(0.0, 100.0));
        gear.push(r.gear);
        steer.push(if st_deg { r.st } else { (r.st.to_degrees() * 10.0).round() / 10.0 });
    }
    Ok(Lap { n, len_m: len.round(), t, spd, thr, brk, gear, steer })
}

/// Comando dalla scheda Voce: carica il file scelto. Risponde con una frase per l'utente.
#[tauri::command]
pub fn coach_ref_file(name: String, text: String) -> Result<String, String> {
    let lap = parse(&text, *TRACK_LEN.lock().unwrap())?;
    let secs = *lap.t.last().unwrap_or(&0.0);
    let msg = format!("Caricato: giro in {}:{:06.3}, pista di {:.2} km", (secs / 60.0).floor() as i64, secs % 60.0, lap.len_m / 1000.0);
    let label = name.trim_end_matches(".csv").trim_end_matches(".CSV").to_string();
    *FILE_REF.lock().unwrap() = Some((label, lap));
    Ok(msg)
}

/// Il giro caricato, se c'è (per la scheda Voce dopo un riavvio della finestra)
#[tauri::command]
pub fn coach_ref_file_name() -> Option<String> {
    FILE_REF.lock().unwrap().as_ref().map(|(n, _)| n.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn csv(sep: &str, pct100: bool, kmh: bool) -> String {
        let mut s = format!("Garage61 export{sep}x\nSpeed{sep}LapDistPct{sep}Throttle{sep}Brake{sep}Gear{sep}SteeringWheelAngle\n");
        for k in 0..=1000 {
            let p = k as f64 / 1000.0;
            let v = if (0.4..0.5).contains(&p) { 30.0 } else { 60.0 };
            let v = if kmh { v * 3.6 } else { v };
            let brk = if (0.38..0.42).contains(&p) { 0.8 } else { 0.0 };
            let pv = if pct100 { p * 100.0 } else { p };
            s.push_str(&format!("{v}{sep}{pv}{sep}{}{sep}{brk}{sep}4{sep}0.1\n", if brk > 0.0 { 0.0 } else { 1.0 }));
        }
        if sep == ";" {
            s = s.replace('.', ",");
        }
        s
    }

    #[test]
    fn giro_da_garage61() {
        let l = parse(&csv(",", false, false), 5000.0).unwrap();
        assert_eq!(l.n, 500);
        assert_eq!(l.len_m, 5000.0);
        // 0.9 del giro a 60 m/s e 0.1 a 30 m/s: 75 + 16,7 secondi
        let lap = *l.t.last().unwrap();
        assert!((lap - 91.67).abs() < 0.3, "giro {lap}");
        assert!(l.spd.iter().cloned().fold(0.0, f64::max) > 210.0);
        assert!(l.brk.iter().cloned().fold(0.0, f64::max) == 80.0);
        assert!(l.thr.iter().cloned().fold(0.0, f64::max) == 100.0);
    }

    #[test]
    fn punto_e_virgola_percentuali_e_kmh() {
        let l = parse(&csv(";", true, true), 5000.0).unwrap();
        assert!((l.t.last().unwrap() - 91.67).abs() < 0.3);
        assert!((l.spd[0] - 216.0).abs() < 0.5);
    }

    #[test]
    fn senza_pista_non_si_puo() {
        assert!(parse(&csv(",", false, false), 0.0).is_err());
        assert!(parse("ciao\n1,2,3", 5000.0).is_err());
    }
}
