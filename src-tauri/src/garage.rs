//! 1/1/2027 · Overlay «Da cambiare» nel garage (bozza B approvata da Gianluca): una regolazione alla volta sopra iRacing.
//! Si apre con il tasto nella scheda Assetto, per la scheda dei valori o per la modifica in prova. Dopo Apply il programma
//! rilegge il setup: le voci giuste escono dall'elenco, e quando è vuoto l'overlay si chiude da solo.

use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// La finestra dell'overlay deve essere aperta (lo legge overlay::sync)
pub static OPEN: AtomicBool = AtomicBool::new(false);
/// iRacing è collegato
pub static LIVE: AtomicBool = AtomicBool::new(false);

/// Quanto resta «Setup a posto» prima di chiudersi
const END: Duration = Duration::from_millis(5500);

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Mode {
    #[default]
    Off,
    /// scheda dei valori
    Sheet,
    /// modifica in prova, o valore da rimettere
    Trial,
}

/// Cosa resta da cambiare
#[derive(Debug, PartialEq)]
pub enum Left {
    /// il setup montato non si legge: non si toglie niente
    Unread,
    /// non c'è più una scheda da seguire
    Gone,
    Rows(Vec<Value>),
}

#[derive(Default, Clone)]
pub struct Garage {
    pub mode: Mode,
    /// cambia quando l'elenco ricomincia: l'overlay non deve dire «letto» per le voci tolte così
    rev: u32,
    tot: usize,
    /// voci saltate, nell'ordine: tornano in fondo
    skip: Vec<String>,
    end: Option<Instant>,
    /// da quando è aperto il pilota è già stato fuori dall'auto
    out: bool,
    car: (i64, i64),
}

fn id(r: &Value) -> String {
    format!("{}/{}", r["page"].as_str().unwrap_or(""), r["name"].as_str().unwrap_or(""))
}

/// Prima le voci mai saltate nell'ordine del garage, poi quelle saltate
fn arrange(mut rows: Vec<Value>, skip: &[String]) -> Vec<Value> {
    rows.sort_by_key(|r| skip.iter().position(|s| *s == id(r)).map_or(0, |p| p + 1));
    rows
}

/// Dalla scheda dei valori: solo le voci sbagliate
pub fn from_sheet(j: &Value) -> Left {
    if j["state"] != "sheet" {
        return Left::Gone;
    }
    if j["read"] != true {
        return Left::Unread;
    }
    let pages = j["pages"].as_array().into_iter().flatten();
    Left::Rows(pages.flat_map(|p| p["rows"].as_array().into_iter().flatten().filter(|r| r["state"] == "no").map(|r| json!({ "page": p["name"], "name": r["name"], "value": r["value"], "now": r["now"] }))).collect())
}

impl Garage {
    pub fn open(&mut self, mode: Mode, car: (i64, i64)) {
        *self = Garage { mode, rev: self.rev + 1, car, ..Default::default() };
    }
    pub fn close(&mut self) {
        self.open(Mode::Off, (0, 0));
    }
    /// L'elenco è cambiato per una scelta del pilota (versione, base): si riparte da capo
    pub fn again(&mut self) {
        if self.mode != Mode::Off {
            self.open(self.mode, self.car);
        }
    }
    /// Passa alla voce dopo (`next`) o riprende l'ultima saltata
    pub fn skip(&mut self, next: bool, left: Left) {
        if !next {
            self.skip.pop();
            return;
        }
        if let Left::Rows(rows) = left {
            if let Some(r) = arrange(rows, &self.skip).first() {
                let k = id(r);
                self.skip.retain(|s| *s != k);
                self.skip.push(k);
            }
        }
    }
    /// Un passo: chiude se serve e restituisce quello che l'overlay deve mostrare
    pub fn step(&mut self, left: Left, car: (i64, i64), on_track: bool, now: Instant) -> Value {
        self.out |= !on_track;
        if self.mode == Mode::Off {
            return json!({ "show": false });
        }
        // salito in auto, auto o pista cambiata, scheda sparita
        if (on_track && self.out) || car != self.car || left == Left::Gone {
            self.close();
            return json!({ "show": false });
        }
        let (read, rows) = match left {
            Left::Rows(r) => (true, arrange(r, &self.skip)),
            _ => (false, vec![]),
        };
        self.tot = self.tot.max(rows.len());
        if read && rows.is_empty() {
            if now.duration_since(*self.end.get_or_insert(now)) >= END {
                self.close();
                return json!({ "show": false });
            }
        } else {
            self.end = None;
        }
        json!({ "show": true, "trial": self.mode == Mode::Trial, "rev": self.rev, "read": read, "tot": self.tot, "rows": rows })
    }
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(names: &[&str]) -> Left {
        Left::Rows(names.iter().map(|n| json!({ "page": "Telaio", "name": n, "value": "2", "now": "3" })).collect())
    }
    fn names(v: &Value) -> Vec<String> {
        v["rows"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap().to_string()).collect()
    }
    const C: (i64, i64) = (5, 7);

    #[test]
    fn una_alla_volta_fino_in_fondo() {
        let t = Instant::now();
        let mut g = Garage::default();
        assert_eq!(g.step(rows(&["a"]), C, false, t)["show"], false);
        g.open(Mode::Sheet, C);
        let v = g.step(rows(&["a", "b", "c"]), C, false, t);
        assert_eq!((names(&v), &v["tot"]), (vec!["a".to_string(), "b".into(), "c".into()], &json!(3)));
        // saltare: va in fondo, e si può riprendere
        g.skip(true, rows(&["a", "b", "c"]));
        assert_eq!(names(&g.step(rows(&["a", "b", "c"]), C, false, t)), ["b", "c", "a"]);
        g.skip(true, rows(&["a", "b", "c"]));
        g.skip(true, rows(&["a", "b", "c"]));
        assert_eq!(names(&g.step(rows(&["a", "b", "c"]), C, false, t)), ["a", "b", "c"]); // giro completo
        g.skip(false, rows(&[]));
        assert_eq!(names(&g.step(rows(&["a", "b", "c"]), C, false, t)), ["c", "a", "b"]);
        // letta la prima: il totale resta quello di partenza
        assert_eq!(g.step(rows(&["a", "b"]), C, false, t)["tot"], 3);
        // setup non letto: resta aperto e non dice che è tutto a posto
        let v = g.step(Left::Unread, C, false, t + END * 3);
        assert_eq!((&v["show"], &v["read"]), (&json!(true), &json!(false)));
        // finite: messaggio, poi si chiude
        assert_eq!(g.step(rows(&[]), C, false, t)["show"], true);
        assert_eq!(g.step(rows(&[]), C, false, t + END)["show"], false);
        assert_eq!(g.mode, Mode::Off);
    }

    #[test]
    fn si_chiude_da_solo() {
        let t = Instant::now();
        let open = || {
            let mut g = Garage::default();
            g.open(Mode::Sheet, C);
            g
        };
        // aperto stando seduti in auto: aspetta che il pilota esca, e si chiude quando risale
        let mut g = open();
        assert_eq!(g.step(rows(&["a"]), C, true, t)["show"], true);
        assert_eq!(g.step(rows(&["a"]), C, false, t)["show"], true);
        assert_eq!(g.step(rows(&["a"]), C, true, t)["show"], false);
        assert_eq!(open().step(rows(&["a"]), (5, 8), false, t)["show"], false);
        assert_eq!(open().step(Left::Gone, C, false, t)["show"], false);
        // un valore rimesso sbagliato prima della chiusura ferma il conto
        let mut g = open();
        g.step(rows(&[]), C, false, t);
        g.step(rows(&["a"]), C, false, t + END / 2);
        assert_eq!(g.step(rows(&[]), C, false, t + END)["show"], true);
        // versione cambiata: elenco nuovo
        let was = g.step(rows(&["a"]), C, false, t)["rev"].clone();
        g.again();
        assert_ne!(g.step(rows(&["a"]), C, false, t)["rev"], was);
    }
}
