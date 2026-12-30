//! S4 (30/12/2026, bozza A approvata da Gianluca) · Confronto tra due setup: i giri prima e dopo una modifica.
//! Con lo stesso setup due gruppi di 5 giri di F4 differiscono di solito di 0,25 s: il tempo sul giro da solo non dà
//! un verdetto. Contano il problema (in quanti giri si vede), il tempo in quella curva e il parere del pilota.

use crate::assetto::Said;
use crate::diagnosi::{corners, Diag, Zone};
use serde::Serialize;

/// giri puliti che servono per parte
pub const NEED: usize = 5;
/// quota di giri che deve cambiare perché il problema conti; nelle altre curve (sono tante) serve di più
const MOVE: f64 = 0.3;
const MOVE_ELSE: f64 = 0.6;
/// quanto deve superare la variazione normale: tarato su 23 uscite vere di F4 divise in due (stesso setup)
const SURE: f64 = 2.0;
/// come SURE, per il giro intero tra due basi
const LAP: f64 = 2.8;
/// condizioni confrontabili: gradi di pista e litri di benzina
const TEMP: f32 = 5.0;
const FUEL: f32 = 5.0;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub value: String,
    /// "g" meglio · "b" peggio · "" non conta
    pub level: &'static str,
    pub word: &'static str,
}

#[derive(Serialize, Clone, Debug)]
pub struct Turn {
    pub n: usize,
    /// secondi in più (+) o in meno, e quanto varia di solito
    pub d: f64,
    pub lim: f64,
    /// quota di giri con il problema, prima e dopo
    pub a: f64,
    pub b: f64,
    pub focus: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Side {
    pub laps: usize,
    pub temp: f32,
    pub fuel: f32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Cmp {
    /// "yes" meglio · "no" peggio · "mix" meglio lì e peggio altrove · "unk" non si può dire · "bad" non confrontabile
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    pub a: Side,
    pub b: Side,
    pub rows: Vec<Row>,
    pub turns: Vec<Turn>,
}

fn secs(x: f64) -> String {
    format!("{}{:.2} s", if x > 0.004 { "+" } else if x < -0.004 { "−" } else { "" }, x.abs()).replace('.', ",")
}
fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}
fn fuel(d: &Diag) -> f32 {
    (d.fuel[0] + d.fuel[1]) / 2.0
}
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// Le uscite si possono mettere insieme o confrontare?
fn alike(a: &Diag, b: &Diag) -> bool {
    a.wet == b.wet && (a.temp - b.temp).abs() <= TEMP && (fuel(a) - fuel(b)).abs() <= FUEL
}

/// Tempo di ogni giro tra due punti della pista
fn part(runs: &[&Diag], s: f64, e: f64) -> Vec<f64> {
    let mut out = vec![];
    for lap in runs.iter().flat_map(|d| &d.splits) {
        let n = lap.len() as f64;
        let t: f64 = lap.iter().enumerate().map(|(i, ms)| ((e * n).min(i as f64 + 1.0) - (s * n).max(i as f64)).clamp(0.0, 1.0) * *ms as f64).sum();
        out.push(t / 1000.0);
    }
    out
}

/// Differenza tra due gruppi di giri e quanto può variare per caso (k: quanto essere severi)
fn delta(a: Vec<f64>, b: Vec<f64>, k: f64) -> Option<(f64, f64)> {
    if a.len() < 3 || b.len() < 3 {
        return None;
    }
    let var = |v: &[f64]| {
        let m = v.iter().sum::<f64>() / v.len() as f64;
        v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64 / v.len() as f64
    };
    // con pochi giri la variazione si conosce male: si allarga il margine
    let k = k * (1.0 + 1.2 / (a.len() + b.len() - 2) as f64);
    let lim = (k * 1.25 * (var(&a) + var(&b)).sqrt()).max(0.05);
    Some((median(b) - median(a), lim))
}

/// Quota di giri di un gruppo di uscite con il problema, nella curva che contiene quel punto
fn share(runs: &[&Diag], z: &Zone, f: &dyn Fn(&Zone) -> f64) -> f64 {
    let (mut hit, mut all) = (0.0, 0.0);
    for d in runs {
        let w = d.used().max(1) as f64;
        all += w;
        if let Some(x) = d.zones.iter().filter(|x| z.apex >= x.s - 0.02 && z.apex <= x.e + 0.02).min_by(|a, b| (a.apex - z.apex).abs().total_cmp(&(b.apex - z.apex).abs())) {
            hit += w * f(x).min(1.0);
        }
    }
    if all > 0.0 { hit / all } else { 0.0 }
}

/// Di quanto deve cambiare la quota di giri per non essere un caso: con pochi giri serve di più
fn move_lim(a: f64, b: f64, na: usize, nb: usize, min: f64, k: f64) -> f64 {
    let (na, nb) = (na.max(1) as f64, nb.max(1) as f64);
    let p = (a * na + b * nb) / (na + nb);
    (k * (p * (1.0 - p) * (1.0 / na + 1.0 / nb)).sqrt()).max(min) - 1e-9
}

fn any(x: &[f64; 3]) -> f64 {
    x.iter().sum()
}

/// Quota di giri del problema in una curva. La parte della curva non conta: può spostarsi. None = non si misura
fn metric(problem: &str) -> Option<(&'static str, fn(&Zone) -> f64)> {
    Some(match problem {
        "under" => ("Sottosterzo", |z| any(&z.under)),
        "over" => ("Sovrasterzo", |z| any(&z.over)),
        "brake" => ("Posteriore instabile in frenata", |z| z.over[0].max(z.lock_r)),
        "traction" => ("Pattinamento", |z| z.spin),
        "bottom" => ("Fondo a rischio", |z| z.low),
        "lock" => ("Bloccaggi davanti", |z| z.lock_f),
        _ => return None,
    })
}

const SIDE: [&str; 4] = ["under", "over", "lock", "traction"];

/// `before` e `after`: uscite con il setup di prima e con quello nuovo, la più recente per ultima.
/// `feel`: parere del pilota ("yes" | "eq" | "no")
pub fn compare(before: &[Diag], after: &[Diag], said: &Said, pct: Option<f64>, feel: &str) -> Option<Cmp> {
    let last = after.last()?;
    // l'uscita di prima più simile a quella nuova; poi si sommano quelle uguali per condizioni
    let base = before.iter().rev().find(|d| alike(d, last)).or(before.last())?;
    let a: Vec<&Diag> = before.iter().filter(|d| alike(d, base)).collect();
    let good: Vec<&Diag> = after.iter().filter(|d| alike(d, base)).collect();
    let ok = !good.is_empty();
    let b = if ok { good } else { vec![last] };
    let side = |r: &[&Diag]| Side { laps: r.iter().map(|d| d.laps).sum(), temp: r.iter().map(|d| d.temp).sum::<f32>() / r.len() as f32, fuel: r.iter().map(|d| fuel(d)).sum::<f32>() / r.len() as f32 };
    let (sa, sb) = (side(&a), side(&b));
    let stop = |title: &str, text: String| Some(Cmp { kind: "bad", title: title.into(), text, a: sa.clone(), b: sb.clone(), rows: vec![], turns: vec![] });
    if !ok {
        let mut why = vec![];
        if base.wet != last.wet {
            why.push("pista bagnata in una sola delle due uscite".to_string());
        }
        if (base.temp - last.temp).abs() > TEMP {
            why.push(format!("pista {:+.0} gradi", last.temp - base.temp).replace('-', "−"));
        }
        if (fuel(base) - fuel(last)).abs() > FUEL {
            why.push(format!("benzina {:+.0} litri", fuel(last) - fuel(base)).replace('-', "−"));
        }
        return stop("Confronto non valido", format!("{}: la differenza può venire da lì, non dalla modifica.", cap(&why.join(", "))));
    }
    if sa.laps < NEED || sb.laps < NEED {
        return stop("Servono altri giri", format!("Per confrontare servono almeno {NEED} giri puliti per parte: prima sono {}, dopo {}.", sa.laps, sb.laps));
    }

    let m = metric(&said.problem);
    let f = m.map(|x| x.1);
    let sh = |r: &[&Diag], z: &Zone| f.map(|f| share(r, z, &f)).unwrap_or(0.0);
    // le curve del commento
    let focus: Vec<usize> = if said.place == "corner" {
        base.corner(said, pct).map(|z| vec![z.n]).unwrap_or_default()
    } else {
        base.zones.iter().filter(|z| base.of_place(&said.place, z) && sh(&a, z) >= 0.2).map(|z| z.n).collect()
    };
    let is = |z: &Zone| focus.contains(&z.n);
    let used = |r: &[&Diag]| r.iter().map(|d| d.used()).sum::<usize>();
    let (na, nb) = (used(&a), used(&b));
    // tempo: dalla frenata a poco dopo la curva
    let time = |z: &Zone, k: f64| delta(part(&a, z.s - 0.02, z.e + 0.02), part(&b, z.s - 0.02, z.e + 0.02), k);
    // nelle altre curve si è più severi: con tante curve qualcuna cambia per caso
    let turns: Vec<Turn> = base.zones.iter().map(|z| {
        let (d, lim) = time(z, if is(z) { SURE } else { 2.8 }).unwrap_or((0.0, 0.0));
        Turn { n: z.n, d, lim, a: sh(&a, z), b: sh(&b, z), focus: is(z) }
    }).collect();

    let level = |x: f64, lim: f64| if x <= -lim { "g" } else if x >= lim { "b" } else { "" };
    let word = |l: &str| match l { "g" => "Meglio", "b" => "Peggio", _ => "Nella norma" };
    let names = if focus.is_empty() { String::new() } else { corners(&focus) };
    let mut rows: Vec<Row> = vec![];
    let mut signs: Vec<&'static str> = vec![];

    let balance = !matches!(said.problem.as_str(), "under" | "over" | "brake") || a.iter().chain(&b).all(|d| d.balance);
    if let (Some((name, _)), true, true) = (m, balance, !focus.is_empty()) {
        let av = |g: fn(&Turn) -> f64| turns.iter().filter(|t| t.focus).map(g).sum::<f64>() / focus.len() as f64;
        let (x, y) = (av(|t| t.a), av(|t| t.b));
        let l = level(y - x, move_lim(x, y, na, nb, MOVE, 1.64));
        signs.push(l);
        rows.push(Row { name: format!("{name} in {names}"), value: format!("{:.0}% dei giri diventa {:.0}%", x * 100.0, y * 100.0), level: l, word: if l.is_empty() { "Non cambia" } else { word(l) } });
    }
    let sum = |r: &[&Diag]| -> Vec<f64> {
        let mut out: Vec<f64> = vec![];
        for z in base.zones.iter().filter(|z| is(z)) {
            for (i, t) in part(r, z.s - 0.02, z.e + 0.02).into_iter().enumerate() {
                if let Some(x) = out.get_mut(i) { *x += t } else { out.push(t) }
            }
        }
        out
    };
    if let Some((d, lim)) = (!focus.is_empty()).then(|| delta(sum(&a), sum(&b), SURE)).flatten() {
        let l = level(d, lim);
        signs.push(l);
        rows.push(Row { name: format!("Tempo in {names}"), value: secs(d), level: l, word: word(l) });
    }
    let l = match feel { "yes" => "g", "no" => "b", _ => "" };
    signs.push(l);
    rows.push(Row { name: "Il tuo parere".into(), value: match feel { "yes" => "Meglio", "no" => "Peggio", _ => "Uguale" }.into(), level: l, word: match l { "" => "Uguale", l => word(l) } });

    // cosa è peggiorato altrove, o un problema nuovo nella stessa curva
    let slower: Vec<usize> = turns.iter().filter(|t| !t.focus && t.lim > 0.0 && t.d >= t.lim.max(0.1)).map(|t| t.n).collect();
    let mut lost: Vec<String> = vec![];
    if !slower.is_empty() {
        lost.push(format!("più lento in {}", corners(&slower)));
    }
    for k in SIDE {
        let Some((name, f)) = metric(k) else { continue };
        if matches!(k, "under" | "over") && !a.iter().chain(&b).all(|d| d.balance) {
            continue;
        }
        let v: Vec<usize> = base.zones.iter().filter(|z| !(is(z) && k == said.problem)).filter(|z| {
            let (x, y) = (share(&a, z, &f), share(&b, z, &f));
            y - x >= move_lim(x, y, na, nb, MOVE_ELSE, 2.6)
        }).map(|z| z.n).collect();
        if !v.is_empty() {
            lost.push(format!("{} in {}", name.to_lowercase(), corners(&v)));
        }
    }
    rows.push(Row { name: "Altre curve".into(), value: if lost.is_empty() { "Nessuna differenza che conta".into() } else { cap(&lost.join(", ")) }, level: if lost.is_empty() { "" } else { "b" }, word: if lost.is_empty() { "Nella norma" } else { "Peggio" } });
    if let Some((d, lim)) = delta(part(&a, 0.0, 1.0), part(&b, 0.0, 1.0), SURE) {
        let l = level(d, lim);
        rows.push(Row { name: "Tempo sul giro".into(), value: secs(d), level: l, word: word(l) });
    }

    let (g, bad) = (signs.iter().filter(|x| **x == "g").count(), signs.iter().filter(|x| **x == "b").count());
    let wh = if names.is_empty() { "lì".to_string() } else { format!("in {names}") };
    let (kind, title, text) = if g >= 2 && bad == 0 && lost.is_empty() {
        ("yes", "Meglio: tienila".to_string(), format!("Migliora {wh} e nelle altre curve non perdi niente che conti."))
    } else if g >= 2 && bad == 0 {
        ("mix", format!("Dipende: migliora {wh}, ma non altrove"), format!("C'è qualcosa di peggio: {}. Decidi tu cosa pesa di più.", lost.join(", ")))
    } else if g == 0 && bad >= 2 {
        ("no", "Peggio: torna a prima".to_string(), format!("La modifica non ha aiutato {wh}{}.", if lost.is_empty() { String::new() } else { format!(" e c'è di più: {}", lost.join(", ")) }))
    } else if g > 0 && bad > 0 {
        ("unk", "Non si può dire".to_string(), "I segnali non sono d'accordo tra loro. Fai altri 5 giri con questo setup, o torna a prima per 5 giri.".to_string())
    } else {
        ("unk", "Non si può dire".to_string(), "Le differenze sono quelle normali tra un giro e l'altro. Fai altri 5 giri con questo setup, o torna a prima per 5 giri.".to_string())
    };
    Some(Cmp { kind, title, text, a: sa, b: sb, rows, turns })
}

/// S5 · Due basi sulla stessa pista: quale è più veloce. Qui non c'è un problema da guardare, quindi conta il giro
/// intero e il margine è più severo. `kind`: "a" | "b" | "unk" | "bad"
pub fn bases(a: &[Diag], b: &[Diag], names: [&str; 2]) -> Option<Cmp> {
    // le due uscite più recenti con condizioni simili; poi si sommano quelle uguali
    let (x, y) = b.iter().rev().flat_map(|y| a.iter().rev().map(move |x| (x, y))).find(|(x, y)| alike(x, y)).or(a.last().zip(b.last()))?;
    let ok = alike(x, y);
    let pick = |r: &'_ [Diag], z: &Diag| -> Vec<Diag> { r.iter().filter(|d| alike(d, z) && (!ok || alike(d, x))).cloned().collect() };
    let (a, b) = (pick(a, x), pick(b, y));
    let (a, b): (Vec<&Diag>, Vec<&Diag>) = (a.iter().collect(), b.iter().collect());
    let side = |r: &[&Diag]| Side { laps: r.iter().map(|d| d.laps).sum(), temp: r.iter().map(|d| d.temp).sum::<f32>() / r.len().max(1) as f32, fuel: r.iter().map(|d| fuel(d)).sum::<f32>() / r.len().max(1) as f32 };
    let (sa, sb) = (side(&a), side(&b));
    let out = |kind, title: String, text: String, turns| Some(Cmp { kind, title, text, a: sa.clone(), b: sb.clone(), rows: vec![], turns });
    if !ok {
        return out("bad", "Confronto non valido".into(), format!("Tra le due uscite cambia troppo: servono la stessa pista asciutta o bagnata, al massimo {TEMP:.0} gradi e {FUEL:.0} litri di differenza."), vec![]);
    }
    if sa.laps < NEED || sb.laps < NEED {
        return out("bad", "Servono altri giri".into(), format!("Servono almeno {NEED} giri puliti per base, in condizioni simili: adesso sono {} e {}.", sa.laps, sb.laps), vec![]);
    }
    let Some((d, lim)) = delta(part(&a, 0.0, 1.0), part(&b, 0.0, 1.0), LAP) else {
        return out("bad", "Servono altri giri".into(), "I primi giri di ogni uscita non contano, perché le gomme sono fredde. Fanne altri 5 per base.".into(), vec![]);
    };
    let turns: Vec<Turn> = x.zones.iter().map(|z| {
        let (d, lim) = delta(part(&a, z.s - 0.02, z.e + 0.02), part(&b, z.s - 0.02, z.e + 0.02), 2.8).unwrap_or((0.0, 0.0));
        Turn { n: z.n, d, lim, a: 0.0, b: 0.0, focus: false }
    }).collect();
    let n = |x: f64| format!("{x:.2}").replace('.', ",");
    if d.abs() < lim {
        return out("unk", "Non si può dire".into(), format!("Sul giro ci sono {} s di differenza, ma la variazione normale arriva a {}. Tieni quella che ti dà più fiducia, o fai altri 5 giri per base.", n(d.abs()), n(lim)), turns);
    }
    let k = (d < 0.0) as usize;
    out(["a", "b"][k], format!("{}: è la più veloce", names[k]), format!("{} s in meno al giro, oltre la variazione normale ({}).", n(d.abs()), n(lim)), turns)
}

impl Cmp {
    pub fn say(&self) -> String {
        format!("{}. {}", self.title.replace(':', ","), self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> Said {
        Said { problem: "under".into(), phase: "mid".into(), place: "corner".into(), corner: 2, strength: 0 }
    }
    /// 10 tratti da 10 s, con una piccola variazione; `slow`: ms in più nel tratto della curva
    fn run(u: [f64; 3], slow: [i32; 3], laps: usize) -> Diag {
        let zones = (0..3).map(|k| Zone { n: k + 1, s: 0.12 + k as f64 * 0.3, e: 0.18 + k as f64 * 0.3, apex: 0.15 + k as f64 * 0.3, min_spd: 80.0 + k as f64 * 40.0, under: [0.0, u[k], 0.0], ..Default::default() }).collect();
        let splits = (0..laps)
            .map(|l| (0..10).map(|i| (10_000 + [0, 30, -20, 10, -30][l % 5] + if i % 3 == 1 && i < 9 { slow[i / 3] } else { 0 }) as u16).collect())
            .collect();
        Diag { laps, zones, splits, balance: true, temp: 30.0, fuel: [15.0, 13.0], ..Default::default() }
    }
    fn go(b: Diag, feel: &str) -> Cmp {
        compare(&[run([0.0, 0.8, 0.0], [0, 0, 0], 8)], &[b], &said(), None, feel).unwrap()
    }

    #[test]
    fn verdetti() {
        let c = go(run([0.0, 0.2, 0.0], [0, -200, 0], 8), "yes");
        assert_eq!((c.kind, c.title.as_str()), ("yes", "Meglio: tienila"));
        assert_eq!((c.rows[0].name.as_str(), c.rows[0].value.as_str()), ("Sottosterzo in curva 2", "80% dei giri diventa 20%"));
        assert_eq!(c.rows[1].value, "−0,20 s");
        assert!(c.turns[1].focus && !c.turns[0].focus);
        // il problema resta, la curva è più lenta e al pilota non piace
        assert_eq!(go(run([0.0, 0.8, 0.0], [0, 200, 0], 8), "no").kind, "no");
        // risolto lì, ma nasce sottosterzo in un'altra curva
        let c = go(run([0.0, 0.1, 0.9], [0, -200, 0], 8), "yes");
        assert_eq!(c.kind, "mix");
        assert!(c.text.contains("sottosterzo in curva 3"), "{}", c.text);
        assert!(go(run([0.0, 0.1, 0.0], [0, -200, 300], 8), "yes").text.contains("più lento in curva 3"));
        // differenze normali, o un segnale solo, o segnali contrari
        assert_eq!(go(run([0.0, 0.7, 0.0], [0, 10, 0], 8), "eq").kind, "unk");
        assert_eq!(go(run([0.0, 0.8, 0.0], [0, 0, 0], 8), "yes").kind, "unk");
        assert!(go(run([0.0, 0.1, 0.0], [0, -200, 0], 8), "no").text.contains("non sono d'accordo"));
    }

    #[test]
    fn confronti_che_non_valgono() {
        assert_eq!(go(run([0.0; 3], [0; 3], 4), "yes").title, "Servono altri giri");
        let mut b = run([0.0; 3], [0; 3], 6);
        (b.temp, b.fuel) = (39.0, [24.0, 22.0]);
        let c = go(b.clone(), "yes");
        assert_eq!((c.kind, c.title.as_str()), ("bad", "Confronto non valido"));
        assert!(c.text.starts_with("Pista +9 gradi, benzina +9 litri"), "{}", c.text);
        // dopo un'uscita buona quella sbagliata non conta più
        let a = [run([0.0, 0.8, 0.0], [0; 3], 6)];
        assert_eq!(compare(&a, &[b, run([0.0; 3], [0, -200, 0], 6)], &said(), None, "yes").unwrap().b.laps, 6);
        // due uscite uguali si sommano
        assert_eq!(compare(&a, &[run([0.0; 3], [0; 3], 3), run([0.0; 3], [0; 3], 4)], &said(), None, "yes").unwrap().b.laps, 7);
        assert!(compare(&[], &a, &said(), None, "yes").is_none());
        // riassunti vecchi, senza tempi: restano il problema e il parere
        let mut old = run([0.0, 0.8, 0.0], [0; 3], 8);
        old.splits.clear();
        let c = compare(&[old], &[run([0.0; 3], [0; 3], 8)], &said(), None, "yes").unwrap();
        assert_eq!((c.kind, c.rows.len()), ("yes", 3));
    }
}
