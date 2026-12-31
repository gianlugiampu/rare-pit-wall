//! S6 (31/12/2026, bozza approvata da Gianluca: programma e sito, con i nomi) · Memoria del team.
//! Setup condivisi: solo quelli che il pilota segna «del team», solo a setup libero; quelli comprati restano sul PC.
//! Modifiche provate: conta l'esito del confronto. Due piloti «meglio» e nessuno «peggio» = affidabile, sale per prima.
//! Qui ci sono le regole; invio e comandi sono in assetto.rs, il sito risponde da /api/pitwall/setup-team.

use crate::consiglio::{Opt, Try, F4};
use crate::partenza::{self, Sheet};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// giri puliti prima di chiedere se condividerlo
const LAPS: u32 = crate::consiglio::LAPS;
/// un setup comprato e poi ritoccato resta comprato: fino a tante voci diverse, sulla stessa pista
const TOUCHED: usize = 4;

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
    track: i64,
    sheet: Sheet,
    bought: bool,
}

/// Setup di un pilota, dal sito
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Mate {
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
    /// ultima risposta del sito (0 = mai: la memoria non compare)
    pub at: u64,
}

/// Il setup con cui si è girato, da condividere o no
pub struct Run<'a> {
    pub track: i64,
    pub name: &'a str,
    pub sheet: Sheet,
    pub laps: u32,
    pub temp: Option<f32>,
    pub wet: bool,
    pub changes: Vec<Change>,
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
pub fn changes(tries: &[Try], track: i64, sheet: &Sheet) -> Vec<Change> {
    let mut out: Vec<Change> = vec![];
    for t in tries.iter().filter(|t| t.car == F4 && t.track == track && t.result == "yes") {
        match out.iter_mut().find(|c| c.adj == t.adj) {
            Some(c) if partenza::near(&t.adj, c.to, t.from) => c.to = t.to,
            Some(c) => (c.from, c.to) = (t.from, t.to),
            None => out.push(Change { adj: t.adj.clone(), from: t.from, to: t.to }),
        }
    }
    out.retain(|c| !partenza::near(&c.adj, c.from, c.to) && sheet.get(&c.adj).is_some_and(|x| partenza::near(&c.adj, *x, c.to)));
    out
}

impl Team {
    /// Comprato, o comprato e poi ritoccato
    pub fn bought(&self, track: i64, s: &Sheet) -> bool {
        self.marks.iter().any(|m| m.bought && m.track == track && partenza::apart(&m.sheet, s) <= TOUCHED)
    }

    fn live(&self, track: i64) -> Option<&Mine> {
        self.mine.iter().find(|m| m.track == track && !m.gone)
    }

    /// "" = niente da chiedere
    fn state(&self, r: &Run) -> &'static str {
        if self.bought(r.track, &r.sheet) {
            return "bought";
        }
        let own = self.marks.iter().any(|m| !m.bought && m.track == r.track && partenza::same(&m.sheet, &r.sheet));
        match self.live(r.track) {
            Some(m) if partenza::same(&m.sheet, &r.sheet) && m.changes == r.changes => "shared",
            Some(_) if own => "other",
            // il setup di un compagno, così com'è: è già del team
            _ if self.setups.iter().any(|x| !x.me && x.track == r.track && partenza::same(&x.sheet, &r.sheet)) => "",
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
        let changes: Vec<String> = r.changes.iter().filter_map(|c| partenza::change(&c.adj, c.from, c.to)).collect();
        json!({ "state": state, "track": r.name, "laps": r.laps, "changes": changes, "sent": self.live(r.track).is_none_or(|m| m.sent) })
    }

    /// I tasti: "share" | "bought" | "mine" | "remove" | "free" (non è comprato)
    pub fn set(&mut self, key: &str, r: &Run, at: u64) {
        let drop_marks = |t: &mut Team| t.marks.retain(|m| m.track != r.track || if m.bought { partenza::apart(&m.sheet, &r.sheet) > TOUCHED } else { !partenza::same(&m.sheet, &r.sheet) });
        let mark = |t: &mut Team, bought: bool| {
            t.marks.push(Mark { track: r.track, sheet: r.sheet.clone(), bought });
            let n = t.marks.len().saturating_sub(100);
            t.marks.drain(..n);
        };
        match key {
            // solo quando il programma l'ha chiesto o si può ancora fare: mai uno comprato
            "share" if ["ask", "update", "mine", "other"].contains(&self.state(r)) => {
                drop_marks(self);
                self.mine.retain(|m| m.track != r.track);
                let mut sheet = r.sheet.clone();
                sheet.remove("fuel");
                self.mine.push(Mine { track: r.track, name: r.name.into(), sheet, laps: r.laps, temp: r.temp, wet: r.wet, changes: r.changes.clone(), at, ..Default::default() });
            }
            "bought" | "mine" => {
                drop_marks(self);
                mark(self, key == "bought");
                // quello condiviso era lo stesso: esce dal team
                if key == "bought" {
                    for m in self.mine.iter_mut().filter(|m| m.track == r.track && partenza::apart(&m.sheet, &r.sheet) <= TOUCHED) {
                        (m.gone, m.sent) = (true, false);
                    }
                }
            }
            "remove" => {
                for m in self.mine.iter_mut().filter(|m| m.track == r.track) {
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
    pub fn mates(&self, track: i64) -> Vec<&Mate> {
        let mut l: Vec<&Mate> = self.setups.iter().filter(|m| !m.me && m.track == track).collect();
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
    pub fn order(&self, problem: &str, opts: &mut [Opt]) {
        if self.at == 0 {
            return;
        }
        let way = |o: &Opt| self.ways.iter().find(|w| w.problem == problem && w.adj == o.id && w.dir * (o.nums.1 - o.nums.0) > 0.0 && !w.votes.is_empty());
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
        let id = |m: &Mine| json!({ "trackId": m.track, "carId": F4, "track": m.name, "at": m.at });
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
        let hit = |l: &[Value], m: &Mine| l.iter().any(|v| v["trackId"] == m.track && v["at"] == m.at);
        self.mine.retain(|m| !(m.gone && hit(gone, m)));
        for m in self.mine.iter_mut().filter(|m| !m.gone && hit(share, m)) {
            m.sent = true;
        }
    }

    /// Risposta del sito. Anche un altro PC può aver condiviso o tolto il mio setup
    pub fn learn(&mut self, c: Cloud, at: u64) {
        self.at = at;
        self.ways = c.ways;
        self.setups = c.setups.into_iter().filter(|m| partenza::whole(&m.sheet)).collect();
        self.mine.retain(|m| !m.sent || self.setups.iter().any(|x| x.me && x.track == m.track));
        for x in self.setups.iter().filter(|x| x.me) {
            if !self.mine.iter().any(|m| m.track == x.track) {
                self.mine.push(Mine { track: x.track, sheet: x.sheet.clone(), laps: x.laps, temp: x.temp, wet: x.wet, at: x.at, sent: true, ..Default::default() });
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
        Run { track: 5, name: "Suzuka", sheet: sheet(&raw(2, rw, false)).unwrap(), laps, temp: Some(29.0), wet: false, changes: vec![] }
    }
    fn vote(name: &str, outcome: &str) -> Vote {
        Vote { name: name.into(), me: false, outcome: outcome.into(), track: "Suzuka".into() }
    }
    fn mate(id: &str, me: bool, rw: i32) -> Mate {
        let mut s = sheet(&raw(2, rw, false)).unwrap();
        s.remove("fuel");
        Mate { id: id.into(), name: "Anna".into(), me, track: 5, sheet: s, laps: 41, at: 10, ..Default::default() }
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
        assert!(!t.bought(6, &run(8, 9).sheet)); // un'altra pista
        t.set("free", &run(6, 9), 4);
        assert_eq!(t.state(&run(8, 9)), "ask");
    }

    #[test]
    fn modifiche_tenute() {
        let t = |adj: &str, from, to, result: &str| Try { car: F4, track: 5, adj: adj.into(), from, to, result: result.into(), ..Default::default() };
        let l = [t("rw", 10.0, 8.0, "yes"), t("farb", 5.0, 4.0, "no"), t("rw", 8.0, 6.0, "yes"), t("fw", 1.0, 3.0, "yes")];
        assert_eq!(changes(&l, 5, &run(6, 9).sheet), [Change { adj: "rw".into(), from: 10.0, to: 6.0 }]); // l'ala davanti non è più quella
        assert!(changes(&l, 6, &run(6, 9).sheet).is_empty());
        assert_eq!(partenza::change("rw", 10.0, 6.0).unwrap(), "Ala posteriore da 10° a 6°");
        // tenere un'altra modifica: chiede se aggiornare
        let mut m = Team::default();
        m.set("share", &run(6, 9), 1);
        assert_eq!(m.state(&Run { changes: changes(&l, 5, &run(6, 9).sheet), ..run(6, 9) }), "update");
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
            t.order("under_slow", &mut o);
            o.into_iter().map(|o| (o.id, o.team.map(|l| l.text).unwrap_or_default())).collect::<Vec<_>>()
        };
        let mut t = Team::default();
        assert_eq!(ids(&t), [("farb", String::new()), ("rarb", String::new()), ("fspr", String::new())]); // sito mai sentito
        let way = |adj: &str, dir, votes| Way { problem: "under_slow".into(), adj: adj.into(), dir, votes };
        t.learn(Cloud { setups: vec![], ways: vec![way("rarb", 1.0, vec![vote("Anna", "better")]), way("fspr", 1.0, vec![vote("Anna", "better"), vote("Bruno", "better")])] }, 9);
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
        t.learn(Cloud { setups: vec![mate("io", true, 8), mate("a", false, 6), half], ways: vec![] }, 9);
        assert_eq!((t.state(&run(8, 9)), t.state(&run(6, 9)), t.mates(5).len(), t.mate("io").is_none()), ("shared", "", 1, true));
        t.skip("a");
        assert!(t.skipped(t.mate("a").unwrap()));
        t.setups[1].at = 99;
        assert!(!t.skipped(t.mate("a").unwrap()));
        // tolto altrove
        t.learn(Cloud::default(), 10);
        assert_eq!(t.state(&run(8, 9)), "ask");
        // la risposta vera del sito
        let c: Cloud = serde_json::from_str(r#"{"setups":[{"id":"u","name":"Anna","me":false,"track":5,"sheet":{"rw":8},"laps":3,"temp":null,"wet":false,"kept":0,"at":5}],"ways":[{"problem":"lock","adj":"bias","dir":-1,"votes":[{"name":"Anna","me":false,"outcome":"better","track":"Suzuka"}]}]}"#).unwrap();
        assert_eq!((c.setups[0].laps, c.ways[0].dir), (3, -1.0));
    }
}
