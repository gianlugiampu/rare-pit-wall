//! Lettura dei dati di iRacing dalla memoria condivisa (iRacing SDK ufficiale, solo lettura).
//! iRacing pubblica i dati in "Local\IRSDKMemMapFileName": un'intestazione, l'elenco delle variabili
//! (nome, tipo, posizione) e alcuni buffer che si alternano 60 volte al secondo. Più un testo YAML con le
//! informazioni della sessione (pista, auto, piloti, risultati).

use std::collections::HashMap;

#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Memory::{MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS},
};

const STATUS_CONNECTED: i32 = 1;

#[derive(Clone, Copy, Debug)]
struct VarInfo {
    kind: i32, // 0 char, 1 bool, 2 int, 3 bitfield, 4 float, 5 double
    offset: usize,
    count: usize,
}

/// Valore di una variabile (il primo elemento, se è un array)
#[derive(Clone, Copy, Debug)]
pub enum Value {
    Bool(bool),
    Int(i32),
    Float(f32),
    Double(f64),
}

impl Value {
    pub fn as_f64(self) -> f64 {
        match self {
            Value::Bool(b) => b as i32 as f64,
            Value::Int(i) => i as f64,
            Value::Float(f) => f as f64,
            Value::Double(d) => d,
        }
    }
    pub fn as_i32(self) -> i32 {
        self.as_f64() as i32
    }
    pub fn as_bool(self) -> bool {
        self.as_f64() != 0.0
    }
}

/// Collegamento alla memoria di iRacing. `None` se iRacing non è aperto.
pub struct Irsdk {
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HANDLE,
    base: *const u8,
    vars: HashMap<String, VarInfo>,
    vars_for_update: i32,
}

// La memoria è solo letta e il puntatore resta valido finché il collegamento esiste
unsafe impl Send for Irsdk {}

impl Irsdk {
    /// Apre la memoria condivisa di iRacing (se c'è)
    #[cfg(windows)]
    pub fn open() -> Option<Irsdk> {
        let name: Vec<u16> = "Local\\IRSDKMemMapFileName\0".encode_utf16().collect();
        unsafe {
            let handle = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
            if handle.is_null() {
                return None;
            }
            let view: MEMORY_MAPPED_VIEW_ADDRESS = MapViewOfFile(handle, FILE_MAP_READ, 0, 0, 0);
            if view.Value.is_null() {
                CloseHandle(handle);
                return None;
            }
            let mut sdk = Irsdk { handle, base: view.Value as *const u8, vars: HashMap::new(), vars_for_update: -1 };
            sdk.load_vars();
            Some(sdk)
        }
    }

    #[cfg(not(windows))]
    pub fn open() -> Option<Irsdk> {
        None
    }

    fn i32_at(&self, off: usize) -> i32 {
        unsafe { std::ptr::read_unaligned(self.base.add(off) as *const i32) }
    }

    /// iRacing è collegato (in una sessione)?
    pub fn connected(&self) -> bool {
        self.i32_at(4) & STATUS_CONNECTED != 0
    }

    /// Contatore che cambia quando cambiano le informazioni della sessione
    pub fn session_info_update(&self) -> i32 {
        self.i32_at(12)
    }

    /// Elenco delle variabili: nome → tipo e posizione (si rilegge se iRacing lo cambia)
    fn load_vars(&mut self) {
        let num = self.i32_at(24).max(0) as usize;
        let header_off = self.i32_at(28).max(0) as usize;
        let mut vars = HashMap::with_capacity(num);
        for i in 0..num {
            let h = header_off + i * 144;
            let kind = self.i32_at(h);
            let offset = self.i32_at(h + 4).max(0) as usize;
            let count = self.i32_at(h + 8).max(1) as usize;
            let name_bytes = unsafe { std::slice::from_raw_parts(self.base.add(h + 16), 32) };
            let end = name_bytes.iter().position(|&c| c == 0).unwrap_or(32);
            let name = String::from_utf8_lossy(&name_bytes[..end]).to_string();
            vars.insert(name, VarInfo { kind, offset, count });
        }
        self.vars = vars;
        self.vars_for_update = self.session_info_update();
    }

    /// Posizione del buffer più recente (quello con il contatore più alto)
    fn latest_buffer(&self) -> usize {
        let num_buf = self.i32_at(32).clamp(1, 4) as usize;
        let mut best = (i32::MIN, 0usize);
        for i in 0..num_buf {
            let b = 48 + i * 16;
            let tick = self.i32_at(b);
            let off = self.i32_at(b + 4).max(0) as usize;
            if tick > best.0 {
                best = (tick, off);
            }
        }
        best.1
    }

    /// Valore di una variabile per nome (es. "Speed", "Gear", "FuelLevel")
    pub fn get(&mut self, name: &str) -> Option<Value> {
        if self.vars.is_empty() || self.vars_for_update != self.session_info_update() {
            self.load_vars();
        }
        let v = *self.vars.get(name)?;
        let _ = v.count;
        let p = unsafe { self.base.add(self.latest_buffer() + v.offset) };
        unsafe {
            Some(match v.kind {
                0 | 1 => Value::Bool(*p != 0),
                2 | 3 => Value::Int(std::ptr::read_unaligned(p as *const i32)),
                4 => Value::Float(std::ptr::read_unaligned(p as *const f32)),
                5 => Value::Double(std::ptr::read_unaligned(p as *const f64)),
                _ => return None,
            })
        }
    }

    #[allow(dead_code)] // servirà in P2 (classifica di tutta la griglia)
    /// Elemento `idx` di una variabile-array (es. "CarIdxPosition" per l'auto idx)
    pub fn get_at(&mut self, name: &str, idx: usize) -> Option<Value> {
        let v = *self.vars.get(name)?;
        if idx >= v.count {
            return None;
        }
        let size = match v.kind {
            0 | 1 => 1,
            5 => 8,
            _ => 4,
        };
        let p = unsafe { self.base.add(self.latest_buffer() + v.offset + idx * size) };
        unsafe {
            Some(match v.kind {
                0 | 1 => Value::Bool(*p != 0),
                2 | 3 => Value::Int(std::ptr::read_unaligned(p as *const i32)),
                4 => Value::Float(std::ptr::read_unaligned(p as *const f32)),
                5 => Value::Double(std::ptr::read_unaligned(p as *const f64)),
                _ => return None,
            })
        }
    }

    /// Testo YAML con le informazioni della sessione
    pub fn session_info(&self) -> String {
        let len = self.i32_at(16).max(0) as usize;
        let off = self.i32_at(20).max(0) as usize;
        let bytes = unsafe { std::slice::from_raw_parts(self.base.add(off), len) };
        let end = bytes.iter().position(|&c| c == 0).unwrap_or(len);
        legacy_form(&decode(&bytes[..end]))
    }
}

/// Testo della sessione: dalla 2027 Season 1 (build 2026.12.08.01) iRacing può scriverlo in UTF-8, prima era latin-1.
/// Provo UTF-8; se i byte non sono UTF-8 valido è il formato vecchio e converto carattere per carattere.
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

/// Dalla 2027 Season 1 iRacing mette tra virgolette tutti i testi (`SessionType: "Race"`). Il programma e il sito
/// leggono il formato vecchio (testi senza virgolette), quindi tolgo le virgolette. Restano solo dove servono, come
/// prima: testi vuoti e testi che sembrano numeri (es. CarNumber: "007", che senza virgolette diventerebbe 7).
pub fn legacy_form(yaml: &str) -> String {
    let mut out = String::with_capacity(yaml.len());
    for line in yaml.split_inclusive('\n') {
        let (body, nl) = match line.strip_suffix('\n') {
            Some(b) => (b.strip_suffix('\r').unwrap_or(b), &line[b.strip_suffix('\r').unwrap_or(b).len()..]),
            None => (line, ""),
        };
        out.push_str(&unquote_line(body).unwrap_or_else(|| body.to_string()));
        // 12/12/2026: «a capo» sempre "\n". Dalla 2027 S1 iRacing usa "\r\n" e le ricerche come «SessionNum: 2\n»
        // non trovavano più la sessione: il tipo di sessione era sempre quello della prima (la prova), anche in gara
        out.push_str(if nl.is_empty() { "" } else { "\n" });
    }
    out
}

/// «  - Chiave: "valore"» → «  - Chiave: valore» (None se la riga non va toccata)
fn unquote_line(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let after_dash = rest.strip_prefix("- ").unwrap_or(rest);
    let key_len = after_dash.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
    if key_len == 0 || !after_dash[key_len..].starts_with(": ") {
        return None;
    }
    let value_start = line.len() - after_dash.len() + key_len + 2;
    let raw = line[value_start..].trim();
    let plain = if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        let mut s = String::new();
        let mut chars = raw[1..raw.len() - 1].chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => s.push(' '),
                    Some('t') => s.push(' '),
                    Some(o) => s.push(o),
                    None => {}
                }
            } else {
                s.push(c);
            }
        }
        s
    } else if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        raw[1..raw.len() - 1].replace("''", "'")
    } else {
        return None;
    };
    let numeric = {
        let t = plain.strip_prefix('-').unwrap_or(&plain);
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.') && t.chars().filter(|c| *c == '.').count() <= 1
    };
    if plain.trim().is_empty() || numeric {
        return None;
    }
    Some(format!("{}{}", &line[..value_start], plain.trim()))
}

#[cfg(windows)]
impl Drop for Irsdk {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.base as *mut _ });
            CloseHandle(self.handle);
        }
    }
}

/// Ultima gara (SessionType: Race) nelle informazioni di sessione: numero della sessione e se la classifica è ufficiale.
/// Nei replay e a fine gara la classifica c'è già, qualunque sia la sessione che si sta guardando.
pub fn race_session(yaml: &str) -> Option<(i32, bool)> {
    let key = "SessionNum: ";
    let starts: Vec<usize> = yaml.match_indices(key).map(|(i, _)| i).collect();
    let mut found = None;
    for (k, &i) in starts.iter().enumerate() {
        let end = starts.get(k + 1).copied().unwrap_or(yaml.len());
        let block = &yaml[i..end];
        let num = block[key.len()..].lines().next().and_then(|l| l.trim().parse::<i32>().ok());
        if let Some(num) = num {
            if block.contains("SessionType: Race") {
                found = Some((num, block.contains("ResultsOfficial: 1")));
            }
        }
    }
    found
}

/// Primo valore di una chiave nel YAML della sessione (es. "TrackDisplayName"), dopo un punto di partenza opzionale
pub fn yaml_value(yaml: &str, key: &str, after: Option<&str>) -> Option<String> {
    let start = after.and_then(|a| yaml.find(a)).unwrap_or(0);
    let needle = format!("{key}: ");
    let i = yaml[start..].find(&needle)? + start + needle.len();
    let line = yaml[i..].lines().next()?.trim();
    Some(line.trim_matches('"').to_string())
}

/// Blocco di un elenco: dalla riga «- {key}: {n}» fino alla voce successiva dello stesso elenco (o alla fine della sezione)
fn block<'a>(yaml: &'a str, section: &str, key: &str, n: impl std::fmt::Display) -> Option<&'a str> {
    let at = if yaml.starts_with(section) { 0 } else { yaml.find(&format!("\n{section}"))? + 1 };
    let sec = &yaml[at..];
    // la sezione finisce alla prima riga senza rientro
    let end = sec.match_indices('\n').map(|(i, _)| i + 1).find(|&i| sec[i..].starts_with(|c: char| c.is_ascii_alphabetic())).unwrap_or(sec.len());
    let sec = &sec[..end];
    let i = sec.find(&format!("\n - {key}: {n}\n"))? + 1;
    let rest = &sec[i..];
    Some(&rest[..rest[1..].find("\n - ").map_or(rest.len(), |e| e + 2)])
}

/// Valore di una sessione del weekend (es. SessionType della numero 2).
/// 23/12/2026: iRacing ha aggiunto la riga «CurrentSessionNum: 2» prima dell'elenco. La ricerca di «SessionNum: 2» trovava
/// quella e leggeva la prima sessione: in gara tutto il programma credeva di essere in prova (Classifica per giro migliore).
pub fn session_value(yaml: &str, num: i32, key: &str) -> Option<String> {
    yaml_value(block(yaml, "SessionInfo:", "SessionNum", num)?, key, None)
}

/// Valore di un'auto dell'elenco piloti (non dei risultati, dove «CarIdx: N» c'è pure)
pub fn driver_value(yaml: &str, idx: &str, key: &str) -> Option<String> {
    yaml_value(block(yaml, "DriverInfo:", "CarIdx", idx)?, key, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Come il testo vero del 23/12/2026 (build 2026.12.16.02)
    #[test]
    fn sessione_con_current_session_num() {
        let y = "WeekendInfo:\n SubSessionID: 0\nSessionInfo:\n CurrentSessionNum: 2\n Sessions:\n - SessionNum: 0\n   SessionType: Practice\n   ResultsPositions:\n   - Position: 1\n     CarIdx: 1\n - SessionNum: 1\n   SessionType: Open Qualify\n - SessionNum: 2\n   SessionType: Race\n   ResultsFastestLap:\n   - CarIdx: 1\n     FastestLap: 3\nDriverInfo:\n DriverCarIdx: 1\n Drivers:\n - CarIdx: 0\n   CarScreenName: Safety\n   CarNumber: \"0\"\n - CarIdx: 1\n   CarScreenName: Radical SR10\n   CarNumber: \"63\"\nSplitTimeInfo:\n Sectors:\n - SectorNum: 0\n";
        assert_eq!(session_value(y, 2, "SessionType").as_deref(), Some("Race"));
        assert_eq!(session_value(y, 1, "SessionType").as_deref(), Some("Open Qualify"));
        assert_eq!(session_value(y, 0, "SessionType").as_deref(), Some("Practice"));
        assert_eq!(session_value(y, 3, "SessionType"), None, "mai la sessione di un altro");
        assert_eq!(session_value(y, 1, "ResultsFastestLap"), None);
        assert_eq!(session_value(&y.replace(" CurrentSessionNum: 2\n", ""), 2, "SessionType").as_deref(), Some("Race"));
        assert_eq!(driver_value(y, "1", "CarScreenName").as_deref(), Some("Radical SR10"));
        assert_eq!(driver_value(y, "1", "CarNumber").as_deref(), Some("63"));
        assert_eq!(race_session(y), Some((2, false)));
        let l = legacy_form(&y.replace('\n', "\r\n").replace("Race", "\"Race\""));
        assert_eq!(session_value(&l, 2, "SessionType").as_deref(), Some("Race"));
    }
    #[test]
    fn trova_la_gara() {
        let y = "SessionInfo:\n Sessions:\n - SessionNum: 0\n   SessionType: Practice\n   ResultsOfficial: 1\n - SessionNum: 1\n   SessionType: Lone Qualify\n - SessionNum: 2\n   SessionType: Race\n   ResultsPositions:\n   - Position: 1\n   ResultsOfficial: 1\nDriverInfo:\n DriverCarIdx: 3\n";
        assert_eq!(race_session(y), Some((2, true)));
        let y2 = y.replace("   ResultsOfficial: 1\nDriverInfo", "   ResultsOfficial: 0\nDriverInfo");
        assert_eq!(race_session(&y2), Some((2, false)));
        assert_eq!(race_session("SessionInfo:\n Sessions:\n - SessionNum: 0\n   SessionType: Practice\n"), None);
    }

    #[test]
    fn sessione_in_corso_con_a_capo_windows() {
        let y = "SessionInfo:\r\n Sessions:\r\n - SessionNum: 0\r\n   SessionType: \"Practice\"\r\n - SessionNum: 1\r\n   SessionType: \"Lone Qualify\"\r\n - SessionNum: 2\r\n   SessionType: \"Race\"\r\nDriverInfo:\r\n Drivers:\r\n - CarIdx: 0\r\n";
        let l = legacy_form(y);
        assert!(!l.contains('\r'));
        assert_eq!(session_value(&l, 2, "SessionType").as_deref(), Some("Race"));
        assert_eq!(session_value(&l, 1, "SessionType").as_deref(), Some("Lone Qualify"));
    }

    #[test]
    fn formato_nuovo_2027_s1() {
        // testi tra virgolette (UTF-8, dalla 2027 Season 1): la gara si trova lo stesso
        let y = "SessionInfo:\r\n Sessions:\r\n - SessionNum: 2\r\n   SessionType: \"Race\"\r\n   ResultsOfficial: 1\r\nDriverInfo:\r\n Drivers:\r\n - CarIdx: 0\r\n   UserName: \"Jürgen \\\"JJ\\\" Müller\"\r\n   AbbrevName: \", J\"\r\n   CarNumber: \"007\"\r\n   TeamName: 'O''Brien Racing'\r\n   TelemetryDiskFile: \"\"\r\n";
        let l = legacy_form(y);
        assert_eq!(race_session(&l), Some((2, true)));
        assert!(l.contains("   SessionType: Race\n"));
        assert!(l.contains("UserName: Jürgen \"JJ\" Müller\n"));
        assert!(l.contains("AbbrevName: , J\n"));
        assert!(l.contains("CarNumber: \"007\"\n"), "i numeri-testo restano tra virgolette");
        assert!(l.contains("TeamName: O'Brien Racing\n"));
        assert!(l.contains("TelemetryDiskFile: \"\"\n"));
        assert_eq!(yaml_value(&l, "UserName", None).as_deref(), Some("Jürgen \"JJ\" Müller"));
        // il formato vecchio non cambia
        let old = "WeekendInfo:\n TrackDisplayName: Spa\n CarNumber: \"7\"\n";
        assert_eq!(legacy_form(old), old);
    }

    #[test]
    fn codifica() {
        assert_eq!(decode("Nürburgring".as_bytes()), "Nürburgring"); // UTF-8 nuovo
        assert_eq!(decode(&[b'N', 0xFC, b'r']), "Nür"); // latin-1 vecchio
    }
}
