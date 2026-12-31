//! S5 (30/12/2026, bozza approvata da Gianluca: A, e B solo sulle piste nuove) · Setup di partenza della FIA F4.
//! I setup già usati su ogni pista vengono dai file di telemetria sul PC e dalle uscite dal vivo. Pista conosciuta: una
//! base e la scheda dei valori nell'ordine del garage. Pista nuova: due basi, più carico e più scarico, da provare.
//! La «pista simile» non si sceglie da sola: sui dati veri indovinava le ali 7 volte su 14 (docs/claude/piano-setup.md del sito).

use crate::consiglio::{num, Try, Values, F4};
use crate::diagnosi::Diag;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// i valori della scheda, per nome breve
pub type Sheet = BTreeMap<String, f64>;

struct Item {
    /// uguale a quello delle modifiche in consiglio.rs, dove c'è
    id: &'static str,
    name: &'static str,
    page: &'static str,
    keys: &'static [&'static str],
    unit: &'static str,
    dec: usize,
}
const fn i(id: &'static str, name: &'static str, page: &'static str, keys: &'static [&'static str], unit: &'static str, dec: usize) -> Item {
    Item { id, name, page, keys, unit, dec }
}
const AERO: &str = "Tires & Aero";
const FRONT: &str = "Chassis, Front";
const FW: &str = "Chassis, Left Front e Right Front";
const RW: &str = "Chassis, Left Rear e Right Rear";
const REAR: &str = "Chassis, Rear";
/// nell'ordine delle schermate del garage
const ITEMS: [Item; 20] = [
    i("cold", "Pressione a freddo, tutte", AERO, &["TiresAero > LeftFront > ColdPressure", "TiresAero > RightFront > ColdPressure", "TiresAero > LeftRear > ColdPressure", "TiresAero > RightRear > ColdPressure"], " kPa", 0),
    i("fw", "Ala anteriore", AERO, &["TiresAero > Aero > FrontMainplaneAngle"], "°", 0),
    i("rw", "Ala posteriore", AERO, &["TiresAero > Aero > RearWingAngle"], "°", 0),
    i("push", "Puntone anteriore", FRONT, &["Chassis > Front > PushrodOffset"], " mm", 1),
    i("farb", "Barra anteriore", FRONT, &["Chassis > Front > ArbBlade"], "", 0),
    i("fcomp", "Compressione anteriore", FRONT, &["Chassis > Front > DamperCompressionStiffness"], " clic", 0),
    i("freb", "Estensione anteriore", FRONT, &["Chassis > Front > DamperReboundStiffness"], " clic", 0),
    i("bias", "Ripartizione dei freni", FRONT, &["Chassis > Front > BrakePressureBias"], "%", 1),
    i("fspr", "Molle anteriori", FW, &["Chassis > LeftFront > SpringRate", "Chassis > RightFront > SpringRate"], " N/mm", 0),
    i("caster", "Caster", FW, &["Chassis > LeftFront > Caster", "Chassis > RightFront > Caster"], "°", 1),
    i("fcam", "Campanatura anteriore", FW, &["Chassis > LeftFront > Camber", "Chassis > RightFront > Camber"], "°", 1),
    i("ftoe", "Convergenza anteriore", FW, &["Chassis > LeftFront > ToeIn", "Chassis > RightFront > ToeIn"], " mm", 1),
    i("rspr", "Molle posteriori", RW, &["Chassis > LeftRear > SpringRate", "Chassis > RightRear > SpringRate"], " N/mm", 0),
    i("rcam", "Campanatura posteriore", RW, &["Chassis > LeftRear > Camber", "Chassis > RightRear > Camber"], "°", 1),
    i("rtoe", "Convergenza posteriore", RW, &["Chassis > LeftRear > ToeIn", "Chassis > RightRear > ToeIn"], " mm", 1),
    i("fuel", "Benzina", REAR, &["Chassis > Rear > FuelLevel"], " L", 0),
    i("rpush", "Puntone posteriore", REAR, &["Chassis > Rear > PushrodOffset"], " mm", 1),
    i("rarb", "Barra posteriore", REAR, &["Chassis > Rear > ArbBlade"], "", 0),
    i("rcomp", "Compressione posteriore", REAR, &["Chassis > Rear > DamperCompressionStiffness"], " clic", 0),
    i("rreb", "Estensione posteriore", REAR, &["Chassis > Rear > DamperReboundStiffness"], " clic", 0),
];

/// dopo tanto tempo iRacing può averlo aggiornato
const OLD: u64 = 120 * 86_400;
/// i setup liberi di oggi non sono ancora «quelli della pista»: la scheda non deve inseguire quello che si sta provando
const FRESH: u64 = 12 * 3600;
/// giri puliti per ogni base
const NEED: usize = crate::confronto::NEED;

impl Item {
    fn read(&self, v: &Values) -> Option<f64> {
        let unit = self.unit.trim();
        // i numeri valgono solo nelle unità della scheda (con quelle inglesi sarebbero altri); clic e gradi cambiano parola con la lingua
        let one = |k: &&str| v.get(*k).filter(|x| !matches!(unit, "kPa" | "mm" | "N/mm" | "L") || x.trim().ends_with(unit)).and_then(|x| num(x));
        let mut it = self.keys.iter().map(one);
        let first = it.next()??;
        // a destra e a sinistra diversi: la scheda non sa scriverlo
        it.all(|x| x == Some(first)).then_some(first)
    }
    fn show(&self, x: f64) -> String {
        let x = if x.abs() < 1e-6 { 0.0 } else { x };
        format!("{x:.*}{}", self.dec, self.unit).replace('.', ",").replace('-', "−")
    }
    fn same(&self, a: f64, b: f64) -> bool {
        (a - b).abs() < if self.dec == 0 { 0.5 } else { 0.06 }
    }
}

/// None = non è un setup di F4 che la scheda sa scrivere
pub fn sheet(v: &Values) -> Option<Sheet> {
    ITEMS.iter().map(|i| Some((i.id.to_string(), i.read(v)?))).collect()
}

/// Stesso setup? Benzina e freni si cambiano a ogni uscita: non contano
pub fn same(a: &Sheet, b: &Sheet) -> bool {
    apart(a, b) == 0
}
/// Quante voci sono diverse
pub fn apart(a: &Sheet, b: &Sheet) -> usize {
    ITEMS.iter().filter(|i| !matches!(i.id, "fuel" | "bias")).filter(|i| !matches!((a.get(i.id), b.get(i.id)), (Some(x), Some(y)) if i.same(*x, *y))).count()
}
/// Stesso valore, per questa voce
pub fn near(id: &str, a: f64, b: f64) -> bool {
    item(id).is_some_and(|i| i.same(a, b))
}
/// Ci sono tutte le voci (la benzina non si condivide)
pub fn whole(s: &Sheet) -> bool {
    ITEMS.iter().all(|i| i.id == "fuel" || s.get(i.id).is_some_and(|x| x.is_finite()))
}
/// «Ala posteriore da 10° a 8°»
pub fn change(id: &str, from: f64, to: f64) -> Option<String> {
    item(id).map(|i| format!("{} da {} a {}", i.name, i.show(from), i.show(to)))
}

/// Un setup usato su una pista
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Base {
    pub track: i64,
    pub name: String,
    pub fixed: bool,
    /// uscite in cui si è visto, e l'ultima
    pub n: u32,
    pub at: u64,
    /// scelto dopo la prova delle due basi
    pub won: bool,
    pub v: Sheet,
    /// giri puliti contati dal vivo
    pub laps: u32,
}

impl Base {
    fn title(&self) -> String {
        format!("Il {} di {}", if self.fixed { "setup fisso" } else { "tuo setup" }, self.name)
    }
}

/// Le due basi di una pista nuova
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Two {
    v: [Sheet; 2],
    from: [String; 2],
    pick: usize,
}
const NAMES: [&str; 2] = ["Più carico", "Più scarico"];

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Plan {
    track: i64,
    at: u64,
    v: Sheet,
    title: String,
    why: String,
    /// l'ha scelto il pilota: non si rifà da solo il giorno dopo
    chosen: bool,
    /// "race" | "qual" | "safe"
    variant: String,
    laps: u32,
    /// modifiche tenute, con il perché
    over: Sheet,
    two: Option<Two>,
    /// S6: setup condiviso da un compagno (il suo id)
    mate: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Shelf {
    bases: Vec<Base>,
    /// file di telemetria letti fin qui (data dell'ultimo)
    pub seen: u64,
    plan: Option<Plan>,
}

/// Cosa c'è adesso
pub struct Now<'a> {
    pub track: i64,
    pub name: &'a str,
    pub values: &'a Values,
    pub at: u64,
    /// litri a giro su questa pista
    pub per_lap: Option<f32>,
    /// modifica del consiglio montata adesso
    pub trying: Option<&'a str>,
}

impl Shelf {
    pub fn learn(&mut self, track: i64, name: &str, fixed: bool, at: u64, values: &Values) -> bool {
        let Some(v) = sheet(values).filter(|_| track > 0) else { return false };
        if let Some(b) = self.bases.iter_mut().find(|b| b.track == track && b.fixed == fixed && same(&b.v, &v)) {
            // la stessa uscita si vede dal vivo e poi nel file: conta una volta
            if at.abs_diff(b.at) > 3 * 3600 {
                b.n += 1;
            }
            if at > b.at {
                (b.at, b.v) = (at, v);
            }
            return true;
        }
        self.bases.push(Base { track, name: name.into(), fixed, n: 1, at, won: false, v, laps: 0 });
        // di ogni pista restano le ultime sei
        let mut ats: Vec<(bool, u64)> = self.bases.iter().filter(|b| b.track == track).map(|b| (b.won, b.at)).collect();
        if ats.len() > 6 {
            ats.sort();
            let cut = ats[0];
            self.bases.retain(|b| b.track != track || (b.won, b.at) != cut);
        }
        true
    }

    /// Un giro pulito con questo setup
    pub fn lap(&mut self, track: i64, values: &Values) {
        let Some(v) = sheet(values) else { return };
        if let Some(b) = self.bases.iter_mut().find(|b| b.track == track && !b.fixed && same(&b.v, &v)) {
            b.laps += 1;
        }
    }
    pub fn laps(&self, track: i64, v: &Sheet) -> u32 {
        self.bases.iter().find(|b| b.track == track && !b.fixed && same(&b.v, v)).map_or(0, |b| b.laps)
    }
    /// È un setup fisso di iRacing: ce l'hanno già tutti
    pub fn stock(&self, v: &Sheet) -> bool {
        self.bases.iter().any(|b| b.fixed && same(&b.v, v))
    }

    /// S6 · Parte dal setup di un compagno. La benzina non arriva: resta quella che c'è
    pub fn from_mate(&mut self, m: &crate::condivisi::Mate, n: &Now) {
        let mut v = m.sheet.clone();
        let fuel = sheet(n.values).and_then(|s| s.get("fuel").copied()).or_else(|| self.bases.iter().max_by_key(|b| b.at).and_then(|b| b.v.get("fuel").copied()));
        v.insert("fuel".into(), fuel.unwrap_or(15.0));
        let why = "L'ha condiviso con il team. Provalo: ogni pilota guida in modo diverso.".into();
        self.plan = Some(Plan { track: n.track, at: n.at, chosen: true, v, title: format!("Il setup di {}", m.name), why, variant: "race".into(), laps: 3, mate: m.id.clone(), ..Default::default() });
    }
    /// Il mio (scheda, o quello montato) e quello del compagno: solo le righe diverse. None = è già lui, o è uguale
    pub fn versus(&self, m: &crate::condivisi::Mate, n: &Now) -> Option<Value> {
        let plan = self.plan.as_ref().filter(|p| p.track == n.track);
        if plan.is_some_and(|p| p.mate == m.id) {
            return None;
        }
        let Some(mine) = plan.map(|p| p.source(p.two.as_ref().map(|t| t.pick)).clone().into_iter().chain(p.over.clone()).collect::<Sheet>()).or_else(|| sheet(n.values)) else {
            return Some(json!({ "rows": [], "same": 0 }));
        };
        let rows: Vec<[String; 3]> = ITEMS.iter().filter(|i| i.id != "fuel" && !i.same(mine[i.id], m.sheet[i.id])).map(|i| [i.name.to_string(), i.show(mine[i.id]), i.show(m.sheet[i.id])]).collect();
        (!rows.is_empty()).then(|| json!({ "same": ITEMS.len() - 1 - rows.len(), "rows": rows }))
    }

    /// La base di una pista già fatta: prima quella vinta, poi il setup libero più usato, poi quello fisso più recente
    fn base(&self, track: i64, at: u64) -> Option<&Base> {
        let mine = |b: &&Base| b.track == track && (b.fixed || b.won || at.saturating_sub(b.at) > FRESH);
        self.bases.iter().filter(mine).max_by_key(|b| (b.won, !b.fixed, if b.fixed { 0 } else { b.n }, b.at))
    }

    /// Pista nuova: il setup più tipico tra i più carichi, e il più tipico tra quelli con circa metà ala
    fn pair(&self) -> Option<[&Base; 2]> {
        let rw = |b: &Base| b.v.get("rw").copied().unwrap_or(0.0);
        // un setup per pista, così una pista con tante uscite non pesa di più
        let mut one: Vec<&Base> = vec![];
        for b in &self.bases {
            match one.iter_mut().find(|x| x.track == b.track) {
                Some(x) if (b.won, b.at) > (x.won, x.at) => *x = b,
                Some(_) => {}
                None => one.push(b),
            }
        }
        let top = one.iter().map(|b| rw(b)).fold(0.0, f64::max);
        // tipico = ha più valori in comune con gli altri del gruppo: un setup insolito non fa da base
        let typical = |g: Vec<&'_ Base>| -> Option<usize> {
            let votes = |b: &Base| g.iter().map(|x| ITEMS.iter().filter(|i| i.id != "fuel" && i.same(x.v[i.id], b.v[i.id])).count()).sum::<usize>();
            let b = g.iter().max_by_key(|b| (votes(b), b.at))?;
            self.bases.iter().position(|x| std::ptr::eq(x, *b))
        };
        let hi = typical(one.iter().copied().filter(|b| rw(b) >= top - 0.5).collect())?;
        let gap = one.iter().filter(|b| rw(b) <= top - 2.0).map(|b| (rw(b) - top / 2.0).abs()).min_by(f64::total_cmp)?;
        let lo = typical(one.iter().copied().filter(|b| rw(b) <= top - 2.0 && (rw(b) - top / 2.0).abs() <= gap + 1.0).collect())?;
        Some([&self.bases[hi], &self.bases[lo]])
    }

    /// Prepara la scheda della pista. true = è cambiata
    pub fn ensure(&mut self, track: i64, at: u64, tries: &[Try]) -> bool {
        let old = self.plan.as_ref().filter(|p| p.track == track);
        if old.is_some_and(|p| p.chosen || at.saturating_sub(p.at) < FRESH) || track == 0 {
            return false;
        }
        let (variant, laps) = old.map(|p| (p.variant.clone(), p.laps)).unwrap_or_default();
        let Some(b) = self.base(track, at).cloned() else {
            return self.plan.take().is_some();
        };
        let mut p = of_base(&b, track, at);
        if !variant.is_empty() {
            (p.variant, p.laps) = (variant, laps);
        }
        // le prove finite dopo l'ultima volta che si è visto quel setup
        for t in tries.iter().filter(|t| t.car == F4 && t.track == track && t.at > b.at) {
            let Some(i) = item(&t.adj) else { continue };
            let x = p.over.get(i.id).or(p.v.get(i.id)).copied().unwrap_or(f64::NAN);
            if t.result == "yes" && i.same(x, t.from) {
                p.over.insert(i.id.into(), t.to);
            }
        }
        self.plan = Some(p);
        true
    }

    /// Una modifica del consiglio tenuta: entra nella scheda
    pub fn keep(&mut self, track: i64, adj: &str, to: f64) {
        if let (Some(p), Some(i)) = (self.plan.as_mut().filter(|p| p.track == track), item(adj)) {
            p.over.insert(i.id.into(), to);
        }
    }

    fn mine(&mut self, track: i64) -> Option<&mut Plan> {
        self.plan.as_mut().filter(|p| p.track == track)
    }

    /// I tasti della scheda
    pub fn set(&mut self, key: &str, value: &str, n: &Now) {
        let k: usize = value.parse().unwrap_or(0);
        match key {
            "variant" if ["race", "qual", "safe"].contains(&value) => {
                if let Some(p) = self.mine(n.track) {
                    p.variant = value.into();
                }
            }
            "laps" => {
                if let Some(p) = self.mine(n.track) {
                    p.laps = k.clamp(1, 10) as u32;
                }
            }
            "two" if k < 2 => {
                let Some([a, b]) = self.pair() else { return };
                let two = Two { v: [a.v.clone(), b.v.clone()], from: [a.name.clone(), b.name.clone()], pick: k };
                self.plan = Some(Plan { track: n.track, at: n.at, chosen: true, variant: "race".into(), laps: 3, two: Some(two), ..Default::default() });
            }
            "swap" => {
                if let Some(t) = self.mine(n.track).and_then(|p| p.two.as_mut()) {
                    t.pick = 1 - t.pick;
                }
            }
            "win" if k < 2 => {
                let Some(p) = self.mine(n.track) else { return };
                let Some(t) = p.two.take() else { return };
                p.v = t.v[k].clone();
                p.title = format!("{}, come a {}", NAMES[k], t.from[k]);
                p.why = "L'hai scelto dopo la prova delle due basi.".into();
                let (v, over) = (p.v.clone(), p.over.clone());
                let v: Sheet = v.into_iter().chain(over).collect();
                self.bases.iter_mut().filter(|b| b.track == n.track).for_each(|b| b.won = false);
                match self.bases.iter_mut().find(|b| b.track == n.track && !b.fixed && same(&b.v, &v)) {
                    Some(b) => b.won = true,
                    None => self.bases.push(Base { track: n.track, name: n.name.into(), fixed: false, n: 1, at: n.at, won: true, v, laps: 0 }),
                }
            }
            "now" => {
                let Some(v) = sheet(n.values) else { return };
                self.plan = Some(Plan { track: n.track, at: n.at, chosen: true, v, title: "Il setup che avevi montato".into(), why: "Se è quello di iRacing per questa pista, è un buon punto di partenza.".into(), variant: "race".into(), laps: 3, ..Default::default() });
            }
            "base" => {
                let Some(b) = self.bases.get(k).cloned() else { return };
                let mut p = of_base(&b, n.track, n.at);
                p.chosen = true;
                if b.track != n.track {
                    p.why = "È di un'altra pista: da provare.".into();
                }
                self.plan = Some(p);
            }
            "reset" => self.plan = None,
            _ => {}
        }
    }

    pub fn json(&self, n: &Now) -> Value {
        // setup di partenza tra cui scegliere, per nome
        // di ogni pista solo l'ultima versione di quello fisso
        let last = |b: &Base| !self.bases.iter().any(|x| x.fixed == b.fixed && x.name == b.name && (b.fixed || same(&x.v, &b.v)) && x.at > b.at);
        let mut others: Vec<(usize, String)> = self.bases.iter().enumerate().filter(|(_, b)| last(b)).map(|(k, b)| (k, format!("{}, {} ({}°, {}°)", b.name, if b.fixed { "setup fisso" } else { "setup libero" }, b.v["fw"], b.v["rw"]))).collect();
        others.sort_by(|a, b| a.1.cmp(&b.1));
        let now = sheet(n.values);
        let Some(p) = self.plan.as_ref().filter(|p| p.track == n.track) else {
            let two = self.pair().map(|[a, b]| diff(&a.v, &b.v, [&a.name, &b.name]));
            return json!({ "state": "pick", "two": two, "others": others, "read": now.is_some() });
        };
        let v = p.values(p.two.as_ref().map(|t| t.pick), n.per_lap);
        let mut pages: Vec<Value> = vec![];
        let (mut ok, mut tot) = (0, 0);
        for i in &ITEMS {
            let (x, base) = (v[i.id], p.source(p.two.as_ref().map(|t| t.pick))[i.id]);
            let got = now.as_ref().map(|s| s[i.id]);
            // in gara i litri dipendono dalla durata: si consigliano e basta
            let free = i.id == "fuel" && p.variant != "qual";
            let state = match got {
                None => "",
                _ if free => "free",
                Some(_) if n.trying == Some(i.id) => "try",
                Some(g) if i.same(g, x) => "ok",
                _ => "no",
            };
            if !free {
                tot += 1;
                ok += matches!(state, "ok" | "try") as usize;
            }
            let note = if state == "try" {
                format!("Modifica in prova: adesso {}.", i.show(got.unwrap_or(x)))
            } else if p.over.contains_key(i.id) {
                format!("Era {}. Modifica che hai tenuto.", i.show(base))
            } else if free {
                "Regolala sulla durata della gara.".into()
            } else if i.id == "fuel" {
                match n.per_lap {
                    Some(l) => format!("L'uscita e {} gir{} lanciat{}, a {} litri a giro.", p.laps, if p.laps == 1 { "o" } else { "i" }, if p.laps == 1 { "o" } else { "i" }, format!("{l:.1}").replace('.', ",")),
                    None => "Il consumo qui non lo conosco ancora: serve un'uscita con la telemetria accesa.".into(),
                }
            } else if !i.same(x, base) {
                format!("Nella versione da gara è {}.", i.show(base))
            } else {
                String::new()
            };
            let row = json!({ "name": i.name, "value": i.show(x), "state": state, "now": got.map(|g| i.show(g)), "note": note });
            match pages.last_mut().filter(|q| q["name"] == i.page) {
                Some(q) => q["rows"].as_array_mut().unwrap().push(row),
                None => pages.push(json!({ "name": i.page, "rows": [row] })),
            }
        }
        json!({
            "state": "sheet", "variant": p.variant, "laps": p.laps, "others": others, "read": now.is_some(), "pages": pages, "ok": ok, "tot": tot, "chosen": p.chosen,
            "title": match &p.two { Some(t) => format!("{}, come a {}", NAMES[t.pick], t.from[t.pick]), None => p.title.clone() },
            "why": if p.two.is_some() { "Pista nuova: provi tutte e due le basi, poi il programma confronta i giri." } else { p.why.as_str() },
            "duel": p.two.as_ref().map(|t| {
                let runs = self.runs(n);
                json!({ "pick": t.pick, "names": NAMES, "laps": runs.as_ref().map(|r| [laps(&r[0]), laps(&r[1])]), "need": NEED, "cmp": runs.filter(|r| laps(&r[0]) >= NEED && laps(&r[1]) >= NEED).and_then(|r| crate::confronto::bases(&r[0], &r[1], NAMES)) })
            }),
        })
    }

    /// Per le prove: la pista che comincia così, e il suo setup come lo scriverebbe iRacing
    #[cfg(test)]
    pub fn track_of(&self, name: &str) -> i64 {
        self.bases.iter().find(|b| b.name.starts_with(name)).unwrap().track
    }
    #[cfg(test)]
    pub fn values_of(&self, name: &str) -> Values {
        let b = self.bases.iter().find(|b| b.name.starts_with(name)).unwrap();
        ITEMS.iter().flat_map(|i| i.keys.iter().map(|k| (k.to_string(), format!("{}{}", b.v[i.id], i.unit)))).collect()
    }

    /// Le uscite fatte con l'una e con l'altra base
    fn runs(&self, n: &Now) -> Option<[Vec<Diag>; 2]> {
        let p = self.plan.as_ref().filter(|p| p.track == n.track)?;
        p.two.as_ref()?;
        let all = crate::diagnosi::since(n.track, F4, p.at as i64 - FRESH as i64);
        Some([0, 1].map(|k| {
            let v = p.values(Some(k), None);
            all.iter().filter(|d| sheet(&d.values).is_some_and(|s| same(&s, &v))).cloned().collect()
        }))
    }
}

fn laps(r: &[Diag]) -> usize {
    r.iter().map(|d| d.laps).sum()
}

fn item(id: &str) -> Option<&'static Item> {
    ITEMS.iter().find(|i| i.id == id)
}

fn of_base(b: &Base, track: i64, at: u64) -> Plan {
    let why = if b.won {
        "L'hai scelto dopo la prova delle due basi.".into()
    } else if !b.fixed {
        format!("Il setup libero con cui hai girato di più qui ({} uscit{}).", b.n, if b.n == 1 { "a" } else { "e" })
    } else if at.saturating_sub(b.at) > OLD {
        "L'hai usato mesi fa nelle uscite a setup fisso: iRacing può averlo cambiato. Se puoi, confrontalo con quello nel garage.".into()
    } else {
        "È quello delle ultime uscite a setup fisso su questa pista.".to_string()
    };
    Plan { track, at, v: b.v.clone(), title: b.title(), why, variant: "race".into(), laps: 3, ..Default::default() }
}

impl Plan {
    fn source(&self, k: Option<usize>) -> &Sheet {
        match (&self.two, k) {
            (Some(t), Some(k)) => &t.v[k],
            _ => &self.v,
        }
    }
    /// I valori da mettere: base, versione scelta, modifiche tenute
    fn values(&self, k: Option<usize>, per_lap: Option<f32>) -> Sheet {
        let mut v = self.source(k).clone();
        match self.variant.as_str() {
            // dai box: un giro per uscire, quelli lanciati e mezzo di margine
            "qual" => {
                if let Some(l) = per_lap {
                    v.insert("fuel".into(), (l as f64 * (self.laps as f64 + 1.5)).ceil());
                }
            }
            // posteriore più fermo: le stesse regole del consiglio (consiglio.rs)
            "safe" => {
                v.entry("fw".into()).and_modify(|x| *x = (*x - 1.0).max(0.0));
                v.entry("bias".into()).and_modify(|x| *x += 0.5);
            }
            _ => {}
        }
        v.extend(self.over.clone());
        v
    }
}

/// Solo i valori diversi tra due basi
fn diff(a: &Sheet, b: &Sheet, from: [&str; 2]) -> Value {
    let rows: Vec<[String; 3]> = ITEMS.iter().filter(|i| i.id != "fuel" && !i.same(a[i.id], b[i.id])).map(|i| [i.name.to_string(), i.show(a[i.id]), i.show(b[i.id])]).collect();
    json!({ "names": NAMES, "from": from, "same": ITEMS.len() - 1 - rows.len(), "rows": rows })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// un setup di F4 come lo scrive iRacing; `it` = in italiano
    pub fn raw(fw: i32, rw: i32, it: bool) -> Values {
        let (clic, deg) = if it { ("clic", "Â°") } else { ("clicks", " deg") };
        let mut v = Values::new();
        for i in &ITEMS {
            for k in i.keys {
                let x = match i.id {
                    "cold" => "117 kPa".into(),
                    "fw" => format!("{fw}{deg}"),
                    "rw" => format!("{rw}{deg}"),
                    "push" => "7.0 mm".into(),
                    "rpush" => "-17.0 mm".into(),
                    "farb" => "5".into(),
                    "rarb" => "3".into(),
                    "bias" => "57.5%".into(),
                    "fspr" | "rspr" => "106 N/mm".into(),
                    "caster" => format!("+11.0{deg}"),
                    "fcam" => format!("-4.0{deg}"),
                    "rcam" => format!("-3.9{deg}"),
                    "ftoe" => "-1.6 mm".into(),
                    "rtoe" => "+0.0 mm".into(),
                    "fuel" => "15.0 L".into(),
                    _ => format!("+7 {clic}"),
                };
                v.insert(k.to_string(), x);
            }
        }
        v
    }
    fn now(track: i64, values: &Values, at: u64) -> Now<'_> {
        Now { track, name: "Pista", values, at, per_lap: None, trying: None }
    }
    fn row(j: &Value, name: &str) -> Value {
        j["pages"].as_array().unwrap().iter().flat_map(|p| p["rows"].as_array().unwrap()).find(|r| r["name"] == name).unwrap().clone()
    }
    const T: u64 = 1_800_000_000;

    #[test]
    fn legge_in_ogni_lingua() {
        let (a, b) = (sheet(&raw(2, 10, false)).unwrap(), sheet(&raw(2, 10, true)).unwrap());
        assert_eq!(a, b);
        assert_eq!((a["fcam"], a["rpush"], a["rtoe"]), (-4.0, -17.0, 0.0));
        // unità inglesi o lati diversi: niente scheda
        let mut v = raw(2, 10, false);
        v.insert("Chassis > LeftFront > SpringRate".into(), "605 lbs/in".into());
        assert!(sheet(&v).is_none());
        let mut v = raw(2, 10, false);
        v.insert("Chassis > LeftFront > Camber".into(), "-3.5 deg".into());
        assert!(sheet(&v).is_none());
        assert_eq!(item("rtoe").unwrap().show(-0.0), "0,0 mm");
    }

    #[test]
    fn pista_conosciuta() {
        let mut s = Shelf::default();
        let fix = raw(2, 10, false);
        assert!(s.learn(5, "Suzuka", true, T, &fix) && s.learn(5, "Suzuka", true, T + 60, &fix));
        assert_eq!((s.bases.len(), s.bases[0].n), (1, 1)); // la stessa uscita, vista due volte
        let day = T + 86_400;
        // quello che sto provando oggi non diventa la base
        s.learn(5, "Suzuka", false, day - 60, &raw(1, 8, false));
        assert!(s.ensure(5, day, &[]));
        let mut mine = fix.clone();
        mine.insert("TiresAero > Aero > RearWingAngle".into(), "5 deg".into());
        let j = s.json(&now(5, &mine, day));
        assert_eq!((&j["title"], &j["ok"], &j["tot"]), (&json!("Il setup fisso di Suzuka"), &json!(18), &json!(19)));
        let r = row(&j, "Ala posteriore");
        assert_eq!((&r["value"], &r["state"], &r["now"]), (&json!("10°"), &json!("no"), &json!("5°")));
        assert_eq!(row(&j, "Benzina")["state"], "free");
        assert_eq!(j["pages"].as_array().unwrap().iter().map(|p| p["rows"].as_array().unwrap().len()).collect::<Vec<_>>(), [3, 5, 4, 3, 5]);
        // versioni
        s.set("variant", "safe", &now(5, &fix, day));
        let j = s.json(&now(5, &fix, day));
        assert_eq!((row(&j, "Ala anteriore")["value"].clone(), row(&j, "Ripartizione dei freni")["value"].clone()), (json!("1°"), json!("58,0%")));
        s.set("variant", "qual", &now(5, &fix, day));
        let n = Now { per_lap: Some(2.0), ..now(5, &fix, day) };
        assert_eq!(row(&s.json(&n), "Benzina")["value"], "9 L"); // 4 giri e mezzo da 2 litri
        assert_eq!((row(&s.json(&n), "Benzina")["state"].clone(), row(&s.json(&now(5, &fix, day)), "Benzina")["value"].clone()), (json!("no"), json!("15 L")));
        // il giorno dopo vale il setup libero, con la versione scelta; le modifiche tenute dopo entrano da sole
        let t = |adj: &str, from, to, result: &str, at| Try { at, car: F4, track: 5, adj: adj.into(), from, to, result: result.into(), ..Default::default() };
        let tries = [t("rarb", 3.0, 2.0, "yes", day), t("farb", 5.0, 4.0, "no", day), t("rarb", 3.0, 2.0, "yes", T)];
        assert!(s.ensure(5, day + FRESH + 60, &tries));
        let j = s.json(&now(5, &fix, day));
        assert_eq!((&j["title"], &j["variant"]), (&json!("Il tuo setup di Suzuka"), &json!("qual")));
        assert_eq!((row(&j, "Barra posteriore")["value"].clone(), row(&j, "Barra anteriore")["value"].clone()), (json!("2"), json!("5")));
        // modifica in prova: non è un errore
        let n = Now { trying: Some("rcomp"), ..now(5, &fix, day) };
        assert_eq!(row(&s.json(&n), "Compressione posteriore")["state"], "try");
        // unità non lette: scheda senza controllo
        assert_eq!(s.json(&now(5, &Values::new(), day))["read"], false);
    }

    #[test]
    fn pista_nuova_due_basi() {
        let mut s = Shelf::default();
        let v = raw(2, 10, false);
        assert!(!s.ensure(9, T, &[]));
        assert!(s.json(&now(9, &v, T))["two"].is_null()); // niente in archivio
        for (t, n, f, r) in [(1, "Monza", 0, 0), (2, "Suzuka", 2, 10), (3, "Imola", 2, 10), (4, "Phillip Island", 1, 5), (6, "Hockenheim", 1, 9)] {
            s.learn(t, n, true, T - 86_400 * t as u64, &raw(f, r, false));
        }
        let j = s.json(&now(9, &v, T));
        assert_eq!((&j["state"], &j["two"]["from"]), (&json!("pick"), &json!(["Suzuka", "Phillip Island"])));
        assert_eq!((&j["two"]["rows"], &j["two"]["same"]), (&json!([["Ala anteriore", "2°", "1°"], ["Ala posteriore", "10°", "5°"]]), &json!(17)));
        s.set("two", "1", &now(9, &v, T));
        // scelta del pilota: non si rifà da sola nemmeno dopo giorni
        assert!(!s.ensure(9, T + 10 * 86_400, &[]));
        let j = s.json(&now(9, &v, T));
        assert_eq!((&j["title"], row(&j, "Ala posteriore")["value"].clone(), &j["duel"]["laps"]), (&json!("Più scarico, come a Phillip Island"), json!("5°"), &json!([0, 0])));
        s.set("swap", "", &now(9, &v, T));
        assert_eq!(row(&s.json(&now(9, &v, T)), "Ala posteriore")["value"], "10°");
        s.keep(9, "rarb", 2.0);
        s.set("win", "1", &now(9, &v, T));
        let j = s.json(&now(9, &v, T));
        assert!(j["duel"].is_null() && row(&j, "Ala posteriore")["value"] == "5°" && row(&j, "Barra posteriore")["value"] == "2");
        // e resta la base di questa pista, con la modifica tenuta
        s.set("reset", "", &now(9, &v, T));
        assert!(s.ensure(9, T + 60, &[]));
        let j = s.json(&now(9, &v, T));
        assert!(row(&j, "Barra posteriore")["value"] == "2" && j["title"] == "Il tuo setup di Pista");
        // «quello montato adesso» e la base di un'altra pista
        s.set("now", "", &now(9, &v, T));
        assert_eq!(s.json(&now(9, &v, T))["ok"], 19);
        s.set("base", "0", &now(9, &v, T));
        assert_eq!(row(&s.json(&now(9, &v, T)), "Ala posteriore")["value"], "0°");
        // si salva e si rilegge
        let t = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Shelf>(&t).unwrap().json(&now(9, &v, T)), s.json(&now(9, &v, T)));
    }
}
