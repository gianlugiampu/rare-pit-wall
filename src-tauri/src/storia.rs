//! 27 · Storia della gara (22/12/2026): la posizione di classe di tutte le auto alla fine di ogni giro e i giri delle soste.
//! Va al sito con i giri della sessione (POST /api/pitwall/session, campo «story») per il grafico «Storia della gara».
//! Niente nomi: solo numero dell'auto, classe, posizioni e soste.
//! 34 · Analisi dopo la gara: anche l'ora del traguardo a ogni giro (tempo di sessione), per i distacchi e «se ti fermavi prima».

use std::collections::BTreeMap;

/// Secondi dopo il traguardo prima di leggere la posizione: iRacing la aggiorna con un attimo di ritardo
const WAIT: f64 = 1.0;
/// La prima lettura di un'auto a gara iniziata non dice se è appena passata sul traguardo
const UNSEEN: i32 = -1;

/// Una lettura di un'auto
#[derive(Clone, Copy)]
pub struct Read {
    pub lapc: i32,
    pub pos: i32,
    pub class: i32,
    /// ferma nella sua piazzola
    pub stall: bool,
}

#[derive(Default)]
struct Car {
    number: String,
    class: i32,
    seen: bool,
    last_lapc: i32,
    stall: bool,
    pending: Option<(i32, f64)>,
    done: bool,
    /// giro -> (posizione, ora del traguardo in secondi di sessione; 0 = non vista)
    pos: BTreeMap<i32, (i32, f64)>,
    stops: Vec<i32>,
}

#[derive(Default)]
pub struct Story {
    cars: BTreeMap<usize, Car>,
    /// bandiera a scacchi: quando è uscita e i giri del primo (dopo non si conta il giro di rientro)
    flag_at: Option<f64>,
    end_lap: Option<i32>,
}

impl Story {
    /// Numero dell'auto, dai dati della sessione (senza numero l'auto non si segue: safety car e spettatori)
    pub fn set_number(&mut self, idx: usize, number: &str) {
        self.cars.entry(idx).or_insert_with(|| Car { last_lapc: UNSEEN, ..Default::default() }).number = number.to_string();
    }

    /// Soste fatte finora da ogni auto (muretto sul telefono)
    pub fn stops(&self) -> std::collections::HashMap<usize, usize> {
        self.cars.iter().map(|(i, c)| (*i, c.stops.len())).collect()
    }

    pub fn idxs(&self) -> Vec<usize> {
        self.cars.keys().copied().collect()
    }

    /// `state`: 4 gara, 5 bandiera a scacchi, 6 giro di rientro. Prima del via non si registra.
    pub fn tick(&mut self, state: i32, t: f64, reads: &[(usize, Read)]) {
        if state < 4 {
            return;
        }
        if state >= 5 && self.flag_at.is_none() {
            self.flag_at = Some(t);
        }
        if let (Some(at), None) = (self.flag_at, self.end_lap) {
            if t - at >= WAIT {
                self.end_lap = reads.iter().map(|(_, r)| r.lapc).max().filter(|m| *m > 0);
            }
        }
        for (i, r) in reads {
            let Some(c) = self.cars.get_mut(i) else { continue };
            if r.lapc < 0 {
                // uscita dal gioco: se torna si riparte da lì
                c.pending = None;
                c.stall = false;
                continue;
            }
            c.class = r.class;
            // griglia: la prima posizione letta prima di finire un giro
            if r.lapc == 0 && r.pos > 0 && state == 4 {
                c.pos.entry(0).or_insert((r.pos, 0.0));
            }
            if !c.seen {
                // chi parte dai box, o era già fermo quando si è acceso il programma, non ha fatto una sosta
                c.seen = true;
                c.last_lapc = r.lapc;
                c.stall = r.stall;
                continue;
            }
            if r.lapc > c.last_lapc {
                if !c.done {
                    c.pending = Some((r.lapc, t));
                }
                c.done = c.done || state >= 5;
                c.last_lapc = r.lapc;
            }
            if r.stall && !c.stall && !c.done && state == 4 {
                let lap = r.lapc + 1;
                if c.stops.last() != Some(&lap) {
                    c.stops.push(lap);
                }
            }
            c.stall = r.stall;
            if let Some((n, at)) = c.pending {
                if t - at >= WAIT {
                    c.pending = None;
                    if r.pos > 0 {
                        c.pos.insert(n, (r.pos, at));
                    }
                }
            }
        }
    }

    /// Per il sito: `{ v, cars: [{ n, c, p: [[giro, posizione]], t: [ora del traguardo in centesimi, una per voce di p], s: [giri delle soste] }] }`; niente se non c'è almeno un giro
    pub fn json(&self) -> serde_json::Value {
        let end = self.end_lap.unwrap_or(i32::MAX);
        let cars: Vec<serde_json::Value> = self
            .cars
            .values()
            .filter(|c| !c.number.is_empty() && c.pos.keys().any(|n| *n > 0 && *n <= end))
            .map(|c| {
                let p: Vec<[i32; 2]> = c.pos.iter().filter(|(n, _)| **n <= end).map(|(n, (p, _))| [*n, *p]).collect();
                let t: Vec<i64> = c.pos.iter().filter(|(n, _)| **n <= end).map(|(_, (_, t))| (t * 100.0).round() as i64).collect();
                let last = p.last().map(|x| x[0]).unwrap_or(0);
                // sosta nell'ultimo giro mai finito (ritiro ai box): resta sull'ultimo giro fatto
                let mut s: Vec<i32> = c.stops.iter().map(|n| (*n).min(last.max(1))).collect();
                s.dedup();
                serde_json::json!({ "n": c.number, "c": c.class, "p": p, "t": t, "s": s })
            })
            .collect();
        if cars.is_empty() {
            return serde_json::Value::Null;
        }
        serde_json::json!({ "v": 1, "cars": cars })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(lapc: i32, pos: i32, stall: bool) -> Read {
        Read { lapc, pos, class: 7, stall }
    }
    fn story() -> Story {
        let mut s = Story::default();
        s.set_number(1, "98");
        s.set_number(2, "112");
        s
    }

    #[test]
    fn posizioni_giro_per_giro_e_soste() {
        let mut s = story();
        s.tick(3, 0.0, &[(1, r(0, 9, false))]); // giro di formazione: niente
        s.tick(4, 10.0, &[(1, r(0, 2, false)), (2, r(0, 1, false))]);
        s.tick(4, 100.0, &[(1, r(1, 2, false)), (2, r(1, 1, false))]);
        // la posizione si legge un secondo dopo
        s.tick(4, 101.1, &[(1, r(1, 1, false)), (2, r(1, 2, false))]);
        s.tick(4, 150.0, &[(1, r(1, 1, false)), (2, r(1, 2, true))]);
        s.tick(4, 160.0, &[(1, r(1, 1, false)), (2, r(1, 2, true))]);
        s.tick(4, 200.0, &[(1, r(2, 1, false)), (2, r(2, 2, false))]);
        s.tick(4, 201.5, &[(1, r(2, 1, false)), (2, r(2, 2, false))]);
        let j = s.json();
        assert_eq!(j["cars"][0], serde_json::json!({ "n": "98", "c": 7, "p": [[0, 2], [1, 1], [2, 1]], "t": [0, 10000, 20000], "s": [] }));
        assert_eq!(j["cars"][1], serde_json::json!({ "n": "112", "c": 7, "p": [[0, 1], [1, 2], [2, 2]], "t": [0, 10000, 20000], "s": [2] }));
    }

    #[test]
    fn il_giro_di_rientro_non_conta() {
        let mut s = story();
        s.tick(4, 0.0, &[(1, r(9, 1, false)), (2, r(8, 2, false))]);
        // il primo taglia il traguardo un attimo prima della bandiera, il secondo (doppiato) dopo
        s.tick(4, 10.0, &[(1, r(10, 1, false)), (2, r(8, 2, false))]);
        s.tick(5, 10.1, &[(1, r(10, 1, false)), (2, r(8, 2, false))]);
        s.tick(5, 11.2, &[(1, r(10, 1, false)), (2, r(8, 2, false))]);
        s.tick(5, 30.0, &[(1, r(10, 1, false)), (2, r(9, 2, false))]);
        s.tick(5, 31.5, &[(1, r(10, 1, false)), (2, r(9, 2, false))]);
        // giro di rientro di tutti e due, e rientro in piazzola
        s.tick(6, 120.0, &[(1, r(11, 1, true)), (2, r(10, 2, true))]);
        s.tick(6, 122.0, &[(1, r(11, 1, true)), (2, r(10, 2, true))]);
        let j = s.json();
        assert_eq!(j["cars"][0]["p"], serde_json::json!([[10, 1]]));
        assert_eq!(j["cars"][1]["p"], serde_json::json!([[9, 2]]));
        assert_eq!(j["cars"][0]["s"], serde_json::json!([]));
    }

    #[test]
    fn chi_parte_dai_box_non_ha_fatto_una_sosta() {
        let mut s = story();
        s.tick(4, 0.0, &[(1, r(0, 0, true))]);
        s.tick(4, 5.0, &[(1, r(0, 0, false))]);
        s.tick(4, 90.0, &[(1, r(1, 20, false))]);
        s.tick(4, 91.5, &[(1, r(1, 20, false))]);
        assert_eq!(s.json()["cars"][0], serde_json::json!({ "n": "98", "c": 7, "p": [[1, 20]], "t": [9000], "s": [] }));
        assert!(story().json().is_null());
    }
}
