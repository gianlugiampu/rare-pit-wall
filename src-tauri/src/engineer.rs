//! P4 · Ingegnere a voce: frasi brevi nelle cuffie con la sintesi vocale di Windows (gratis).
//! Regole per non parlare sopra lo spotter di iRacing:
//! - non ripete quello che dice lo spotter (auto a sinistra/destra, partenza, ultimo giro, caution);
//! - parla solo senza auto affiancate, in rettilineo (gas pieno, volante dritto) oppure da fermo ai box;
//! - un messaggio alla volta con una pausa; i messaggi vecchi si buttano, gli avvisi importanti passano avanti.
//! Parla in gara e in qualifica; in qualifica, prova e test dice il tempo del giro e il delta a ogni giro. Quantità «media»: tempi e distacchi ogni 3 giri.

use serde::{Deserialize, Serialize};
use crate::voice;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    pub voice: Option<String>,
    pub volume: u8, // 0–100
    pub fuel: bool,
    pub laptime: bool,
    pub gaps: bool,
    pub flags: bool,
    pub race: bool,
    /// P13 · stratega in gara: chi arriva da dietro, chi puoi prendere, auto ferma davanti, ultimi giri
    pub strategy: bool,
    /// P12 · coach dal vivo (fuori gara) e andamento del passo
    pub coach: bool,
    /// riferimento del coach: "mio" (tuo migliore della sessione) o "compagno" (il più veloce del team, dal sito)
    pub coach_ref: String,
    /// Coach in overlay: bip di frenata 3-2-1 e in quali sessioni
    pub beep: bool,
    pub beep_practice: bool,
    pub beep_quali: bool,
    pub beep_race: bool,
    /// F32 · box automatico: all'entrata in corsia box, benzina e gomme impostate da sole in iRacing
    pub auto_pit: bool,
    /// "tutte", "nessuna" o "iracing" (lascia come impostato in iRacing)
    pub auto_pit_tyres: String,
    /// giri di benzina in più oltre a quelli che servono
    pub auto_pit_margin: f32,
    /// Modalità Scoperta: in prova, prima di ogni curva verso, marcia e frenata
    pub discover: bool,
    /// T3 (10/12/2026): nella Scoperta anche la nota della curva da 1 a 6, come un copilota di rally
    #[serde(default)]
    pub rally: bool,
    /// C3 (11/12/2026): nel consiglio di fine giro la causa vera della perdita e quanto costa ogni pezzo
    pub chain: bool,
    /// C5 (11/12/2026): dopo ogni sosta ingresso, corsia e uscita confrontati con il tuo meglio
    pub pit_analysis: bool,
    /// I12 (22/12/2026): Serena parla delle soste dei compagni
    pub mate_pits: bool,
    /// 29 (22/12/2026): Serena propone di cambiare piano di sosta; soste obbligatorie («auto», «0», «1», «2»)
    pub plans: bool,
    pub must_stops: String,
    /// T2 (10/12/2026): sottosterzo e sovrasterzo nel consiglio di fine giro; solo i problemi che si ripetono
    pub handling: bool,
    pub handling_rep: bool,
    /// B1 (10/12/2026): focus della sessione («» = tutto)
    pub focus: String,
    /// Dispositivo audio per Serena e i bip (vuoto = quello predefinito di Windows)
    pub out_device: String,
    /// Spotter Rare (2/12/2026): auto affiancate dette da Serena, per chi spegne la voce di iRacing
    pub spotter: bool,
    /// Velocità della voce in percentuale (100 = normale)
    pub speed: u8,
    /// Frasi corte (2/12/2026): «P6, davanti 1 e 2» invece della frase intera; i tempi senza i minuti
    pub short: bool,
    /// Quante informazioni dà Serena (richiesta di Gianluca del 4/12/2026): 1 poche, 2 normali, 3 tante
    pub info: u8,
    /// C1 (12/12/2026): manda Coach, distacchi, benzina, box e frasi di Serena a SimHub
    pub simhub: bool,
    /// I1 (21/12/2026): carattere dell'ingegnere, «calmo» (professionale) o «secco» (tipo F1)
    pub style: String,
    /// I1: effetto radio sulla voce di Serena, «leggera» o «nessuna»
    pub radio: String,
    /// I1: i messaggi normali aspettano un rettilineo (gas pieno, volante dritto); spotter e urgenze subito
    pub straights: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: true, voice: None, volume: 80, fuel: true, laptime: true, gaps: true, flags: true, race: true, strategy: true, coach: true, coach_ref: "mio".into(), beep: true, beep_practice: true, beep_quali: true, beep_race: false, auto_pit: false, auto_pit_tyres: "iracing".into(), auto_pit_margin: 1.0, discover: false, rally: false, chain: true, pit_analysis: true, mate_pits: true, plans: true, must_stops: "auto".into(), handling: true, handling_rep: true, focus: String::new(), out_device: String::new(), spotter: false, speed: 100, short: false, info: 2, simhub: false, style: "calmo".into(), radio: "leggera".into(), straights: true }
    }
}

#[derive(Serialize, Clone)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
}

/// Dati di iRacing letti a ogni giro del programma (20 volte al secondo)
// auto affiancate, gas e sterzo non servono più per decidere quando parlare (2/12/2026): restano letti per usi futuri
#[allow(dead_code)]
#[derive(Default, Clone)]
pub struct Tele {
    pub session: String,
    pub on_track: bool,
    pub on_pit_road: bool,
    pub lap_completed: i32,
    pub last_lap: f32,
    pub best_lap: f32,
    pub fuel_l: f32,
    pub fuel_per_lap: Option<f32>,
    pub position: i32,
    pub laps_remain: Option<i32>,
    pub time_remain: Option<f64>,
    pub flags: u32,
    pub incidents: i32,
    pub inc_limit: Option<i32>,
    pub car_alongside: bool,
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub gap_ahead: Option<f32>,
    pub gap_behind: Option<f32>,
    pub speed_kmh: f32,
    /// P13: auto ferma o lentissima in pista davanti, a quanti metri
    pub slow_ahead_m: Option<f32>,
    /// P13: auto davanti e dietro in classifica (indice iRacing, -1 = nessuna)
    pub ahead_idx: i32,
    pub behind_idx: i32,
    /// V2: compagno di squadra più vicino in classifica (distacco: + = è davanti a te), posizione e numero
    pub mate_gap: Option<f32>,
    pub mate_pos: i32,
    pub mate_num: String,
    /// V2: temperature (gradi)
    pub track_temp: Option<f32>,
    pub air_temp: Option<f32>,
    /// P13: dove rientri se ti fermi adesso
    pub rejoin: Option<Rejoin>,
    /// P13: auto di una classe più veloce dietro di te in pista (secondi)
    pub faster_behind: Option<f32>,
    /// 20: auto più vicina in pista davanti e dietro (secondi), di qualsiasi classe e giro; None = nessuna
    pub near_ahead_s: Option<f32>,
    pub near_behind_s: Option<f32>,
    /// E4: serbatoio pieno (litri)
    pub tank_l: Option<f32>,
    /// E9/F33: numero, passo (ultimi 3 giri), calo sui suoi migliori e soste di chi è davanti e dietro; le tue soste
    pub ahead_num: String,
    pub behind_num: String,
    pub ahead_pace: Option<(f32, Option<f32>)>,
    pub behind_pace: Option<(f32, Option<f32>)>,
    pub ahead_stops: Option<i32>,
    pub behind_stops: Option<i32>,
    pub my_stops: Option<i32>,
    /// E10: pista bagnata (0 = non si sa, 1 asciutta … 7 molto bagnata), dichiarata bagnata, temperatura per il trend
    pub wetness: i32,
    pub declared_wet: bool,
    /// F12: arrivo previsto e, con 3 decimi a giro in meno, la posizione possibile
    pub forecast: Option<(i32, i32)>,
    /// 29 · piani di sosta: tuo tempo dietro al primo, tuo passo e (tempo dietro al primo, passo, soste) delle altre auto
    pub my_f2: f32,
    pub my_pace: f32,
    pub field: Vec<(f32, Option<f32>, i32)>,
    /// gara nel calendario del team: di solito la sosta è obbligatoria
    pub team_event: bool,
    /// F13: gomme diverse dalle tue in pista: (quanti secondi a giro sono più veloci, sei con le gomme da asciutto)
    pub tyre_gap: Option<(f32, bool)>,
    /// F19: la tua auto è fuori pista adesso (quattro ruote fuori)
    pub off_track: bool,
    /// posizione nel giro (0–1), per sapere in che curva si esce di pista
    pub lap_pct: f32,
    /// tempo del giro in corso (secondi), per i tempi dei settori
    pub lap_cur: f32,
    /// Spotter: CarLeftRight di iRacing (1 libero, 2 sinistra, 3 destra, 4 in mezzo, 5 due a sinistra, 6 due a destra)
    pub car_lr: i32,
    /// stato della sessione di iRacing (1 in macchina, 2 riscaldamento, 3 giro di formazione, 4 in gara)
    pub session_state: i32,
    /// Aiuto ai box: limite di velocità in corsia (km/h) e limitatore acceso
    pub pit_limit_kmh: Option<f32>,
    pub limiter_on: bool,
    /// traffico: auto in pista davanti entro 3 secondi e più lenta di te (secondi)
    pub traffic_ahead_s: Option<f32>,
    /// nome breve della pista
    pub track_short: String,
    /// Momenti di chi ti precede e ti segue (idea di Gianluca del 4/12/2026): penalità, avvertimenti, uscite di pista.
    /// (frase, importante, è un'uscita di pista)
    pub rival_news: Vec<(String, bool, bool)>,
    /// I2 (21/12/2026): numero di chi arriva a doppiarti (bandiera blu), allarmi del motore (EngineWarnings),
    /// gomma più consumata (0–1, aggiornata ai box)
    pub blue_by: String,
    pub engine_warn: i32,
    pub tyre_wear: Option<f32>,
    /// I3: chi ti precede o ti segue in classifica è in corsia box
    pub ahead_pit: bool,
    pub behind_pit: bool,
    /// I7 (21/12/2026): tempi medi dei settori (ultimi giri) tuoi, di chi è davanti e di chi è dietro
    pub my_secs: Option<Vec<f32>>,
    pub ahead_secs: Option<Vec<f32>>,
    pub behind_secs: Option<Vec<f32>>,
    /// I8: giro più veloce della sessione tra tutte le auto (per la qualifica)
    pub field_best: Option<f32>,
    /// I9 (21/12/2026): secondi di riparazione obbligatoria e facoltativa (PitRepairLeft, PitOptRepairLeft),
    /// riparazioni veloci che restano (None = senza limite o non si sa)
    pub repair_left: f32,
    pub opt_repair_left: f32,
    pub fast_repairs_left: Option<i32>,
    /// I9: le tue gomme sono da asciutto (None = non si sa)
    pub my_tyre_dry: Option<bool>,
    /// I10 (22/12/2026): primo della tua classe e doppiato più vicino davanti in pista
    pub leader: Option<crate::squadra::Leader>,
    pub lapped: Option<crate::squadra::Lapped>,
    /// I11: gara a squadre (chi guida, turni del piano, dati del compagno); None = gara normale
    pub team: Option<crate::squadra::Team>,
    /// I12: compagni in gara su altre auto, con le loro soste
    pub mates: Vec<crate::compagni::Mate>,
}

/// I7 · cronometro dei settori di tutte le auto, dalla posizione in pista (CarIdxLapDistPct) e dal SessionTime
#[derive(Default)]
pub struct RivalSectors {
    starts: Vec<f32>,
    cars: Vec<CarSec>,
    last_time: f64,
}

#[derive(Default, Clone)]
struct CarSec {
    k: i32,
    t0: f64,
    prev_pct: f32,
    cur: Vec<Option<f32>>,
    laps: std::collections::VecDeque<Vec<f32>>,
}

impl RivalSectors {
    /// pcts: posizione nel giro di ogni auto (-1 = non in pista); pit: auto in corsia box
    pub fn update(&mut self, starts: &[f32], pcts: &[f32], now: f64, pit: &[bool]) {
        if starts.len() < 2 {
            return;
        }
        if self.starts != starts || now < self.last_time || self.cars.len() != pcts.len() {
            self.starts = starts.to_vec();
            self.cars = vec![CarSec { k: -1, ..Default::default() }; pcts.len()];
        }
        self.last_time = now;
        let n = starts.len() as i32;
        for (i, c) in self.cars.iter_mut().enumerate() {
            let pct = pcts[i];
            if pct < 0.0 || pit.get(i).copied().unwrap_or(false) {
                *c = CarSec { k: -1, laps: std::mem::take(&mut c.laps), ..Default::default() };
                continue;
            }
            let k = starts.iter().rposition(|s| pct >= *s).unwrap_or(0) as i32;
            if c.k < 0 {
                c.k = k;
                c.prev_pct = pct;
                c.cur = vec![None; n as usize];
                continue;
            }
            if k != c.k {
                let next = (c.k + 1) % n;
                let wrapped = pct < c.prev_pct - 0.5;
                if k == next && (next != 0 || wrapped) {
                    // settore finito: vale solo se si è partiti dal suo inizio (t0 > 0)
                    if c.t0 > 0.0 {
                        c.cur[c.k as usize] = Some((now - c.t0) as f32);
                    }
                    if next == 0 {
                        if c.cur.iter().all(|x| x.is_some()) {
                            c.laps.push_back(c.cur.iter().map(|x| x.unwrap_or(0.0)).collect());
                            if c.laps.len() > 3 {
                                c.laps.pop_front();
                            }
                        }
                        c.cur = vec![None; n as usize];
                    }
                    c.t0 = now;
                } else {
                    // salto strano (box, teletrasporto): si ricomincia dal prossimo settore
                    c.cur = vec![None; n as usize];
                    c.t0 = 0.0;
                }
                c.k = k;
            }
            c.prev_pct = pct;
        }
    }

    /// Media dei settori degli ultimi giri completi (almeno 2)
    pub fn avg(&self, idx: i32) -> Option<Vec<f32>> {
        let c = self.cars.get(usize::try_from(idx).ok()?)?;
        if c.laps.len() < 2 {
            return None;
        }
        let n = c.laps[0].len();
        Some((0..n).map(|j| c.laps.iter().map(|l| l[j]).sum::<f32>() / c.laps.len() as f32).collect())
    }
}

/// I7 · «Il 7 è più veloce di 3 decimi nel settore 2; tu guadagni 2 decimi nel settore 3: attaccalo lì»
pub fn sectors_text(mine: &[f32], rival: &[f32], num: &str, ahead: bool) -> Option<String> {
    if mine.len() != rival.len() || mine.len() < 2 {
        return None;
    }
    let who = match (ahead, num.is_empty()) {
        (true, true) => "Chi ti precede".to_string(),
        (true, false) => format!("Il {num}"),
        (false, true) => "Chi ti segue".to_string(),
        (false, false) => format!("Il {num} dietro"),
    };
    // d > 0: lui è più veloce in quel settore
    let d: Vec<f32> = mine.iter().zip(rival).map(|(m, r)| m - r).collect();
    let (wi, wd) = d.iter().copied().enumerate().fold((0, f32::MIN), |a, (i, x)| if x > a.1 { (i, x) } else { a });
    let (bi, bd) = d.iter().copied().enumerate().fold((0, f32::MAX), |a, (i, x)| if x < a.1 { (i, x) } else { a });
    let faster = wd >= 0.15;
    let slower = bd <= -0.15;
    let mut parts = vec![];
    if faster {
        parts.push(format!("{who} è più veloce di {} nel settore {}", say_gap(wd), wi + 1));
    }
    if slower {
        let tail = if ahead { ": attaccalo lì" } else { ": lì sei tranquillo" };
        parts.push(format!("tu guadagni {} nel settore {}{tail}", say_gap(-bd), bi + 1));
    } else if faster && !ahead {
        parts.push(format!("difendi all'uscita del settore {}", wi + 1));
    }
    if parts.is_empty() {
        return Some(format!("{who} ha il tuo stesso passo in tutti i settori"));
    }
    let mut text = parts.join("; ");
    if !faster {
        text = format!("{who}: {text}");
    }
    Some(text)
}

/// I7 · safety car: conviene fermarsi adesso? (la sosta costa meno con le auto lente)
pub fn sc_box_text(t: &Tele, tyre: Option<(f32, usize)>, margin: f32) -> Option<String> {
    let per = t.fuel_per_lap.filter(|p| *p > 0.05)?;
    let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
        (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
        _ => None,
    })?;
    if remain < 2.0 {
        return None;
    }
    let need = ((remain + margin) * per - t.fuel_l).max(0.0).ceil();
    let tyres = matches!(tyre, Some((d, _)) if d >= 0.5) && remain > 5.0;
    let gomme = if tyres { ", cambia le gomme" } else { "" };
    if need < 1.0 {
        return Some(if tyres { "Safety car: la benzina basta, ma le gomme sono calate: box per le gomme se vuoi".to_string() } else { "Safety car: la benzina basta, resta fuori".to_string() });
    }
    let room = t.tank_l.map(|tk| (tk - t.fuel_l).max(0.0).floor()).unwrap_or(f32::MAX);
    Some(if need <= room {
        format!("Safety car: box adesso, metti {} litri{gomme} e arrivi in fondo. La sosta costa molto meno", need as i32)
    } else if t.tank_l.is_some_and(|tk| t.fuel_l < tk * 0.5) {
        format!("Safety car: box adesso, metti il pieno, {} litri{gomme}. Servirà un'altra sosta, ma questa costa poco", room as i32)
    } else {
        "Safety car: hai ancora tanta benzina, la sosta adesso non basta per arrivare in fondo. Resta fuori".to_string()
    })
}

#[cfg(test)]
mod i7 {
    use super::*;
    #[test]
    fn settori() {
        assert_eq!(sectors_text(&[30.0, 40.0, 35.0], &[30.0, 39.7, 35.2], "7", true).unwrap(), "Il 7 è più veloce di 3 decimi nel settore 2; tu guadagni 2 decimi nel settore 3: attaccalo lì");
        assert_eq!(sectors_text(&[30.0, 40.0], &[30.05, 39.95], "7", true).unwrap(), "Il 7 ha il tuo stesso passo in tutti i settori");
        assert_eq!(sectors_text(&[30.0, 40.0], &[29.7, 40.0], "22", false).unwrap(), "Il 22 dietro è più veloce di 3 decimi nel settore 1; difendi all'uscita del settore 1");
    }
    #[test]
    fn cronometro() {
        let mut r = RivalSectors::default();
        let starts = [0.0, 0.5];
        let mut tm = 100.0;
        // 3 giri da 60 s (30 + 30) per l'auto 0, a passi di 0,1 s
        let mut pct = 0.9f32;
        while tm < 100.0 + 200.0 {
            r.update(&starts, &[pct], tm, &[false]);
            tm += 0.1;
            pct += 0.1 / 60.0;
            if pct >= 1.0 {
                pct -= 1.0;
            }
        }
        let a = r.avg(0).unwrap();
        assert!((a[0] - 30.0).abs() < 0.2 && (a[1] - 30.0).abs() < 0.2, "{a:?}");
    }
    #[test]
    fn safety_car() {
        let t = Tele { fuel_l: 20.0, fuel_per_lap: Some(2.5), laps_remain: Some(14), tank_l: Some(60.0), ..Default::default() };
        assert_eq!(sc_box_text(&t, Some((0.8, 10)), 1.0).unwrap(), "Safety car: box adesso, metti 18 litri, cambia le gomme e arrivi in fondo. La sosta costa molto meno");
        let t2 = Tele { fuel_l: 50.0, ..t.clone() };
        assert_eq!(sc_box_text(&t2, None, 1.0).unwrap(), "Safety car: la benzina basta, resta fuori");
    }
}

/// P13 · rientro dopo una sosta fatta adesso
#[derive(Default, Clone)]
pub struct Rejoin {
    pub pos: i32,
    pub ahead: Option<(String, f32)>,
    pub behind: Option<(String, f32)>,
    /// secondi persi con la sosta e se sono imparati dalle soste viste (altrimenti stima)
    pub loss: f32,
    pub learned: bool,
}

/// V3 · «silenzio»: fino a quando Serena dice solo le cose importanti
pub static QUIET: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
/// I4 (21/12/2026): «box questo giro» (1) o «resto fuori» (-1), preso dal prossimo aggiornamento
pub static BOX_REQ: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(0);
/// I4: piano risparmio (piano B) acceso: a ogni giro consumo e obiettivo
pub static PLAN_SAVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// Bandiere di iRacing (SessionFlags)
const YELLOW: u32 = 0x8;
const BLUE: u32 = 0x20;
const YELLOW_WAVING: u32 = 0x100;
pub(crate) const CAUTION: u32 = 0x4000 | 0x8000;
const BLACK: u32 = 0x10000;
const FURLED: u32 = 0x80000;
const REPAIR: u32 = 0x100000;
const GREEN: u32 = 0x4;
const ONE_LAP_TO_GREEN: u32 = 0x200;
const WHITE: u32 = 0x2;

/// Uscita della voce: Serena (Piper) se scaricata e scelta, altrimenti la voce di Windows
struct Output {
    tts: Option<tts::Tts>,
    piper: Option<voice::Piper>,
    dir: PathBuf,
    serena: bool,
    volume: f32,
    /// P5: messaggi del team dal pit wall (restano anche se cambia la sessione)
    radio: VecDeque<(String, Instant)>,
    /// V2: ultima frase detta (per «ripeti»)
    last: String,
}

impl Output {
    fn is_speaking(&self) -> bool {
        if self.serena {
            self.piper.as_ref().map(|p| p.is_speaking()).unwrap_or(false)
        } else {
            self.tts.as_ref().and_then(|t| t.is_speaking().ok()).unwrap_or(false)
        }
    }
    /// `loud`: I1, avvisi urgenti un po' più forti
    fn speak(&mut self, text: &str, interrupt: bool, loud: bool) -> bool {
        self.last = text.to_string();
        crate::simhub::said(text);
        let volume = if loud { (self.volume * 1.3).max(0.5) } else { self.volume };
        if self.serena {
            if let Some(p) = self.piper.as_ref() {
                if interrupt {
                    p.speak_now(text, volume);
                } else {
                    p.speak(text, volume);
                }
                return true;
            }
        }
        match self.tts.as_mut() {
            Some(t) => t.speak(text, interrupt).is_ok(),
            None => false,
        }
    }
}

struct Msg {
    text: String,
    important: bool,
    /// pericolo (auto ferma davanti): si dice subito, anche in curva
    urgent: bool,
    at: Instant,
    /// 25/12/2026 · frase con posizioni o distacchi: si rifà con i dati di adesso quando tocca a lei; None = non vale più
    fresh: Option<Fresh>,
}

type Fresh = Box<dyn Fn(&Tele) -> Option<String> + Send>;

pub struct Engineer {
    out: Output,
    /// frasi dette da scrivere nel registro della gara: testo e secondi di attesa
    spoken: Vec<(String, f32)>,
    /// auto davanti e dietro degli ultimi distacchi detti e dell'andamento: se cambiano si riparte
    prev_near: (i32, i32),
    hist_near: (i32, i32),
    applied: Option<Settings>,
    queue: VecDeque<Msg>,
    last_end: Instant,
    speaking_since: Option<Instant>,
    // stato della sessione
    session: String,
    prev_lap: i32,
    laps_done: i32,
    /// tuo giro pulito più veloce della sessione (per «Giro migliore!», come il Delta)
    best_clean: f32,
    /// giro appena chiuso in attesa che iRacing aggiorni il tempo: (quando, tempo vecchio, pulito)
    lap_wait: Option<(Instant, f32, bool, bool)>,
    /// fine sessione in prova e qualifica: «5 minuti alla fine» e «ultimo giro utile» già detti
    end5_said: bool,
    last_lap_said: bool,
    /// idee del 2/12/2026: saluto a inizio sessione, record di sempre già battuto, giri puliti per la media,
    /// posizione detta col tempo, ultimo giro di benzina, traffico
    hello_said: bool,
    record_beaten: f32,
    clean_laps: Vec<f32>,
    pos_said: i32,
    fuel_last_said: bool,
    traffic_said: Option<Instant>,
    lap_from_pit: bool,
    /// spotter: ultimo stato detto; prima del via: 1 = «un minuto», 2 = giro di formazione
    spot_prev: i32,
    start_said: u8,
    /// frasi corte accese; sosta fatta (fermo ai box) per «gomme fredde»; ultimo avviso sul compagno vicino
    short: bool,
    /// I1: carattere secco, attesa del rettilineo e da quando si è in rettilineo
    secco: bool,
    straights: bool,
    calm_since: Option<Instant>,
    /// I2: allarmi del motore già detti (bit → quando), consumo gomme detto in questa sosta,
    /// sorpassi: posizione stabile, chi c'era davanti e dietro, cambio in attesa (da quando) e sorpasso detto nel giro
    engine_said: Vec<(i32, Instant)>,
    wear_said: bool,
    ov_pos: i32,
    ov_ahead: String,
    ov_behind: String,
    ov_change: Option<(i32, Instant)>,
    ov_said_lap: bool,
    /// I3: rivali ai box (giro prima), per undercut e overcut
    rival_pit_prev: (bool, bool),
    /// I4: giro in cui fermarsi (chiesto a voce) e promemoria già detto; carburante a inizio giro (piano risparmio)
    box_lap: Option<i32>,
    box_reminded: bool,
    lap_fuel_start: f32,
    pit_stopped: bool,
    mate_near_said: Option<Instant>,
    /// settore debole (2/12/2026): settore in corso, suo inizio, giro in corso e giri completi
    sec_idx: i32,
    sec_t0: f32,
    sec_prev_pct: f32,
    sec_prev_cur: f32,
    sec_lap: Vec<Option<f32>>,
    sec_laps: Vec<Vec<f32>>,
    /// idea 11: «ultimi 3 giri» già detto; idea 20: entrata in corsia e tempo da fermo nella sosta
    last3_said: bool,
    pit_in_at: Option<Instant>,
    stop_secs: f32,
    stop_tick: Option<Instant>,
    /// limiti della pista: uscita in corso e uscite per curva; fine gara: posizione al via e frase già detta
    off_prev: bool,
    off_counts: std::collections::BTreeMap<usize, u32>,
    start_pos: i32,
    finish_said: bool,
    /// giro in corso: incidenti all'inizio e se è passato dai box
    lap_inc_start: i32,
    lap_pit: bool,
    prev_pos: i32,
    prev_gap_ahead: Option<f32>,
    prev_gap_behind: Option<f32>,
    fuel_first_said: bool,
    fuel_said_at: i32,
    box_said: bool,
    prev_fuel: f32,
    total_laps: Option<i32>,
    half_said: bool,
    five_said: bool,
    time_said: u8,
    inc_warned: i32,
    /// I6 (21/12/2026): incidenti al controllo precedente (per dire i salti di +2 e +4)
    inc_prev: i32,
    /// I8: in corsia box al controllo precedente (giro di lancio in qualifica), confronto con le gare passate già detto
    pit_prev: bool,
    memory_said: bool,
    /// I9: riparazione al controllo precedente; passo prima del danno e giro del danno (per dire quanto perdi)
    repair_prev: f32,
    damage_pace: Option<(f32, i32)>,
    prev_flags: u32,
    flag_said: Vec<(u32, Instant)>,
    // P13 · stratega: distacchi a fine giro (stesse posizioni), ultimo avviso e auto ferma
    hist_ahead: Vec<f32>,
    hist_behind: Vec<f32>,
    hist_pos: i32,
    said_behind_lap: i32,
    said_ahead_lap: i32,
    endgame_said: bool,
    slow_said: Option<Instant>,
    // P12 · andamento del passo
    lap_times: Vec<f32>,
    pace_said_lap: i32,
    // P13 · auto più veloci in arrivo
    faster_said: Option<Instant>,
    // E9 · ultimo avviso sul passo per auto (numero → giro)
    pace_said: Vec<(String, i32)>,
    // E4 · giro del box già detto
    box_said_lap: i32,
    // E10 · meteo: bagnato e temperature (ora, gradi)
    wet_said: i32,
    declared_said: bool,
    temps: Vec<(Instant, f32)>,
    temp_said: Option<Instant>,
    // F17 · gomme: giri buoni dello stint (si riparte all'uscita dai box)
    stint: Vec<f32>,
    was_pit: bool,
    tyre_said: bool,
    // D7 · ultimo giro in cui si è detto il risparmio
    save_said_lap: i32,
    // F13 · ultimo giro in cui si è detto il consiglio sulle gomme da pioggia
    wet_tip_lap: i32,
    // F30 · penalità da scontare (dalla bandiera nera) e squalifica già detta
    penalty: bool,
    dq_said: bool,
    // F19 · uscite di pista della sessione
    offs: u32,
    was_off: bool,
    // F29 · ultimo giro in cui si è detto il margine
    manage_lap: i32,
    // aiuto ai box: avviso limitatore già detto in questa entrata, uscita dai box (quando)
    limiter_said: bool,
    pit_exit_at: Option<Instant>,
    in_pit_lane: bool,
    /// I10: doppiato davanti (da quando lo si vede), giri in cui si è già detto, ultimo avviso; doppiaggio e distacco dal primo
    lapped_since: Option<(String, Instant)>,
    lapped_said: Vec<(String, i32)>,
    lapped_at: Option<Instant>,
    lapping_said: i32,
    /// I11: cambio pilota
    team_watch: crate::squadra::Watch,
    mates_watch: crate::compagni::Watch,
    /// 13 (22/12/2026): giro dell'ultima frase sul gioco di squadra
    play_lap: i32,
    /// 19: dove hai iniziato l'ultima frenata (frazione di giro)
    brake_on: bool,
    brake_at: Option<f64>,
    /// 6: ultima volta con un'auto entro un secondo
    battle_at: Option<Instant>,
    /// 20: da quando sei solo in pista; giro dell'ultimo consiglio in gara
    alone_at: Option<Instant>,
    tip_lap: i32,
    /// 29 · i due piani di sosta
    pub piani: crate::piani::Piani,
}

impl Engineer {
    /// `dir`: cartella dove si scarica la voce Serena
    pub fn new(dir: PathBuf) -> Engineer {
        Engineer::new_with(Output { tts: tts::Tts::default().ok(), piper: None, dir, serena: false, volume: 0.8, radio: VecDeque::new(), last: String::new() }, None)
    }

    /// Voci italiane per prime (le altre servono poco)
    pub fn voices(&self) -> Vec<VoiceInfo> {
        let mut v: Vec<(bool, VoiceInfo)> = self
            .out
            .tts
            .as_ref()
            .and_then(|t| t.voices().ok())
            .unwrap_or_default()
            .into_iter()
            .map(|v| (v.language().as_str().starts_with("it"), VoiceInfo { id: v.id(), name: v.name() }))
            .collect();
        v.sort_by_key(|(it, _)| !*it);
        let mut list = vec![VoiceInfo { id: voice::SERENA.into(), name: "Serena (naturale, consigliata)".into() }];
        list.extend(v.into_iter().map(|(_, v)| v));
        list
    }

    /// Applica voce e volume quando cambiano le impostazioni
    pub fn apply(&mut self, s: &Settings) {
        // Serena: scelta (o voce predefinita) e scaricata → si accende Piper
        let wants = matches!(s.voice.as_deref(), None | Some(voice::SERENA));
        // velocità della voce cambiata: Serena riparte con la velocità nuova
        if self.applied.as_ref().is_some_and(|a| a.speed != s.speed) {
            self.out.piper = None;
        }
        if wants && self.out.piper.is_none() && voice::installed(&self.out.dir) {
            self.out.piper = voice::Piper::start(&self.out.dir, s.speed);
        }
        self.out.serena = wants && self.out.piper.is_some();
        self.out.volume = s.volume.min(100) as f32 / 100.0;
        crate::radio::set(&s.radio);
        self.secco = s.style == "secco";
        crate::frasi::SECCO.store(self.secco, std::sync::atomic::Ordering::SeqCst);
        if self.applied.as_ref() == Some(s) {
            return;
        }
        if let Some(t) = self.out.tts.as_mut() {
            let voices = t.voices().unwrap_or_default();
            let chosen = s
                .voice
                .as_ref()
                .and_then(|id| voices.iter().find(|v| &v.id() == id))
                .or_else(|| voices.iter().find(|v| v.language().as_str().starts_with("it")));
            if let Some(v) = chosen {
                let _ = t.set_voice(v);
            }
            let (min, max) = (t.min_volume(), t.max_volume());
            let _ = t.set_volume(min + (max - min) * (s.volume.min(100) as f32 / 100.0));
            let _ = t.set_rate(t.normal_rate() * 1.12 * s.speed.clamp(70, 140) as f32 / 100.0);
        }
        self.applied = Some(s.clone());
    }

    /// P5: messaggio del team dal pit wall (detto appena si può, prima degli altri)
    pub fn radio(&mut self, text: String) {
        self.out.radio.push_back((text, Instant::now()));
    }

    /// Dice subito una frase (prova della voce dalla finestrella)
    pub fn say_now(&mut self, text: &str) {
        if self.out.speak(text, true, false) {
            self.spoken.push((text.to_string(), 0.0));
            self.speaking_since = Some(Instant::now());
        }
    }

    fn push(&mut self, text: String, important: bool) {
        let text = self.dress(&text, important);
        self.enqueue(Msg { text, important, urgent: false, at: Instant::now(), fresh: None });
    }

    /// Carattere e frasi corte
    fn dress(&self, text: &str, important: bool) -> String {
        let text = crate::frasi::veste(text, self.secco, &crate::DRIVER_FIRST.lock().unwrap().clone(), important);
        if self.short || self.secco { short_text(&text) } else { text }
    }

    fn enqueue(&mut self, m: Msg) {
        if m.important {
            self.queue.push_front(m);
        } else {
            self.queue.push_back(m);
        }
    }

    /// 25/12/2026 · frase con posizioni o distacchi. Tra quando si prepara e quando si dice può passare tempo (curva, duello,
    /// altre frasi): `fresh` la rifà con i dati di quel momento, e se non vale più (None) non si dice
    fn push_live(&mut self, t: &Tele, important: bool, fresh: impl Fn(&Tele) -> Option<String> + Send + 'static) {
        if let Some(text) = fresh(t) {
            let text = self.dress(&text, important);
            self.enqueue(Msg { text, important, urgent: false, at: Instant::now(), fresh: Some(Box::new(fresh)) });
        }
    }

    /// Prossima frase da dire, con i numeri di adesso: (testo, secondi di attesa)
    fn next_text(&mut self, t: &Tele) -> Option<(String, f32)> {
        while let Some(m) = self.queue.pop_front() {
            let waited = m.at.elapsed().as_secs_f32();
            match &m.fresh {
                None => return Some((m.text, waited)),
                Some(f) => {
                    if let Some(text) = f(t) {
                        return Some((self.dress(&text, m.important), waited));
                    }
                }
            }
        }
        None
    }

    /// Frasi dette dall'ultima volta (per il registro della gara)
    pub fn take_spoken(&mut self) -> Vec<(String, f32)> {
        std::mem::take(&mut self.spoken)
    }

    /// La stessa gara è ripartita da capo: si azzera tutto come per una sessione nuova
    pub fn restart(&mut self) {
        self.session.clear();
    }

    /// Pericolo: davanti a tutto, si dice appena possibile anche fuori dal rettilineo
    fn push_urgent(&mut self, text: String) {
        let text = crate::frasi::veste(&text, self.secco, "", false);
        self.queue.retain(|m| !m.urgent);
        self.queue.push_front(Msg { text, important: true, urgent: true, at: Instant::now(), fresh: None });
    }

    /// F1 · frase sulla battaglia (curve dove sei più forte tu o lui): si dice appena c'è un po' di respiro
    pub fn battle_tip(&mut self, text: String) {
        self.push(text, true);
    }

    /// V2: ultima frase detta (per «ripeti»)
    pub fn last_text(&self) -> String {
        if self.out.last.is_empty() {
            "Non ho ancora detto niente".into()
        } else {
            self.out.last.clone()
        }
    }

    /// P13 · dati per l'overlay «Stratega» (stessi calcoli degli avvisi a voce)
    pub fn view(&self, t: &Tele) -> serde_json::Value {
        let (rate_a, rate_b) = (closing(&self.hist_ahead), closing(&self.hist_behind));
        let catch = |gap: Option<f32>, rate: Option<f32>, margin: f32| match (gap, rate) {
            (Some(g), Some(r)) if r > 0.05 => Some(((g - margin) / r).ceil().max(1.0) as i32),
            _ => None,
        };
        let goal = match (t.laps_remain, t.gap_behind) {
            (Some(rem), Some(g)) if (1..=3).contains(&rem) && t.last_lap > 0.0 => Some(needed_time(g, rate_b.unwrap_or(0.0), rem, t.last_lap)),
            _ => None,
        };
        serde_json::json!({
            "race": t.session == "Race",
            "pos": t.position,
            "lapsRemain": t.laps_remain,
            "lastLap": t.last_lap,
            "ahead": { "idx": t.ahead_idx, "gap": t.gap_ahead, "hist": self.hist_ahead, "rate": rate_a, "laps": catch(t.gap_ahead, rate_a, 0.5), "stops": t.ahead_stops },
            "behind": { "idx": t.behind_idx, "gap": t.gap_behind, "hist": self.hist_behind, "rate": rate_b, "laps": catch(t.gap_behind, rate_b, 0.3), "stops": t.behind_stops },
            "goal": goal,
            "plans": self.piani.view(t),
            "slow": t.slow_ahead_m.filter(|_| t.on_track && t.speed_kmh > 60.0),
        })
    }

    /// P12: consiglio del coach (dopo un giro pulito, fuori gara)
    pub fn coach_tip(&mut self, text: String) {
        self.push(text, false);
    }

    /// 20 (22/12/2026) · coach in gara: solo da soli per un giro intero, al massimo ogni 4 giri. Restano fuori gli ultimi
    /// 3 giri, il piano risparmio (direbbe il contrario) e i giri lontani dal tuo passo (pioggia, errori, benzina)
    pub fn race_tip(&mut self, text: String, t: &Tele, s: &Settings) {
        let alone = self.alone_at.map(|a| a.elapsed().as_secs_f32());
        let saving = PLAN_SAVE.load(std::sync::atomic::Ordering::SeqCst);
        if s.info >= 2 && !saving && self.laps_done - self.tip_lap >= 4 && race_tip_ok(t, alone) {
            self.tip_lap = self.laps_done;
            *crate::coach::LAST.lock().unwrap() = Some(text.clone());
            self.push(format!("Strada libera. {text}"), false);
        }
    }

    /// F17 · quanto sono calate le gomme: secondi a giro rispetto all'inizio dello stint (dopo 6 giri)
    pub fn tyre_drop(&self) -> Option<(f32, usize)> {
        tyre_drop(&self.stint).map(|d| (d, self.stint.len()))
    }

    /// P12 · andamento del passo: ultimi 3 giri buoni contro i tuoi 3 migliori
    fn pace_lap(&mut self, t: &Tele) {
        if t.last_lap <= 0.0 || t.on_pit_road {
            return;
        }
        // giri buoni: non più lenti del 5% del migliore (niente box, uscite di pista, traffico pesante)
        let best = if t.best_lap > 0.0 { t.best_lap } else { t.last_lap };
        if t.last_lap > best * 1.05 {
            return;
        }
        self.lap_times.push(t.last_lap);
        self.stint.push(t.last_lap);
        // F17 · gomme che calano (una volta per stint)
        if let Some(d) = tyre_drop(&self.stint) {
            if d >= 0.8 && !self.tyre_said {
                self.tyre_said = true;
                self.push(format!("Le gomme calano: {} più lento di inizio stint", say_gap(d)), false);
            }
        }
        if let Some(text) = msg_pace(&self.lap_times) {
            if self.laps_done - self.pace_said_lap >= 5 {
                self.pace_said_lap = self.laps_done;
                self.push(text, false);
            }
        }
    }

    /// P13 · a fine giro: chi arriva da dietro, chi puoi prendere, quanto basta negli ultimi giri
    fn strategy_lap(&mut self, t: &Tele) {
        // le posizioni sono cambiate: i distacchi di prima erano di altre auto
        if t.position != self.hist_pos {
            self.hist_pos = t.position;
            self.hist_ahead.clear();
            self.hist_behind.clear();
        }
        // stessa posizione ma un'altra auto davanti o dietro (es. una si è fermata ai box)
        if t.ahead_idx != self.hist_near.0 {
            self.hist_ahead.clear();
        }
        if t.behind_idx != self.hist_near.1 {
            self.hist_behind.clear();
        }
        self.hist_near = (t.ahead_idx, t.behind_idx);
        let keep = |h: &mut Vec<f32>, g: Option<f32>| match g {
            Some(g) => {
                h.push(g);
                if h.len() > 4 {
                    h.remove(0);
                }
            }
            None => h.clear(),
        };
        keep(&mut self.hist_ahead, t.gap_ahead);
        keep(&mut self.hist_behind, t.gap_behind);
        let n = self.laps_done;
        if let (Some(rate), Some(&gap)) = (closing(&self.hist_behind), self.hist_behind.last()) {
            if n - self.said_behind_lap >= 4 {
                if msg_behind(gap, rate, t.laps_remain).is_some() {
                    self.said_behind_lap = n;
                    let who = t.behind_idx;
                    self.push_live(t, false, move |t| msg_behind(t.gap_behind.filter(|_| t.behind_idx == who)?, rate, t.laps_remain));
                }
            }
        }
        if let (Some(rate), Some(&gap)) = (closing(&self.hist_ahead), self.hist_ahead.last()) {
            if n - self.said_ahead_lap >= 4 {
                if msg_ahead(gap, rate, t.laps_remain).is_some() {
                    self.said_ahead_lap = n;
                    let who = t.ahead_idx;
                    self.push_live(t, false, move |t| msg_ahead(t.gap_ahead.filter(|_| t.ahead_idx == who)?, rate, t.laps_remain));
                }
            }
        }
        // E9 · chi davanti o dietro sta calando (almeno mezzo secondo più lento dei suoi migliori), una volta ogni 6 giri per auto
        for (num, pace, ahead) in [(&t.ahead_num, t.ahead_pace, true), (&t.behind_num, t.behind_pace, false)] {
            let Some((_, Some(drop))) = pace else { continue };
            if drop < 0.5 || num.is_empty() {
                continue;
            }
            let recent = self.pace_said.iter().any(|(n, l)| n == num && self.laps_done - l < 6);
            if !recent {
                self.pace_said.retain(|(n, _)| n != num);
                self.pace_said.push((num.clone(), self.laps_done));
                let num = num.clone();
                self.push_live(t, false, move |t| {
                    let near = if ahead { &t.ahead_num } else { &t.behind_num };
                    (*near == num).then(|| format!("Il {num} {} sta calando: {} più lento dei suoi giri migliori", if ahead { "davanti" } else { "dietro" }, say_gap(drop)))
                });
            }
        }
        // F13 · strategia meteo: chi ha gomme diverse dalle tue va molto più forte (al massimo ogni 3 giri)
        if let Some((gap, on_dry)) = t.tyre_gap {
            if gap >= 1.5 && self.laps_done - self.wet_tip_lap >= 3 {
                self.wet_tip_lap = self.laps_done;
                // I9: anche quando entrare e quanti litri
                let litres = pit_fuel(t, 1.0).filter(|l| *l >= 1.0).map(|l| format!(", metti {} litri", l as i32)).unwrap_or_default();
                let text = if on_dry {
                    format!("Chi ha le gomme da pioggia gira {} più forte: box al prossimo giro per le gomme da bagnato{litres}", say_gap(gap))
                } else {
                    format!("La pista si asciuga: chi ha le slick gira {} più forte, box al prossimo giro per le slick{litres}", say_gap(gap))
                };
                self.push(text, true);
            }
        } else if let Some(text) = rain_text(t.wetness, t.declared_wet, t.my_tyre_dry).filter(|_| self.laps_done - self.wet_tip_lap >= 5) {
            // I9: prima che lo facciano gli altri, dalla pista che si bagna o si asciuga
            self.wet_tip_lap = self.laps_done;
            self.push(text, true);
        }
        // F29 · ritmo da gestione: buon vantaggio su chi segue e nessuno da prendere davanti (al massimo ogni 5 giri)
        if self.laps_done - self.manage_lap >= 5 {
            let rate = closing(&self.hist_behind);
            let text = move |t: &Tele| manage_text(t, rate).filter(|_| t.gap_ahead.map_or(true, |g| g > 4.0));
            if text(t).is_some() {
                self.manage_lap = self.laps_done;
                self.push_live(t, false, text);
            }
        }
        // D7 · risparmio benzina: ogni 5 giri, quando basta risparmiare per evitare la sosta
        if self.laps_done - self.save_said_lap >= 5 {
            if let Some(text) = Engineer::save_text(t).filter(|x| x.starts_with("Per non fermarti")) {
                self.save_said_lap = self.laps_done;
                self.push(text, false);
            }
        }
        // E4 · finestra per la sosta: a ogni giro dentro la finestra, se rientri in aria libera o nel traffico
        if let (Some(per), Some(tank)) = (t.fuel_per_lap, t.tank_l) {
            let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
                (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
                _ => None,
            });
            let lap = t.lap_completed + 1;
            if let Some((first, last)) = remain.and_then(|r| strategia_window(lap, r, t.fuel_l, per, tank)) {
                if lap >= first && lap <= last && self.box_said_lap != lap {
                    self.box_said_lap = lap;
                    if lap == last {
                        self.push("Ultimo giro utile per il box".into(), true);
                    } else if lap == first {
                        self.push(format!("Si apre la finestra box: puoi fermarti fino al giro {last}"), false);
                    } else {
                        self.push_live(t, false, |t| {
                            let r = t.rejoin.as_ref()?;
                            let clear = r.ahead.as_ref().map_or(true, |a| a.1 >= 2.0) && r.behind.as_ref().map_or(true, |b| b.1 >= 1.5);
                            Some(if clear {
                                format!("Box: questo giro è buono, rientri P{} in aria libera", r.pos)
                            } else {
                                format!("Box: se ti fermi ora rientri P{} nel traffico, meglio aspettare", r.pos)
                            })
                        });
                    }
                }
            }
        }
        if !self.endgame_said {
            if let (Some(rem), Some(gap)) = (t.laps_remain, t.gap_behind) {
                if (1..=3).contains(&rem) && t.last_lap > 0.0 {
                    self.endgame_said = true;
                    let (rate, last) = (closing(&self.hist_behind).unwrap_or(0.0), t.last_lap);
                    self.push_live(t, false, move |t| Some(msg_endgame(t.gap_behind.unwrap_or(gap), rate, rem, last)));
                }
            }
        }
    }

    fn reset(&mut self, session: &str) {
        let out = std::mem::replace(&mut self.out, Output { tts: None, piper: None, dir: PathBuf::new(), serena: false, volume: 0.8, radio: VecDeque::new(), last: String::new() });
        let applied = self.applied.take();
        *self = Engineer::new_with(out, applied);
        self.session = session.to_string();
    }

    fn new_with(out: Output, applied: Option<Settings>) -> Engineer {
        let now = Instant::now();
        Engineer {
            out,
            applied,
            queue: VecDeque::new(),
            spoken: Vec::new(),
            prev_near: (-1, -1),
            hist_near: (-1, -1),
            last_end: now,
            speaking_since: None,
            session: String::new(),
            prev_lap: -1,
            laps_done: 0,
            best_clean: 0.0,
            lap_wait: None,
            end5_said: false,
            last_lap_said: false,
            hello_said: false,
            record_beaten: 0.0,
            clean_laps: Vec::new(),
            pos_said: 0,
            fuel_last_said: false,
            traffic_said: None,
            lap_from_pit: false,
            spot_prev: 1,
            start_said: 0,
            short: false,
            secco: false,
            straights: true,
            calm_since: None,
            engine_said: Vec::new(),
            wear_said: false,
            ov_pos: 0,
            ov_ahead: String::new(),
            ov_behind: String::new(),
            ov_change: None,
            ov_said_lap: false,
            rival_pit_prev: (false, false),
            box_lap: None,
            box_reminded: false,
            lap_fuel_start: 0.0,
            pit_stopped: false,
            mate_near_said: None,
            sec_idx: -1,
            sec_t0: 0.0,
            sec_prev_pct: 0.0,
            sec_prev_cur: 0.0,
            sec_lap: Vec::new(),
            sec_laps: Vec::new(),
            last3_said: false,
            pit_in_at: None,
            stop_secs: 0.0,
            stop_tick: None,
            off_prev: false,
            off_counts: Default::default(),
            start_pos: 0,
            finish_said: false,
            lap_inc_start: -1,
            lap_pit: false,
            prev_pos: 0,
            prev_gap_ahead: None,
            prev_gap_behind: None,
            fuel_first_said: false,
            fuel_said_at: 99,
            box_said: false,
            prev_fuel: 0.0,
            total_laps: None,
            half_said: false,
            five_said: false,
            time_said: 0,
            inc_warned: 99,
            inc_prev: 0,
            pit_prev: false,
            memory_said: false,
            repair_prev: 0.0,
            damage_pace: None,
            prev_flags: 0,
            flag_said: Vec::new(),
            hist_ahead: Vec::new(),
            hist_behind: Vec::new(),
            hist_pos: 0,
            said_behind_lap: -99,
            said_ahead_lap: -99,
            endgame_said: false,
            slow_said: None,
            lap_times: Vec::new(),
            pace_said_lap: -99,
            faster_said: None,
            pace_said: Vec::new(),
            box_said_lap: -1,
            wet_said: 0,
            declared_said: false,
            temps: Vec::new(),
            temp_said: None,
            stint: Vec::new(),
            was_pit: false,
            tyre_said: false,
            save_said_lap: -99,
            wet_tip_lap: -99,
            penalty: false,
            dq_said: false,
            offs: 0,
            was_off: false,
            manage_lap: -99,
            limiter_said: false,
            pit_exit_at: None,
            in_pit_lane: false,
            lapped_since: None,
            lapped_said: Vec::new(),
            lapped_at: None,
            lapping_said: -1,
            team_watch: Default::default(),
            mates_watch: Default::default(),
            play_lap: -10,
            brake_on: false,
            brake_at: None,
            battle_at: None,
            alone_at: None,
            tip_lap: -10,
            piani: Default::default(),
        }
    }

    /// Da chiamare a ogni lettura di iRacing: prepara i messaggi e, se è il momento giusto, ne dice uno
    pub fn update(&mut self, t: &Tele, s: &Settings) {
        self.apply(s);
        if t.session != self.session {
            self.reset(&t.session);
        }
        let race = t.session == "Race";
        let quali = t.session.contains("Qualify");
        // 29 · i piani si contano sempre (servono agli overlay); la frase solo con lo stratega acceso
        let obbligo = s.must_stops.parse::<i32>().unwrap_or(t.team_event as i32);
        if let Some(text) = self.piani.tick(t, obbligo) {
            if s.enabled && s.strategy && s.plans {
                self.push(text, true);
            }
        }
        // 20 · giri tranquilli: da quando non c'è nessuno vicino
        if race && is_alone(t) {
            self.alone_at.get_or_insert_with(Instant::now);
        } else {
            self.alone_at = None;
        }
        self.short = s.short;
        self.secco = s.style == "secco";
        self.straights = s.straights;
        crate::radio::set(&s.radio);
        // ——— Spotter Rare: auto affiancate, subito e interrompendo le altre frasi ———
        if s.spotter && t.on_track && !t.on_pit_road {
            let lr = t.car_lr;
            if lr != self.spot_prev {
                // I1: col carattere secco solo la parola che serve
                let text = match (lr, self.secco) {
                    (2, false) => "Macchina a sinistra",
                    (2, true) => "Sinistra",
                    (3, false) => "Macchina a destra",
                    (3, true) => "Destra",
                    (4, false) => "Sei in mezzo",
                    (4, true) => "In mezzo",
                    (5, _) => "Due a sinistra",
                    (6, _) => "Due a destra",
                    (1, _) if self.spot_prev >= 2 => "Libero",
                    _ => "",
                };
                self.spot_prev = lr;
                if !text.is_empty() {
                    self.out.speak(text, true, false);
                    self.speaking_since = Some(Instant::now());
                    self.last_end = Instant::now();
                }
            }
        } else {
            self.spot_prev = 1;
        }
        // ——— Prima del via, in gara: un minuto e giro di formazione ———
        if race && s.enabled && s.race {
            if t.session_state <= 2 && self.start_said < 1 && t.time_remain.is_some_and(|r| r > 45.0 && r <= 60.0) {
                self.start_said = 1;
                self.push("Un minuto al via".into(), true);
                // I3 (21/12/2026): briefing della gara, come il muretto prima del via
                if let Some(b) = briefing_text(t) {
                    self.push(b, true);
                }
                // I8 · memoria della pista
                if let Some(m) = memory_text(&crate::memoria::track_now()) {
                    self.push(m, false);
                }
            }
            if t.session_state == 3 && self.start_said < 2 {
                self.start_said = 2;
                // I8: con la posizione di partenza e il consiglio per il via
                let from = if t.position > 0 { format!(", parti P{}", t.position) } else { String::new() };
                self.push(format!("Giro di formazione{from}: gomme fredde. Al via tieni la tua linea, alla prima curva c'è traffico"), true);
            }
        }
        // In prova e test (richiesta di Gianluca): solo tempo del giro e delta, a ogni giro
        if !s.enabled {
            self.queue.clear();
            self.prev_lap = t.lap_completed;
            self.prev_flags = t.flags;
            self.speak_if_possible(t); // i messaggi del team si dicono comunque
            return;
        }

        // I4 · «box questo giro»: promemoria nell'ultimo quarto del giro; si cancella entrando ai box o a giro finito
        match BOX_REQ.swap(0, std::sync::atomic::Ordering::SeqCst) {
            1 => {
                self.box_lap = Some(t.lap_completed);
                self.box_reminded = false;
            }
            -1 => self.box_lap = None,
            _ => {}
        }
        if let Some(l) = self.box_lap {
            if t.on_pit_road || t.lap_completed > l + 1 {
                self.box_lap = None;
            } else if t.lap_completed == l && t.lap_pct > 0.75 && !self.box_reminded && t.on_track {
                self.box_reminded = true;
                self.push_urgent("Box box, entra ai box".into());
            } else if t.lap_completed == l + 1 && !self.box_reminded {
                // chiesto a fine giro: il promemoria vale per il giro dopo
                self.box_lap = Some(l + 1);
            }
        }
        // I3 · entrata ai box: riassunto dello stint appena finito
        if !self.was_pit && t.on_pit_road && t.on_track && s.coach {
            if let Some(text) = stint_text(&self.stint) {
                self.push(text, false);
            }
        }
        // I3 · undercut e overcut: chi ti precede o ti segue entra ai box
        if race && s.strategy && t.session_state == 4 && !t.on_pit_road {
            let need_stop = match (t.fuel_per_lap, t.laps_remain) {
                (Some(per), Some(rem)) if per > 0.05 && rem > 0 => per * rem as f32 > t.fuel_l + 0.3,
                _ => false,
            };
            // un compagno non è un rivale: delle sue soste parla I12
            let mate = |num: &str| t.mates.iter().any(|m| m.num == num);
            if t.ahead_pit && !mate(&t.ahead_num) && !self.rival_pit_prev.0 && t.gap_ahead.is_some_and(|g| g < 20.0) && !t.ahead_num.is_empty() {
                self.push(format!("Il {} davanti è ai box: spingi adesso, hai pista libera per passarlo con la sosta", t.ahead_num), true);
            }
            if t.behind_pit && !mate(&t.behind_num) && !self.rival_pit_prev.1 && t.gap_behind.is_some_and(|g| g < 20.0) && !t.behind_num.is_empty() {
                let text = if need_stop {
                    format!("Il {} dietro si è fermato: rischio undercut, valuta di fermarti al prossimo giro", t.behind_num)
                } else {
                    format!("Il {} dietro si è fermato: tu arrivi in fondo senza soste, tieni il passo", t.behind_num)
                };
                self.push(text, true);
            }
        }
        self.rival_pit_prev = (t.ahead_pit, t.behind_pit);
        // F17 · uscita dai box: nuovo stint (gomme nuove)
        if self.was_pit && !t.on_pit_road && t.on_track {
            self.stint.clear();
            self.tyre_said = false;
        }
        self.was_pit = t.on_pit_road;

        // ——— Fine di un giro ———
        // pulito = senza incidenti (uscite) e senza box, come il Delta e i record
        if self.lap_inc_start < 0 {
            self.lap_inc_start = t.incidents;
        }
        if t.on_pit_road {
            self.lap_pit = true;
        }
        if t.lap_completed > self.prev_lap && self.prev_lap >= 0 && t.on_track {
            let clean = !self.lap_pit && t.incidents <= self.lap_inc_start;
            // iRacing aggiorna il tempo dell'ultimo giro un attimo dopo il traguardo: si aspetta quello vero
            self.lap_wait = Some((Instant::now(), t.last_lap, clean, self.lap_pit));
            // fine sessione in prova e qualifica (richiesta di Gianluca del 2/12/2026): il giro che parte adesso è
            // l'ultimo che vale se il tempo che resta è meno di un giro
            if !race && s.race && !self.last_lap_said {
                let lap_ref = if self.best_clean > 0.0 { self.best_clean } else { t.last_lap };
                if let Some(rem) = t.time_remain {
                    if lap_ref > 0.0 && rem > 0.0 && rem < lap_ref as f64 {
                        self.last_lap_said = true;
                        self.push("Ultimo giro utile".into(), true);
                    }
                }
            }
            self.lap_inc_start = t.incidents;
            self.lap_pit = t.on_pit_road;
            // il giro che parte adesso è un giro di uscita solo se sei in corsia box
            self.lap_from_pit = t.on_pit_road;
        }
        self.prev_lap = t.lap_completed;
        if let Some((at, old, clean, pit)) = self.lap_wait {
            if (t.last_lap > 0.0 && (t.last_lap - old).abs() > 0.0005) || at.elapsed() > Duration::from_millis(2500) {
                self.lap_wait = None;
                self.laps_done += 1;
                self.lap_messages(t, s, race, clean, pit);
            }
        }
        // fine sessione in prova e qualifica: 5 minuti alla fine
        if !race && s.race && !self.end5_said {
            if let Some(rem) = t.time_remain {
                if rem < 300.0 && rem > 240.0 {
                    self.end5_said = true;
                    self.push("5 minuti alla fine della sessione".into(), false);
                }
            }
        }

        if race && s.race {
            // I11 · gare a squadre: cambio pilota (si parla anche a chi aspetta fuori dalla macchina)
            for (text, important) in self.team_watch.update(t) {
                self.push(text, important);
            }
        }
        // I12 · box dei compagni (con «poche informazioni» solo a richiesta)
        if race && t.session_state == 4 && t.on_track {
            for text in self.mates_watch.update(t) {
                if s.mate_pits && s.info >= 2 {
                    self.push(text, false);
                }
            }
        }
        // I10 · doppiato davanti: lo stesso per almeno 2 secondi, una volta ogni 3 giri per auto e mai più di una frase ogni 20 secondi
        if race && s.strategy && s.info >= 2 && t.session_state == 4 && t.on_track && !t.on_pit_road && t.lap_completed >= 2 && t.flags & CAUTION == 0 {
            match (&t.lapped, &self.lapped_since) {
                (Some(l), Some((num, since))) if *num == l.num => {
                    let steady = since.elapsed() > Duration::from_secs(2) && self.lapped_at.map_or(true, |a| a.elapsed() > Duration::from_secs(20));
                    if steady && !self.lapped_said.iter().any(|(n, lap)| *n == l.num && t.lap_completed - lap < 3) {
                        if let Some(text) = crate::squadra::lapped_text(l) {
                            self.lapped_said.retain(|(n, _)| *n != l.num);
                            self.lapped_said.push((l.num.clone(), t.lap_completed));
                            self.lapped_at = Some(Instant::now());
                            self.push(text, false);
                        }
                    }
                }
                (Some(l), _) => self.lapped_since = Some((l.num.clone(), Instant::now())),
                (None, _) => self.lapped_since = None,
            }
        }

        if race {
            // Tempo che manca (gare a tempo): 10 e 5 minuti
            if s.race {
                if let Some(rem) = t.time_remain {
                    if rem < 600.0 && rem > 540.0 && self.time_said < 1 {
                        self.time_said = 1;
                        self.push("10 minuti alla fine".into(), false);
                    } else if rem < 300.0 && rem > 240.0 && self.time_said < 2 {
                        self.time_said = 2;
                        self.push("5 minuti alla fine".into(), false);
                    }
                }
                // Incidenti: a metà del limite, a 5 e a 2 dalla squalifica (I6: anche la metà)
                if let Some(limit) = t.inc_limit.filter(|l| *l > 0) {
                    let left = limit - t.incidents;
                    let half = limit / 2;
                    let level = if left <= 2 { 2 } else if left <= 5 { 5 } else if half > 5 && left <= half { half } else { 99 };
                    if level < self.inc_warned {
                        self.inc_warned = level;
                        let text = if level > 5 { format!("Sei a metà del limite incidenti: {} su {limit}", t.incidents) } else { format!("Attenzione agli incidenti: sei a {} su {limit}, ne mancano {left}", t.incidents) };
                        self.push(text, true);
                    }
                }
                // I6 · contatti e perdite di controllo (+2, +4): si dice subito il conto
                // (gare a squadre: solo a chi guida)
                if t.incidents >= self.inc_prev + 2 && self.inc_prev >= 0 && t.session_state == 4 && t.team.as_ref().map_or(true, |x| x.me) {
                    if let Some(text) = incident_jump_text(t.incidents - self.inc_prev, t.incidents, t.inc_limit) {
                        self.push(text, true);
                    }
                }
                self.inc_prev = t.incidents;
                // I9 · danni: la riparazione obbligatoria cresce
                if t.repair_left + t.opt_repair_left >= self.repair_prev + 3.0 && t.on_track && !t.on_pit_road {
                    let stop_needed = pit_advice(t, None, s.auto_pit_margin).is_some();
                    self.push(damage_text(t.repair_left, t.opt_repair_left, t.fast_repairs_left, stop_needed), true);
                    let pace = (self.lap_times.len() >= 3).then(|| self.lap_times[self.lap_times.len() - 3..].iter().sum::<f32>() / 3.0);
                    self.damage_pace = pace.map(|p| (p, t.lap_completed));
                }
                if t.on_pit_road {
                    self.damage_pace = None;
                }
                self.repair_prev = t.repair_left + t.opt_repair_left;
            }
            // P13: auto ferma o lentissima davanti (non lo dice lo spotter); al massimo ogni 20 secondi
            if s.strategy && t.on_track && !t.on_pit_road && t.speed_kmh > 60.0 && t.flags & CAUTION == 0 {
                if let Some(m) = t.slow_ahead_m {
                    if self.slow_said.map_or(true, |at| at.elapsed() > Duration::from_secs(20)) {
                        self.slow_said = Some(Instant::now());
                        self.push_urgent(format!("Attenzione, auto ferma davanti a {} metri", ((m / 50.0).round() * 50.0).max(50.0) as i32));
                    }
                }
            }
            // P13: auto di una classe più veloce in arrivo da dietro (multiclasse), al massimo ogni 45 secondi
            if s.strategy && t.on_track && !t.on_pit_road {
                if let Some(g) = t.faster_behind.filter(|g| *g < 6.0) {
                    if self.faster_said.map_or(true, |at| at.elapsed() > Duration::from_secs(45)) {
                        self.faster_said = Some(Instant::now());
                        self.push(format!("Auto più veloci in arrivo, a {} secondi", g.round().max(1.0) as i32), true);
                    }
                }
            }
            // Box per la benzina rifatta: si può riavvisare nello stint dopo
            if t.fuel_l > self.prev_fuel + 2.0 {
                self.box_said = false;
                self.fuel_said_at = 99;
            }
            self.prev_fuel = t.fuel_l;
        }

        // ——— E10 · meteo che cambia (in tutte le sessioni, con lo Stratega acceso) ———
        if s.strategy && t.on_track {
            if t.declared_wet && !self.declared_said {
                self.declared_said = true;
                self.push("Pista dichiarata bagnata: si possono montare le gomme da pioggia".into(), true);
            }
            if t.wetness > 0 {
                if self.wet_said == 0 {
                    self.wet_said = t.wetness;
                } else if t.wetness >= self.wet_said + 2 {
                    self.wet_said = t.wetness;
                    self.push("La pista si sta bagnando".into(), true);
                } else if t.wetness + 2 <= self.wet_said {
                    self.wet_said = t.wetness;
                    self.push("La pista si sta asciugando".into(), false);
                }
            }
            if let Some(tt) = t.track_temp {
                let now = Instant::now();
                if self.temps.last().map_or(true, |(at, _)| at.elapsed() > Duration::from_secs(60)) {
                    self.temps.push((now, tt));
                    self.temps.retain(|(at, _)| at.elapsed() < Duration::from_secs(25 * 60));
                }
                if let Some((at, old)) = self.temps.first().copied() {
                    let d = tt - old;
                    if at.elapsed() > Duration::from_secs(10 * 60) && d.abs() >= 3.0 && self.temp_said.map_or(true, |x| x.elapsed() > Duration::from_secs(15 * 60)) {
                        self.temp_said = Some(now);
                        let mins = (at.elapsed().as_secs() / 60) as i32;
                        // I7: cosa vuol dire per l'aderenza
                        let grip = match (d > 0.0, d.abs() >= 6.0) {
                            (true, true) => ": molta meno aderenza, occhio al posteriore in uscita e alle gomme",
                            (true, false) => ": un po' meno aderenza, frena un filo prima",
                            (false, true) => ": più aderenza, ma le gomme ci mettono di più a scaldarsi",
                            (false, false) => ": un po' più di aderenza",
                        };
                        self.push(format!("Pista {} di {} gradi negli ultimi {mins} minuti{grip}", if d > 0.0 { "più calda" } else { "più fresca" }, d.abs().round() as i32), d.abs() >= 6.0);
                    }
                }
            }
        }

        // ——— Chi ti precede e chi ti segue (4/12/2026): penalità sempre, uscite di pista se non scegli «Poco» ———
        if race && s.race {
            for (text, important, off) in &t.rival_news {
                if !*off || s.info >= 2 {
                    self.push(text.clone(), *important);
                }
            }
        }

        // ——— Limiti della pista (2/12/2026): dopo 2 uscite nella stessa curva ———
        // 19 · inizio dell'ultima frenata, per dire la causa quando l'errore si ripete
        let brake_on = t.brake > 0.08;
        if brake_on && !self.brake_on {
            self.brake_at = Some(t.lap_pct as f64);
        }
        self.brake_on = brake_on;
        let off_now = t.off_track && t.on_track && !t.on_pit_road;
        if off_now && !self.off_prev && s.race {
            if let Some(plan) = crate::coach::current_plan() {
                let pct = t.lap_pct as f64;
                // la curva in cui sei, oppure l'ultima che hai passato
                let zone = plan.zones.iter().position(|z| pct >= z.s - 0.01 && pct <= z.e + 0.02).or_else(|| plan.zones.iter().rposition(|z| z.s <= pct));
                if let Some(i) = zone {
                    crate::memoria::add_off(&crate::memoria::track_now(), i + 1);
                    let c = self.off_counts.entry(i + 1).or_insert(0);
                    *c += 1;
                    if (2..=5).contains(c) {
                        let z = &plan.zones[i];
                        let late = z.brake.zip(self.brake_at.filter(|b| *b <= pct && pct - *b < 0.1)).map(|(r, b)| ((b - r) * plan.len_m) as f32);
                        let text = repeat_text(i + 1, *c as i32, late);
                        self.push(text, true);
                    }
                }
            }
        }
        self.off_prev = off_now;
        // ——— Tempi dei settori (per il settore debole) ———
        if race && t.on_track && t.lap_pct >= 0.0 {
            let starts = crate::SECTORS.lock().unwrap().clone();
            if starts.len() > 1 {
                if self.sec_lap.len() != starts.len() {
                    self.sec_lap = vec![None; starts.len()];
                    self.sec_laps.clear();
                    self.sec_idx = -1;
                }
                let wrapped = t.lap_pct < self.sec_prev_pct - 0.5;
                let k = starts.iter().rposition(|s| t.lap_pct >= *s).unwrap_or(0) as i32;
                if self.sec_idx >= 0 && (k != self.sec_idx || wrapped) {
                    let end = if wrapped { self.sec_prev_cur } else { t.lap_cur };
                    let dt = end - self.sec_t0;
                    if dt > 1.0 && !t.on_pit_road {
                        self.sec_lap[self.sec_idx as usize] = Some(dt);
                    }
                    self.sec_t0 = if wrapped { 0.0 } else { t.lap_cur };
                }
                if wrapped {
                    // giro completo, senza box: si tiene per la media
                    if self.sec_lap.iter().all(|x| x.is_some()) && !self.lap_pit {
                        self.sec_laps.push(self.sec_lap.iter().map(|x| x.unwrap_or(0.0)).collect());
                        if self.sec_laps.len() > 30 {
                            self.sec_laps.remove(0);
                        }
                    }
                    self.sec_lap = vec![None; starts.len()];
                }
                if self.sec_idx < 0 {
                    self.sec_t0 = t.lap_cur;
                }
                self.sec_idx = k;
                self.sec_prev_pct = t.lap_pct;
                self.sec_prev_cur = t.lap_cur;
            }
        }
        // ——— Compagno vicino in gara (2/12/2026): per correre di squadra senza toccarsi ———
        if race && s.race && t.on_track && !t.on_pit_road {
            if let Some(g) = t.mate_gap.filter(|g| g.abs() < 1.0) {
                if self.mate_near_said.map_or(true, |at| at.elapsed() > Duration::from_secs(90)) {
                    self.mate_near_said = Some(Instant::now());
                    let tenths = ((g.abs() * 10.0).round() as i32).max(1);
                    let gap = format!("{tenths} decim{}", if tenths == 1 { "o" } else { "i" });
                    let text = if g > 0.0 { format!("Compagno davanti a {gap}") } else { format!("Il compagno ti segue a {gap}") };
                    self.push(text, false);
                }
            }
        }
        // ——— Fine gara: la posizione al via (quando parte la gara) ———
        if race && t.session_state == 4 && self.start_pos == 0 && t.position > 0 {
            self.start_pos = t.position;
        }
        // ——— Inizio sessione in prova e qualifica: pista, temperatura e il tuo record ———
        if !race && !self.hello_said && t.on_track && !t.on_pit_road && t.speed_kmh > 30.0 {
            self.hello_said = true;
            let mut parts: Vec<String> = Vec::new();
            if !t.track_short.is_empty() {
                parts.push(t.track_short.clone());
            }
            if let Some(tt) = t.track_temp {
                parts.push(format!("pista {} gradi", tt.round() as i32));
            }
            let mut text = parts.join(", ");
            if let Some(rec) = crate::coach::alltime_time() {
                text = format!("{}{}Il tuo record è {}", text, if text.is_empty() { "" } else { ". " }, say_time(rec));
            }
            // I8 · memoria della pista
            if let Some(m) = memory_text(&crate::memoria::track_now()) {
                text = format!("{}{}{m}", text, if text.is_empty() { "" } else { ". " });
            }
            if !text.is_empty() {
                self.push(text, false);
            }
        }
        // ——— Traffico in qualifica, sul giro lanciato (non quello di uscita dai box) ———
        if quali && t.on_track && !t.on_pit_road && !self.lap_from_pit {
            if t.traffic_ahead_s.is_some() && self.traffic_said.map_or(true, |at| at.elapsed() > Duration::from_secs(20)) {
                self.traffic_said = Some(Instant::now());
                self.push_urgent("Traffico davanti".into());
            }
        }
        if t.on_pit_road {
            self.lap_from_pit = true;
        }
        // I8 · giro di lancio in qualifica
        if quali && s.race && self.pit_prev && !t.on_pit_road && t.on_track {
            self.push("Giro di lancio: scalda gomme e freni, spingi dall'ultima curva".into(), false);
        }
        self.pit_prev = t.on_pit_road;
        // ——— Ultimo giro di benzina (prova e qualifica; in gara c'è già «Box questo giro») ———
        if !race && t.on_track && !t.on_pit_road {
            if let Some(per) = t.fuel_per_lap.filter(|p| *p > 0.0) {
                let laps = t.fuel_l / per;
                if laps < 1.5 && !self.fuel_last_said {
                    self.fuel_last_said = true;
                    self.push("Ultimo giro di benzina".into(), true);
                } else if laps > 2.5 {
                    self.fuel_last_said = false; // fatto rifornimento
                }
            }
        }

        // ——— Aiuto ai box: limitatore all'entrata e all'uscita della corsia ———
        if t.on_track {
            if t.on_pit_road {
                if !self.in_pit_lane {
                    self.in_pit_lane = true;
                    self.limiter_said = false;
                    self.pit_stopped = false;
                    self.pit_in_at = Some(Instant::now());
                    self.stop_secs = 0.0;
                    self.stop_tick = None;
                }
                if t.speed_kmh < 3.0 {
                    self.pit_stopped = true; // fermo nella piazzola: gomme nuove o fredde
                    // tempo da fermo (idea 20)
                    if let Some(at) = self.stop_tick {
                        self.stop_secs += at.elapsed().as_secs_f32();
                    }
                    self.stop_tick = Some(Instant::now());
                } else {
                    self.stop_tick = None;
                }
                // all'entrata senza limitatore: subito (2/12/2026), anche se non si sa il limite di velocità della corsia
                let fast = t.pit_limit_kmh.map_or(t.speed_kmh > 40.0, |lim| t.speed_kmh > lim - 5.0);
                if !t.limiter_on && fast && !self.limiter_said {
                    self.limiter_said = true;
                    self.push_urgent("Limitatore!".into());
                }
            } else if self.in_pit_lane {
                self.in_pit_lane = false;
                self.pit_exit_at = Some(Instant::now());
                // durata della sosta (idea 20, 3/12/2026) e gomme fredde (2/12/2026)
                if self.pit_stopped && s.enabled {
                    let lane = self.pit_in_at.map(|a| a.elapsed().as_secs_f32()).unwrap_or(0.0);
                    let stop = self.stop_secs;
                    let head = if lane > 5.0 && stop > 1.0 {
                        format!("Sosta: {} secondi in corsia, {} fermo. ", lane.round() as i32, stop.round() as i32)
                    } else {
                        String::new()
                    };
                    self.push(format!("{head}Gomme fredde, primo giro con calma"), false);
                }
            }
            if let Some(at) = self.pit_exit_at {
                if at.elapsed() > Duration::from_secs(3) {
                    self.pit_exit_at = None;
                    if t.limiter_on {
                        self.push_urgent("Togli il limitatore".into());
                    }
                }
            }
        }
        // ——— F30 · penalità: si ricorda a ogni giro finché non è scontata ———
        if (race || quali) && s.flags {
            let black = t.flags & BLACK != 0;
            if t.flags & 0x20000 != 0 && !self.dq_said {
                self.dq_said = true;
                self.push("Squalificato dalla direzione gara".into(), true);
            } else if black {
                self.penalty = true;
            } else if self.penalty {
                self.penalty = false;
                self.push("Penalità scontata".into(), true);
            }
        }
        // ——— F19 · limiti di pista: ogni uscita con le quattro ruote fuori ———
        if (race || quali) && s.race && t.on_track && !t.on_pit_road {
            if t.off_track && !self.was_off {
                self.offs += 1;
                let nth = ["", "il primo", "il secondo", "il terzo", "il quarto", "il quinto"].get(self.offs as usize).copied().map(String::from).unwrap_or_else(|| format!("il {}°", self.offs));
                let text = match t.inc_limit {
                    Some(l) if l > 0 => format!("Fuori pista, {nth}: sei a {} incidenti su {l}", t.incidents + 1),
                    _ => format!("Fuori pista, {nth}"),
                };
                self.push(text, self.offs >= 3);
            }
            self.was_off = t.off_track;
        }

        // ——— Bandiere (solo quelle che lo spotter non dice) ———
        if s.flags && t.on_track && (race || quali) {
            let new = t.flags & !self.prev_flags;
            let rules: [(u32, &str, bool, u64); 5] = [
                (BLACK, "Bandiera nera: passa ai box", true, 30),
                (REPAIR, "Danni: devi fermarti ai box per riparare", true, 60),
                (FURLED, "Attenzione: avvertimento della direzione gara", true, 60),
                (BLUE, "Bandiera blu: lascia passare", false, 45),
                (YELLOW | YELLOW_WAVING, "Bandiera gialla, rallenta", true, 30),
            ];
            for (bit, text, important, gap) in rules {
                if new & bit != 0 && t.flags & CAUTION == 0 {
                    let recent = self.flag_said.iter().any(|(b, at)| *b == bit && at.elapsed() < Duration::from_secs(gap));
                    if !recent {
                        self.flag_said.retain(|(b, _)| *b != bit);
                        self.flag_said.push((bit, Instant::now()));
                        // I2: con la bandiera blu anche chi arriva
                        let text = if bit == BLUE && !t.blue_by.is_empty() { format!("Bandiera blu: arriva il {}, lascia passare", t.blue_by) } else { text.to_string() };
                        self.push(text, important);
                    }
                }
            }
        }
        // ——— I2 (21/12/2026): allarmi del motore ———
        if s.flags && t.on_track && !t.on_pit_road {
            let rules: [(i32, &str, bool); 5] = [
                (0x08, "Motore spento, riaccendi", true),
                (0x01, "Temperatura dell'acqua alta: cerca aria pulita", false),
                (0x40, "Temperatura dell'olio alta", false),
                (0x04, "Pressione dell'olio bassa", false),
                (0x02, "Pressione della benzina bassa", false),
            ];
            for (bit, text, urgent) in rules {
                if t.engine_warn & bit != 0 && (bit != 0x08 || t.speed_kmh < 5.0) {
                    let recent = self.engine_said.iter().any(|(b, at)| *b == bit && at.elapsed() < Duration::from_secs(if urgent { 15 } else { 120 }));
                    if !recent {
                        self.engine_said.retain(|(b, _)| *b != bit);
                        self.engine_said.push((bit, Instant::now()));
                        if urgent {
                            self.push_urgent(text.into());
                        } else {
                            self.push(text.into(), true);
                        }
                    }
                }
            }
        }
        // ——— I2: consumo delle gomme quando ti fermi ai box (iRacing lo aggiorna nella piazzola) ———
        if t.on_pit_road && t.speed_kmh < 3.0 && self.stop_secs > 1.5 && !self.wear_said && (race || t.session == "Practice") {
            if let Some(w) = t.tyre_wear.filter(|w| *w < 0.97) {
                self.wear_said = true;
                let used = ((1.0 - w) * 100.0).round() as i32;
                self.push(format!("Gomme: la più consumata ha perso il {used} per cento"), false);
            }
        }
        if !t.on_pit_road {
            self.wear_said = false;
        }
        // ——— I2: sorpassi col numero («Passato il 7», «Ti ha passato il 12»), quando la posizione resta 2 secondi ———
        if race && s.race && t.on_track && !t.on_pit_road && t.session_state == 4 && t.position > 0 {
            if self.ov_pos == 0 || t.position == self.ov_pos {
                self.ov_change = None;
                if self.ov_pos == 0 || (!t.ahead_num.is_empty() || !t.behind_num.is_empty()) {
                    self.ov_pos = t.position;
                    self.ov_ahead = t.ahead_num.clone();
                    self.ov_behind = t.behind_num.clone();
                }
            } else {
                let since = self.ov_change.filter(|(p, _)| *p == t.position).map(|(_, at)| at).unwrap_or_else(Instant::now);
                self.ov_change = Some((t.position, since));
                if since.elapsed() >= Duration::from_secs(2) {
                    if let Some(text) = overtake_text(self.ov_pos, t.position, &self.ov_ahead, &self.ov_behind, &t.ahead_num, &t.behind_num) {
                        self.ov_said_lap = true;
                        // se intanto la posizione è cambiata ancora, non vale più
                        let now = t.position;
                        self.push_live(t, false, move |t| (t.position == now).then(|| text.clone()));
                    }
                    self.ov_pos = t.position;
                    self.ov_ahead = t.ahead_num.clone();
                    self.ov_behind = t.behind_num.clone();
                    self.ov_change = None;
                }
            }
        } else if !race {
            self.ov_pos = 0;
        }
        // ——— Safety car e ripartenza (2/12/2026): con la voce di iRacing spenta lo dice Serena ———
        if s.flags && t.on_track && race {
            let new = t.flags & !self.prev_flags;
            if new & CAUTION != 0 && self.prev_flags & CAUTION == 0 {
                self.push("Safety car in pista".into(), true);
                // I7: conviene fermarsi adesso?
                if s.fuel {
                    if let Some(text) = sc_box_text(t, self.tyre_drop(), s.auto_pit_margin) {
                        self.push(text, true);
                    }
                }
            }
            if new & ONE_LAP_TO_GREEN != 0 {
                // I2: alla ripartenza anche chi hai dietro
                let behind = if t.behind_num.is_empty() { String::new() } else { format!(": dietro hai il {}", t.behind_num) };
                self.push(format!("Ultimo giro di safety car, ripartenza al prossimo giro{behind}"), true);
            }
            // I2: bandiera bianca, ultimo giro (con la voce di iRacing spenta)
            if new & WHITE != 0 && t.flags & CAUTION == 0 {
                self.push("Bandiera bianca, ultimo giro: portala a casa".into(), true);
            }
            if new & GREEN != 0 && self.prev_flags & CAUTION != 0 && t.flags & CAUTION == 0 {
                self.push_urgent("Bandiera verde, si riparte".into());
            }
        }
        self.prev_flags = t.flags;

        self.speak_if_possible(t);
    }

    fn lap_messages(&mut self, t: &Tele, s: &Settings, race: bool, clean: bool, pit: bool) {
        let n = self.laps_done;
        // F30 · penalità ancora da scontare
        if self.penalty && s.flags {
            self.push("Penalità ancora da scontare: passa dai box".into(), true);
        }
        // Tempo del giro (richiesta di Gianluca del 2/12/2026): a ogni giro, in tutte le sessioni, il tempo appena
        // fatto; «Giro migliore!» solo se è il tuo giro pulito più veloce della sessione
        if s.laptime && t.last_lap > 0.0 {
            // in gara, se la posizione è cambiata dall'ultima volta: «…, sei P6»
            let with_pos = race && t.position > 0 && (t.position != self.pos_said || s.info >= 3);
            if with_pos {
                self.pos_said = t.position;
            }
            let lap = move |base: String| move |t: &Tele| Some(if with_pos && t.position > 0 { format!("{base}, sei P{}", t.position) } else { base.clone() });
            let pb = clean && (self.best_clean == 0.0 || t.last_lap < self.best_clean - 0.0005);
            // record di sempre su questa pista e auto (dal sito): vale più del migliore della sessione
            let alltime = crate::coach::alltime_time().map(|a| if self.record_beaten > 0.0 { a.min(self.record_beaten) } else { a });
            let record = clean && alltime.is_some_and(|a| t.last_lap < a - 0.0005);
            if pb {
                self.best_clean = t.last_lap;
            }
            if record {
                self.record_beaten = t.last_lap;
                let name = crate::DRIVER_FIRST.lock().unwrap().clone();
                let who = if name.is_empty() { String::new() } else { format!(", {name}") };
                self.push_live(t, true, lap(format!("Nuovo record personale{who}! {}", say_time(t.last_lap))));
            } else if pb && n > 1 {
                self.push_live(t, false, lap(format!("Giro migliore! {}", say_time(t.last_lap))));
            } else if !clean && !pit {
                // giro con un'uscita (richiesta di Gianluca del 2/12/2026): si sa subito che non conta
                // I2: quanto è costato l'errore rispetto al tuo migliore pulito della sessione
                let lost = if self.best_clean > 0.0 && t.last_lap - self.best_clean >= 0.5 { format!(", persi {}", say_gap(t.last_lap - self.best_clean)) } else { String::new() };
                self.push_live(t, false, lap(format!("{}, giro non valido{lost}", say_time(t.last_lap))));
            } else if s.info <= 1 {
                // poche informazioni: il giro normale non si dice, solo la posizione se è cambiata
                if with_pos {
                    self.push_live(t, false, |t| (t.position > 0).then(|| format!("Sei P{}", t.position)));
                }
            } else if s.info >= 3 && clean && !pit && self.best_clean > 0.0 {
                // tante informazioni: anche quanto manca al tuo migliore
                let d = t.last_lap - self.best_clean;
                self.push_live(t, false, lap(format!("{}, {} dal migliore", say_time(t.last_lap), say_gap(d))));
            } else {
                self.push_live(t, false, lap(say_time(t.last_lap)));
            }
        }
        // ultimi 3 giri (idea 11, 3/12/2026): chi hai davanti e quanto recuperare a giro per prenderlo
        if race && s.race && !self.last3_said {
            let rem = t.laps_remain.or_else(|| match (t.time_remain, t.last_lap > 0.0) {
                (Some(sec), true) => Some((sec as f32 / t.last_lap).ceil() as i32),
                _ => None,
            });
            if rem == Some(3) {
                self.last3_said = true;
                self.push_live(t, true, |t| {
                    Some(match t.gap_ahead {
                        Some(g) if g / 3.0 <= 1.0 => format!("Ultimi 3 giri: davanti a {}, ce la fai se recuperi {} a giro", say_gap(g), say_gap(g / 3.0)),
                        _ if t.position > 0 => format!("Ultimi 3 giri: sei P{}, porta a casa la posizione", t.position),
                        _ => "Ultimi 3 giri".to_string(),
                    })
                });
            }
        }
        // I7 · dove è più veloce chi lotta con te: ogni 4 giri, se è vicino (davanti entro 3 s, dietro entro 1,5 s)
        if race && s.race && s.strategy && n > 0 && n % 4 == 2 {
            if let Some(my) = &t.my_secs {
                let text = match (&t.ahead_secs, t.gap_ahead, &t.behind_secs, t.gap_behind) {
                    (Some(a), Some(g), _, _) if g < 3.0 => sectors_text(my, a, &t.ahead_num, true),
                    (_, _, Some(b), Some(g)) if g < 1.5 => sectors_text(my, b, &t.behind_num, false),
                    _ => None,
                };
                if let Some(text) = text.filter(|x| !x.contains("stesso passo")) {
                    let near = (t.ahead_idx, t.behind_idx);
                    self.push_live(t, false, move |t| ((t.ahead_idx, t.behind_idx) == near).then(|| text.clone()));
                }
            }
        }
        // settore debole (2/12/2026): in gara ogni 5 giri, il settore dove perdi di più dal tuo migliore
        let every = if s.info >= 3 { 3 } else { 5 };
        if race && s.race && s.info >= 2 && n > 0 && n % every == 0 {
            if let Some(text) = weak_sector(&self.sec_laps) {
                self.push(text, false);
            }
        }
        // fine gara (2/12/2026): posizione, posizioni guadagnate o perse, giro migliore
        if race && t.session_state >= 5 && !self.finish_said && t.position > 0 {
            self.finish_said = true;
            let g = if self.start_pos > 0 { self.start_pos - t.position } else { 0 };
            let moved = match g {
                1 => ", una posizione guadagnata".to_string(),
                x if x > 1 => format!(", {x} posizioni guadagnate"),
                -1 => ", una posizione persa".to_string(),
                x if x < -1 => format!(", {} posizioni perse", -x),
                _ if self.start_pos > 0 => ", stessa posizione del via".to_string(),
                _ => String::new(),
            };
            let best = if self.best_clean > 0.0 { self.best_clean } else { t.best_lap };
            let best = if best > 0.0 { format!(", giro migliore {}", say_time(best)) } else { String::new() };
            let head = finish_head(t.position, g, t.leader.as_ref().is_some_and(|l| l.me), &crate::DRIVER_FIRST.lock().unwrap());
            self.push(format!("{head}: P{}{moved}{best}", t.position), true);
            // I6 · debrief: incidenti, soste, consumo, passo e costanza
            if let Some(text) = debrief_text(t, &self.lap_times) {
                self.push(text, false);
            }
        }
        // prova e qualifica: ogni 5 giri puliti la media e la costanza
        if !race && clean && t.last_lap > 0.0 {
            self.clean_laps.push(t.last_lap);
            if s.info >= 2 && self.clean_laps.len() % 5 == 0 {
                let last5 = &self.clean_laps[self.clean_laps.len() - 5..];
                let mean = last5.iter().sum::<f32>() / 5.0;
                let sd = (last5.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / 5.0).sqrt();
                let tenths = (sd * 10.0).round() as i32;
                let cost = if tenths == 0 { "costanza sotto il decimo".to_string() } else { format!("costanza più o meno {} decim{}", tenths, if tenths == 1 { "o" } else { "i" }) };
                self.push(format!("Media degli ultimi 5: {}, {}", say_time(mean), cost), false);
            }
        }

        if s.coach {
            self.pace_lap(t);
        }
        // I8 · giro lanciato in qualifica: posizione, distacco dal primo, se c'è tempo per un altro giro
        if !race && t.session.contains("Qualify") && !pit && t.last_lap > 0.0 && s.race {
            if let Some(text) = quali_text(t) {
                self.push(text, false);
            }
        }
        if !race {
            return;
        }
        // I4 · piano risparmio (piano B): consumo dell'ultimo giro e obiettivo per arrivare in fondo
        if PLAN_SAVE.load(std::sync::atomic::Ordering::SeqCst) {
            let used = self.lap_fuel_start - t.fuel_l;
            if let Some(text) = plan_save_text(used, t.fuel_l, t.laps_remain) {
                self.push(text, true);
            }
        }
        self.lap_fuel_start = t.fuel_l;
        // I9 · primo giro intero dopo il danno: quanto perdi a giro e se conviene la riparazione
        if let Some((before, lap)) = self.damage_pace {
            if t.lap_completed >= lap + 2 && t.last_lap > 0.0 {
                self.damage_pace = None;
                let loss = t.last_lap - before;
                if loss >= 0.3 {
                    let rem = t.laps_remain.unwrap_or(0).max(0) as f32;
                    let total = loss * rem;
                    let fix = t.repair_left + t.opt_repair_left;
                    let tail = if rem > 0.0 && total > fix + 20.0 {
                        format!(": in {} giri sono {} secondi, più della riparazione. Box per ripararla", rem as i32, total.round() as i32)
                    } else if rem > 0.0 {
                        ": la riparazione costa di più, resta fuori".to_string()
                    } else {
                        String::new()
                    };
                    self.push(format!("Con i danni perdi {} a giro{tail}", say_gap(loss)), true);
                } else {
                    self.push("I danni non ti rallentano: resta fuori".into(), false);
                }
            }
        }
        // I8 · primo giro: posizioni rispetto al via e chi hai intorno
        let mut first = false;
        if t.lap_completed == 1 && self.start_pos > 0 && t.position > 0 {
            first = true;
            let start = self.start_pos;
            self.push_live(t, true, move |t| Some(first_lap_text(start, t)));
        }
        // I8 · al giro 5 il passo di oggi contro il tuo migliore in gara su questa pista
        if !self.memory_said && t.lap_completed >= 5 && self.best_clean > 0.0 {
            self.memory_said = true;
            if let Some(m) = crate::memoria::compare_text(&crate::memoria::past(&crate::memoria::track_now()), self.best_clean) {
                self.push(m, false);
            }
        }
        // Posizioni guadagnate o perse nel giro
        let named = (std::mem::take(&mut self.ov_said_lap) && (self.prev_pos - t.position).abs() == 1) || first;
        if s.race && s.info >= 2 && !named && self.prev_pos > 0 && t.position > 0 && t.position != self.prev_pos {
            let prev = self.prev_pos;
            self.push_live(t, false, move |t| moved_text(prev, t.position));
        }
        if t.position > 0 {
            self.prev_pos = t.position;
        }
        if s.strategy {
            self.strategy_lap(t);
            // 13 · gioco di squadra con il compagno subito davanti o dietro (al massimo ogni 6 giri)
            if s.info >= 2 && self.laps_done - self.play_lap >= 6 {
                let mine = (self.lap_times.len() >= 3).then(|| self.lap_times[self.lap_times.len() - 3..].iter().sum::<f32>() / 3.0);
                if let Some(text) = mine.and_then(|p| crate::compagni::play_text(t, p)) {
                    self.play_lap = self.laps_done;
                    self.push(text, true);
                }
            }
            // I10 · il primo sta per doppiarti (una volta per ogni doppiaggio); ogni 10 giri il distacco dal primo
            if let Some(l) = t.leader.as_ref().filter(|l| !l.me && t.lap_completed >= 3) {
                let must_stop = pit_fuel(t, s.auto_pit_margin).is_some_and(|x| x >= 1.0);
                let soon = (l.laps_down != self.lapping_said).then(|| crate::squadra::lapping_text(l, crate::squadra::remain_laps(t), t.fuel_per_lap, must_stop)).flatten();
                if let Some(text) = soon {
                    self.lapping_said = l.laps_down;
                    self.push(text, true);
                } else if s.gaps && s.info >= 2 && n % 10 == 0 && l.num != t.ahead_num {
                    self.push_live(t, false, |t| t.leader.is_some().then(|| crate::squadra::leader_text(t, false)));
                }
            }
        }
        // Distacchi ogni 3 giri (sfasati di un giro rispetto ai tempi); con poche informazioni ogni 5, con tante a ogni giro
        let gap_every = match s.info { 0 | 1 => 5, 2 => 3, _ => 1 };
        if s.gaps && n > 1 && (gap_every == 1 || n % gap_every == 1) {
            let (near, pa, pb) = (self.prev_near, self.prev_gap_ahead, self.prev_gap_behind);
            self.push_live(t, false, move |t| gaps_text(t, near, pa, pb));
            self.prev_near = (t.ahead_idx, t.behind_idx);
            self.prev_gap_ahead = t.gap_ahead;
            self.prev_gap_behind = t.gap_behind;
        }
        // Giri che mancano: totale al primo giro, poi metà gara e 5 alla fine
        if let Some(rem) = t.laps_remain {
            if self.total_laps.is_none() {
                self.total_laps = Some(t.lap_completed + rem);
            }
            if s.race {
                let total = self.total_laps.unwrap_or(0);
                if !self.half_said && total >= 10 && rem == total / 2 {
                    self.half_said = true;
                    self.push(format!("Metà gara, mancano {rem} giri"), false);
                    // F12 · previsione dell'arrivo a metà gara
                    if s.strategy {
                        if let Some(text) = forecast_text(t) {
                            self.push(text, false);
                        }
                    }
                }
                if !self.five_said && rem == 5 {
                    self.five_said = true;
                    self.push("5 giri alla fine".into(), false);
                }
            }
        }
        // Benzina
        if s.fuel {
            if let Some(per) = t.fuel_per_lap.filter(|p| *p > 0.05) {
                let laps_fuel = t.fuel_l / per;
                let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
                    (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
                    _ => None,
                });
                if let Some(remain) = remain {
                    if !self.fuel_first_said && n >= 2 {
                        self.fuel_first_said = true;
                        if laps_fuel >= remain + 0.3 {
                            self.push("La benzina basta fino alla fine".into(), false);
                        } else {
                            let missing = ((remain - laps_fuel) * per).ceil();
                            self.push(format!("Mancano circa {} litri: servirà una sosta", missing as i32), true);
                        }
                    }
                    if laps_fuel < remain {
                        if laps_fuel < 1.6 && !self.box_said {
                            self.box_said = true;
                            // I5: anche quanti litri mettere
                            let litres = pit_fuel(t, s.auto_pit_margin).filter(|l| *l >= 1.0).map(|l| format!(": metti {} litri", l as i32)).unwrap_or_default();
                            self.push(format!("Box questo giro per la benzina{litres}"), true);
                        } else {
                            let whole = laps_fuel.floor() as i32;
                            if [10, 5, 3, 2].contains(&whole) && whole < self.fuel_said_at {
                                self.fuel_said_at = whole;
                                // I5 (21/12/2026): a 10 e 5 giri il consiglio completo (quando, litri, gomme)
                                if whole >= 5 {
                                    if let Some(text) = pit_advice(t, self.tyre_drop(), s.auto_pit_margin) {
                                        self.push(text, true);
                                    }
                                } else {
                                    self.push(format!("{whole} giri di benzina"), whole <= 2);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// D7 · risparmio benzina: quanto risparmiare a giro per non fermarsi e dove alzare il piede
    pub fn save_text(t: &Tele) -> Option<String> {
        let per = t.fuel_per_lap.filter(|p| *p > 0.05)?;
        let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
            (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
            _ => None,
        })?;
        let need = (remain + 0.3) * per - t.fuel_l;
        if need <= 0.0 {
            return Some("La benzina basta: non serve risparmiare".into());
        }
        let target = t.fuel_l / (remain + 0.3);
        let save = per - target;
        if target / per < 0.75 {
            return Some("Troppa benzina da risparmiare: meglio fermarsi".into());
        }
        let litres = (save * 10.0).ceil() / 10.0;
        let amount = if litres < 1.0 { format!("{} decimi di litro", (litres * 10.0).round() as i32) } else { format!("{} litri", format!("{litres:.1}").replace('.', " e ")) };
        let base = format!("Per non fermarti risparmia {amount} a giro");
        Some(match crate::coach::lift_plan(save, per) {
            Some((m, corners)) => {
                let list = corners.iter().map(|c| c.to_string()).collect::<Vec<_>>();
                let cs = match list.len() {
                    1 => format!("della curva {}", list[0]),
                    _ => format!("delle curve {} e {}", list[..list.len() - 1].join(", "), list[list.len() - 1]),
                };
                format!("{base}: alza il piede {m} metri prima {cs}")
            }
            None => base,
        })
    }

    /// Parla solo se non ci sono auto affiancate e si è in rettilineo (o fermi ai box), con una pausa tra i messaggi
    fn speak_if_possible(&mut self, t: &Tele) {
        // via i messaggi vecchi (gli avvisi importanti restano di più)
        self.queue.retain(|m| m.at.elapsed() < Duration::from_secs(if m.important { 90 } else { 20 }));
        self.out.radio.retain(|(_, at)| at.elapsed() < Duration::from_secs(120));
        let busy = self.out.is_speaking();
        if busy {
            self.last_end = Instant::now();
            return;
        }
        if let Some(since) = self.speaking_since.take() {
            if since.elapsed() < Duration::from_millis(300) {
                self.speaking_since = Some(since);
                return;
            }
        }
        // V3 · «silenzio»: solo le cose importanti
        if QUIET.lock().unwrap().is_some_and(|until| Instant::now() < until) {
            self.queue.retain(|m| m.important);
        }
        let urgent = self.queue.front().is_some_and(|m| m.urgent && m.at.elapsed() < Duration::from_secs(8));
        self.queue.retain(|m| !m.urgent || m.at.elapsed() < Duration::from_secs(8));
        // F2 · silenzio in battaglia: con un'auto a meno di un secondo, in gara, solo pericoli, avvisi importanti e messaggi del box
        // 6 (22/12/2026): il silenzio dura altri 5 secondi (niente frasi se i distacchi ballano intorno al secondo) e, con
        // un'auto affiancata, anche gli avvisi importanti aspettano (al massimo 10 secondi): passano solo spotter e pericoli
        if t.session == "Race" && (t.gap_ahead.is_some_and(|g| g < 1.0) || t.gap_behind.is_some_and(|g| g < 1.0)) {
            self.battle_at = Some(Instant::now());
        }
        let battle = t.session == "Race" && self.battle_at.is_some_and(|b| b.elapsed() < Duration::from_secs(5));
        if t.session == "Race" && t.on_track && !t.on_pit_road && t.car_alongside && !urgent
            && self.queue.front().is_none_or(|m| m.at.elapsed() < Duration::from_secs(10))
            && self.out.radio.front().is_none_or(|(_, at)| at.elapsed() < Duration::from_secs(10))
        {
            return;
        }
        if battle && !urgent && self.out.radio.is_empty() && !self.queue.front().is_some_and(|m| m.important) {
            return;
        }
        // Breve pausa tra una frase e l'altra
        if self.last_end.elapsed() < Duration::from_millis(if urgent { 200 } else { 500 }) {
            return;
        }
        // I1 (21/12/2026, scelta di Gianluca): i messaggi normali aspettano un tratto tranquillo (gas quasi pieno e
        // volante dritto da almeno 3 decimi), mai più di 7 secondi. Spotter e urgenze restano immediati.
        let calm_now = !t.on_track || t.on_pit_road || t.speed_kmh < 40.0 || (t.throttle > 0.85 && t.steer.abs() < 0.12);
        if calm_now {
            self.calm_since.get_or_insert_with(Instant::now);
        } else {
            self.calm_since = None;
        }
        if self.straights && !urgent {
            let waited = self.queue.front().map(|m| m.at.elapsed()).max(self.out.radio.front().map(|(_, at)| at.elapsed())).unwrap_or_default();
            let calm = self.calm_since.is_some_and(|c| c.elapsed() >= Duration::from_millis(300)) || !t.on_track || t.on_pit_road || t.speed_kmh < 40.0;
            if !calm && waited < Duration::from_secs(7) {
                return;
            }
        }
        let next = if urgent {
            self.next_text(t)
        } else {
            match self.out.radio.pop_front() {
                Some((text, at)) => Some((text, at.elapsed().as_secs_f32())),
                None => self.next_text(t),
            }
        };
        if let Some((text, waited)) = next {
            self.out.speak(&text, false, urgent);
            self.spoken.push((text, waited));
            self.speaking_since = Some(Instant::now());
            self.last_end = Instant::now();
        }
    }
}

/// Distacchi da chi è davanti e dietro. L'andamento si dice solo se le auto sono le stesse dell'altra volta (`near`)
fn gaps_text(t: &Tele, near: (i32, i32), prev_ahead: Option<f32>, prev_behind: Option<f32>) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(a) = t.gap_ahead {
        let trend = prev_ahead.filter(|_| near.0 == t.ahead_idx).map(|p| p - a).filter(|d| d.abs() >= 0.2);
        parts.push(format!("Davanti a {}{}", say_gap(a), trend.map(|d| format!(", {} {}", if d > 0.0 { "recuperi" } else { "perdi" }, say_gap(d.abs()))).unwrap_or_default()));
    }
    if let Some(b) = t.gap_behind {
        let trend = prev_behind.filter(|_| near.1 == t.behind_idx).map(|p| b - p).filter(|d| d.abs() >= 0.2);
        parts.push(format!("dietro a {}{}", say_gap(b), trend.map(|d| format!(", {} {}", if d > 0.0 { "guadagni" } else { "si avvicina di" }, say_gap(d.abs()))).unwrap_or_default()));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// Posizioni guadagnate o perse dal giro prima (None se nel frattempo si è tornati dov'era)
fn moved_text(prev: i32, now: i32) -> Option<String> {
    if now <= 0 || prev == now {
        return None;
    }
    let k = (prev - now).abs();
    let text = match (prev > now, k == 1) {
        (true, true) => "Guadagnata una posizione".to_string(),
        (true, false) => format!("Guadagnate {k} posizioni"),
        (false, true) => "Persa una posizione".to_string(),
        (false, false) => format!("Perse {k} posizioni"),
    };
    Some(format!("{text}, sei in posizione {now}"))
}

/// 7 (22/12/2026) · saluto di fine gara: vittoria, podio, rimonta, gara storta
fn finish_head(pos: i32, gained: i32, class_win: bool, name: &str) -> String {
    let n = if name.is_empty() { String::new() } else { format!(", {name}") };
    match (pos, gained) {
        (1, _) => format!("Vittoria! Gara fantastica{n}"),
        _ if class_win => format!("Vittoria di classe! Gara fantastica{n}"),
        (2 | 3, _) => format!("Podio! Grande gara{n}"),
        (_, g) if g >= 5 => format!("Che rimonta{n}"),
        (_, g) if g >= 0 => format!("Bella gara{n}"),
        (_, g) if g <= -5 => format!("Giornata storta{n}, capita. La riguardiamo insieme"),
        _ => "Gara finita".into(),
    }
}

/// 20 · solo in pista: nessuno entro 5 secondi davanti e 3 dietro, niente bandiere, non ai box, gara in corso
fn is_alone(t: &Tele) -> bool {
    t.session_state == 4
        && t.on_track
        && !t.on_pit_road
        && !t.car_alongside
        && t.flags & (YELLOW | YELLOW_WAVING | CAUTION | BLUE | BLACK | FURLED) == 0
        && t.near_ahead_s.is_none_or(|g| g > 5.0)
        && t.near_behind_s.is_none_or(|g| g > 3.0)
}

/// 20 · si può dare un consiglio in gara? `alone`: da quanti secondi sei solo
fn race_tip_ok(t: &Tele, alone: Option<f32>) -> bool {
    t.last_lap > 0.0
        && t.best_lap > 0.0
        && t.last_lap <= t.best_lap * 1.03
        && alone.is_some_and(|a| a >= t.last_lap)
        && crate::squadra::remain_laps(t).is_none_or(|r| r > 3.0)
}

/// 19 · errore che si ripete nella stessa curva, con la causa se si vede dalla frenata (`late` = metri dopo il riferimento)
fn repeat_text(curve: usize, count: i32, late: Option<f32>) -> String {
    let ord = ["Seconda", "Terza", "Quarta", "Quinta"][(count - 2).clamp(0, 3) as usize];
    let why = match late {
        Some(m) if (5.0..150.0).contains(&m) => format!("hai frenato {} metri dopo il riferimento", (m / 5.0).round() as i32 * 5),
        Some(m) if m.abs() < 150.0 => "la frenata è giusta, entra più piano".to_string(),
        _ => "lascia un po' di margine".to_string(),
    };
    format!("{ord} volta fuori alla curva {curve}: {why}")
}

#[cfg(test)]
mod prove_22_12 {
    use super::*;

    #[test]
    fn saluti() {
        assert_eq!(finish_head(1, 0, true, "Gianluca"), "Vittoria! Gara fantastica, Gianluca");
        assert_eq!(finish_head(8, 1, true, ""), "Vittoria di classe! Gara fantastica");
        assert_eq!(finish_head(3, -2, false, ""), "Podio! Grande gara");
        assert_eq!(finish_head(9, 7, false, "Luca"), "Che rimonta, Luca");
        assert_eq!(finish_head(20, -9, false, "Luca"), "Giornata storta, Luca, capita. La riguardiamo insieme");
        assert_eq!(finish_head(12, -1, false, "Luca"), "Gara finita");
    }

    #[test]
    fn coach_quando_sei_solo() {
        let t = Tele { session: "Race".into(), session_state: 4, on_track: true, last_lap: 100.5, best_lap: 100.0, laps_remain: Some(10), near_ahead_s: Some(6.0), near_behind_s: Some(3.5), ..Default::default() };
        assert!(is_alone(&t));
        assert!(!is_alone(&Tele { near_ahead_s: Some(4.0), ..t.clone() }));
        assert!(!is_alone(&Tele { near_behind_s: Some(2.0), ..t.clone() }));
        assert!(!is_alone(&Tele { flags: YELLOW, ..t.clone() }));
        assert!(!is_alone(&Tele { on_pit_road: true, ..t.clone() }));
        assert!(race_tip_ok(&t, Some(101.0)));
        assert!(!race_tip_ok(&t, Some(60.0)));
        assert!(!race_tip_ok(&t, None));
        assert!(!race_tip_ok(&Tele { laps_remain: Some(3), ..t.clone() }, Some(101.0)));
        assert!(!race_tip_ok(&Tele { last_lap: 110.0, ..t.clone() }, Some(200.0)));
        // dal vero: un consiglio, poi niente per 4 giri; con «poche» parole mai
        let s = Settings { info: 2, ..Default::default() };
        let mut e = Engineer::new(std::env::temp_dir());
        e.laps_done = 5;
        e.alone_at = Instant::now().checked_sub(Duration::from_secs(120));
        e.race_tip("curva 5".into(), &t, &Settings { info: 1, ..Default::default() });
        assert_eq!(e.tip_lap, -10);
        e.race_tip("curva 5".into(), &t, &s);
        assert_eq!(e.tip_lap, 5);
        e.laps_done = 8;
        e.race_tip("curva 5".into(), &t, &s);
        assert_eq!(e.tip_lap, 5);
        e.laps_done = 9;
        e.race_tip("curva 5".into(), &t, &s);
        assert_eq!(e.tip_lap, 9);
    }

    #[test]
    fn errori_ripetuti() {
        assert_eq!(repeat_text(6, 3, Some(13.0)), "Terza volta fuori alla curva 6: hai frenato 15 metri dopo il riferimento");
        assert_eq!(repeat_text(6, 2, Some(-2.0)), "Seconda volta fuori alla curva 6: la frenata è giusta, entra più piano");
        assert_eq!(repeat_text(2, 9, None), "Quinta volta fuori alla curva 2: lascia un po' di margine");
    }
}

/// I4 · piano risparmio: «Consumo 2 e 4, obiettivo 2 e 2: alza prima» (litri con un decimale)
fn plan_save_text(used: f32, fuel: f32, laps_remain: Option<i32>) -> Option<String> {
    let rem = laps_remain.filter(|r| *r > 0)?;
    if !(0.05..20.0).contains(&used) {
        return None; // primo giro del piano o rifornimento nel giro
    }
    let target = fuel / rem as f32;
    let l = |x: f32| format!("{x:.1}").replace('.', " e ");
    Some(if used > target + 0.05 {
        format!("Piano B: consumo {}, obiettivo {}: alza prima delle frenate", l(used), l(target))
    } else {
        format!("Piano B: consumo {}, obiettivo {}, ci sei", l(used), l(target))
    })
}

impl Engineer {
    /// I6 · «ce la faccio a prenderlo?»
    pub fn catch_answer(&self, t: &Tele) -> String {
        let my = (self.lap_times.len() >= 3).then(|| {
            let l = &self.lap_times[self.lap_times.len() - 3..];
            l.iter().sum::<f32>() / 3.0
        });
        catch_text(t.gap_ahead, closing(&self.hist_ahead), t.laps_remain, &t.ahead_num, t.ahead_pace.map(|p| p.0), my)
    }

    /// I4 · «e quello davanti / dietro?»: numero, distacco, chi recupera, passo e soste
    pub fn rival_text(&self, t: &Tele, ahead: bool) -> String {
        let (num, gap, hist, pace, stops) = if ahead { (&t.ahead_num, t.gap_ahead, &self.hist_ahead, t.ahead_pace, t.ahead_stops) } else { (&t.behind_num, t.gap_behind, &self.hist_behind, t.behind_pace, t.behind_stops) };
        let Some(g) = gap else {
            return if ahead { "Davanti non c'è nessuno".into() } else { "Dietro non c'è nessuno".into() };
        };
        let who = if num.is_empty() { (if ahead { "Davanti" } else { "Dietro" }).to_string() } else { format!("{} il {num}", if ahead { "Davanti" } else { "Dietro" }) };
        let mut s = format!("{who} a {}", say_gap(g));
        if let Some(r) = closing(hist).filter(|r| r.abs() >= 0.05) {
            s += &match (ahead, r > 0.0) {
                (true, true) => format!(", recuperi {} a giro", say_gap(r)),
                (true, false) => format!(", perdi {} a giro", say_gap(r)),
                (false, true) => format!(", ti recupera {} a giro", say_gap(r)),
                (false, false) => format!(", perde {} a giro", say_gap(r)),
            };
        }
        if let Some((p, _)) = pace.filter(|p| p.0 > 0.0) {
            s += &format!(", gira in {}", say_time(p));
        }
        if let Some(n) = stops {
            s += &format!(", {n} sost{}", if n == 1 { "a" } else { "e" });
        }
        s
    }
}

/// I9 · «Danni: 45 secondi di riparazione obbligatoria, più 20 facoltativi. …»
fn damage_text(must: f32, opt: f32, fast_left: Option<i32>, stop_needed: bool) -> String {
    let mut s = if must >= 1.0 {
        format!("Danni: {} secondi di riparazione obbligatoria", must.round() as i32)
    } else {
        "Danni leggeri".to_string()
    };
    if opt >= 1.0 {
        s += &format!(", {}{} facoltativi", if must >= 1.0 { "più " } else { "" }, opt.round() as i32);
    }
    if stop_needed {
        s += ". Ripari alla sosta per la benzina";
    } else {
        s += ". Se la macchina va, resta fuori: vediamo quanto perdi";
    }
    match fast_left {
        Some(0) => s += ". Riparazioni veloci finite",
        Some(1) => s += ". Ti resta una riparazione veloce",
        Some(n) if n > 1 => s += &format!(". Ti restano {n} riparazioni veloci"),
        _ => {}
    }
    s
}

/// I9 · pioggia: la pista si bagna (o si asciuga) e sei con le gomme sbagliate
fn rain_text(wetness: i32, declared_wet: bool, on_dry: Option<bool>) -> Option<String> {
    match on_dry? {
        true if declared_wet && wetness >= 4 => Some(format!("Pista {}: con le slick perdi molto, conviene il box per le gomme da bagnato", if wetness >= 5 { "molto bagnata" } else { "bagnata" })),
        false if wetness > 0 && wetness <= 2 => Some("La pista è quasi asciutta: le gomme da bagnato si consumano, valuta il box per le slick".to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod i9 {
    use super::*;
    #[test]
    fn danni() {
        assert_eq!(damage_text(45.2, 20.0, Some(1), false), "Danni: 45 secondi di riparazione obbligatoria, più 20 facoltativi. Se la macchina va, resta fuori: vediamo quanto perdi. Ti resta una riparazione veloce");
        assert_eq!(damage_text(0.0, 12.0, None, true), "Danni leggeri, 12 facoltativi. Ripari alla sosta per la benzina");
    }
    #[test]
    fn pioggia() {
        assert!(rain_text(5, true, Some(true)).unwrap().starts_with("Pista molto bagnata"));
        assert!(rain_text(2, false, Some(false)).unwrap().starts_with("La pista è quasi asciutta"));
        assert!(rain_text(5, true, Some(false)).is_none());
        assert!(rain_text(5, true, None).is_none());
    }
}

/// I8 · memoria: ultima gara qui e curva dove esci più spesso
fn memory_text(track: &str) -> Option<String> {
    let mut parts = vec![];
    if let Some(l) = crate::memoria::last_race_text(&crate::memoria::past(track)) {
        parts.push(l);
    }
    if let Some((c, n)) = crate::memoria::top_off(track) {
        parts.push(format!("qui esci più spesso alla curva {c}, {n} volte"));
    }
    if parts.is_empty() {
        return None;
    }
    let mut text = parts.join("; ");
    if let Some(f) = text.get(0..1) {
        text = f.to_uppercase() + &text[1..];
    }
    Some(text)
}

/// I8 · «Primo giro: da P8 a P6, guadagnate 2 posizioni. Davanti il 7 a 8 decimi, dietro il 22 a 5 decimi»
fn first_lap_text(start: i32, t: &Tele) -> String {
    let d = start - t.position;
    let moved = match d {
        0 => "stessa posizione".to_string(),
        1 => "guadagnata una posizione".to_string(),
        -1 => "persa una posizione".to_string(),
        x if x > 1 => format!("guadagnate {x} posizioni"),
        x => format!("perse {} posizioni", -x),
    };
    let mut s = format!("Primo giro: da P{start} a P{}, {moved}", t.position);
    let who = |n: &str| if n.is_empty() { String::new() } else { format!(" il {n}") };
    let mut around = vec![];
    if let Some(g) = t.gap_ahead {
        around.push(format!("davanti{} a {}", who(&t.ahead_num), say_gap(g)));
    }
    if let Some(g) = t.gap_behind {
        around.push(format!("dietro{} a {}", who(&t.behind_num), say_gap(g)));
    }
    if !around.is_empty() {
        let a = around.join(", ");
        s += &format!(". {}{}", a[..1].to_uppercase(), &a[1..]);
    }
    s
}

/// I8 · qualifica: «Sei P5, il primo è a 4 decimi. C'è tempo per un altro giro»
fn quali_text(t: &Tele) -> Option<String> {
    if t.position <= 0 {
        return None;
    }
    let mine = if t.best_lap > 0.0 { t.best_lap } else { t.last_lap };
    let mut s = match t.field_best.filter(|b| *b > 0.0) {
        _ if t.position == 1 => "Sei in pole provvisoria".to_string(),
        Some(b) if mine > b => format!("Sei P{}, il primo è a {}", t.position, say_gap(mine - b)),
        _ => format!("Sei P{}", t.position),
    };
    if let Some(rem) = t.time_remain {
        let fuel_ok = t.fuel_per_lap.map_or(true, |p| t.fuel_l >= p * 1.1);
        s += if rem > 3.0 && fuel_ok {
            ". C'è tempo per un altro giro"
        } else if rem > 3.0 {
            ". Benzina finita, rientra"
        } else {
            ". Tempo finito"
        };
    }
    Some(s)
}

#[cfg(test)]
mod i8 {
    use super::*;
    #[test]
    fn primo_giro() {
        let t = Tele { position: 6, gap_ahead: Some(0.8), ahead_num: "7".into(), gap_behind: Some(0.5), behind_num: "22".into(), ..Default::default() };
        assert_eq!(first_lap_text(8, &t), "Primo giro: da P8 a P6, guadagnate 2 posizioni. Davanti il 7 a 8 decimi, dietro il 22 a 5 decimi");
    }
    #[test]
    fn qualifica() {
        let t = Tele { position: 5, best_lap: 100.4, field_best: Some(100.0), time_remain: Some(300.0), fuel_l: 10.0, fuel_per_lap: Some(2.5), ..Default::default() };
        assert_eq!(quali_text(&t).unwrap(), "Sei P5, il primo è a 4 decimi. C'è tempo per un altro giro");
        let t2 = Tele { position: 1, time_remain: Some(0.0), ..t.clone() };
        assert_eq!(quali_text(&t2).unwrap(), "Sei in pole provvisoria. Tempo finito");
    }
}

/// I3 · briefing prima del via: posizione di partenza, giri, benzina e limite degli incidenti
fn briefing_text(t: &Tele) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if t.position > 0 {
        parts.push(format!("parti P{}", t.position));
    }
    let laps = t.laps_remain.filter(|n| *n > 0 && *n < 1000);
    if let Some(n) = laps {
        parts.push(format!("{n} giri"));
    }
    match (t.fuel_per_lap.filter(|p| *p > 0.05), laps) {
        (Some(per), Some(n)) => {
            let need = per * n as f32 - t.fuel_l;
            if need <= 0.0 {
                parts.push("la benzina basta per tutta la gara".into());
            } else {
                let stops = t.tank_l.filter(|x| *x > 1.0).map(|tank| (need / tank).ceil().max(1.0) as i32).unwrap_or(1);
                parts.push(if stops == 1 { format!("servirà una sosta, mancano circa {} litri", need.ceil() as i32) } else { format!("serviranno {stops} soste") });
            }
        }
        _ => parts.push("il consumo lo calcolo nei primi giri".into()),
    }
    if let Some(l) = t.inc_limit.filter(|l| *l > 0) {
        parts.push(format!("limite incidenti {l}"));
    }
    if parts.is_empty() {
        return None;
    }
    let mut text = format!("Briefing: {}", parts.join(", "));
    text.push_str(". Pulito alla prima curva, la gara è lunga");
    Some(text)
}

/// I3 · riassunto dello stint quando rientri: giri, migliore, media e costanza (servono almeno 3 giri buoni)
fn stint_text(stint: &[f32]) -> Option<String> {
    let laps: Vec<f32> = stint.iter().copied().filter(|x| *x > 0.0).collect();
    if laps.len() < 3 {
        return None;
    }
    let best = laps.iter().copied().fold(f32::MAX, f32::min);
    let mean = laps.iter().sum::<f32>() / laps.len() as f32;
    let spread = (laps.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / laps.len() as f32).sqrt();
    let tenths = (spread * 10.0).round() as i32;
    let cost = if tenths == 0 { "costanza sotto il decimo".to_string() } else { format!("costanza {tenths} decim{}", if tenths == 1 { "o" } else { "i" }) };
    Some(format!("Stint di {} giri: migliore {}, media {}, {cost}", laps.len(), say_time(best), say_time(mean)))
}

#[cfg(test)]
mod muretto {
    use super::*;
    #[test]
    fn piano_b() {
        assert_eq!(plan_save_text(2.4, 22.0, Some(10)).unwrap(), "Piano B: consumo 2 e 4, obiettivo 2 e 2: alza prima delle frenate");
        assert!(plan_save_text(2.1, 22.0, Some(10)).unwrap().ends_with("ci sei"));
        assert!(plan_save_text(-30.0, 50.0, Some(10)).is_none());
    }
    #[test]
    fn chi_e_davanti() {
        let e = Engineer::new_with(Output { tts: None, piper: None, dir: PathBuf::new(), serena: false, volume: 0.8, radio: VecDeque::new(), last: String::new() }, None);
        let t = Tele { ahead_num: "7".into(), gap_ahead: Some(1.24), ahead_pace: Some((105.6, None)), ahead_stops: Some(1), ..Default::default() };
        assert_eq!(e.rival_text(&t, true), "Davanti il 7 a 1 e 2, gira in 1 minuto 45 e 6, 1 sosta");
        assert_eq!(e.rival_text(&t, false), "Dietro non c'è nessuno");
    }
    #[test]
    fn briefing() {
        let t = Tele { position: 8, laps_remain: Some(24), fuel_per_lap: Some(2.5), fuel_l: 40.0, tank_l: Some(45.0), inc_limit: Some(17), ..Default::default() };
        assert_eq!(briefing_text(&t).unwrap(), "Briefing: parti P8, 24 giri, servirà una sosta, mancano circa 20 litri, limite incidenti 17. Pulito alla prima curva, la gara è lunga");
        let t = Tele { position: 3, laps_remain: Some(10), fuel_per_lap: Some(2.0), fuel_l: 30.0, ..Default::default() };
        assert!(briefing_text(&t).unwrap().contains("la benzina basta per tutta la gara"));
        assert!(briefing_text(&Tele::default()).unwrap().contains("consumo"));
    }
    #[test]
    fn stint() {
        assert!(stint_text(&[100.0, 101.0]).is_none());
        assert_eq!(stint_text(&[105.3, 105.6, 105.9]).unwrap(), "Stint di 3 giri: migliore 1 minuto 45 e 3, media 1 minuto 45 e 6, costanza 2 decimi");
    }
}

/// I2 · sorpasso di una posizione: chi hai passato o chi ti ha passato (dai numeri di prima e di adesso)
fn overtake_text(old_pos: i32, new_pos: i32, old_ahead: &str, old_behind: &str, new_ahead: &str, new_behind: &str) -> Option<String> {
    if new_pos == old_pos - 1 && !old_ahead.is_empty() && new_behind == old_ahead {
        Some(format!("Passato il {old_ahead}, sei P{new_pos}"))
    } else if new_pos == old_pos + 1 && !old_behind.is_empty() && new_ahead == old_behind {
        Some(format!("Ti ha passato il {old_behind}, sei P{new_pos}"))
    } else {
        None
    }
}

#[cfg(test)]
mod numeri_freschi {
    use super::*;

    fn eng() -> Engineer {
        Engineer::new_with(Output { tts: None, piper: None, dir: PathBuf::new(), serena: false, volume: 0.8, radio: VecDeque::new(), last: String::new() }, None)
    }

    /// 25/12/2026, Gianluca: «a volte mi dà posizioni e distacchi del giro prima»
    #[test]
    fn i_numeri_sono_di_quando_parla() {
        let mut e = eng();
        let mut t = Tele { session: "Race".into(), position: 5, ahead_idx: 3, behind_idx: 8, gap_ahead: Some(2.0), gap_behind: Some(1.5), ..Default::default() };
        // preparata a 2 secondi, detta quando sono 1 e 2
        e.push_live(&t, false, |t| gaps_text(t, (3, 8), Some(2.4), None));
        t.gap_ahead = Some(1.2);
        assert_eq!(e.next_text(&t).unwrap().0, "Davanti a 1 e 2, recuperi 1 e 2; dietro a 1 e 5");
        // un'altra auto davanti: il distacco sì, l'andamento no
        e.push_live(&t, false, |t| gaps_text(t, (3, 8), Some(2.4), None));
        t.ahead_idx = 9;
        assert_eq!(e.next_text(&t).unwrap().0, "Davanti a 1 e 2; dietro a 1 e 5");
    }

    #[test]
    fn la_frase_che_non_vale_piu_non_si_dice() {
        let mut e = eng();
        let mut t = Tele { session: "Race".into(), position: 4, ..Default::default() };
        e.push_live(&t, false, |t| moved_text(5, t.position));
        e.push("Frase dopo".into(), false);
        // ripassato: è di nuovo P5
        t.position = 5;
        assert_eq!(e.next_text(&t).unwrap().0, "Frase dopo");
        assert!(e.next_text(&t).is_none());
        assert_eq!(moved_text(5, 3).as_deref(), Some("Guadagnate 2 posizioni, sei in posizione 3"));
        assert_eq!(moved_text(1, 2).as_deref(), Some("Persa una posizione, sei in posizione 2"));
    }
}

#[cfg(test)]
mod sorpassi {
    #[test]
    fn dice_chi() {
        assert_eq!(super::overtake_text(6, 5, "7", "12", "3", "7").as_deref(), Some("Passato il 7, sei P5"));
        assert_eq!(super::overtake_text(6, 7, "7", "12", "12", "4").as_deref(), Some("Ti ha passato il 12, sei P7"));
        // cambi strani (pit stop, più posizioni): niente
        assert!(super::overtake_text(6, 4, "7", "12", "3", "9").is_none());
        assert!(super::overtake_text(6, 5, "7", "12", "3", "9").is_none());
    }
}

/// 105,6 s → «1 minuto 45 e 6»
#[cfg(test)]
mod frasi_corte {
    #[test]
    fn accorcia() {
        assert_eq!(super::short_text("Giro migliore! 1 minuto 46 e 3, sei P6"), "Migliore! 46 e 3, P6");
        assert_eq!(super::short_text("Un minuto al via"), "Un minuto al via");
        assert_eq!(super::short_text("Davanti a 1 e 2, dietro a 8 decimi"), "Davanti 1 e 2, dietro 8 decimi");
    }
}

/// per gli altri moduli (memoria della pista)
pub fn say_time_pub(sec: f32) -> String {
    say_time(sec)
}
pub fn say_gap_pub(g: f32) -> String {
    say_gap(g)
}

fn say_time(sec: f32) -> String {
    let tenths = (sec * 10.0).round() as i32;
    let (m, s, d) = (tenths / 600, (tenths % 600) / 10, tenths % 10);
    match m {
        0 => format!("{s} e {d}"),
        1 => format!("1 minuto {s} e {d}"),
        _ => format!("{m} minuti {s} e {d}"),
    }
}

/// Settore debole: media degli ultimi 5 giri meno il tuo migliore in quel settore; si dice solo da 2 decimi in su
pub fn weak_sector(laps: &[Vec<f32>]) -> Option<String> {
    if laps.len() < 5 {
        return None;
    }
    let n = laps[0].len();
    let recent = &laps[laps.len() - 5..];
    let mut worst: Option<(usize, f32)> = None;
    for k in 0..n {
        let best = laps.iter().map(|l| l[k]).fold(f32::MAX, f32::min);
        let avg = recent.iter().map(|l| l[k]).sum::<f32>() / 5.0;
        let loss = avg - best;
        if worst.map_or(true, |w| loss > w.1) {
            worst = Some((k, loss));
        }
    }
    let (k, loss) = worst?;
    let tenths = (loss * 10.0).round() as i32;
    (tenths >= 2).then(|| format!("Settore {} è il tuo punto debole: {} decimi dal tuo migliore", k + 1, tenths))
}

#[cfg(test)]
mod settore_debole {
    #[test]
    fn trova_il_settore() {
        let mut laps = vec![vec![30.0, 40.0, 35.0]; 3];
        laps.extend(vec![vec![30.1, 40.5, 35.05]; 5]);
        assert_eq!(super::weak_sector(&laps).as_deref(), Some("Settore 2 è il tuo punto debole: 5 decimi dal tuo migliore"));
        assert!(super::weak_sector(&laps[..4]).is_none());
    }
}

/// Frasi corte (2/12/2026): via le parole che non servono e i minuti dai tempi («1 minuto 46 e 3» → «46 e 3»)
pub fn short_text(t: &str) -> String {
    let mut s = t.to_string();
    // i minuti dei tempi sul giro, solo se segue un numero
    for m in ["1 minuto ", "2 minuti ", "3 minuti "] {
        while let Some(i) = s.find(m) {
            let rest = &s[i + m.len()..];
            if rest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                s.replace_range(i..i + m.len(), "");
            } else {
                break;
            }
        }
    }
    for (a, b) in [
        ("Giro migliore! ", "Migliore! "),
        ("Nuovo record personale! ", "Record! "),
        (", sei P", ", P"),
        ("Davanti a ", "Davanti "),
        (", dietro a ", ", dietro "),
        ("Guadagnata una posizione", "Su di una"),
        ("Benzina: ", ""),
        (". Al box servono ", ", al box "),
        (", giro non valido", ", non valido"),
        ("Box questo giro per la benzina", "Box questo giro"),
        ("5 minuti alla fine della sessione", "5 minuti"),
        ("Ultimo giro di benzina", "Ultimo giro benzina"),
    ] {
        s = s.replace(a, b);
    }
    s
}

/// +0,34 → «più 3 decimi»
fn say_delta(d: f32) -> String {
    let tenths = (d.abs() * 10.0).round() as i32;
    if tenths == 0 {
        return "uguale".into();
    }
    let sign = if d > 0.0 { "più" } else { "meno" };
    if tenths < 10 {
        format!("{sign} {} decim{}", tenths, if tenths == 1 { "o" } else { "i" })
    } else {
        format!("{sign} {} e {}", tenths / 10, tenths % 10)
    }
}

/// Risposta a una domanda fatta con un comando rapido: «benzina», «distacchi», «posizione», «tempi»
pub fn answer(t: &Tele, what: &str) -> String {
    match what {
        // I7
        "settori" => match (&t.my_secs, &t.ahead_secs, &t.behind_secs) {
            (None, _, _) => "I settori li so dopo un paio di giri".into(),
            (Some(m), Some(a), b) => {
                let mut x = sectors_text(m, a, &t.ahead_num, true).unwrap_or_default();
                if let Some(y) = b.as_ref().filter(|_| t.gap_behind.is_some_and(|g| g < 2.0)).and_then(|b| sectors_text(m, b, &t.behind_num, false)) {
                    x = format!("{x}. {y}");
                }
                x
            }
            (Some(m), None, Some(b)) => sectors_text(m, b, &t.behind_num, false).unwrap_or_default(),
            _ => "Non ho ancora i settori degli altri".into(),
        },
        // I10 e I11
        "primo" => crate::squadra::leader_text(t, true),
        "doppiati" => crate::squadra::doppiati_text(t),
        "cambio" => crate::squadra::cambio_text(t),
        "box_compagni" => crate::compagni::text(t),
        // I9
        "danni" => {
            let fix = t.repair_left + t.opt_repair_left;
            if fix < 1.0 {
                "Nessun danno da riparare".into()
            } else {
                damage_text(t.repair_left, t.opt_repair_left, t.fast_repairs_left, false)
            }
        }
        // I6
        "incidenti" => match t.inc_limit.filter(|l| *l > 0) {
            Some(l) => format!("Sei a {} incidenti su {l}, ne mancano {}", t.incidents, l - t.incidents),
            None => format!("Sei a {} incidenti, senza limite", t.incidents),
        },
        "benzina" => {
            let mut s = format!("Benzina: {} litri", t.fuel_l.round() as i32);
            if let Some(per) = t.fuel_per_lap.filter(|p| *p > 0.05) {
                let laps = t.fuel_l / per;
                s += &format!(", {} giri", (laps * 10.0).floor() / 10.0).replace('.', " e ");
                let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
                    (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
                    _ => None,
                });
                if let Some(r) = remain {
                    let need = ((r + 0.3) * per - t.fuel_l).ceil();
                    s += &if need > 0.0 { format!(". Al box servono {} litri", need as i32) } else { ". Basta fino alla fine".to_string() };
                }
            } else {
                s += ". Il consumo lo so dopo un paio di giri";
            }
            s
        }
        "distacchi" => {
            let a = t.gap_ahead.map(|g| format!("davanti a {}", say_gap(g)));
            let b = t.gap_behind.map(|g| format!("dietro a {}", say_gap(g)));
            match (a, b) {
                (Some(a), Some(b)) => format!("{}, {}", capitalize(&a), b),
                (Some(a), None) => capitalize(&a),
                (None, Some(b)) => capitalize(&b),
                _ => "Distacchi non disponibili".into(),
            }
        }
        "posizione" => {
            let mut s = if t.position > 0 { format!("Sei P{}", t.position) } else { "Posizione non disponibile".into() };
            if let Some(l) = t.laps_remain {
                s += &match l {
                    0 => ", ultimo giro".to_string(),
                    1 => ", manca un giro".to_string(),
                    n => format!(", mancano {n} giri"),
                };
            } else if let Some(sec) = t.time_remain {
                let m = (sec / 60.0).round() as i32;
                s += &format!(", mancano {m} minut{}", if m == 1 { "o" } else { "i" });
            }
            s
        }
        "tempi" => {
            if t.last_lap <= 0.0 && t.best_lap <= 0.0 {
                return "Nessun giro ancora".into();
            }
            let mut s = String::new();
            if t.last_lap > 0.0 {
                s += &format!("Ultimo {}", say_time(t.last_lap));
            }
            if t.best_lap > 0.0 {
                s += &format!("{}migliore {}", if s.is_empty() { "" } else { ", " }, say_time(t.best_lap));
                if t.last_lap > 0.0 {
                    s += &format!(", {}", say_delta(t.last_lap - t.best_lap));
                }
            }
            capitalize(&s)
        }
        // V2 · distacco dal compagno di squadra più vicino in classifica
        "compagno" => match (t.mate_gap, t.mate_pos) {
            (Some(g), p) if p > 0 => {
                let num = if t.mate_num.is_empty() { String::new() } else { format!(", il {},", t.mate_num) };
                if g > 0.0 {
                    format!("Il compagno{num} è P{p}, davanti a {}", say_gap(g))
                } else {
                    format!("Il compagno{num} è P{p}, dietro a {}", say_gap(-g))
                }
            }
            _ => "Nessun compagno in questa sessione".into(),
        },
        // E9 · passo di chi è davanti e dietro, e il tuo
        "passo" => {
            let mut parts = vec![];
            if let Some((p, _)) = t.ahead_pace {
                parts.push(format!("davanti il {} gira in {}", t.ahead_num, say_time(p)));
            }
            if let Some((p, _)) = t.behind_pace {
                parts.push(format!("dietro il {} in {}", t.behind_num, say_time(p)));
            }
            if parts.is_empty() {
                "Il passo degli altri lo so dopo qualche giro".into()
            } else {
                capitalize(&parts.join(", "))
            }
        }
        // F33 · soste fatte
        "soste" => match t.my_stops {
            Some(me) => {
                let mut s = format!("Hai fatto {me} sost{}", if me == 1 { "a" } else { "e" });
                if let Some(a) = t.ahead_stops {
                    s += &format!(", il {} davanti {a}", t.ahead_num);
                }
                if let Some(b) = t.behind_stops {
                    s += &format!(", il {} dietro {b}", t.behind_num);
                }
                s
            }
            None => "Le soste le conto in gara".into(),
        },
        // V2 · temperature
        "meteo" => match (t.track_temp, t.air_temp) {
            (Some(tr), Some(a)) => format!("Pista {} gradi, aria {}", tr.round() as i32, a.round() as i32),
            (Some(tr), None) => format!("Pista {} gradi", tr.round() as i32),
            _ => "Temperature non disponibili".into(),
        },
        // P13 · dove rientri se ti fermi adesso
        "box" => match &t.rejoin {
            Some(r) => {
                let mut s = format!("Se ti fermi ora rientri P{}", r.pos);
                if let Some((n, g)) = &r.ahead {
                    s += &format!(", dietro al {n} di {}", say_gap(*g));
                }
                if let Some((n, g)) = &r.behind {
                    s += &format!(", davanti al {n} di {}", say_gap(*g));
                }
                if !r.learned {
                    s += &format!(". Stima con {} secondi di sosta", r.loss.round() as i32);
                }
                s
            }
            None => "Il rientro dopo il box lo calcolo in gara".into(),
        },
        _ => String::new(),
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// 1,24 → «1 e 2», 0,8 → «8 decimi»
fn say_gap(g: f32) -> String {
    let tenths = (g.abs() * 10.0).round() as i32;
    if tenths < 10 {
        format!("{} decim{}", tenths.max(1), if tenths <= 1 { "o" } else { "i" })
    } else if tenths >= 100 {
        // I1: oltre i 10 secondi i decimi non servono («12 secondi», non «12 e 3»)
        format!("{} secondi", (tenths as f32 / 10.0).round() as i32)
    } else if tenths % 10 == 0 {
        format!("{} second{}", tenths / 10, if tenths == 10 { "o" } else { "i" })
    } else {
        format!("{} e {}", tenths / 10, tenths % 10)
    }
}

/// E4 · finestra della sosta (calcolo in strategia.rs)
fn strategia_window(lap: i32, remain: f32, fuel: f32, per: f32, tank: f32) -> Option<(i32, i32)> {
    crate::strategia::pit_window(lap, remain, fuel, per, tank)
}

// ——— F29 · ritmo da gestione ———

/// «Hai 8 decimi a giro di margine su chi ti segue»: quanto puoi rallentare e restare davanti fino alla fine
pub fn manage_text(t: &Tele, rate_behind: Option<f32>) -> Option<String> {
    let rem = t.laps_remain.filter(|r| *r >= 2)? as f32;
    let gap = t.gap_behind?;
    let margin = (gap - 1.0) / rem - rate_behind.unwrap_or(0.0).max(0.0);
    (margin >= 0.5).then(|| format!("Hai {} a giro di margine su chi ti segue: puoi gestire gomme e benzina", say_gap(margin)))
}

/// F31 · sosta prevista: corsia box (imparata o stimata) più il tempo per la benzina (circa 2,5 litri al secondo)
pub fn stop_text(t: &Tele) -> Option<String> {
    let r = t.rejoin.as_ref()?;
    let fuel = pit_fuel(t, 0.5).unwrap_or(0.0);
    let fuel_s = fuel / 2.5;
    let lane = if r.learned { (r.loss - fuel_s).max(15.0) } else { 20.0 };
    let total = (lane + fuel_s).round();
    Some(if fuel >= 1.0 {
        format!("Sosta prevista circa {} secondi: {} di corsia e {} per {} litri", total as i32, lane.round() as i32, fuel_s.round() as i32, fuel as i32)
    } else {
        format!("Sosta prevista circa {} secondi, senza benzina", total as i32)
    })
}

// ——— I5 (21/12/2026) · consiglio per la sosta: quando, quanti litri, gomme sì o no ———

/// Secondi per cambiare 4 gomme quando non si conosce l'auto (in iRacing benzina e gomme vanno insieme)
const TYRE_CHANGE_S: f32 = 15.0;

/// «Box tra 5 giri: metti 32 litri. Gomme: cambiale, …». None se la benzina basta o il consumo non si sa ancora.
pub fn pit_advice(t: &Tele, tyre: Option<(f32, usize)>, margin: f32) -> Option<String> {
    let per = t.fuel_per_lap.filter(|p| *p > 0.05)?;
    let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
        (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
        _ => None,
    })?;
    let laps_fuel = t.fuel_l / per;
    if laps_fuel >= remain + 0.3 {
        return None;
    }
    // ti fermi alla fine del giro N (l'ultimo che la benzina ti fa finire, tenendo mezzo giro di riserva)
    let n = ((laps_fuel - 0.5).floor() as i32).max(0);
    let when = match n {
        0 => "Box questo giro".to_string(),
        1 => "Box al prossimo giro".to_string(),
        _ => format!("Box tra {n} giri"),
    };
    // litri: quelli che servono per arrivare in fondo, ma non più di quanti ne entrano al momento della sosta
    let need = ((remain + margin) * per - t.fuel_l).max(0.0).ceil();
    let at_stop = (t.fuel_l - n as f32 * per).max(0.0);
    let room = t.tank_l.map(|tk| (tk - at_stop).max(0.0).floor());
    let fuel = match room {
        Some(r) if need > r => format!("metti il pieno, circa {} litri: servirà un'altra sosta", r as i32),
        _ => format!("metti {} litri", need as i32),
    };
    // gomme: il calo del passo dello stint contro il tempo in più per cambiarle
    let after = (remain - n as f32).max(0.0);
    let fuel_s = need.min(room.unwrap_or(need)) / 2.5;
    let extra = (TYRE_CHANGE_S - fuel_s).max(0.0);
    let tyres = match tyre {
        _ if after <= 3.0 => "Gomme: tienile, mancano pochi giri".to_string(),
        Some((d, _)) => {
            let gain = d * 0.7 * after;
            if gain > extra + 2.0 {
                let cost = if extra < 1.0 { "il tempo lo copre la benzina".to_string() } else { format!("ci metti circa {} secondi in più", extra.round() as i32) };
                format!("Gomme: cambiale, sei {} più lento e recuperi circa {} secondi; {cost}", say_gap(d.max(0.1)), gain.round() as i32)
            } else {
                format!("Gomme: tienile, il calo è piccolo ({})", say_gap(d.max(0.1)))
            }
        }
        None => "Gomme: decidi tu, non ho ancora abbastanza giri per vedere il calo".to_string(),
    };
    Some(format!("{when}: {fuel}. {tyres}"))
}

#[cfg(test)]
mod consiglio_sosta {
    use super::*;
    fn t(fuel: f32, remain: i32) -> Tele {
        Tele { fuel_l: fuel, fuel_per_lap: Some(2.5), laps_remain: Some(remain), tank_l: Some(45.0), ..Default::default() }
    }
    #[test]
    fn quando_e_quanto() {
        // 14 litri = 5,6 giri → box tra 5 giri; servono (20 + 1) × 2,5 − 14 = 38,5 → 39 litri, entrano 45 − 1,5 = 43
        let a = pit_advice(&t(14.0, 20), Some((0.8, 12)), 1.0).unwrap();
        assert!(a.starts_with("Box tra 5 giri: metti 39 litri. Gomme: cambiale"), "{a}");
        assert!(pit_advice(&t(60.0, 20), None, 1.0).is_none(), "la benzina basta");
        let b = pit_advice(&t(14.0, 20), Some((0.1, 12)), 1.0).unwrap();
        assert!(b.contains("Gomme: tienile, il calo è piccolo"), "{b}");
        let c = pit_advice(&t(2.0, 6), None, 1.0).unwrap();
        assert!(c.starts_with("Box questo giro: metti 16 litri. Gomme: decidi tu"), "{c}");
    }
    #[test]
    fn serbatoio_piccolo() {
        let a = pit_advice(&t(14.0, 40), None, 1.0).unwrap();
        assert!(a.contains("metti il pieno, circa 43 litri: servirà un'altra sosta"), "{a}");
    }
}

// ——— F32 · box automatico ———

/// Litri da mettere per arrivare in fondo con `margin` giri in più (None se il consumo non si conosce ancora)
pub fn pit_fuel(t: &Tele, margin: f32) -> Option<f32> {
    let per = t.fuel_per_lap.filter(|p| *p > 0.05)?;
    let remain = t.laps_remain.map(|r| r as f32).or_else(|| match (t.time_remain, t.best_lap > 0.0) {
        (Some(sec), true) => Some((sec as f32 / t.best_lap).ceil() + 1.0),
        _ => None,
    })?;
    let need = (remain + margin) * per - t.fuel_l;
    let room = t.tank_l.map(|tk| (tk - t.fuel_l).max(0.0)).unwrap_or(f32::MAX);
    Some(need.clamp(0.0, room).ceil())
}

// ——— F12 · previsione dell'arrivo ———

/// «Arrivo previsto P5; con 3 decimi a giro in meno arrivi P4»
/// Riassunto della gara a richiesta (idea 18, 3/12/2026): posizione e giri, distacchi, benzina, previsione, gomme
pub fn summary_text(t: &Tele, tyre: Option<(f32, usize)>) -> String {
    let mut parts: Vec<String> = vec![answer(t, "posizione")];
    if t.gap_ahead.is_some() || t.gap_behind.is_some() {
        parts.push(answer(t, "distacchi"));
    }
    if let Some(per) = t.fuel_per_lap.filter(|p| *p > 0.05) {
        parts.push(format!("Benzina per {} giri", ((t.fuel_l / per) * 10.0).floor() / 10.0).replace('.', " e "));
    }
    if let Some(f) = forecast_text(t) {
        parts.push(f);
    }
    if let Some((d, n)) = tyre {
        parts.push(if d >= 0.2 { format!("Gomme: {} decimi più lento dopo {n} giri", (d * 10.0).round() as i32) } else { "Gomme buone".to_string() });
    }
    parts.join(". ")
}

pub fn forecast_text(t: &Tele) -> Option<String> {
    let (pos, better) = t.forecast?;
    Some(if better < pos {
        format!("Arrivo previsto P{pos}; con 3 decimi a giro in meno arrivi P{better}")
    } else {
        format!("Arrivo previsto P{pos}")
    })
}

// ——— F17 · gomme ———

/// Media degli ultimi 3 giri dello stint meno la media dei 3 migliori dei primi 6 (da 6 giri in su)
fn tyre_drop(stint: &[f32]) -> Option<f32> {
    if stint.len() < 6 {
        return None;
    }
    let mut first: Vec<f32> = stint[..6].to_vec();
    first.sort_by(|a, b| a.total_cmp(b));
    let base = first[..3].iter().sum::<f32>() / 3.0;
    let last3 = stint[stint.len() - 3..].iter().sum::<f32>() / 3.0;
    Some(last3 - base)
}

// ——— P12 · andamento del passo ———

/// «Passo in calo»: media degli ultimi 3 giri buoni contro la media dei 3 migliori (almeno 6 giri)
fn msg_pace(laps: &[f32]) -> Option<String> {
    if laps.len() < 6 {
        return None;
    }
    let last3 = laps[laps.len() - 3..].iter().sum::<f32>() / 3.0;
    let mut sorted = laps.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let best3 = sorted[..3].iter().sum::<f32>() / 3.0;
    let diff = last3 - best3;
    (diff >= 0.4).then(|| format!("Passo in calo: ultimi 3 giri {} più lenti dei tuoi migliori", say_gap(diff)))
}

// ——— P13 · stratega ———

/// Quanto si accorcia il distacco a giro (positivo = si avvicinano), dagli ultimi giri (almeno 3 misure)
fn closing(h: &[f32]) -> Option<f32> {
    (h.len() >= 3).then(|| (h[0] - h[h.len() - 1]) / (h.len() - 1) as f32)
}

/// Auto dietro più veloce: quando arriva
fn msg_behind(gap: f32, rate: f32, laps_remain: Option<i32>) -> Option<String> {
    if rate < 0.25 || gap > 6.0 {
        return None;
    }
    let laps = ((gap - 0.3) / rate).ceil().max(1.0) as i32;
    if laps_remain.is_some_and(|r| laps > r) {
        return Some(format!("L'auto dietro recupera {} a giro, ma non ti prende prima della fine", say_gap(rate)));
    }
    Some(if laps <= 1 {
        format!("L'auto dietro recupera {} a giro: è già sotto, difendi", say_gap(rate))
    } else {
        format!("L'auto dietro recupera {} a giro: ti prende in {laps} giri", say_gap(rate))
    })
}

/// Auto davanti più lenta: quando la prendi
fn msg_ahead(gap: f32, rate: f32, laps_remain: Option<i32>) -> Option<String> {
    if rate < 0.2 || gap > 8.0 {
        return None;
    }
    let laps = ((gap - 0.5) / rate).ceil().max(1.0) as i32;
    if laps_remain.is_some_and(|r| laps > r) {
        return None; // non la prendi: meglio non distrarre
    }
    Some(if laps <= 1 {
        format!("Recuperi {} a giro su chi ti precede: ce l'hai, attacca", say_gap(rate))
    } else {
        format!("Recuperi {} a giro su chi ti precede: lo prendi in {laps} giri", say_gap(rate))
    })
}

// ——— I6 (21/12/2026) · incidenti, obiettivo su chi è davanti, debrief ———

/// «Contatto, più 4: sei a 8 su 17»
fn incident_jump_text(jump: i32, total: i32, limit: Option<i32>) -> Option<String> {
    let what = match jump {
        4 => "Contatto, più 4",
        // salti più grandi: programma aperto a gara iniziata, non si sa cosa è successo
        2 | 3 => "Più 2, perdita di controllo",
        _ => return None,
    };
    Some(match limit.filter(|l| *l > 0) {
        Some(l) => format!("{what}: sei a {total} su {l}"),
        None => format!("{what}: sei a {total} incidenti"),
    })
}

/// «Ce la faccio a prenderlo?»: con questo passo quando lo prendi, o che tempo serve
pub fn catch_text(gap: Option<f32>, rate: Option<f32>, laps_remain: Option<i32>, num: &str, their_pace: Option<f32>, my_pace: Option<f32>) -> String {
    let who = if num.is_empty() { "chi ti precede".to_string() } else { format!("il {num}") };
    let Some(g) = gap else {
        return "Davanti non c'è nessuno".into();
    };
    if g < 0.6 {
        return format!("Hai {who} a {}: sei già sotto, attacca", say_gap(g));
    }
    // giri per prenderlo: quelli che restano meno uno (serve il tempo per passare), al massimo 5
    let rem = laps_remain.filter(|r| *r > 0);
    if let (Some(r), Some(rt)) = (rem, rate.filter(|r| *r > 0.05)) {
        let laps = ((g - 0.5) / rt).ceil().max(1.0) as i32;
        if laps < r {
            return format!("Sì: recuperi {} a giro, prendi {who} in {laps} giri", say_gap(rt));
        }
    }
    let n = rem.map(|r| (r - 1).clamp(1, 5)).unwrap_or(5);
    let need = (g - 0.5) / n as f32;
    let target = match (their_pace.filter(|p| *p > 0.0), my_pace.filter(|p| *p > 0.0)) {
        (Some(p), _) => Some(p - need),
        (None, Some(m)) => Some(m - need - rate.unwrap_or(0.0)),
        _ => None,
    };
    let head = match rate {
        Some(r) if r > 0.05 && rem.is_some() => format!("Con questo passo non prendi {who} prima della fine. "),
        _ => String::new(),
    };
    match target {
        Some(tt) => format!("{head}Per prenderlo in {n} giri devi girare in {}, {} a giro più di lui", say_time(tt), say_gap(need)),
        None => format!("{head}Per prenderlo in {n} giri devi recuperare {} a giro", say_gap(need)),
    }
}

/// Debrief dopo la bandiera a scacchi
fn debrief_text(t: &Tele, laps: &[f32]) -> Option<String> {
    let mut parts: Vec<String> = vec![];
    parts.push(match t.incidents {
        0 => "zero incidenti, pulito".to_string(),
        1 => "un incidente".to_string(),
        n => format!("{n} incidenti"),
    });
    if let Some(n) = t.my_stops {
        parts.push(match n {
            0 => "nessuna sosta".to_string(),
            1 => "una sosta".to_string(),
            n => format!("{n} soste"),
        });
    }
    if let Some(p) = t.fuel_per_lap.filter(|p| *p > 0.05) {
        parts.push(format!("consumo medio {} litri a giro", format!("{p:.1}").replace('.', " e ")));
    }
    if laps.len() >= 5 {
        let mean = laps.iter().sum::<f32>() / laps.len() as f32;
        let sd = (laps.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / laps.len() as f32).sqrt();
        parts.push(format!("passo medio {}, costanza più o meno {}", say_time(mean), say_gap(sd.max(0.1))));
    }
    (parts.len() >= 2).then(|| format!("Debrief: {}", parts.join(", ")))
}

#[cfg(test)]
mod i6 {
    use super::*;
    #[test]
    fn incidenti() {
        assert_eq!(incident_jump_text(4, 8, Some(17)).unwrap(), "Contatto, più 4: sei a 8 su 17");
        assert_eq!(incident_jump_text(2, 3, None).unwrap(), "Più 2, perdita di controllo: sei a 3 incidenti");
        assert!(incident_jump_text(1, 1, None).is_none());
        assert!(incident_jump_text(9, 9, None).is_none());
    }
    #[test]
    fn prenderlo() {
        assert_eq!(catch_text(Some(2.0), Some(0.5), Some(10), "7", None, None), "Sì: recuperi 5 decimi a giro, prendi il 7 in 3 giri");
        let a = catch_text(Some(3.0), Some(0.1), Some(6), "7", Some(105.0), None);
        assert!(a.starts_with("Con questo passo non prendi il 7 prima della fine. Per prenderlo in 5 giri devi girare in 1 minuto 44 e 5"), "{a}");
        assert_eq!(catch_text(None, None, None, "", None, None), "Davanti non c'è nessuno");
    }
    #[test]
    fn debrief() {
        let t = Tele { incidents: 2, my_stops: Some(1), fuel_per_lap: Some(2.43), ..Default::default() };
        let d = debrief_text(&t, &[100.0, 100.2, 99.8, 100.1, 99.9]).unwrap();
        assert!(d.starts_with("Debrief: 2 incidenti, una sosta, consumo medio 2 e 4 litri a giro, passo medio 1 minuto 40"), "{d}");
    }
}

/// Tempo sul giro che basta per tenere dietro chi ti segue fino alla fine
fn needed_time(gap: f32, rate: f32, laps_remain: i32, last_lap: f32) -> f32 {
    let rem = laps_remain.max(1) as f32;
    let their = last_lap - rate; // passo di chi ti segue
    their + (gap - 0.3) / rem
}

/// Ultimi giri: che tempo basta per tenere dietro chi ti segue
fn msg_endgame(gap: f32, rate: f32, laps_remain: i32, last_lap: f32) -> String {
    let needed = needed_time(gap, rate, laps_remain, last_lap);
    if needed - last_lap >= 2.0 {
        "Hai margine su chi ti segue: porta a casa la posizione".into()
    } else {
        format!("Per tenere la posizione basta girare in {}", say_time(needed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn risposte() {
        let t = Tele { fuel_l: 22.4, fuel_per_lap: Some(2.6), laps_remain: Some(10), position: 6, gap_ahead: Some(1.24), gap_behind: Some(0.8), last_lap: 105.6, best_lap: 105.3, ..Default::default() };
        assert_eq!(answer(&t, "benzina"), "Benzina: 22 litri, 8 e 6 giri. Al box servono 5 litri");
        assert_eq!(answer(&t, "distacchi"), "Davanti a 1 e 2, dietro a 8 decimi");
        assert_eq!(answer(&t, "posizione"), "Sei P6, mancano 10 giri");
        assert_eq!(answer(&t, "tempi"), "Ultimo 1 minuto 45 e 6, migliore 1 minuto 45 e 3, più 3 decimi");
    }
    #[test]
    fn frasi() {
        assert_eq!(say_time(105.62), "1 minuto 45 e 6");
        assert_eq!(say_time(45.04), "45 e 0");
        assert_eq!(say_delta(0.34), "più 3 decimi");
        assert_eq!(say_delta(-1.26), "meno 1 e 3");
        assert_eq!(say_gap(0.8), "8 decimi");
        assert_eq!(say_gap(1.24), "1 e 2");
    }
    #[test]
    fn risposte_v2() {
        let t = Tele { mate_gap: Some(-2.4), mate_pos: 8, mate_num: "22".into(), track_temp: Some(31.4), air_temp: Some(22.2), rejoin: Some(Rejoin { pos: 9, ahead: Some(("33".into(), 2.0)), behind: Some(("4".into(), 1.5)), loss: 25.0, learned: false }), ..Default::default() };
        assert_eq!(answer(&t, "compagno"), "Il compagno, il 22, è P8, dietro a 2 e 4");
        assert_eq!(answer(&t, "meteo"), "Pista 31 gradi, aria 22");
        assert_eq!(answer(&t, "box"), "Se ti fermi ora rientri P9, dietro al 33 di 2 secondi, davanti al 4 di 1 e 5. Stima con 25 secondi di sosta");
    }
    #[test]
    fn risposte_stratega() {
        let t = Tele { ahead_num: "7".into(), behind_num: "12".into(), ahead_pace: Some((106.2, None)), behind_pace: Some((105.8, Some(0.2))), my_stops: Some(0), ahead_stops: Some(1), behind_stops: Some(0), ..Default::default() };
        assert_eq!(answer(&t, "passo"), "Davanti il 7 gira in 1 minuto 46 e 2, dietro il 12 in 1 minuto 45 e 8");
        assert_eq!(answer(&t, "soste"), "Hai fatto 0 soste, il 7 davanti 1, il 12 dietro 0");
    }
    #[test]
    fn margine_e_sosta() {
        let t = Tele { laps_remain: Some(5), gap_behind: Some(6.0), ..Default::default() };
        assert_eq!(manage_text(&t, Some(0.1)).unwrap(), "Hai 9 decimi a giro di margine su chi ti segue: puoi gestire gomme e benzina");
        assert!(manage_text(&t, Some(0.8)).is_none());
        let t = Tele { fuel_per_lap: Some(2.5), laps_remain: Some(10), fuel_l: 8.0, tank_l: Some(45.0), rejoin: Some(Rejoin { pos: 5, ahead: None, behind: None, loss: 25.0, learned: false }), ..Default::default() };
        assert_eq!(stop_text(&t).unwrap(), "Sosta prevista circa 28 secondi: 20 di corsia e 8 per 19 litri");
    }
    #[test]
    fn box_automatico() {
        // mancano 10 giri, 2,5 L a giro, 8 L nel serbatoio da 45: (10 + 1) × 2,5 − 8 = 19,5 → 20 L
        let t = Tele { fuel_per_lap: Some(2.5), laps_remain: Some(10), fuel_l: 8.0, tank_l: Some(45.0), ..Default::default() };
        assert_eq!(pit_fuel(&t, 1.0), Some(20.0));
        // non si va oltre il serbatoio
        let t = Tele { fuel_per_lap: Some(2.5), laps_remain: Some(30), fuel_l: 8.0, tank_l: Some(45.0), ..Default::default() };
        assert_eq!(pit_fuel(&t, 1.0), Some(37.0));
    }
    #[test]
    fn previsione_frase() {
        let t = Tele { forecast: Some((5, 4)), ..Default::default() };
        assert_eq!(forecast_text(&t).unwrap(), "Arrivo previsto P5; con 3 decimi a giro in meno arrivi P4");
        let t = Tele { forecast: Some((3, 3)), ..Default::default() };
        assert_eq!(forecast_text(&t).unwrap(), "Arrivo previsto P3");
    }
    #[test]
    fn gomme() {
        assert!(tyre_drop(&[100.0, 100.1, 100.2]).is_none());
        let d = tyre_drop(&[100.0, 100.1, 100.0, 100.2, 100.3, 100.4, 100.8, 100.9, 101.0]).unwrap();
        assert!((d - 0.867).abs() < 0.01, "{d}");
    }
    #[test]
    fn passo() {
        assert!(msg_pace(&[100.0, 100.1, 100.0, 100.2, 100.1, 100.0]).is_none());
        assert_eq!(msg_pace(&[100.0, 100.1, 100.0, 100.6, 100.7, 100.5]).unwrap(), "Passo in calo: ultimi 3 giri 6 decimi più lenti dei tuoi migliori");
    }
    #[test]
    fn stratega() {
        assert_eq!(closing(&[3.0, 2.5, 2.0]), Some(0.5));
        assert_eq!(msg_behind(2.0, 0.5, Some(10)).unwrap(), "L'auto dietro recupera 5 decimi a giro: ti prende in 4 giri");
        assert_eq!(msg_behind(2.0, 0.5, Some(2)).unwrap(), "L'auto dietro recupera 5 decimi a giro, ma non ti prende prima della fine");
        assert!(msg_behind(2.0, 0.1, None).is_none());
        assert_eq!(msg_ahead(1.5, 0.4, Some(8)).unwrap(), "Recuperi 4 decimi a giro su chi ti precede: lo prendi in 3 giri");
        assert!(msg_ahead(5.0, 0.3, Some(3)).is_none());
        assert_eq!(msg_endgame(1.5, 0.2, 3, 106.0), "Per tenere la posizione basta girare in 1 minuto 46 e 2");
        assert_eq!(msg_endgame(10.0, 0.0, 2, 106.0), "Hai margine su chi ti segue: porta a casa la posizione");
    }
}
