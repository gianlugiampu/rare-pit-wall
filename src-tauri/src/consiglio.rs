//! S3 (30/12/2026, bozza A approvata da Gianluca) · Consiglio di assetto: una modifica alla volta, con il perché.
//! Qui ci sono le regole e la prova in corso; commenti, pista e comandi sono in assetto.rs.
//! FIA F4: i versi delle regolazioni vengono dal manuale iRacing V3 (docs/claude/piano-setup.md del sito);
//! l'ordine e la grandezza dei passi sono una scelta nostra, da rivedere con l'esperienza dei piloti.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, String>;

/// CarID iRacing della FIA F4: l'unica auto con le regole, per ora
pub const F4: i64 = 148;
/// giri puliti da fare prima di giudicare
pub const LAPS: u32 = 5;
/// una modifica scartata non si ripropone per un giorno, una al limite per un mese
const DAY: u64 = 86_400;
/// scelte delle molle (N/mm): le prime tre viste nei setup veri, le altre dal manuale (500–1000 lb/in)
const SPRINGS: [f64; 6] = [88.0, 106.0, 124.0, 140.0, 158.0, 175.0];

struct Adj {
    id: &'static str,
    name: &'static str,
    /// dove si trova nel garage
    path: &'static str,
    keys: &'static [&'static str],
    step: f64,
    min: f64,
    max: f64,
    unit: &'static str,
    dec: usize,
}

const NO: f64 = f64::INFINITY;
const ADJ: [Adj; 12] = [
    Adj { id: "farb", name: "Barra antirollio anteriore", path: "Chassis, Front, ARB Blade", keys: &["Chassis > Front > ArbBlade"], step: 1.0, min: 1.0, max: 5.0, unit: "", dec: 0 },
    Adj { id: "rarb", name: "Barra antirollio posteriore", path: "Chassis, Rear, ARB Blade", keys: &["Chassis > Rear > ArbBlade"], step: 1.0, min: 1.0, max: 5.0, unit: "", dec: 0 },
    // il manuale non dice i limiti delle ali e dei freni: se la modifica non si può fare lo dice il pilota
    Adj { id: "fw", name: "Ala anteriore", path: "Tires & Aero, Front Mainplane Angle", keys: &["TiresAero > Aero > FrontMainplaneAngle"], step: 1.0, min: 0.0, max: NO, unit: "°", dec: 0 },
    Adj { id: "rw", name: "Ala posteriore", path: "Tires & Aero, Rear Wing Angle", keys: &["TiresAero > Aero > RearWingAngle"], step: 2.0, min: 0.0, max: NO, unit: "°", dec: 0 },
    Adj { id: "bias", name: "Ripartizione dei freni", path: "Chassis, Front, Brake Pressure Bias", keys: &["Chassis > Front > BrakePressureBias"], step: 0.5, min: 0.0, max: 100.0, unit: "%", dec: 1 },
    Adj { id: "rcomp", name: "Compressione ammortizzatori posteriori", path: "Chassis, Rear, Damper Compression Stiffness", keys: &["Chassis > Rear > DamperCompressionStiffness"], step: 1.0, min: 1.0, max: 10.0, unit: " clic", dec: 0 },
    Adj { id: "fcomp", name: "Compressione ammortizzatori anteriori", path: "Chassis, Front, Damper Compression Stiffness", keys: &["Chassis > Front > DamperCompressionStiffness"], step: 1.0, min: 1.0, max: 10.0, unit: " clic", dec: 0 },
    Adj { id: "rreb", name: "Estensione ammortizzatori posteriori", path: "Chassis, Rear, Damper Rebound Stiffness", keys: &["Chassis > Rear > DamperReboundStiffness"], step: 1.0, min: 1.0, max: 10.0, unit: " clic", dec: 0 },
    Adj { id: "push", name: "Puntone anteriore", path: "Chassis, Front, Pushrod Offset", keys: &["Chassis > Front > PushrodOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1 },
    Adj { id: "rpush", name: "Puntone posteriore", path: "Chassis, Rear, Pushrod Offset", keys: &["Chassis > Rear > PushrodOffset"], step: 1.0, min: -NO, max: NO, unit: " mm", dec: 1 },
    Adj { id: "rspr", name: "Molle posteriori", path: "Chassis, Left Rear e Right Rear, Spring Rate", keys: &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], step: 18.0, min: 88.0, max: 175.0, unit: " N/mm", dec: 0 },
    Adj { id: "fspr", name: "Molle anteriori", path: "Chassis, Left Front e Right Front, Spring Rate", keys: &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], step: 18.0, min: 88.0, max: 175.0, unit: " N/mm", dec: 0 },
];

const HEIGHT: &str = "Dopo il cambio rimetti le altezze di prima con i puntoni (minimo 20 mm davanti, 30 dietro).";

struct Rule {
    adj: &'static str,
    dir: f64,
    why: &'static str,
    lose: &'static str,
}
const fn r(adj: &'static str, dir: f64, why: &'static str, lose: &'static str) -> Rule {
    Rule { adj, dir, why, lose }
}
const RARB_SOFT: Rule = r("rarb", -1.0, "Più morbida dietro: le posteriori tengono di più.", "L'auto risponde più piano nei cambi di direzione.");
const RSPR_SOFT: Rule = r("rspr", -1.0, "Molle più morbide: più presa quando apri il gas.", "L'auto si muove di più nel veloce.");
const RCOMP_SOFT: Rule = r("rcomp", -1.0, "Più morbidi dietro: più presa in uscita quando apri il gas.", "Posteriore meno pronto nei cambi di direzione.");

/// (problema, strade in ordine)
const RULES: [(&str, &[Rule]); 10] = [
    ("under_slow", &[
        r("farb", -1.0, "Più morbida davanti: le anteriori tengono di più nelle curve lente.", "Sterzo un po' meno pronto e più rollio nel veloce."),
        r("rarb", 1.0, "Più rigida dietro: il posteriore aiuta l'auto a girare.", "Meno presa dietro, soprattutto in uscita."),
        r("fspr", -1.0, "Molle più morbide: più presa meccanica davanti.", "L'auto si muove di più nel veloce."),
    ]),
    ("under_fast", &[
        r("fw", 1.0, "Più carico davanti: è la regolazione più forte nelle curve veloci.", "Il posteriore diventa più leggero nel veloce."),
        r("rw", -1.0, "Meno carico dietro: l'anteriore pesa di più nel veloce, e in rettilineo guadagni.", "Posteriore più leggero nei curvoni."),
    ]),
    ("over_slow", &[RARB_SOFT, RSPR_SOFT]),
    ("over_fast", &[
        r("rw", 1.0, "Più carico dietro: il posteriore è più fermo nel veloce.", "Meno velocità in rettilineo."),
        r("fw", -1.0, "Meno carico davanti: l'equilibrio torna verso il posteriore.", "Un po' meno velocità in tutte le curve veloci."),
    ]),
    ("brake", &[
        r("bias", 1.0, "Più freno davanti: il posteriore resta più fermo in frenata.", "Le anteriori si bloccano più facilmente."),
        r("rreb", 1.0, "Il posteriore si alza più piano quando freni: frenata più stabile.", "Troppa può staccare la gomma da terra sulle buche."),
    ]),
    ("lock", &[r("bias", -1.0, "Meno freno davanti: le anteriori si bloccano più tardi.", "Il posteriore è un po' meno stabile in frenata.")]),
    ("traction", &[RCOMP_SOFT, RARB_SOFT, RSPR_SOFT]),
    ("bottom", &[
        r("push", 1.0, "Alza l'auto davanti: il fondo tocca di meno.", "Meno carico davanti: può comparire sottosterzo nel veloce."),
        r("fspr", 1.0, "Molle più rigide: l'auto si abbassa meno in velocità.", "Meno presa sullo sconnesso."),
    ]),
    // tocca dietro: le stesse due strade, sull'altro asse
    ("bottom_rear", &[
        r("rpush", 1.0, "Alza l'auto dietro: il fondo tocca di meno.", "Il posteriore può diventare più leggero nel veloce. L'altezza dietro non può superare 40 mm."),
        r("rspr", 1.0, "Molle più rigide: l'auto si abbassa meno in velocità.", "Meno trazione in uscita dalle curve lente."),
    ]),
    ("kerb", &[r("fcomp", -1.0, "Più morbidi davanti: più presa e colpi più dolci.", "Inserimento un po' meno pronto."), RCOMP_SOFT]),
];

fn adj(id: &str) -> Option<&'static Adj> {
    ADJ.iter().find(|a| a.id == id)
}

/// Primo numero di un valore iRacing: «-17.0 mm» → -17
pub fn num(s: &str) -> Option<f64> {
    let t: String = s.trim().trim_start_matches('+').chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).collect();
    t.parse().ok()
}

impl Adj {
    /// valore di adesso; a destra e a sinistra diversi (o voce mancante) = non si consiglia
    fn read(&self, v: &Values, bias: Option<f32>) -> Option<f64> {
        if self.id == "bias" {
            // la ripartizione si cambia anche in macchina: vale quella che usa l'auto
            if let Some(b) = bias {
                return Some((b as f64 * 10.0).round() / 10.0);
            }
        }
        let mut it = self.keys.iter().map(|k| v.get(*k).and_then(|x| num(x)));
        let first = it.next()??;
        it.all(|x| x == Some(first)).then_some(first)
    }

    fn target(&self, from: f64, dir: f64) -> Option<f64> {
        let to = if self.id.ends_with("spr") {
            // lo scatto dopo tra quelli che esistono
            if dir > 0.0 { SPRINGS.iter().copied().find(|x| *x > from + 5.0)? } else { SPRINGS.iter().rev().copied().find(|x| *x < from - 5.0)? }
        } else if self.id == "rw" && dir < 0.0 {
            // vicino allo zero basta quello che resta
            if from < 1.0 { return None } else { (from - self.step).max(0.0) }
        } else {
            from + dir * self.step
        };
        (to >= self.min - 1e-6 && to <= self.max + 1e-6).then_some(to)
    }

    fn show(&self, x: f64, unit: bool) -> String {
        format!("{x:.*}{}", self.dec, if unit { self.unit } else { "" }).replace('.', ",")
    }

    /// parole per la voce: «106 newton»… bastano i numeri
    fn say(&self, x: f64) -> String {
        format!("{x:.*}", self.dec).replace(',', ".").trim_end_matches(".0").replace('.', ",").replace('-', "meno ")
    }
}

/// Una strada da proporre
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Opt {
    pub id: &'static str,
    pub name: &'static str,
    pub path: &'static str,
    /// da → a, già scritti
    pub from: String,
    pub to: String,
    pub why: &'static str,
    pub lose: String,
    #[serde(skip)]
    pub say: String,
    #[serde(skip)]
    pub nums: (f64, f64),
    /// S6: cosa ne sa il team (None = il sito non ha ancora risposto)
    pub team: Option<crate::condivisi::Line>,
}

/// La prova in corso
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Trial {
    pub car: i64,
    pub track: i64,
    /// commento da cui nasce (vuoto = dalla telemetria)
    pub note: String,
    pub problem: String,
    pub title: String,
    /// dove guardare se migliora
    pub watch: String,
    pub adj: String,
    pub from: f64,
    pub to: f64,
    /// setup di partenza: serve a vedere se è cambiato anche altro
    base: Values,
    /// letto da iRacing il valore nuovo
    pub set: bool,
    pub laps: u32,
    /// non è andata meglio: si aspetta che rimetta il valore di prima
    pub back: bool,
    pub others: bool,
    /// S4: quando è cominciata, commento e punto del giro (per confrontare i giri prima e dopo)
    pub at: u64,
    pub said: crate::assetto::Said,
    pub pct: Option<f64>,
    /// parere del pilota: "yes" | "eq" | "no", vuoto = non ancora detto
    pub feel: String,
}

/// Una prova finita
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Try {
    pub at: u64,
    pub car: i64,
    pub track: i64,
    pub note: String,
    pub problem: String,
    pub adj: String,
    pub from: f64,
    pub to: f64,
    /// "yes" | "eq" | "no" | "lim"
    pub result: String,
    /// S4: cosa diceva il confronto (vuoto = non c'era) e il parere del pilota
    pub verdict: String,
    pub feel: String,
    /// S6: già sul sito, o da non mandare
    pub sent: bool,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Book {
    pub trial: Option<Trial>,
    pub tries: Vec<Try>,
}

/// A chi e a cosa serve il consiglio
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub car: i64,
    pub track: i64,
    pub values: &'a Values,
    pub bias: Option<f32>,
    pub fixed: bool,
    pub at: u64,
}

/// Voci che cambiano da sole insieme alla modifica
fn derived(key: &str, id: &str) -> bool {
    const ALWAYS: [&str; 5] = ["CornerWeight", "RideHeight", "AeroCalculator", "FuelLevel", "CrossWeight"];
    const HEIGHTS: [&str; 4] = ["PushrodOffset", "Camber", "Caster", "ToeIn"];
    ALWAYS.iter().any(|x| key.contains(x)) || (matches!(id, "push" | "rpush" | "fspr" | "rspr") && HEIGHTS.iter().any(|x| key.contains(x)))
}

impl Book {
    /// Le strade per un problema, in ordine: via quelle al limite, già provate senza risultato o che non si leggono
    pub fn options(&self, problem: &str, n: &Now) -> Vec<Opt> {
        let rules = RULES.iter().find(|(k, _)| *k == problem).map(|(_, r)| *r).unwrap_or(&[]);
        rules
            .iter()
            .filter(|r| !n.fixed || r.adj == "bias")
            .filter_map(|r| {
                let a = adj(r.adj)?;
                let from = a.read(n.values, n.bias)?;
                let to = a.target(from, r.dir)?;
                let tried = self.tries.iter().any(|t| {
                    let same = t.car == n.car && t.adj == r.adj && (t.to - t.from) * r.dir > 0.0 && (t.from - from).abs() < a.step * 0.4;
                    let age = n.at.saturating_sub(t.at);
                    same && match t.result.as_str() {
                        "lim" => age < 30 * DAY,
                        "eq" | "no" => t.track == n.track && t.problem == problem && age < DAY,
                        _ => false,
                    }
                });
                if tried {
                    return None;
                }
                let lose = if r.adj.ends_with("spr") { format!("{} {HEIGHT}", r.lose) } else { r.lose.to_string() };
                Some(Opt {
                    id: a.id,
                    name: a.name,
                    path: if n.fixed { "In macchina, con i tasti del bilanciamento freni" } else { a.path },
                    from: a.show(from, false),
                    to: a.show(to, true),
                    why: r.why,
                    lose,
                    say: format!("{}: da {} a {}", a.name, a.say(from), a.say(to)),
                    nums: (from, to),
                    team: None,
                })
            })
            .collect()
    }

    fn log(&mut self, t: Try) {
        self.tries.push(t);
        let n = self.tries.len().saturating_sub(300);
        self.tries.drain(..n);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start(&mut self, o: &Opt, n: &Now, problem: &str, note: &str, title: &str, watch: &str, said: &crate::assetto::Said, pct: Option<f64>) {
        self.trial = Some(Trial {
            car: n.car,
            track: n.track,
            note: note.into(),
            problem: problem.into(),
            title: title.into(),
            watch: watch.into(),
            adj: o.id.into(),
            from: o.nums.0,
            to: o.nums.1,
            base: n.values.clone(),
            at: n.at,
            said: said.clone(),
            pct,
            ..Default::default()
        });
    }

    /// Modifica impossibile: si salta
    pub fn limit(&mut self, o: &Opt, n: &Now, problem: &str, note: &str) {
        self.log(Try { at: n.at, car: n.car, track: n.track, note: note.into(), problem: problem.into(), adj: o.id.into(), from: o.nums.0, to: o.nums.1, result: "lim".into(), ..Default::default() });
    }

    /// Prova di questa pista e di quest'auto
    pub fn running(&self, car: i64, track: i64) -> Option<&Trial> {
        self.trial.as_ref().filter(|t| t.car == car && t.track == track)
    }

    /// Setup letto da iRacing: cambio fatto, tolto o rimesso com'era. true = qualcosa è cambiato
    pub fn read(&mut self, car: i64, track: i64, values: &Values, bias: Option<f32>) -> bool {
        let Some(t) = self.trial.as_mut().filter(|t| t.car == car && t.track == track) else { return false };
        let Some(a) = adj(&t.adj) else { return false };
        let Some(x) = a.read(values, bias) else { return false };
        let tol = a.step * 0.4;
        if t.back {
            if (x - t.from).abs() < tol {
                self.trial = None;
                return true;
            }
            return false;
        }
        let set = (x - t.from) * (t.to - t.from).signum() >= tol;
        let others = t.base.keys().chain(values.keys()).any(|k| !a.keys.contains(&k.as_str()) && !derived(k, a.id) && t.base.get(k) != values.get(k));
        let changed = set != t.set || others != t.others || (set && (x - t.to).abs() > 1e-6);
        if set != t.set || (set && (x - t.to).abs() > tol) {
            t.laps = 0; // i giri valgono solo con lo stesso valore
        }
        if set {
            t.to = x; // il valore che ha messo davvero
        }
        (t.set, t.others) = (set, others);
        changed
    }

    /// Un giro pulito con la modifica montata
    pub fn lap(&mut self, car: i64, track: i64) -> bool {
        match self.trial.as_mut().filter(|t| t.car == car && t.track == track && t.set && !t.back) {
            Some(t) => {
                t.laps += 1;
                true
            }
            None => false,
        }
    }

    /// Parere del pilota: "yes" | "eq" | "no"; "" = fa altri giri. false = non c'è niente da giudicare
    pub fn feel(&mut self, feel: &str, car: i64, track: i64) -> bool {
        let Some(t) = self.trial.as_mut().filter(|t| t.car == car && t.track == track && t.set && !t.back) else { return false };
        if feel.is_empty() {
            t.laps = 0;
        } else if t.laps == 0 && t.feel.is_empty() || !["yes", "eq", "no"].contains(&feel) {
            return false;
        }
        t.feel = feel.into();
        true
    }

    /// Il pilota decide: si tiene, oppure si rimette com'era. None = la modifica non è montata
    pub fn decide(&mut self, keep: bool, verdict: &str, car: i64, track: i64, at: u64) -> Option<Trial> {
        let t = self.running(car, track).filter(|t| t.set && !t.back)?.clone();
        let result = if keep { "yes" } else if t.feel == "eq" { "eq" } else { "no" };
        self.log(Try { at, car, track, note: t.note.clone(), problem: t.problem.clone(), adj: t.adj.clone(), from: t.from, to: t.to, result: result.into(), verdict: verdict.into(), feel: t.feel.clone(), sent: false });
        if keep {
            self.trial = None;
        } else if let Some(x) = self.trial.as_mut() {
            x.back = true;
        }
        Some(t)
    }

    /// Problema segnalato (o visto) a quest'ora: risolto dopo?
    pub fn solved_after(&self, problem: &str, car: i64, track: i64, at: i64) -> bool {
        self.tries.iter().any(|t| t.problem == problem && t.car == car && t.track == track && t.result == "yes" && t.at as i64 > at)
    }

    /// Prove dell'ultimo giorno su questa pista, le più recenti prima: (modifica, com'è andata)
    pub fn history(&self, car: i64, track: i64, now: u64) -> Vec<(String, &'static str)> {
        self.tries
            .iter()
            .rev()
            .filter(|t| t.car == car && t.track == track && now.saturating_sub(t.at) < DAY)
            .filter_map(|t| {
                let a = adj(&t.adj)?;
                let r = match t.result.as_str() {
                    "yes" => "Tenuta",
                    "eq" => "Uguale, tolta",
                    "no" => "Tolta",
                    _ => "Al limite, saltata",
                };
                Some((format!("{}: {} diventa {}", a.name, a.show(t.from, false), a.show(t.to, true)), r))
            })
            .collect()
    }
}

impl Trial {
    /// setup di partenza della prova
    pub fn before(&self) -> &Values {
        &self.base
    }
    /// L'uscita è con il setup di prima (false) o con quello nuovo (true)? None = un altro setup
    pub fn side(&self, d: &crate::diagnosi::Diag) -> Option<bool> {
        let a = adj(&self.adj)?;
        let x = a.read(&d.values, (d.bias > 0.0).then_some(d.bias))?;
        let near = |y: f64| (x - y).abs() < a.step * 0.4;
        if near(self.to) {
            return Some(true);
        }
        let same = self.base.keys().chain(d.values.keys()).all(|k| a.keys.contains(&k.as_str()) || derived(k, a.id) || self.base.get(k) == d.values.get(k));
        (near(self.from) && same).then_some(false)
    }
    pub fn json(&self, fixed: bool) -> serde_json::Value {
        let Some(a) = adj(&self.adj) else { return serde_json::Value::Null };
        serde_json::json!({
            "title": self.title, "watch": self.watch, "name": a.name, "path": if fixed { "In macchina, con i tasti del bilanciamento freni" } else { a.path },
            "from": a.show(self.from, self.back), "to": a.show(self.to, true), "set": self.set, "laps": self.laps, "need": LAPS, "back": self.back, "feel": self.feel, "others": self.others,
        })
    }
    pub fn say(&self) -> String {
        let Some(a) = adj(&self.adj) else { return String::new() };
        if self.back {
            return format!("Prima rimetti {} a {}", a.name.to_lowercase(), a.say(self.from));
        }
        format!("{}: da {} a {}", a.name, a.say(self.from), a.say(self.to))
    }
    /// perché e cosa si può perdere
    pub fn reason(&self) -> String {
        RULES
            .iter()
            .filter(|(k, _)| *k == self.problem)
            .flat_map(|(_, r)| r.iter())
            .find(|r| r.adj == self.adj)
            .map(|r| format!("{} {}", r.why, r.lose))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Values {
        // valori di un setup vero di F4, senza dati personali
        [
            ("Chassis > Front > ArbBlade", "5"),
            ("Chassis > Rear > ArbBlade", "3"),
            ("TiresAero > Aero > FrontMainplaneAngle", "2 deg"),
            ("TiresAero > Aero > RearWingAngle", "10 deg"),
            ("Chassis > Front > BrakePressureBias", "57.2%"),
            ("Chassis > Rear > DamperCompressionStiffness", "+10 clicks"),
            ("Chassis > Front > DamperCompressionStiffness", "+7 clicks"),
            ("Chassis > Rear > DamperReboundStiffness", "+10 clicks"),
            ("Chassis > Front > PushrodOffset", "7.0 mm"),
            ("Chassis > Rear > PushrodOffset", "-17.0 mm"),
            ("Chassis > LeftRear > SpringRate", "106 N/mm"),
            ("Chassis > RightRear > SpringRate", "106 N/mm"),
            ("Chassis > LeftFront > SpringRate", "106 N/mm"),
            ("Chassis > RightFront > SpringRate", "106 N/mm"),
            ("Chassis > LeftFront > RideHeight", "20.1 mm"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .into()
    }
    fn now(v: &Values) -> Now<'_> {
        Now { car: F4, track: 1, values: v, bias: None, fixed: false, at: 1_000_000 }
    }
    fn ids(o: &[Opt]) -> Vec<&'static str> {
        o.iter().map(|x| x.id).collect()
    }

    #[test]
    fn strade_e_limiti() {
        let (b, mut v) = (Book::default(), setup());
        let o = b.options("under_slow", &now(&v));
        assert_eq!(ids(&o), ["farb", "rarb", "fspr"]);
        assert_eq!((o[0].from.as_str(), o[0].to.as_str()), ("5", "4"));
        assert_eq!((o[2].from.as_str(), o[2].to.as_str()), ("106", "88 N/mm"));
        assert!(o[2].lose.contains("altezze"));
        // estensione posteriore già a 10: resta solo la ripartizione
        let o = b.options("brake", &now(&v));
        assert_eq!((ids(&o), o[0].to.as_str()), (vec!["bias"], "57,7%"));
        assert_eq!(o[0].say, "Ripartizione dei freni: da 57,2 a 57,7");
        // ogni regola usa una regolazione che esiste e si legge
        for (k, r) in &RULES {
            assert!(!b.options(k, &now(&v)).is_empty(), "{k}");
            assert!(r.iter().all(|r| adj(r.adj).is_some_and(|a| a.read(&v, None).is_some())), "{k}");
        }
        assert_eq!(b.options("bottom_rear", &now(&v))[0].to, "-16,0 mm");
        // barra al minimo, molle al minimo, ala a zero
        v.insert("Chassis > Front > ArbBlade".into(), "1".into());
        v.insert("Chassis > LeftFront > SpringRate".into(), "88 N/mm".into());
        assert_eq!(ids(&b.options("under_slow", &now(&v))), ["rarb"]); // molle diverse a destra e a sinistra: non si toccano
        v.insert("Chassis > RightFront > SpringRate".into(), "88 N/mm".into());
        assert_eq!(ids(&b.options("under_slow", &now(&v))), ["rarb"]);
        v.insert("TiresAero > Aero > RearWingAngle".into(), "0 deg".into());
        assert_eq!(ids(&b.options("under_fast", &now(&v))), ["fw"]);
        v.insert("TiresAero > Aero > RearWingAngle".into(), "1 deg".into());
        assert_eq!(b.options("under_fast", &now(&v))[1].to, "0°");
        // setup fisso: solo i freni
        let f = Now { fixed: true, bias: Some(57.24), ..now(&v) };
        assert_eq!(ids(&b.options("lock", &f)), ["bias"]);
        assert!(b.options("under_slow", &f).is_empty());
    }

    #[test]
    fn una_prova_per_volta() {
        let (mut b, base) = (Book::default(), setup());
        let n = now(&base);
        let o = b.options("under_slow", &n);
        b.start(&o[0], &n, "under_slow", "nota1", "Curva 5", "Curva 5", &Default::default(), None);
        // niente ancora cambiato: non si contano giri e non si giudica
        assert!(!b.read(F4, 1, &base, None) && !b.lap(F4, 1) && !b.feel("yes", F4, 1) && b.decide(true, "", F4, 1, 5).is_none());
        let mut v = base.clone();
        v.insert("Chassis > Front > ArbBlade".into(), "4".into());
        v.insert("Chassis > LeftFront > RideHeight".into(), "20.4 mm".into());
        assert!(b.read(F4, 1, &v, None));
        assert!(b.trial.as_ref().is_some_and(|t| t.set && !t.others)); // l'altezza cambia da sola
        assert!(!b.read(F4, 1, &v, None));
        // un'altra modifica insieme: si avvisa
        v.insert("TiresAero > Aero > RearWingAngle".into(), "8 deg".into());
        assert!(b.read(F4, 1, &v, None) && b.trial.as_ref().unwrap().others);
        // altra pista: non conta
        assert!(!b.lap(F4, 2) && b.lap(F4, 1));
        // parere, altri giri, di nuovo parere
        assert!(b.feel("yes", F4, 1) && b.feel("", F4, 1) && !b.feel("no", F4, 1) && b.lap(F4, 1) && b.feel("no", F4, 1));
        assert!(b.decide(false, "no", F4, 1, 1_000_000).is_some());
        assert!(b.decide(false, "no", F4, 1, 1_000_000).is_none()); // una volta sola
        assert!(b.trial.as_ref().unwrap().say().contains("rimetti barra antirollio anteriore a 5"));
        assert!(b.read(F4, 1, &base, None) && b.trial.is_none());
        assert_eq!(ids(&b.options("under_slow", &n)), ["rarb", "fspr"]);
        // il giorno dopo si può riprovare
        assert_eq!(b.options("under_slow", &Now { at: 1_000_000 + DAY, ..n }).len(), 3);
        // al limite: si salta anche per un altro problema e su un'altra pista
        let o = b.options("over_slow", &n);
        b.limit(&o[0], &n, "over_slow", "");
        assert_eq!(b.options("traction", &Now { track: 9, ..n }).iter().filter(|x| x.id == "rarb").count(), 0);
        // verso opposto: si può
        assert!(ids(&b.options("under_slow", &n)).contains(&"rarb"));
        // meglio: il commento è risolto
        let o = b.options("under_slow", &n);
        b.start(&o[0], &n, "under_slow", "nota1", "", "", &Default::default(), None);
        v = base.clone();
        v.insert("Chassis > Rear > ArbBlade".into(), "4".into());
        b.read(F4, 1, &v, None);
        b.lap(F4, 1);
        assert!(b.feel("yes", F4, 1) && b.decide(true, "yes", F4, 1, 1_000_001).is_some() && b.trial.is_none() && b.solved_after("under_slow", F4, 1, 900_000) && !b.solved_after("under_slow", F4, 1, 1_000_001));
        assert_eq!(b.history(F4, 1, 1_000_002)[0], ("Barra antirollio posteriore: 3 diventa 4".to_string(), "Tenuta"));
        assert_eq!(b.history(F4, 1, 1_000_002).len(), 3);
        // si salva e si rilegge
        let t = serde_json::to_string(&b).unwrap();
        assert_eq!(serde_json::from_str::<Book>(&t).unwrap().tries.len(), 3);
    }
}
