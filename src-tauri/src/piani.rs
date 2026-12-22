//! 29 · Strategia dal vivo (22/12/2026, scelta di Gianluca: A nello Stratega o B in un overlay a parte).
//! In gara due piani sempre pronti, per esempio una o due soste, ricalcolati a ogni giro con passo, gomme, benzina e distacchi.
//! Serena propone di cambiare solo se l'altro piano fa guadagnare almeno 3 secondi o una posizione; decide chi guida.
//!
//! Conto: ogni giro costa `calo` × età delle gomme, ogni sosta costa il tempo perso ai box. Il primo stint può essere lungo
//! quanto si vuole (entro la benzina), gli altri si dividono in parti uguali: è sempre la divisione che costa meno.

use crate::engineer::Tele;

/// Giri puliti prima di mostrare i piani
const IMPARA: usize = 4;
/// Guadagno minimo per parlare (secondi)
const SOGLIA: f32 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Piano {
    /// soste in tutta la gara
    pub total: i32,
    /// giri delle soste ancora da fare
    pub stops: Vec<i32>,
    /// tempo perso da qui alla fine con gomme e soste
    pub cost: f32,
    pub pos: i32,
}

/// Da qui alla fine: giri che mancano, età delle gomme, calo a giro, costo della sosta, giri di benzina adesso e col pieno
#[derive(Clone, Copy)]
struct Base {
    left: i32,
    age: i32,
    calo: f32,
    loss: f32,
    now_max: i32,
    full_max: i32,
}

/// Somma delle età delle gomme in uno stint di `n` giri che parte da `age`
fn eta(age: i32, n: i32) -> f32 {
    (n * age) as f32 + (n * (n - 1)) as f32 / 2.0
}

/// Il modo migliore di fare `k` soste da qui alla fine: (giri del primo stint, costo). None = non ci si arriva con la benzina
fn migliore(b: Base, k: i32) -> Option<(i32, f32)> {
    // senza calo ogni giro va bene: un calo minuscolo fa scegliere quello che divide meglio la gara
    let calo = b.calo.max(1e-4);
    if k == 0 {
        return (b.left <= b.now_max).then(|| (b.left, calo * eta(b.age, b.left)));
    }
    let mut best: Option<(i32, f32)> = None;
    for n in 1..=(b.left - k).min(b.now_max) {
        let rest = b.left - n;
        let (each, more) = (rest / k, rest % k);
        if each + (more > 0) as i32 > b.full_max {
            continue;
        }
        let c = calo * (eta(b.age, n) + more as f32 * eta(0, each + 1) + (k - more) as f32 * eta(0, each)) + k as f32 * b.loss;
        if best.is_none_or(|(_, x)| c < x - 1e-4) {
            best = Some((n, c));
        }
    }
    best
}

/// Giri (assoluti) delle soste: `lap` giri già fatti, primo stint di `n`
fn giri(lap: i32, left: i32, n: i32, k: i32) -> Vec<i32> {
    if k == 0 {
        return vec![];
    }
    let (rest, mut at) = (left - n, lap + n);
    (0..k)
        .map(|i| {
            let x = at;
            at += rest / k + (i < rest % k) as i32;
            x
        })
        .collect()
}

/// Calo a giro dai giri dello stint (età, tempo): pendenza mediana, che non si fa spostare da un giro storto, e incertezza
fn calo(v: &[(i32, f32)]) -> Option<(f32, f32)> {
    if v.len() < IMPARA {
        return None;
    }
    let med = |mut x: Vec<f32>| {
        x.sort_by(|a, b| a.total_cmp(b));
        let n = x.len();
        if n % 2 == 1 { x[n / 2] } else { (x[n / 2 - 1] + x[n / 2]) / 2.0 }
    };
    let mut p = vec![];
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            if v[j].0 != v[i].0 {
                p.push((v[j].1 - v[i].1) / (v[j].0 - v[i].0) as f32);
            }
        }
    }
    if p.is_empty() {
        return None;
    }
    let d = med(p);
    let q = med(v.iter().map(|(a, t)| t - d * *a as f32).collect());
    let sd = (1.48 * med(v.iter().map(|(a, t)| (t - d * *a as f32 - q).abs()).collect())).max(0.05);
    let m = v.iter().map(|x| x.0 as f32).sum::<f32>() / v.len() as f32;
    let sxx: f32 = v.iter().map(|x| (x.0 as f32 - m).powi(2)).sum();
    Some((d.clamp(0.0, 2.0), sd / sxx.sqrt().max(1.0)))
}

pub fn soste(n: i32, maiuscola: bool) -> String {
    let s = match n {
        0 => "nessuna sosta".to_string(),
        1 => "una sosta".into(),
        2 => "due soste".into(),
        3 => "tre soste".into(),
        _ => format!("{n} soste"),
    };
    if maiuscola { s[..1].to_uppercase() + &s[1..] } else { s }
}

fn secondi(x: f32) -> String {
    match x.round() as i32 {
        i32::MIN..=1 => "un secondo".into(),
        n => format!("{n} secondi"),
    }
}

/// Quando fermarsi, detto a voce: `lap` giri già fatti
fn quando(lap: i32, stop: i32) -> String {
    match stop - lap {
        i32::MIN..=1 => "box questo giro".into(),
        2 => "box al prossimo giro".into(),
        _ => format!("box al giro {stop}"),
    }
}

#[derive(Default)]
pub struct Piani {
    prev: i32,
    /// tempo del giro in attesa: (tempo vecchio, controlli passati, giro buono)
    wait: Option<(f32, u32, bool)>,
    lap_ok: bool,
    inc: i32,
    was_pit: bool,
    fermo: bool,
    /// giri delle soste fatte
    fatte: Vec<i32>,
    /// giri dello stint: (età delle gomme, tempo)
    stint: Vec<(i32, f32)>,
    ultimo_calo: Option<(f32, f32)>,
    puliti: usize,
    /// safety car o pioggia: piani fermi; giri regolari dopo
    fermi: bool,
    regolari: u32,
    lap: i32,
    left: i32,
    pub rows: Vec<Piano>,
    /// soste del piano che segui
    segui: Option<i32>,
    /// l'altro piano conviene: da quanti giri di fila, guadagno (secondi, posizioni) e ultimo guadagno detto
    di_fila: u32,
    gain: (f32, i32),
    detto: Option<(i32, f32)>,
    /// la benzina non basta più per il piano seguito: giri di fila
    corta: u32,
}

impl Piani {
    fn scelto(&self) -> Option<&Piano> {
        self.rows.iter().find(|p| Some(p.total) == self.segui)
    }
    fn altro(&self) -> Option<&Piano> {
        self.rows.iter().find(|p| Some(p.total) != self.segui)
    }
    /// Conviene cambiare, visto per due giri di fila
    fn conviene(&self) -> bool {
        self.di_fila >= 2 && self.altro().is_some()
    }

    /// A ogni lettura. `obbligo`: soste obbligatorie. Restituisce la frase da dire, se serve
    pub fn tick(&mut self, t: &Tele, obbligo: i32) -> Option<String> {
        if t.session != "Race" || t.session_state < 4 {
            *self = Piani { prev: -1, ..Default::default() };
            return None;
        }
        if t.session_state > 4 {
            self.rows.clear();
            return None;
        }
        let c = t.lap_completed;
        // soste vere: fermo in corsia box (il passaggio per una penalità non conta). Se guida un compagno non si vede se è fermo
        if t.on_pit_road {
            self.lap_ok = false;
            self.fermo |= t.speed_kmh < 3.0 || !t.on_track;
        } else if self.was_pit && std::mem::take(&mut self.fermo) && c >= 1 {
            self.fatte.push(c);
            self.stint.clear();
        }
        self.was_pit = t.on_pit_road;
        let ferma = t.flags & crate::engineer::CAUTION != 0 || t.declared_wet || t.wetness >= 3;
        if ferma {
            self.fermi = true;
            self.regolari = 0;
            self.lap_ok = false;
            self.stint.clear();
            self.di_fila = 0;
        }
        if c != self.prev {
            // il primo giro (partenza) e i giri con un incidente non dicono il passo
            let ok = self.lap_ok && c == self.prev + 1 && c >= 2 && t.incidents <= self.inc && t.on_track;
            if self.prev >= 0 && c > self.prev {
                self.wait = Some((t.last_lap, 0, ok));
            }
            self.prev = c;
            self.inc = t.incidents;
            self.lap_ok = !t.on_pit_road && !ferma;
        }
        // iRacing scrive il tempo un attimo dopo il traguardo
        let (old, n, ok) = self.wait?;
        if t.last_lap == old && n < 40 {
            self.wait = Some((old, n + 1, ok));
            return None;
        }
        self.wait = None;
        let from = self.fatte.last().copied().unwrap_or(0);
        let best = self.stint.iter().map(|x| x.1).fold(f32::MAX, f32::min);
        if ok && t.last_lap > 0.0 && t.last_lap < best * 1.07 {
            self.stint.push((c - 1 - from, t.last_lap));
            self.puliti += 1;
            if let Some(x) = calo(&self.stint) {
                self.ultimo_calo = Some(x);
            }
        }
        if self.fermi && !ferma {
            self.regolari += 1;
            self.fermi = self.regolari < 3;
        }
        self.conta(t, obbligo)
    }

    /// Ricalcola i due piani a fine giro
    fn conta(&mut self, t: &Tele, obbligo: i32) -> Option<String> {
        self.rows.clear();
        self.lap = t.lap_completed;
        let pace = [t.my_pace, t.best_lap, t.last_lap].into_iter().find(|x| *x > 0.0).unwrap_or(0.0);
        self.left = t.laps_remain.or_else(|| t.time_remain.filter(|_| pace > 0.0).map(|s| (s as f32 / pace).ceil() as i32 + 1)).unwrap_or(0);
        if self.fermi || self.puliti < IMPARA || self.left < 1 {
            return None;
        }
        let (d, se) = self.ultimo_calo?;
        let m = self.fatte.len() as i32;
        let (loss, learned) = t.rejoin.as_ref().map(|r| (r.loss, r.learned)).unwrap_or((25.0, false));
        let per = t.fuel_per_lap.filter(|p| *p > 0.05);
        // come la finestra della sosta: 0,3 giri di riserva
        let laps = |l: f32| per.map(|p| (l / p - 0.3).floor() as i32).unwrap_or(9999);
        let b = Base { left: self.left, age: self.lap - self.fatte.last().copied().unwrap_or(0), calo: d, loss, now_max: laps(t.fuel_l), full_max: t.tank_l.map(laps).unwrap_or(9999) };
        // la prima quantità di soste che porta in fondo, poi una in più
        let first = (0..=40).find(|k| m + k >= obbligo && migliore(b, *k).is_some())?;
        let gomme = migliore(b, first)?.1 - first as f32 * loss;
        for k in [first, first + 1] {
            let Some((n, cost)) = migliore(b, k) else { continue };
            // posizione prevista: gli altri fanno le soste del piano di partenza e consumano le gomme come te
            let mine = t.my_f2 + b.left as f32 * pace + cost;
            let ahead = t.field.iter().filter(|(f2, p, s)| f2 + b.left as f32 * p.unwrap_or(pace) + gomme + (m + first - s).max(0) as f32 * loss < mine).count();
            self.rows.push(Piano { total: m + k, stops: giri(self.lap, b.left, n, k), cost, pos: ahead as i32 + 1 });
        }
        // il piano seguito: all'inizio il primo, poi quello scelto finché si può fare
        let (lo, hi) = (self.rows[0].total, self.rows.last()?.total);
        let Some(s) = self.segui else {
            self.segui = Some(lo);
            return None;
        };
        if s < lo {
            self.corta += 1;
            if m >= lo || self.corta >= 2 {
                self.segui = Some(lo);
                self.azzera();
                // ti sei fermato una volta in più: non è una notizia
                return (m < lo).then(|| format!("La benzina non basta per {}: ne servono {lo}", soste(s, false)));
            }
            return None;
        }
        self.corta = 0;
        if s > hi {
            self.segui = Some(hi);
            self.azzera();
        }
        let (me, o) = (self.scelto()?.clone(), self.altro()?.clone());
        self.gain = (me.cost - o.cost, me.pos - o.pos);
        // deve restare un guadagno anche se il calo o il costo della sosta sono un po' diversi
        let sicuro = [-1.0f32, 1.0].iter().all(|x| {
            let dl = if learned { 0.0 } else { 4.0 } * (o.total - me.total).signum() as f32;
            let b = Base { calo: (d + x * se).max(0.0), loss: loss + dl, ..b };
            match (migliore(b, me.total - m), migliore(b, o.total - m)) {
                (Some(a), Some(z)) => a.1 - z.1 > 0.0,
                _ => false,
            }
        });
        let buono = sicuro && (self.gain.0 >= SOGLIA || (self.gain.1 >= 1 && self.gain.0 >= 1.0));
        self.di_fila = if buono { self.di_fila + 1 } else { 0 };
        if !self.conviene() || self.left <= 3 {
            return None;
        }
        // si ripete solo se il vantaggio cresce di altri 3 secondi
        if self.detto.is_some_and(|(k, g)| k == o.total && self.gain.0 < g + SOGLIA) {
            return None;
        }
        self.detto = Some((o.total, self.gain.0));
        let g = if self.gain.0 >= SOGLIA { secondi(self.gain.0) } else if self.gain.1 == 1 { "una posizione".into() } else { format!("{} posizioni", self.gain.1) };
        let perche = if o.total > me.total { "Le gomme calano" } else { "Le gomme tengono" };
        let poi = match o.stops.first() {
            Some(x) => {
                let q = quando(self.lap, *x);
                q[..1].to_uppercase() + &q[1..]
            }
            None => "Resta fuori".into(),
        };
        Some(format!("{perche}. Con {} guadagni {g}. {poi}. Decidi tu", soste(o.total, false)))
    }

    fn azzera(&mut self) {
        self.di_fila = 0;
        self.detto = None;
    }

    fn manca(&self, t: &Tele) -> Option<String> {
        if t.session != "Race" {
            Some("I piani di sosta li faccio in gara".into())
        } else if self.fermi {
            Some("Con safety car o pioggia i piani sono fermi, li rifaccio dopo qualche giro regolare".into())
        } else if self.rows.is_empty() {
            Some(format!("I piani arrivano dopo {IMPARA} giri puliti"))
        } else {
            None
        }
    }

    /// «strategia»: «Una sosta, box al giro 17. Con due soste perdi 6 secondi»
    pub fn text(&self, t: &Tele) -> String {
        if let Some(x) = self.manca(t) {
            return x;
        }
        let Some(me) = self.scelto() else { return "Non ho ancora un piano".into() };
        let ora = me.stops.first().map(|x| quando(self.lap, *x)).unwrap_or_else(|| "nessun altro box da fare".into());
        let altro = self.altro().map(|o| {
            let g = me.cost - o.cost;
            if g.abs() < 1.0 { format!(". Con {} è quasi uguale", soste(o.total, false)) } else { format!(". Con {} {} {}", soste(o.total, false), if g > 0.0 { "guadagni" } else { "perdi" }, secondi(g.abs())) }
        });
        format!("{}, {ora}{}", soste(me.total, true), altro.unwrap_or_default())
    }

    /// Chi guida sceglie: "piano_uno", "piano_due" (per numero di soste) o "cambia_piano". (testo, scelta accettata)
    pub fn scegli(&mut self, t: &Tele, cosa: &str) -> (String, bool) {
        if let Some(x) = self.manca(t) {
            return (x, false);
        }
        let want = match cosa {
            "piano_uno" => self.rows.iter().find(|p| p.total == 1).or(self.rows.first()),
            "piano_due" => self.rows.iter().find(|p| p.total == 2).or(self.rows.get(1)),
            _ => self.altro(),
        };
        let Some(p) = want.cloned() else { return ("Adesso si può fare un piano solo".into(), false) };
        if self.segui != Some(p.total) {
            self.segui = Some(p.total);
            self.azzera();
        }
        let ora = p.stops.first().map(|x| quando(self.lap, *x)).unwrap_or_else(|| "resta fuori".into());
        (format!("{}, {ora}", soste(p.total, true)), true)
    }

    /// Dati per gli overlay (A nello Stratega, B a parte)
    pub fn view(&self, t: &Tele) -> serde_json::Value {
        let me = self.scelto().map(|p| p.cost);
        let go = self.conviene();
        serde_json::json!({
            "state": if self.fermi { "fermi" } else if self.rows.is_empty() { "impara" } else { "ok" },
            "need": IMPARA.saturating_sub(self.puliti),
            "lap": t.lap_completed,
            "end": self.lap + self.left,
            "key": crate::controls::bound("cambia_piano"),
            "rows": self.rows.iter().map(|p| serde_json::json!({
                "total": p.total,
                "done": self.fatte,
                "stops": p.stops,
                "pos": p.pos,
                "diff": me.map(|m| p.cost - m),
                "mine": Some(p.total) == self.segui,
                "go": go && Some(p.total) != self.segui,
            })).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engineer::Rejoin;

    fn base(left: i32, age: i32, calo: f32, loss: f32) -> Base {
        Base { left, age, calo, loss, now_max: 9999, full_max: 9999 }
    }

    /// Prova tutte le combinazioni: la divisione in parti uguali è davvero la migliore
    #[test]
    fn divisione_migliore() {
        fn tutte(left: i32, age: i32, k: i32) -> f32 {
            if k == 0 {
                return eta(age, left);
            }
            (1..=left - k).map(|n| eta(age, n) + tutte(left - n, 0, k - 1)).fold(f32::MAX, f32::min)
        }
        for left in 4..20 {
            for age in [0, 3, 9] {
                for k in 0..=3 {
                    let (n, c) = migliore(base(left, age, 1.0, 0.0), k).unwrap();
                    assert!((c - tutte(left, age, k)).abs() < 1e-3, "{left} {age} {k}");
                    let g = giri(age, left, n, k);
                    assert_eq!(g.len() as i32, k);
                    assert!(g.windows(2).all(|w| w[1] > w[0]) && g.iter().all(|x| *x > age && *x < age + left), "{g:?}");
                }
            }
        }
    }

    #[test]
    fn benzina() {
        let b = Base { now_max: 10, full_max: 14, ..base(40, 0, 0.1, 25.0) };
        assert!(migliore(b, 0).is_none() && migliore(b, 1).is_none() && migliore(b, 2).is_none());
        assert!(migliore(b, 3).unwrap().0 <= 10);
    }

    #[test]
    fn stima_del_calo() {
        let mut v: Vec<(i32, f32)> = (1..12).map(|i| (i, 100.0 + 0.2 * i as f32)).collect();
        v[4].1 += 4.0; // un giro storto non sposta la stima
        let (d, se) = calo(&v).unwrap();
        assert!((d - 0.2).abs() < 0.02 && se < 0.03, "{d} {se}");
        assert!(calo(&v[..3]).is_none());
        assert_eq!(calo(&(1..8).map(|i| (i, 100.0 - 0.1 * i as f32)).collect::<Vec<_>>()).unwrap().0, 0.0);
    }

    /// Una gara finta: calo per giro, soste da fare (giro), rumore; restituisce le frasi con il giro
    struct Gara {
        giri: i32,
        calo: fn(i32) -> f32,
        rumore: f32,
        obbligo: i32,
        fermate: Vec<i32>,
        sc: std::ops::Range<i32>,
        seme: u32,
    }
    impl Default for Gara {
        fn default() -> Self {
            Gara { giri: 34, calo: |_| 0.0, rumore: 0.05, obbligo: 1, fermate: vec![], sc: 0..0, seme: 7 }
        }
    }
    fn corri(g: Gara, mut a_giro: impl FnMut(i32, &mut Piani, &Tele)) -> (Piani, Vec<(i32, String)>) {
        let mut seme = g.seme;
        let mut rnd = || {
            seme = seme.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seme >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0
        };
        let field: Vec<(f32, Option<f32>, i32)> = (1..20).map(|i| (i as f32 * 3.0, Some(104.4), 0)).collect();
        let mut t = Tele { session: "Race".into(), session_state: 4, on_track: true, speed_kmh: 150.0, lap_completed: 0, laps_remain: Some(g.giri), last_lap: -1.0, my_f2: 14.0, my_pace: 104.4, field, rejoin: Some(Rejoin { pos: 9, ahead: None, behind: None, loss: 25.0, learned: true }), ..Default::default() };
        let (mut p, mut out, mut age, mut extra) = (Piani { prev: -1, ..Default::default() }, vec![], 0, 0.0);
        for lap in 1..=g.giri {
            t.flags = if g.sc.contains(&lap) { crate::engineer::CAUTION } else { 0 };
            for _ in 0..5 {
                assert!(p.tick(&t, g.obbligo).is_none());
            }
            extra += (g.calo)(lap);
            let time = 104.4 + extra + g.rumore * rnd() + if g.sc.contains(&lap) { 60.0 } else { 0.0 };
            t.lap_completed = lap;
            t.laps_remain = Some(g.giri - lap);
            for _ in 0..6 {
                assert!(p.tick(&t, g.obbligo).is_none()); // tempo vecchio: non si conta ancora
            }
            t.last_lap = time;
            if let Some(x) = p.tick(&t, g.obbligo) {
                out.push((lap, x));
            }
            age += 1;
            if g.fermate.contains(&lap) {
                t.on_pit_road = true;
                p.tick(&t, g.obbligo);
                t.speed_kmh = 0.0;
                p.tick(&t, g.obbligo);
                t.speed_kmh = 150.0;
                t.on_pit_road = false;
                p.tick(&t, g.obbligo);
                (age, extra) = (0, 0.0);
            }
            a_giro(lap, &mut p, &t);
        }
        let _ = age;
        (p, out)
    }

    #[test]
    fn f4_zitta() {
        // gomme che non calano e sosta obbligatoria: una sosta a metà, Serena non dice niente
        for seme in 1..200 {
            let (_, out) = corri(Gara { giri: 25, rumore: 0.4, seme, ..Default::default() }, |lap, p, _| {
                if (6..11).contains(&lap) {
                    assert_eq!(p.rows.iter().map(|r| r.total).collect::<Vec<_>>(), [1, 2]);
                    assert!((9..=16).contains(&p.rows[0].stops[0]), "{:?}", p.rows);
                }
            });
            assert!(out.len() <= 1, "{seme}: {out:?}");
        }
        let zitte = (1..200).filter(|s| corri(Gara { giri: 25, rumore: 0.4, seme: *s, ..Default::default() }, |_, _, _| {}).1.is_empty()).count();
        assert!(zitte >= 190, "{zitte}");
    }

    #[test]
    fn propone_due_soste() {
        let (p, out) = corri(Gara { calo: |_| 0.35, fermate: vec![], ..Default::default() }, |_, _, _| {});
        assert!(!out.is_empty());
        println!("{out:?}");
        assert!(out[0].0 <= 8, "{out:?}");
        assert!(out[0].1.starts_with("Le gomme calano. Con due soste guadagni ") && out[0].1.ends_with(". Decidi tu"), "{out:?}");
        assert!(out.len() <= 3, "{out:?}");
        let _ = p;
    }

    #[test]
    fn chi_guida_decide() {
        let mut detto = String::new();
        let (p, out) = corri(Gara { calo: |_| 0.35, fermate: vec![11, 22], ..Default::default() }, |lap, p, t| {
            if lap == 8 {
                assert!(p.text(t).starts_with("Una sosta, box "), "{}", p.text(t));
                let v = p.view(t);
                assert_eq!(v["rows"][1]["go"], true);
                assert_eq!(v["rows"][0]["mine"], true);
                detto = p.scegli(t, "piano_due").0;
                assert_eq!(p.segui, Some(2));
                assert_eq!(p.view(t)["rows"][1]["mine"], true);
            }
            if lap == 12 {
                assert_eq!(p.fatte, [11]);
                assert_eq!(p.rows.iter().map(|r| (r.total, r.stops.len())).collect::<Vec<_>>(), [(1, 0), (2, 1)]);
                assert_eq!(p.segui, Some(2));
            }
        });
        assert!(detto.starts_with("Due soste, box "), "{detto}");
        assert_eq!(p.fatte, [11, 22]);
        // dopo la scelta non insiste per tornare indietro
        assert!(out.iter().all(|x| x.0 <= 8), "{out:?}");
    }

    #[test]
    fn safety_car_e_primi_giri() {
        corri(Gara { calo: |_| 0.2, sc: 10..13, ..Default::default() }, |lap, p, t| {
            let s = p.view(t)["state"].as_str().unwrap().to_string();
            match lap {
                1..=4 => assert_eq!(s, "impara", "{lap}"),
                6..=9 => assert_eq!(s, "ok", "{lap}"),
                10..=14 => assert_eq!(s, "fermi", "{lap}"),
                17..=30 => assert_eq!(s, "ok", "{lap}"),
                _ => {}
            }
        });
    }

    #[test]
    fn altre_gare() {
        // sprint senza obbligo: nessuna sosta, e l'altra è peggio
        let (_, out) = corri(Gara { giri: 12, obbligo: 0, ..Default::default() }, |lap, p, t| {
            if lap == 7 {
                assert_eq!(p.rows[0].total, 0);
                assert!(p.text(t).starts_with("Nessuna sosta, nessun altro box da fare. Con una sosta perdi 25 secondi"), "{}", p.text(t));
            }
        });
        assert!(out.is_empty());
        // passaggio ai box senza fermarsi (penalità): non è una sosta
        let mut p = Piani { prev: -1, ..Default::default() };
        let mut t = Tele { session: "Race".into(), session_state: 4, on_track: true, speed_kmh: 60.0, lap_completed: 5, on_pit_road: true, ..Default::default() };
        p.tick(&t, 0);
        t.on_pit_road = false;
        p.tick(&t, 0);
        assert!(p.fatte.is_empty());
        // fuori dalla gara non dà numeri
        let t = Tele { session: "Practice".into(), ..Default::default() };
        p.tick(&t, 0);
        assert_eq!(p.scegli(&t, "cambia_piano"), ("I piani di sosta li faccio in gara".into(), false));
    }

    #[test]
    fn lunga_e_in_fretta() {
        // 24 ore: 700 giri, pieno da 30; il conto di un giro deve costare poco
        let b = Base { left: 700, age: 0, calo: 0.05, loss: 40.0, now_max: 30, full_max: 30 };
        let t = std::time::Instant::now();
        let k = (0..=40).find(|k| migliore(b, *k).is_some()).unwrap();
        assert_eq!(k, 23);
        assert!(t.elapsed().as_millis() < 20);
    }
}
