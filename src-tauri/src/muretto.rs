//! 23 · Muretto sul telefono (22/12/2026): classifica e auto vicine per la pagina Pit wall del sito.
//! Usa gli stessi calcoli degli overlay (`live_order`, `timing.rs`), così telefono e overlay dicono la stessa cosa, ma con un
//! cronometro suo: gli overlay possono essere chiusi. Va al sito dentro i dati dal vivo (campo «field»), solo per il team.

use super::*;
use crate::timing::{Sample, Timing};
use serde_json::{json, Map, Value};

#[derive(Default)]
pub struct Field {
    timing: Timing,
    clocks: HashMap<usize, LapClock>,
    /// ultimo giro cronometrato da noi, quando iRacing non lo dà
    laps: HashMap<usize, (f32, bool)>,
}

/// Giri di differenza sulla pista: +1 = `o` ti ha già dato (o ti sta dando) un giro, -1 = è doppiato da te, 0 = stesso giro.
fn laps_apart(me: f64, o: f64) -> i32 {
    let diff = o - me;
    let mut near = diff.rem_euclid(1.0);
    if near > 0.5 {
        near -= 1.0;
    }
    (diff - near).round() as i32
}

fn r1(x: f32) -> f64 {
    (x as f64 * 10.0).round() / 10.0
}
fn r3(x: f32) -> f64 {
    (x as f64 * 1000.0).round() / 1000.0
}

impl Field {
    /// Nuova sessione
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Una lettura (20 volte al secondo, solo con il pit wall acceso)
    pub fn tick(&mut self, s: &mut irsdk::Irsdk) {
        let t = s.get("SessionTime").map(|v| v.as_f64()).unwrap_or(0.0);
        let idxs: Vec<usize> = DRIVERS.lock().unwrap().list.iter().map(|d| d.idx).collect();
        for i in idxs {
            let Some(pct) = s.get_at("CarIdxLapDistPct", i).map(|v| v.as_f64() as f32) else { continue };
            let surf = s.get_at("CarIdxTrackSurface", i).map(|v| v.as_i32()).unwrap_or(-1);
            let lap = s.get_at("CarIdxLap", i).map(|v| v.as_i32()).unwrap_or(-1);
            let last = s.get_at("CarIdxLastLapTime", i).map(|v| v.as_f64() as f32).unwrap_or(0.0);
            let pit = s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false);
            self.timing.step(t, &Sample { i, lap, pct, surf, pit });
            match self.clocks.entry(i).or_default().step(t, pct, surf, last) {
                Some(x) => self.laps.insert(i, x),
                None => self.laps.remove(&i),
            };
        }
    }

    /// Le auto con posizione e distacchi come in Classifica (25/12/2026: li usa anche l'ingegnere)
    fn cars(&self, s: &mut irsdk::Irsdk, me: usize, session: &str) -> (Vec<Car>, i32) {
        let idxs: Vec<usize> = DRIVERS.lock().unwrap().list.iter().map(|d| d.idx).collect();
        let results = RESULTS.lock().unwrap().clone();
        let mut cars = vec![];
        for i in idxs {
            let gi = |s: &mut irsdk::Irsdk, k: &str, no: i32| s.get_at(k, i).map(|v| v.as_i32()).unwrap_or(no);
            let gf = |s: &mut irsdk::Irsdk, k: &str| s.get_at(k, i).map(|v| v.as_f64() as f32).unwrap_or(0.0);
            let (r_best, r_last, r_pos) = results.get(&i).copied().unwrap_or((0.0, 0.0, 0));
            let (pos, best, last) = (gi(s, "CarIdxPosition", 0), gf(s, "CarIdxBestLapTime"), gf(s, "CarIdxLastLapTime"));
            let (last, dirty) = self.laps.get(&i).copied().unwrap_or((if last > 0.0 { last } else { r_last }, false));
            cars.push(Car {
                i,
                pos: if pos > 0 { pos } else { r_pos },
                cpos: gi(s, "CarIdxClassPosition", 0),
                lap: gi(s, "CarIdxLap", 0),
                lapc: gi(s, "CarIdxLapCompleted", 0),
                f2: gf(s, "CarIdxF2Time"),
                last,
                dirty,
                best: if best > 0.0 && r_best > 0.0 { best.min(r_best) } else { best.max(r_best) },
                pit: s.get_at("CarIdxOnPitRoad", i).map(|v| v.as_bool()).unwrap_or(false),
                surf: gi(s, "CarIdxTrackSurface", -1),
                prog: self.timing.progress(i).unwrap_or(-1.0),
                ..Default::default()
            });
        }
        let state = s.get("SessionState").map(|v| v.as_i32()).unwrap_or(0);
        live_order(&mut cars, &self.timing, &Slow { session: session.into(), session_state: state, me: me as i32, ..Default::default() });
        (cars, state)
    }

    /// Per il sito, ogni 2 secondi. `stops`: soste fatte da ogni auto (dalla storia della gara)
    pub fn snapshot(&self, s: &mut irsdk::Irsdk, me: usize, session: &str, stops: &HashMap<usize, usize>) -> Value {
        let list = DRIVERS.lock().unwrap().list.clone();
        let (cars, state) = self.cars(s, me, session);
        field_json(&list, &cars, me, session == "Race" && state >= 4, stops)
    }

    /// 25/12/2026 · in gara, posizioni e distacchi per l'ingegnere, il muretto e i momenti: gli stessi della Classifica.
    /// Fuori dalla gara è vuoto (lì valgono i dati ufficiali di iRacing).
    pub fn live(&self, s: &mut irsdk::Irsdk, me: usize, session: &str) -> Live {
        if session != "Race" {
            return Live::default();
        }
        let (cars, _) = self.cars(s, me, session);
        Live::from_cars(&cars, me, |a, b| self.timing.gap(a, b))
    }
}

/// Una fotografia della gara vista da `me`
#[derive(Default, Clone)]
pub struct Live {
    cars: HashMap<usize, LiveCar>,
}

#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct LiveCar {
    pub pos: i32,
    pub cpos: i32,
    /// giri fatti + punto del giro; None = mai vista in pista
    pub prog: Option<f64>,
    /// secondi dal primo
    pub f2: f32,
    /// secondi da te: positivo = è davanti, negativo = è dietro
    pub gap: Option<f32>,
}

impl Live {
    pub(super) fn from_cars(cars: &[Car], me: usize, gap: impl Fn(usize, usize) -> Option<f32>) -> Live {
        let my_pos = cars.iter().find(|c| c.i == me).map_or(0, |c| c.pos);
        let one = |c: &Car| {
            let g = match (c.pos, my_pos) {
                _ if c.i == me => Some(0.0),
                (p, m) if p <= 0 || m <= 0 => None,
                (p, m) if p < m => gap(c.i, me),
                _ => gap(me, c.i).map(|g| -g),
            };
            (c.i, LiveCar { pos: c.pos, cpos: c.cpos, prog: (c.prog >= 0.0).then_some(c.prog), f2: c.f2, gap: g })
        };
        Live { cars: cars.iter().map(one).collect() }
    }

    pub fn get(&self, i: usize) -> Option<LiveCar> {
        self.cars.get(&i).copied()
    }

    /// posizione dell'auto (0 = non si sa)
    pub fn pos(&self, i: usize) -> i32 {
        self.get(i).map_or(0, |c| c.pos)
    }

    /// l'auto in posizione `p`, con il distacco da te
    pub fn at(&self, p: i32) -> Option<(usize, LiveCar)> {
        self.cars.iter().find(|(_, c)| p > 0 && c.pos == p).map(|(i, c)| (*i, *c))
    }

    pub fn is_empty(&self) -> bool {
        self.cars.is_empty()
    }
}

/// `{ cls: [{ id, name, color }], cars: [{ n, name, c, p, cp, … }] }`: i campi vuoti non si mandano, per pesare poco
fn field_json(list: &[Driver], cars: &[Car], me: usize, race: bool, stops: &HashMap<usize, usize>) -> Value {
    let mine = cars.iter().find(|c| c.i == me).map(|c| c.prog).filter(|p| *p >= 0.0);
    let mut cls: BTreeMap<i32, Value> = BTreeMap::new();
    let mut out: Vec<(i32, Value)> = vec![];
    for (d, c) in cars.iter().filter_map(|c| list.iter().find(|d| d.idx == c.i).map(|d| (d, c))) {
        // iscritti mai entrati: né posizione né giri
        if d.number.is_empty() || (c.pos <= 0 && c.surf < 0 && c.i != me) {
            continue;
        }
        cls.entry(d.class_id).or_insert_with(|| json!({ "id": d.class_id, "name": d.class_name, "color": d.class_color }));
        let mut o = Map::new();
        o.insert("n".into(), json!(d.number));
        o.insert("name".into(), json!(if d.name.is_empty() { &d.team } else { &d.name }));
        o.insert("c".into(), json!(d.class_id));
        o.insert("p".into(), json!(c.pos.max(0)));
        o.insert("cp".into(), json!(c.cpos.max(0)));
        let mut put = |k: &str, v: Value| {
            o.insert(k.into(), v);
        };
        if c.last > 0.0 {
            put("last", json!(r3(c.last)));
        }
        if c.dirty {
            put("dirty", json!(true));
        }
        if c.best > 0.0 {
            put("best", json!(r3(c.best)));
        }
        if c.i == me {
            put("me", json!(true));
        }
        if d.rare {
            put("rare", json!(true));
        }
        if c.surf < 0 {
            put("out", json!(true));
        } else if c.pit {
            put("pit", json!(true));
        }
        if race {
            put("st", json!(stops.get(&c.i).copied().unwrap_or(0)));
            if let Some(g) = c.gap {
                put("gap", json!(r1(g)));
            } else if c.prog >= 0.0 {
                // distacco in giri dal primo della classe
                let first = cars.iter().filter(|x| x.cpos == 1 && list.iter().any(|y| y.idx == x.i && y.class_id == d.class_id)).map(|x| x.prog).next();
                if let Some(n) = first.map(|f| (f - c.prog).floor() as i32).filter(|n| *n >= 1) {
                    put("down", json!(n));
                }
            }
        }
        // vicini in pista: solo chi è sull'asfalto e non ai box
        if let (Some(rel), true, Some(m)) = (c.rel, c.surf >= 0 && !c.pit, mine) {
            if c.i != me && rel.abs() < 60.0 {
                put("rel", json!(r1(rel)));
                let k = if race && c.prog >= 0.0 { laps_apart(m, c.prog) } else { 0 };
                if k != 0 {
                    put("lk", json!(k));
                }
            }
        }
        out.push((if c.pos > 0 { c.pos } else { 999 }, Value::Object(o)));
    }
    out.sort_by_key(|x| x.0);
    json!({ "race": race, "cls": cls.into_values().collect::<Vec<_>>(), "cars": out.into_iter().map(|x| x.1).collect::<Vec<_>>() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(idx: usize, n: &str, class: i32, rare: bool) -> Driver {
        Driver { idx, number: n.into(), name: format!("P. {n}"), class_id: class, class_name: format!("C{class}"), rare, ..Default::default() }
    }

    #[test]
    fn giri_di_differenza() {
        assert_eq!(laps_apart(10.95, 11.02), 0); // davanti, appena passato il traguardo
        assert_eq!(laps_apart(11.02, 10.95), 0);
        assert_eq!(laps_apart(10.50, 9.55), -1); // doppiato appena davanti
        assert_eq!(laps_apart(10.50, 11.45), 1); // ci doppia, appena dietro
        assert_eq!(laps_apart(10.50, 12.52), 2);
    }

    #[test]
    fn classifica_per_il_sito() {
        let list = vec![d(1, "7", 1, false), d(2, "112", 1, true), d(3, "88", 1, false), d(4, "5", 2, false), d(5, "99", 2, false)];
        let car = |i, pos, cpos, prog, gap, rel| Car { i, pos, cpos, prog, gap, rel, surf: 3, last: 123.4567, best: 122.0, ..Default::default() };
        let mut cars = vec![
            car(2, 2, 2, 10.5, Some(24.12), Some(0.0)),
            car(1, 1, 1, 10.7, Some(0.0), Some(24.12)),
            car(3, 3, 3, 9.55, None, Some(5.96)),
            car(4, 4, 1, 9.4, Some(0.0), Some(-12.0)),
            Car { i: 5, surf: -1, prog: -1.0, ..Default::default() }, // mai entrato
        ];
        cars[1].pit = true;
        let j = field_json(&list, &cars, 2, true, &HashMap::from([(2, 1)]));
        let c = j["cars"].as_array().unwrap();
        assert_eq!(c.iter().map(|x| x["n"].as_str().unwrap()).collect::<Vec<_>>(), ["7", "112", "88", "5"]);
        assert_eq!(j["cls"].as_array().unwrap().len(), 2);
        // il primo è ai box: niente «vicino in pista»
        assert_eq!((c[0]["pit"].as_bool(), c[0]["rel"].is_null()), (Some(true), true));
        assert_eq!((c[1]["me"].as_bool(), c[1]["rare"].as_bool(), c[1]["st"].as_i64(), c[1]["gap"].as_f64()), (Some(true), Some(true), Some(1), Some(24.1)));
        // doppiato davanti in pista: un giro dal primo e un giro da noi
        assert_eq!((c[2]["down"].as_i64(), c[2]["lk"].as_i64(), c[2]["rel"].as_f64()), (Some(1), Some(-1), Some(6.0)));
        assert_eq!(c[1]["last"].as_f64(), Some(123.457));
        // fuori gara: niente soste, distacchi e giri
        let j = field_json(&list, &cars, 2, false, &HashMap::new());
        assert!(j["cars"].as_array().unwrap().iter().all(|x| x["st"].is_null() && x["gap"].is_null() && x["lk"].is_null()));
    }

    #[test]
    fn sessanta_auto_pesano_poco() {
        let list: Vec<Driver> = (0..60).map(|i| Driver { name: "G. Giampuzzo Rossi".into(), ..d(i, &format!("{}", 100 + i), 1, false) }).collect();
        let cars: Vec<Car> = (0..60).map(|i| Car { i, pos: i as i32 + 1, cpos: i as i32 + 1, prog: 9.0, gap: Some(100.1), rel: Some(33.3), surf: 3, last: 123.456, best: 122.345, ..Default::default() }).collect();
        let n = field_json(&list, &cars, 0, true, &HashMap::new()).to_string().len();
        println!("60 auto: {n} byte");
        assert!(n < 9000, "{n} byte");
    }
}
