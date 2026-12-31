//! S6 (31/12/2026, bozza approvata da Gianluca: programma e sito, con i nomi) · Memoria del team.
//! Setup condivisi: solo quelli che il pilota segna «del team», solo a setup libero; quelli comprati restano sul PC.
//! Modifiche provate: conta l'esito del confronto. Due piloti «meglio» e nessuno «peggio» = affidabile, sale per prima.
//! Qui ci sono le regole; invio e comandi sono in assetto.rs, il sito risponde da /api/pitwall/setup-team.

use crate::consiglio::{Opt, Try, Values, F4};
use crate::partenza::{self, Sheet};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// giri puliti prima di chiedere se condividerlo
const LAPS: u32 = crate::consiglio::LAPS;
/// un setup comprato e poi ritoccato resta comprato: fino a una voce diversa su cinque, sulla stessa pista (F4: 4)
fn touched(car: i64) -> usize {
    partenza::count(car) / 5
}
/// archivi salvati quando c'era solo la F4
fn f4() -> i64 {
    F4
}

/// Una modifica tenuta, dentro un setup condiviso
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Change {
    pub adj: String,
    pub from: f64,
    pub to: f64,
}

/// Il mio setup condiviso di una pista
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
struct Mine {
    #[serde(default = "f4")]
    car: i64,
    track: i64,
    name: String,
    sheet: Sheet,
    laps: u32,
    temp: Option<f32>,
    wet: bool,
    changes: Vec<Change>,
    at: u64,
    sent: bool,
    /// tolto dal team: si tiene finché il sito non conferma
    gone: bool,
}

/// «Solo per me» o «È comprato»
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
struct Mark {
    #[serde(default = "f4")]
    car: i64,
    track: i64,
    sheet: Sheet,
    bought: bool,
}

/// Setup di un pilota, dal sito
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Mate {
    #[serde(default = "f4")]
    pub car: i64,
    pub id: String,
    pub name: String,
    pub me: bool,
    pub track: i64,
    pub sheet: Sheet,
    pub laps: u32,
    pub temp: Option<f32>,
    pub wet: bool,
    /// modifiche tenute che contiene
    pub kept: u32,
    pub at: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
struct Vote {
    name: String,
    me: bool,
    /// "better" | "same" | "worse"
    outcome: String,
    track: String,
}

/// Una modifica provata nel team, un voto per pilota
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
struct Way {
    #[serde(default = "f4")]
    car: i64,
    problem: String,
    adj: String,
    dir: f64,
    votes: Vec<Vote>,
}

/// Risposta del sito
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Cloud {
    setups: Vec<Mate>,
    ways: Vec<Way>,
}

/// Cosa sa il team di una strada del consiglio
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Line {
    pub votes: Vec<String>,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Team {
    mine: Vec<Mine>,
    marks: Vec<Mark>,
    /// setup dei compagni già visti e lasciati lì («Tengo il mio»)
    skip: Vec<String>,
    setups: Vec<Mate>,
    ways: Vec<Way>,
    /// ultima risposta del sito per ogni auto (senza, la memoria non compare)
    pub seen: BTreeMap<i64, u64>,
}

/// Il setup con cui si è girato, da condividere o no
pub struct Run<'a> {
    pub car: i64,
    pub track: i64,
    pub name: &'a str,
    pub sheet: Sheet,
    pub laps: u32,
    pub temp: Option<f32>,
    pub wet: bool,
    pub changes: Vec<Change>,
}

impl Run<'_> {
    fn on(&self, car: i64, track: i64) -> bool {
        (self.car, self.track) == (car, track)
    }
    fn is(&self, s: &Sheet) -> bool {
        partenza::same_of(self.car, s, &self.sheet)
    }
    /// uguale o solo ritoccato
    fn like(&self, s: &Sheet) -> bool {
        partenza::apart_of(self.car, s, &self.sheet) <= touched(self.car)
    }
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Trust {
    Good,
    Bad,
    Split,
    Few,
}

impl Way {
    fn n(&self, o: &str) -> usize {
        self.votes.iter().filter(|v| v.outcome == o).count()
    }
    /// Uno solo può essere un caso: servono due piloti d'accordo e nessuno contrario
    fn trust(&self) -> Trust {
        match (self.n("better"), self.n("worse")) {
            (g, b) if g > 0 && b > 0 => Trust::Split,
            (g, _) if g >= 2 => Trust::Good,
            (_, b) if b >= 2 => Trust::Bad,
            _ => Trust::Few,
        }
    }
    fn line(&self) -> Line {
        let who = |o: &str| {
            let l: Vec<String> = self.votes.iter().filter(|v| v.outcome == o).map(|v| format!("{}{}", if v.me { "te" } else { &v.name }, if v.track.is_empty() { String::new() } else { format!(" ({})", v.track) })).collect();
            (!l.is_empty()).then(|| join(&l))
        };
        let mut said: Vec<String> = vec![];
        for (k, w) in [("better", "meglio"), ("same", "né meglio né peggio"), ("worse", "peggio")] {
            said.extend(who(k).map(|l| format!("{w} per {l}")));
        }
        let mut text = said.join(", ");
        if let Some(c) = text.chars().next() {
            text.replace_range(..c.len_utf8(), &c.to_uppercase().to_string());
        }
        let end = match self.trust() {
            Trust::Good => "Per questo è tra le prime.",
            Trust::Bad => "Per questo è tra le ultime.",
            Trust::Split => "Pareri diversi: l'ordine non cambia.",
            Trust::Few => "Serve un altro pilota per fidarsi.",
        };
        Line { votes: self.votes.iter().map(|v| v.outcome.clone()).collect(), text: format!("{text}. {end}") }
    }
}

/// «A, B e C»
fn join(l: &[String]) -> String {
    match l {
        [a @ .., b] if !a.is_empty() => format!("{} e {b}", a.join(", ")),
        _ => l.concat(),
    }
}

/// Le modifiche tenute che sono ancora in questo setup, una per voce (10 → 8 → 6 diventa 10 → 6)
pub fn changes(tries: &[Try], car: i64, track: i64, sheet: &Sheet) -> Vec<Change> {
    let mut out: Vec<Change> = vec![];
    for t in tries.iter().filter(|t| t.car == car && t.track == track && t.result == "yes") {
        match out.iter_mut().find(|c| c.adj == t.adj) {
            Some(c) if partenza::near(car, &t.adj, c.to, t.from) => c.to = t.to,
            Some(c) => (c.from, c.to) = (t.from, t.to),
            None => out.push(Change { adj: t.adj.clone(), from: t.from, to: t.to }),
        }
    }
    out.retain(|c| !partenza::near(car, &c.adj, c.from, c.to) && sheet.get(&c.adj).is_some_and(|x| partenza::near(car, &c.adj, *x, c.to)));
    out
}

impl Team {
    /// Comprato, o comprato e poi ritoccato
    pub fn bought(&self, car: i64, track: i64, s: &Sheet) -> bool {
        self.marks.iter().any(|m| m.bought && (m.car, m.track) == (car, track) && partenza::apart_of(car, &m.sheet, s) <= touched(car))
    }
    /// Questi valori devono restare sul PC? Se la scheda non li legge tutti, sulla pista di un setup comprato si tengono lo stesso
    pub fn secret(&self, track: i64, v: &Values) -> bool {
        let Some(car) = partenza::car_of(v) else { return false };
        match partenza::sheet_of(car, v) {
            Some(s) => self.bought(car, track, &s),
            None => self.marks.iter().any(|m| m.bought && (m.car, m.track) == (car, track)),
        }
    }

    fn live(&self, r: &Run) -> Option<&Mine> {
        self.mine.iter().find(|m| r.on(m.car, m.track) && !m.gone)
    }
    /// ultima risposta del sito per quest'auto, 0 = mai
    pub fn at(&self, car: i64) -> u64 {
        self.seen.get(&car).copied().unwrap_or(0)
    }

    /// "" = niente da chiedere
    fn state(&self, r: &Run) -> &'static str {
        if self.bought(r.car, r.track, &r.sheet) {
            return "bought";
        }
        let own = self.marks.iter().any(|m| !m.bought && r.on(m.car, m.track) && r.is(&m.sheet));
        match self.live(r) {
            Some(m) if r.is(&m.sheet) && m.changes == r.changes => "shared",
            Some(_) if own => "other",
            // il setup di un compagno, così com'è: è già del team
            _ if self.setups.iter().any(|x| !x.me && r.on(x.car, x.track) && r.is(&x.sheet)) => "",
            _ if own => "mine",
            _ if r.laps < LAPS => "",
            Some(_) => "update",
            None => "ask",
        }
    }

    pub fn json(&self, r: &Run) -> Value {
        let state = self.state(r);
        if state.is_empty() {
            return Value::Null;
        }
        let changes: Vec<String> = r.changes.iter().filter_map(|c| partenza::change(r.car, &c.adj, c.from, c.to)).collect();
        json!({ "state": state, "track": r.name, "laps": r.laps, "changes": changes, "sent": self.live(r).is_none_or(|m| m.sent) })
    }

    /// I tasti: "share" | "bought" | "mine" | "remove" | "free" (non è comprato)
    pub fn set(&mut self, key: &str, r: &Run, at: u64) {
        let drop_marks = |t: &mut Team| t.marks.retain(|m| !r.on(m.car, m.track) || if m.bought { !r.like(&m.sheet) } else { !r.is(&m.sheet) });
        let mark = |t: &mut Team, bought: bool| {
            t.marks.push(Mark { car: r.car, track: r.track, sheet: r.sheet.clone(), bought });
            let n = t.marks.len().saturating_sub(100);
            t.marks.drain(..n);
        };
        match key {
            // solo quando il programma l'ha chiesto o si può ancora fare: mai uno comprato
            "share" if ["ask", "update", "mine", "other"].contains(&self.state(r)) => {
                drop_marks(self);
                self.mine.retain(|m| !r.on(m.car, m.track));
                let mut sheet = r.sheet.clone();
                sheet.remove("fuel");
                self.mine.push(Mine { car: r.car, track: r.track, name: r.name.into(), sheet, laps: r.laps, temp: r.temp, wet: r.wet, changes: r.changes.clone(), at, ..Default::default() });
            }
            "bought" | "mine" => {
                drop_marks(self);
                mark(self, key == "bought");
                // quello condiviso era lo stesso: esce dal team
                if key == "bought" {
                    for m in self.mine.iter_mut().filter(|m| r.on(m.car, m.track) && r.like(&m.sheet)) {
                        (m.gone, m.sent) = (true, false);
                    }
                }
            }
            "remove" => {
                for m in self.mine.iter_mut().filter(|m| r.on(m.car, m.track)) {
                    (m.gone, m.sent) = (true, false);
                }
                drop_marks(self);
                mark(self, false); // non lo richiede subito
            }
            "free" => drop_marks(self),
            _ => {}
        }
    }

    /// Setup dei compagni su questa pista, i più recenti prima
    pub fn mates(&self, car: i64, track: i64) -> Vec<&Mate> {
        let mut l: Vec<&Mate> = self.setups.iter().filter(|m| !m.me && (m.car, m.track) == (car, track)).collect();
        l.sort_by_key(|m| std::cmp::Reverse(m.at));
        l
    }
    pub fn mate(&self, id: &str) -> Option<&Mate> {
        self.setups.iter().find(|m| m.id == id && !m.me)
    }
    pub fn skipped(&self, m: &Mate) -> bool {
        self.skip.contains(&format!("{} {}", m.id, m.at))
    }
    /// «Tengo il mio»: torna in evidenza solo se il compagno lo aggiorna
    pub fn skip(&mut self, id: &str) {
        if let Some(k) = self.mate(id).map(|m| format!("{} {}", m.id, m.at)) {
            self.skip.push(k);
            let n = self.skip.len().saturating_sub(100);
            self.skip.drain(..n);
        }
    }

    /// Le strade del consiglio con quello che sa il team: affidabili prima, andate peggio in fondo, nessuna sparisce
    pub fn order(&self, car: i64, problem: &str, opts: &mut [Opt]) {
        if self.at(car) == 0 {
            return;
        }
        let way = |o: &Opt| self.ways.iter().find(|w| w.car == car && w.problem == problem && w.adj == o.id && w.dir * (o.nums.1 - o.nums.0) > 0.0 && !w.votes.is_empty());
        for o in opts.iter_mut() {
            o.team = Some(way(o).map(Way::line).unwrap_or(Line { votes: vec![], text: "Non l'ha ancora provata nessuno.".into() }));
        }
        opts.sort_by_key(|o| match way(o).map(Way::trust) {
            Some(Trust::Good) => 0,
            Some(Trust::Bad) => 2,
            _ => 1,
        });
    }

    /// Da mandare al sito: (setup condivisi, setup tolti)
    pub fn queue(&self) -> (Vec<Value>, Vec<Value>) {
        let (gone, new): (Vec<&Mine>, Vec<&Mine>) = self.mine.iter().filter(|m| !m.sent).partition(|m| m.gone);
        let id = |m: &Mine| json!({ "trackId": m.track, "carId": m.car, "track": m.name, "at": m.at });
        let full = |m: &Mine| {
            let mut v = id(m);
            for (k, x) in [("sheet", json!(m.sheet)), ("laps", json!(m.laps)), ("temp", json!(m.temp)), ("wet", json!(m.wet)), ("changes", json!(m.changes))] {
                v[k] = x;
            }
            v
        };
        (new.into_iter().map(full).collect(), gone.into_iter().map(id).collect())
    }

    /// Il sito ha salvato quello che c'era in coda (se intanto non è cambiato)
    pub fn done(&mut self, share: &[Value], gone: &[Value]) {
        let hit = |l: &[Value], m: &Mine| l.iter().any(|v| v["trackId"] == m.track && v["carId"] == m.car && v["at"] == m.at);
        self.mine.retain(|m| !(m.gone && hit(gone, m)));
        for m in self.mine.iter_mut().filter(|m| !m.gone && hit(share, m)) {
            m.sent = true;
        }
    }

    /// Risposta del sito per un'auto. Anche un altro PC può aver condiviso o tolto il mio setup
    pub fn learn(&mut self, car: i64, c: Cloud, at: u64) {
        self.seen.insert(car, at);
        self.ways.retain(|w| w.car != car);
        self.ways.extend(c.ways.into_iter().map(|w| Way { car, ..w }));
        self.setups.retain(|m| m.car != car);
        self.setups.extend(c.setups.into_iter().filter(|m| partenza::whole(car, &m.sheet)).map(|m| Mate { car, ..m }));
        self.mine.retain(|m| m.car != car || !m.sent || self.setups.iter().any(|x| x.me && (x.car, x.track) == (m.car, m.track)));
        for x in self.setups.iter().filter(|x| x.me && x.car == car) {
            if !self.mine.iter().any(|m| (m.car, m.track) == (car, x.track)) {
                self.mine.push(Mine { car, track: x.track, sheet: x.sheet.clone(), laps: x.laps, temp: x.temp, wet: x.wet, at: x.at, sent: true, ..Default::default() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consiglio::{Book, Now};
    use crate::partenza::{sheet, tests::raw};

    fn run(rw: i32, laps: u32) -> Run<'static> {
        Run { car: F4, track: 5, name: "Suzuka", sheet: sheet(&raw(2, rw, false)).unwrap(), laps, temp: Some(29.0), wet: false, changes: vec![] }
    }
    fn vote(name: &str, outcome: &str) -> Vote {
        Vote { name: name.into(), me: false, outcome: outcome.into(), track: "Suzuka".into() }
    }
    fn mate(id: &str, me: bool, rw: i32) -> Mate {
        let mut s = sheet(&raw(2, rw, false)).unwrap();
        s.remove("fuel");
        Mate { car: F4, id: id.into(), name: "Anna".into(), me, track: 5, sheet: s, laps: 41, at: 10, ..Default::default() }
    }

    #[test]
    fn condividere_e_togliere() {
        let mut t = Team::default();
        assert_eq!((t.state(&run(8, 2)), t.state(&run(8, 5))), ("", "ask"));
        t.set("mine", &run(8, 9), 1);
        assert_eq!(t.state(&run(8, 9)), "mine");
        t.set("share", &run(8, 9), 2);
        assert_eq!(t.state(&run(8, 20)), "shared");
        let (s, g) = t.queue();
        assert!(s.len() == 1 && g.is_empty() && s[0]["sheet"].get("fuel").is_none() && s[0]["sheet"]["rw"] == 8.0);
        t.done(&s, &g);
        assert!(t.queue().0.is_empty());
        // un altro setup sulla stessa pista: chiede se aggiornarlo, e se no non insiste
        assert_eq!(t.state(&run(6, 9)), "update");
        t.set("mine", &run(6, 9), 3);
        assert_eq!(t.state(&run(6, 9)), "other");
        t.set("share", &run(6, 9), 4);
        // condiviso di nuovo mentre il primo invio era in volo: resta in coda
        t.done(&s, &g);
        assert_eq!(t.queue().0.len(), 1);
        t.set("remove", &run(6, 9), 5);
        let (s, g) = t.queue();
        assert!(s.is_empty() && g.len() == 1 && t.state(&run(6, 9)) == "mine");
        t.done(&s, &g);
        assert!(t.mine.is_empty());
        // si salva e si rilegge
        let b: Team = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(b.state(&run(6, 9)), "mine");
    }

    #[test]
    fn comprato_resta_sul_pc() {
        let mut t = Team::default();
        t.set("share", &run(8, 9), 1);
        t.set("bought", &run(8, 9), 2);
        assert_eq!((t.queue().0.len(), t.queue().1.len()), (0, 1)); // era condiviso: si toglie
        for rw in [8, 6] {
            t.set("share", &run(rw, 9), 3); // anche ritoccato
            assert_eq!((t.state(&run(rw, 9)), t.queue().0.len()), ("bought", 0));
        }
        assert!(!t.bought(F4, 6, &run(8, 9).sheet)); // un'altra pista
        t.set("free", &run(6, 9), 4);
        assert_eq!(t.state(&run(8, 9)), "ask");
    }

    #[test]
    fn modifiche_tenute() {
        let t = |adj: &str, from, to, result: &str| Try { car: F4, track: 5, adj: adj.into(), from, to, result: result.into(), ..Default::default() };
        let l = [t("rw", 10.0, 8.0, "yes"), t("farb", 5.0, 4.0, "no"), t("rw", 8.0, 6.0, "yes"), t("fw", 1.0, 3.0, "yes")];
        assert_eq!(changes(&l, F4, 5, &run(6, 9).sheet), [Change { adj: "rw".into(), from: 10.0, to: 6.0 }]); // l'ala davanti non è più quella
        assert!(changes(&l, F4, 6, &run(6, 9).sheet).is_empty());
        assert_eq!(partenza::change(F4, "rw", 10.0, 6.0).unwrap(), "Ala posteriore da 10° a 6°");
        // tenere un'altra modifica: chiede se aggiornare
        let mut m = Team::default();
        m.set("share", &run(6, 9), 1);
        assert_eq!(m.state(&Run { changes: changes(&l, F4, 5, &run(6, 9).sheet), ..run(6, 9) }), "update");
    }

    #[test]
    fn ordine_dei_consigli() {
        let v = {
            let mut v = raw(2, 10, false);
            v.insert("Chassis > Rear > ArbBlade".into(), "3".into());
            v
        };
        let now = Now { car: F4, track: 5, values: &v, bias: None, fixed: false, at: 1 };
        let ids = |t: &Team| {
            let mut o = Book::default().options("under_slow", &now);
            t.order(F4, "under_slow", &mut o);
            o.into_iter().map(|o| (o.id, o.team.map(|l| l.text).unwrap_or_default())).collect::<Vec<_>>()
        };
        let mut t = Team::default();
        assert_eq!(ids(&t), [("farb", String::new()), ("rarb", String::new()), ("fspr", String::new())]); // sito mai sentito
        let way = |adj: &str, dir, votes| Way { car: F4, problem: "under_slow".into(), adj: adj.into(), dir, votes };
        t.learn(F4, Cloud { setups: vec![], ways: vec![way("rarb", 1.0, vec![vote("Anna", "better")]), way("fspr", 1.0, vec![vote("Anna", "better"), vote("Bruno", "better")])] }, 9);
        let o = ids(&t);
        assert_eq!(o.iter().map(|x| x.0).collect::<Vec<_>>(), ["farb", "rarb", "fspr"]); // uno solo non basta, il verso opposto non conta
        assert_eq!((o[0].1.as_str(), o[1].1.as_str()), ("Non l'ha ancora provata nessuno.", "Meglio per Anna (Suzuka). Serve un altro pilota per fidarsi."));
        t.ways = vec![way("rarb", 1.0, vec![vote("Anna", "better"), Vote { me: true, ..vote("Io", "better") }, vote("Carlo", "same")]), way("farb", -1.0, vec![vote("Anna", "worse"), vote("Bruno", "worse")])];
        let o = ids(&t);
        assert_eq!(o.iter().map(|x| x.0).collect::<Vec<_>>(), ["rarb", "fspr", "farb"]);
        assert_eq!(o[0].1, "Meglio per Anna (Suzuka) e te (Suzuka), né meglio né peggio per Carlo (Suzuka). Per questo è tra le prime.");
        t.ways = vec![way("rarb", 1.0, vec![vote("Anna", "better"), vote("Bruno", "better"), vote("Carlo", "worse")])];
        assert_eq!((ids(&t)[0].0, ids(&t)[1].1.ends_with("Pareri diversi: l'ordine non cambia.")), ("farb", true));
    }

    #[test]
    fn dal_sito() {
        let mut t = Team::default();
        let mut half = mate("x", false, 4);
        half.sheet.remove("rw");
        // condiviso da un altro PC, un compagno, uno incompleto
        t.learn(F4, Cloud { setups: vec![mate("io", true, 8), mate("a", false, 6), half], ways: vec![] }, 9);
        assert_eq!((t.state(&run(8, 9)), t.state(&run(6, 9)), t.mates(F4, 5).len(), t.mate("io").is_none()), ("shared", "", 1, true));
        t.skip("a");
        assert!(t.skipped(t.mate("a").unwrap()));
        t.setups[1].at = 99;
        assert!(!t.skipped(t.mate("a").unwrap()));
        // tolto altrove
        t.learn(F4, Cloud::default(), 10);
        assert_eq!(t.state(&run(8, 9)), "ask");
        // la risposta vera del sito
        let c: Cloud = serde_json::from_str(r#"{"setups":[{"id":"u","name":"Anna","me":false,"track":5,"sheet":{"rw":8},"laps":3,"temp":null,"wet":false,"kept":0,"at":5}],"ways":[{"problem":"lock","adj":"bias","dir":-1,"votes":[{"name":"Anna","me":false,"outcome":"better","track":"Suzuka"}]}]}"#).unwrap();
        assert_eq!((c.setups[0].laps, c.ways[0].dir), (3, -1.0));
    }

    /// Ogni auto ha la sua memoria, anche sulla stessa pista
    #[test]
    fn auto_diverse() {
        use crate::consiglio::{LIGIER, SFL};
        use crate::partenza::{sheet_of, tests::{ligier, sfl}};
        let of = |car, v: &Values| Run { car, track: 5, name: "Suzuka", sheet: sheet_of(car, v).unwrap(), laps: 9, temp: None, wet: false, changes: vec![] };
        let (lv, sv) = (ligier("HDF", "On", "11.5°"), sfl(2, 20, 23, 11, false));
        let (l, s) = (of(LIGIER, &lv), of(SFL, &sv));
        let mut t = Team::default();
        for r in [&run(8, 9), &l, &s] {
            assert_eq!(t.state(r), "ask");
            t.set("share", r, 1);
        }
        let (q, g) = t.queue();
        assert_eq!(q.iter().map(|x| x["carId"].as_i64().unwrap()).collect::<Vec<_>>(), [F4, LIGIER, SFL]);
        assert!(q.iter().all(|x| x["sheet"].get("fuel").is_none()));
        t.done(&q[1..2], &g);
        assert_eq!(t.queue().0.len(), 2);
        t.done(&q, &g);
        // il sito risponde per la Ligier: le altre restano com'erano
        let mut m = Mate { id: "a".into(), name: "Anna".into(), track: 5, sheet: sheet_of(LIGIER, &ligier("MDF", "On", "11.5°")).unwrap(), ..Default::default() };
        m.sheet.remove("fuel");
        let way = |v: Vec<Vote>| Way { problem: "over_slow".into(), adj: "rarb".into(), dir: -1.0, votes: v, ..Default::default() };
        t.learn(LIGIER, Cloud { setups: vec![m], ways: vec![way(vec![vote("Anna", "better"), vote("Bruno", "better")])] }, 9);
        assert_eq!((t.state(&l), t.state(&s), t.state(&run(8, 9))), ("ask", "shared", "shared")); // il mio della Ligier non c'è più
        assert_eq!((t.mates(LIGIER, 5).len(), t.mates(SFL, 5).len(), t.at(SFL)), (1, 0, 0));
        let first = |t: &Team, car, v: &Values| {
            let mut o = Book::default().options("over_slow", &Now { car, track: 5, values: v, bias: None, fixed: false, at: 1 });
            t.order(car, "over_slow", &mut o);
            o[0].clone()
        };
        let o = first(&t, LIGIER, &lv);
        assert!(o.id == "rarb" && o.team.unwrap().text.ends_with("Per questo è tra le prime."));
        assert!(first(&t, SFL, &sv).team.is_none()); // per lei il sito non ha ancora risposto
        t.learn(SFL, Cloud::default(), 9);
        assert_eq!(first(&t, SFL, &sv).team.unwrap().text, "Non l'ha ancora provata nessuno.");
        // comprato: vale solo per quell'auto, anche con destra e sinistra diverse
        t.set("bought", &s, 2);
        let mut odd = sv.clone();
        odd.insert("Chassis > LeftRear > SpringRate".into(), "149 N/mm".into());
        assert!(sheet_of(SFL, &odd).is_none() && t.secret(5, &odd) && t.secret(5, &sv) && !t.secret(6, &sv) && !t.secret(5, &lv));
        // il setup del compagno, scelto come base
        let mut shelf = partenza::Shelf::default();
        let n = partenza::Now { car: LIGIER, track: 5, name: "Suzuka", values: &lv, at: 9, per_lap: None, trying: None };
        let a = t.mates(LIGIER, 5)[0];
        let v = shelf.versus(a, &n).unwrap();
        assert_eq!((&v["rows"], &v["same"]), (&json!([["Alette anteriori", "HDF", "MDF"]]), &json!(39)));
        shelf.from_mate(a, &n);
        assert_eq!(shelf.json(&n)["title"], "Il setup di Anna");
        // archivio di prima: tutto della F4
        let old: Team = serde_json::from_str(r#"{"marks":[{"track":5,"bought":true,"sheet":{}}],"ways":[{"problem":"lock","adj":"bias","dir":-1.0,"votes":[]}],"at":7}"#).unwrap();
        assert_eq!((old.marks[0].car, old.ways[0].car, old.at(F4)), (F4, F4, 0));
    }
}
