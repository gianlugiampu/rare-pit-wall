//! P9 · Comandi a voce (scelte di Gianluca del 24/11/2026): riconoscimento con **Vosk** (gratis, sul PC, senza internet)
//! e ascolto **solo mentre il pilota tiene premuto un tasto** (volante o tastiera, azione «parla» dei comandi rapidi).
//!
//! La prima volta il programma scarica il motore Vosk (GitHub alphacep, ~15 MB) e il modello italiano piccolo
//! (alphacephei.com, ~50 MB), controllando l'impronta sha256. Il motore (libvosk.dll) si carica solo quando serve.
//! Si riconosce un elenco di frasi fisse (grammatica): così basta il modello piccolo ed è preciso anche col rumore.
//! Crediti: Vosk e vosk-model-small-it-0.22 (Apache 2.0, Alpha Cephei).

use crate::voice::{download, VoiceStatus};
use std::ffi::{c_char, c_float, c_int, c_short, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, LazyLock, Mutex};

const LIB_URL: &str = "https://github.com/alphacep/vosk-api/releases/download/v0.3.45/vosk-win64-0.3.45.zip";
const LIB_SHA: &str = "f1dcc9cca460630f81ea8f71794f69c80bed6556d2a4e6237b5785e1d2dff34b";
const MODEL_URL: &str = "https://alphacephei.com/vosk/models/vosk-model-small-it-0.22.zip";
const MODEL_SHA: &str = "9ec65e75861d1c6c2e457cccd932705340dcdf233f5b239f00733b4de0bf3267";
const LIB_DIR: &str = "vosk-win64-0.3.45";
const MODEL_DIR: &str = "vosk-model-small-it-0.22";
const RATE: u32 = 16_000;

/// Frasi riconosciute e azione dei comandi rapidi a cui portano
pub const FRASI: &[(&str, &str)] = &[
    ("benzina", "benzina"),
    ("quanta benzina", "benzina"),
    ("quanta benzina ho", "benzina"),
    ("carburante", "benzina"),
    ("quanti giri di benzina", "benzina"),
    ("quando mi fermo", "consiglio_box"),
    ("distacchi", "distacchi"),
    ("distacco", "distacchi"),
    ("chi ho davanti", "davanti"),
    ("chi ho dietro", "dietro"),
    ("quanto distacco", "distacchi"),
    ("posizione", "posizione"),
    ("che posizione", "posizione"),
    ("in che posizione sono", "posizione"),
    ("quanti giri mancano", "posizione"),
    ("tempi", "tempi"),
    ("tempo", "tempi"),
    ("ultimo giro", "tempi"),
    ("giro migliore", "tempi"),
    ("come vado", "tempi"),
    ("cambia delta", "delta"),
    // un comando per ogni riferimento del delta (richiesta di Gianluca del 27/11/2026)
    ("delta migliore", "delta_best"),
    ("delta giro migliore", "delta_best"),
    ("delta mio migliore", "delta_best"),
    ("delta sessione", "delta_session"),
    ("delta migliore della sessione", "delta_session"),
    ("delta degli altri", "delta_session"),
    ("delta ultimo giro", "delta_last"),
    ("delta ultimo", "delta_last"),
    ("delta compagno", "delta_mate"),
    ("delta sul compagno", "delta_mate"),
    ("delta di sempre", "delta_alltime"),
    ("delta migliore di sempre", "delta_alltime"),
    ("delta record", "delta_alltime"),
    // V2
    ("compagno", "compagno"),
    ("distacco dal compagno", "compagno"),
    ("dove è il compagno", "compagno"),
    ("temperatura", "meteo"),
    ("temperatura pista", "meteo"),
    ("meteo", "meteo"),
    ("ripeti", "ripeti"),
    ("dove rientro", "box"),
    ("se mi fermo", "box"),
    ("quanto metto al box", "benzina"),
    // V3
    ("segna momento", "segna"),
    ("segna questo momento", "segna"),
    ("chiama il box", "chiama"),
    ("avvisa il box", "chiama"),
    ("dove perdo tempo", "coach"),
    ("consiglio", "coach"),
    ("silenzio", "silenzio"),
    ("parla di meno", "silenzio"),
    ("parla di più", "voce"),
    // Stratega avanzato
    ("passo degli avversari", "passo"),
    ("come vanno gli altri", "passo"),
    ("soste", "soste"),
    ("quante soste", "soste"),
    // 29 (22/12/2026): i due piani di sosta («piano A» e «piano B» restano attacco e risparmio)
    ("strategia", "strategia"),
    ("che strategia facciamo", "strategia"),
    ("qual è la strategia", "strategia"),
    ("piano uno", "piano_uno"),
    ("facciamo una sosta", "piano_uno"),
    ("piano due", "piano_due"),
    ("facciamo due soste", "piano_due"),
    ("cambia piano", "cambia_piano"),
    ("cambiamo piano", "cambia_piano"),
    ("cambia strategia", "cambia_piano"),
    // Coach e passo
    ("gomme", "gomme"),
    ("come sono le gomme", "gomme"),
    ("usura gomme", "gomme"),
    ("risparmio", "risparmio"),
    ("come risparmio benzina", "risparmio"),
    ("quanto devo risparmiare", "risparmio"),
    // Idee difficili
    ("come finisco", "previsione"),
    ("previsione", "previsione"),
    ("dove arrivo", "previsione"),
    ("quanto posso rallentare", "margine"),
    ("margine", "margine"),
    ("quanto perdo al box", "sosta"),
    ("quanto dura la sosta", "sosta"),
    // idea 18 (3/12/2026): riassunto della gara
    ("riassunto", "riassunto"),
    ("dammi un riassunto", "riassunto"),
    ("fammi il punto", "riassunto"),
    ("situazione", "riassunto"),
    ("come sta andando la gara", "riassunto"),
    // più frasi per ogni comando (richiesta di Gianluca del 2/12/2026): ogni pilota usa quella che preferisce
    ("benzina rimasta", "benzina"),
    ("quanta benzina rimane", "benzina"),
    ("quanto carburante", "benzina"),
    ("livello benzina", "benzina"),
    ("mi basta la benzina", "benzina"),
    ("arrivo in fondo con la benzina", "benzina"),
    ("quanta benzina devo mettere", "benzina"),
    ("distacco davanti", "davanti"),
    ("distacco dietro", "dietro"),
    ("quanto ho davanti", "davanti"),
    ("quanto ho dietro", "dietro"),
    ("chi è davanti", "davanti"),
    ("chi è dietro", "dietro"),
    ("quanto sono lontano", "distacchi"),
    ("dove sono", "posizione"),
    ("classifica", "posizione"),
    ("quanto manca", "posizione"),
    ("giri rimasti", "posizione"),
    ("quanti giri restano", "posizione"),
    ("a che giro sono", "posizione"),
    ("il mio tempo", "tempi"),
    ("tempo sul giro", "tempi"),
    ("ultimo tempo", "tempi"),
    ("miglior giro", "tempi"),
    ("come sto andando", "tempi"),
    ("tempi sul giro", "tempi"),
    ("cambia riferimento", "delta"),
    ("altro delta", "delta"),
    ("dove sta il compagno", "compagno"),
    ("il mio compagno", "compagno"),
    ("compagno di squadra", "compagno"),
    ("come va il compagno", "compagno"),
    ("pioggia", "meteo"),
    ("piove", "meteo"),
    ("temperatura aria", "meteo"),
    ("come è la pista", "meteo"),
    ("pista bagnata", "meteo"),
    ("ripeti per favore", "ripeti"),
    ("cosa hai detto", "ripeti"),
    ("non ho capito", "ripeti"),
    ("di nuovo", "ripeti"),
    ("dove esco dal box", "box"),
    ("se mi fermo adesso", "box"),
    ("rientro dal box", "box"),
    ("dove esco", "box"),
    ("segna questo", "segna"),
    ("salva momento", "segna"),
    ("salva questo momento", "segna"),
    ("chiama i box", "chiama"),
    ("parlo con il box", "chiama"),
    ("chiama la squadra", "chiama"),
    ("dove posso migliorare", "coach"),
    ("dammi un consiglio", "coach"),
    ("suggerimento", "coach"),
    ("dove sono lento", "coach"),
    ("stai zitta", "silenzio"),
    ("zitta", "silenzio"),
    ("basta", "silenzio"),
    ("meno parole", "silenzio"),
    ("torna a parlare", "voce"),
    ("puoi parlare", "voce"),
    ("parla pure", "voce"),
    ("che passo hanno", "passo"),
    ("passo avversari", "passo"),
    ("quanto vanno gli altri", "passo"),
    ("chi si è fermato", "soste"),
    ("soste degli avversari", "soste"),
    ("quante soste hanno fatto", "soste"),
    ("stato gomme", "gomme"),
    ("consumo gomme", "gomme"),
    ("come vanno le gomme", "gomme"),
    ("risparmio benzina", "risparmio"),
    ("devo risparmiare", "risparmio"),
    ("quanta benzina devo risparmiare", "risparmio"),
    ("come arrivo", "previsione"),
    ("dove finisco", "previsione"),
    ("in che posizione arrivo", "previsione"),
    ("quanto margine ho", "margine"),
    ("posso rallentare", "margine"),
    ("posso gestire", "margine"),
    ("quanto tempo perdo al box", "sosta"),
    ("durata sosta", "sosta"),
    ("quanto dura il box", "sosta"),
    // I4 (21/12/2026): dialogo. Chi è davanti e dietro, domande di seguito, comandi che cambiano il piano
    ("quello davanti", "davanti"),
    ("e quello davanti", "davanti"),
    ("e davanti", "davanti"),
    ("pilota davanti", "davanti"),
    ("quello dietro", "dietro"),
    ("e quello dietro", "dietro"),
    ("e dietro", "dietro"),
    ("pilota dietro", "dietro"),
    ("e poi", "seguito"),
    ("dimmi di più", "seguito"),
    ("e quindi", "seguito"),
    ("cos'altro", "seguito"),
    ("box questo giro", "box_giro"),
    ("mi fermo questo giro", "box_giro"),
    ("rientro questo giro", "box_giro"),
    ("entro ai box", "box_giro"),
    ("resto fuori", "box_annulla"),
    ("annulla box", "box_annulla"),
    ("non mi fermo", "box_annulla"),
    ("piano risparmio", "piano_risparmio"),
    ("modalità risparmio", "piano_risparmio"),
    ("passa al risparmio", "piano_risparmio"),
    ("piano attacco", "piano_attacco"),
    ("modalità attacco", "piano_attacco"),
    ("torna a spingere", "piano_attacco"),
    // I5 (21/12/2026): consiglio per la sosta
    ("consiglio box", "consiglio_box"),
    ("cosa faccio al box", "consiglio_box"),
    ("quanti litri metto", "consiglio_box"),
    ("quanta benzina metto", "consiglio_box"),
    ("cambio le gomme", "consiglio_box"),
    ("devo cambiare le gomme", "consiglio_box"),
    ("piano sosta", "consiglio_box"),
    // I6 (21/12/2026)
    ("incidenti", "incidenti"),
    ("quanti incidenti ho", "incidenti"),
    ("limite incidenti", "incidenti"),
    ("ce la faccio a prenderlo", "prendere"),
    ("lo prendo", "prendere"),
    ("riesco a prenderlo", "prendere"),
    ("quanto devo girare", "prendere"),
    // I7 (21/12/2026)
    ("settori", "settori"),
    ("dove è più veloce", "settori"),
    ("dove posso attaccarlo", "settori"),
    ("dove lo attacco", "settori"),
    ("confronto settori", "settori"),
    // I9 (21/12/2026): danni e impostazioni a voce
    ("danni", "danni"),
    ("quanti danni ho", "danni"),
    ("come è la macchina", "danni"),
    ("riparazione", "danni"),
    // I10 e I11 (22/12/2026): primo, doppiati e cambio pilota
    ("quanto è il primo", "primo"),
    ("distacco dal primo", "primo"),
    ("chi è il primo", "primo"),
    ("mi doppia", "primo"),
    ("doppiati", "doppiati"),
    ("chi devo doppiare", "doppiati"),
    ("cambio pilota", "cambio"),
    ("quando tocca a me", "cambio"),
    ("chi guida", "cambio"),
    ("chi sale dopo", "cambio"),
    // I12 (22/12/2026): box dei compagni
    ("box dei compagni", "box_compagni"),
    ("box del compagno", "box_compagni"),
    ("soste dei compagni", "box_compagni"),
    ("quando si ferma il compagno", "box_compagni"),
    ("il compagno si è fermato", "box_compagni"),
    ("non dirmi i tempi", "set_no_tempi"),
    ("basta tempi", "set_no_tempi"),
    ("dimmi i tempi", "set_si_tempi"),
    ("non dirmi i distacchi", "set_no_distacchi"),
    ("dimmi i distacchi", "set_si_distacchi"),
    ("dimmi solo le cose importanti", "set_poche"),
    ("solo cose importanti", "set_poche"),
    ("parla normale", "set_normali"),
    ("parla di più in gara", "set_tante"),
    ("dimmi più cose", "set_tante"),
    ("radio più forte", "set_volume_su"),
    ("alza il volume", "set_volume_su"),
    ("radio più piano", "set_volume_giu"),
    ("abbassa il volume", "set_volume_giu"),
    ("parla corto", "set_secco"),
    ("parla con calma", "set_calmo"),
    ("parlami anche in curva", "set_sempre"),
    ("parlami sui rettilinei", "set_rettilinei"),
    // S1 (29/12/2026): diario dell'assetto (i commenti veri li legge assetto::parse)
    ("cancella l'ultimo commento", "ass_cancella"),
    ("cancella il commento", "ass_cancella"),
    // S3 (30/12/2026): consiglio di assetto
    ("cosa cambio", "ass_consiglio"),
    ("cosa posso cambiare", "ass_consiglio"),
    ("cosa cambio sulla macchina", "ass_consiglio"),
    ("perché", "ass_perche"),
    ("perché questa modifica", "ass_perche"),
    ("meglio", "ass_meglio"),
    ("va meglio", "ass_meglio"),
    ("uguale", "ass_uguale"),
    ("è uguale", "ass_uguale"),
    ("peggio", "ass_peggio"),
    ("va peggio", "ass_peggio"),
    ("com'è andata", "ass_confronto"),
    ("com'è andata la modifica", "ass_confronto"),
    ("la tengo", "ass_tengo"),
    ("tengo la modifica", "ass_tengo"),
    ("torno a prima", "ass_torno"),
    ("torno al setup di prima", "ass_torno"),
];

/// 32 (22/12/2026) · comandi detti liberamente: parole chiave cercate nella lettura libera, quando la frase non è una di
/// quelle in elenco. Vince la prima regola che va bene, quindi prima le più precise. Ogni pezzo deve esserci («a|b» = uno
/// dei due); si confronta l'inizio della parola, con il punto la parola intera; «!» davanti = non deve esserci.
const CHIAVI: &[(&str, &[&str])] = &[
    ("ass_cancella", &["cancell|elimin|togli", "comment"]),
    ("silenzio", &["zitt|silenzio"]),
    ("silenzio", &["basta|smetti|non.", "parlare|parlarmi"]),
    ("ripeti", &["ripet"]),
    ("ripeti", &["non.", "sentito|capito"]),
    ("set_volume_su", &["alza|aumenta", "volume|voce|radio"]),
    ("set_volume_giu", &["abbassa|diminui", "volume|voce|radio"]),
    ("chiama", &["chiama|avvisa", "box|squadra|muretto"]),
    ("segna", &["segna|salva", "moment|questo"]),
    ("delta_mate", &["delta", "compagn"]),
    ("delta_alltime", &["delta", "sempre|record"]),
    ("delta_session", &["delta", "session|altri"]),
    ("delta_last", &["delta", "ultim"]),
    ("delta_best", &["delta", "miglior"]),
    ("delta", &["delta"]),
    ("cambio", &["cambio|cambiamo", "pilota"]),
    ("cambio", &["tocca", "me."]),
    ("box_compagni", &["compagn", "ferm|sost|box"]),
    // comandi che cambiano il piano: mai da una domanda
    ("box_annulla", &["resto|restiamo|rimango", "fuori", "!se.|quanto|conviene|posso"]),
    ("box_annulla", &["annulla", "box|sosta"]),
    ("box_annulla", &["non.", "mi.", "fermo|entro.|rientro", "!se.|quando|perché"]),
    ("box_giro", &["entro.|rientro|fermo", "questo|adesso|subito", "giro|box", "!se.|non.|quando|quanto|quanti|dove|devo|conviene|posso"]),
    ("piano_risparmio", &["pass|modalità|piano|attiva", "risparmi"]),
    ("piano_attacco", &["pass|modalità|piano|torn", "attacc|sping"]),
    ("piano_uno", &["piano", "uno.", "!se.|quanto|conviene"]),
    ("piano_due", &["piano", "due.", "!se.|quanto|conviene"]),
    ("cambia_piano", &["camb|pass", "piano|strategi", "!se.|quanto|conviene|quando|devo"]),
    ("strategia", &["strategi"]),
    // sosta
    ("sosta", &["quanto|quanti|secondi", "perd|dura|tempo", "sosta|box|ferm"]),
    ("box", &["dove|posizione", "esco|uscir|usciamo|rientr"]),
    ("box", &["se.", "ferm"]),
    ("box", &["mi.|ci.", "ritrov"]),
    ("benzina", &["serbatoio"]),
    ("consiglio_box", &["litri"]),
    ("consiglio_box", &["camb|mett|sosta", "gomm|benz"]),
    ("consiglio_box", &["quant|quale", "fermo|fermiamo|sosta"]),
    ("consiglio_box", &["finestra"]),
    ("consiglio_box", &["quando|devo|dobbiamo|conviene", "ferm|box|entrare|rientrare"]),
    // compagno e avversari
    ("compagno", &["compagn"]),
    ("primo", &["doppia", "mi.|primo"]),
    ("doppiati", &["doppia"]),
    ("dietro", &["dietro|insegu|segue|spalle"]),
    ("dietro", &["mi.", "prend|raggiung"]),
    ("prendere", &["prend", "riesc|facci|posso|quando|lo.|possiamo"]),
    ("davanti", &["davanti"]),
    ("davanti", &["avanti", "prossimo"]),
    ("prendere", &["riprend|raggiung"]),
    ("settori", &["settor"]),
    ("settori", &["dove", "attacc|sorpass|supera"]),
    ("primo", &["primo|leader", "!giro"]),
    ("primo", &["testa.", "gara|corsa"]),
    ("passo", &["passo|vanno", "altri|avversari"]),
    ("soste", &["soste"]),
    ("soste", &["fermat", "altri|avversari|chi."]),
    // auto
    ("danni", &["dann|botta|ripara|rott"]),
    ("incidenti", &["incident"]),
    ("risparmio", &["risparmi"]),
    ("gomme", &["gomm"]),
    ("benzina", &["benz|carburant|serbatoio"]),
    // gara
    ("posizione", &["posizion", "sono.|siamo."]),
    ("previsione", &["dove|come|posizione", "arriv|finir|finisc|finiam"]),
    ("previsione", &["prevision"]),
    ("posizione", &["zona", "punti"]),
    ("margine", &["margin|rallent|gestir"]),
    ("coach", &["perd|recuper|guadagn", "tempo|dove"]),
    ("coach", &["consigli|migliorar|suggeri"]),
    ("coach", &["dove|curva", "lento|perd|sbagli"]),
    ("coach", &["andare|vado|essere", "forte|veloce"]),
    ("distacchi", &["distacc"]),
    ("posizione", &["posizion|classific"]),
    ("posizione", &["giri|quanto", "manc|rest|riman"]),
    ("meteo", &["piov|piogg|temperatur|meteo|bagnat|asfalt|cald|fredd"]),
    ("riassunto", &["riassun|situazion"]),
    ("riassunto", &["fa|fare|facciamo", "punto."]),
    ("riassunto", &["come", "gara."]),
    ("tempi", &["temp", "fatt|gir|ultim|mio."]),
    ("tempi", &["ultimo|andato|miglior|veloce", "giro"]),
    ("tempi", &["girando|giriamo"]),
    ("tempi", &["come", "vado|andando"]),
];

/// 32 · frase libera → azione, dalle parole chiave
fn keywords(text: &str) -> Option<String> {
    // l'apostrofo separa: «com'è» → «com è», «dov'è» → «dov è»
    let t = normalize(text).replace('\'', " ");
    let words: Vec<&str> = t.split_whitespace().collect();
    let any = |alts: &str| alts.split('|').any(|a| match a.strip_suffix('.') {
        Some(w) => words.contains(&w),
        None => words.iter().any(|w| w.starts_with(a)),
    });
    CHIAVI.iter().find(|(_, need)| need.iter().all(|n| n.strip_prefix('!').map_or_else(|| any(n), |no| !any(no)))).map(|(a, _)| a.to_string())
}

/// Stato mostrato nella scheda Voce
#[derive(serde::Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListenState {
    /// installazione di Vosk: "assente" | "scarico" | "pronta" | "errore"
    pub install: VoiceStatus,
    /// sta ascoltando adesso (tasto premuto)
    pub listening: bool,
    /// ultima frase sentita e cosa ha fatto
    pub last: String,
    /// microfoni disponibili e quello scelto (vuoto = quello di Windows)
    pub mics: Vec<String>,
    pub mic: String,
}

static STATUS: LazyLock<Arc<Mutex<VoiceStatus>>> = LazyLock::new(|| Arc::new(Mutex::new(VoiceStatus { state: "assente".into(), percent: 0, message: String::new() })));
static LAST: Mutex<String> = Mutex::new(String::new());
static MIC: Mutex<String> = Mutex::new(String::new());
static LISTENING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static WORKER: LazyLock<Mutex<Option<Sender<Cmd>>>> = LazyLock::new(|| Mutex::new(None));

enum Cmd {
    Start,
    Stop,
    /// frasi del pilota: quali parole il riconoscimento non conosce
    Check(String, Sender<Result<Vec<String>, String>>),
}

// ——— Frasi scritte dal pilota (4/12/2026, richiesta di Gianluca) ———
/// (frase, azione): si aggiungono a quelle di FRASI, salvate in frasi.json
static CUSTOM: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// le frasi sono cambiate: il riconoscimento si ricarica con l'elenco nuovo
static RELOAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn custom() -> Vec<(String, String)> {
    CUSTOM.lock().unwrap().clone()
}
pub fn set_custom(v: Vec<(String, String)>) {
    *CUSTOM.lock().unwrap() = v;
    RELOAD.store(true, std::sync::atomic::Ordering::Relaxed);
}
/// minuscole, senza punteggiatura, spazi singoli («Quanta benzina, ho?» → «quanta benzina ho»)
pub fn normalize(s: &str) -> String {
    let t: String = s.to_lowercase().chars().map(|c| if c.is_alphabetic() || c == '\'' { c } else { ' ' }).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Parole della frase che il riconoscimento non conosce (vuoto = tutte note). Errore se i comandi a voce non sono scaricati.
pub fn unknown_words(phrase: &str) -> Result<Vec<String>, String> {
    let (tx, rx) = channel();
    worker().ok_or("ascolto non disponibile")?.send(Cmd::Check(phrase.to_string(), tx)).map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(60)).map_err(|_| "controllo delle parole non riuscito".to_string())?
}

fn lib_path(dir: &Path) -> PathBuf {
    dir.join(LIB_DIR).join("libvosk.dll")
}
fn model_path(dir: &Path) -> PathBuf {
    dir.join(MODEL_DIR)
}
pub fn installed(dir: &Path) -> bool {
    lib_path(dir).exists() && model_path(dir).join("am").join("final.mdl").exists()
}

/// Cartella dei dati (la stessa della voce Serena) e microfono scelto; da chiamare all'avvio
pub fn init(dir: PathBuf, mic: String) {
    if installed(&dir) {
        *STATUS.lock().unwrap() = VoiceStatus { state: "pronta".into(), percent: 100, message: "Comandi a voce pronti".into() };
    }
    *DIR.lock().unwrap() = Some(dir);
    *MIC.lock().unwrap() = mic;
}

pub fn set_mic(mic: String) {
    *MIC.lock().unwrap() = mic;
}

pub fn state() -> ListenState {
    ListenState {
        install: STATUS.lock().unwrap().clone(),
        listening: LISTENING.load(std::sync::atomic::Ordering::Relaxed),
        last: LAST.lock().unwrap().clone(),
        mics: mics(),
        mic: MIC.lock().unwrap().clone(),
    }
}

/// Scarica Vosk e il modello italiano (una volta sola)
pub async fn install() -> Result<(), String> {
    let Some(dir) = DIR.lock().unwrap().clone() else { return Err("cartella dati non trovata".into()) };
    if STATUS.lock().unwrap().state == "scarico" {
        return Ok(());
    }
    let status = STATUS.clone();
    let res = async {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        *status.lock().unwrap() = VoiceStatus { state: "scarico".into(), percent: 0, message: "Scarico i comandi a voce (circa 65 MB, una volta sola)…".into() };
        for (url, sha, from, span, check) in [(LIB_URL, LIB_SHA, 0u8, 25u8, lib_path(&dir)), (MODEL_URL, MODEL_SHA, 25, 75, model_path(&dir).join("am").join("final.mdl"))] {
            if check.exists() {
                continue;
            }
            let zip_path = dir.join("vosk-download.zip");
            download(url, sha, &zip_path, &status, from, span).await?;
            let file = std::fs::File::open(&zip_path).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
            archive.extract(&dir).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&zip_path);
        }
        Ok::<(), String>(())
    }
    .await;
    *status.lock().unwrap() = match &res {
        Ok(()) => VoiceStatus { state: "pronta".into(), percent: 100, message: "Comandi a voce pronti".into() },
        Err(e) => VoiceStatus { state: "errore".into(), percent: 0, message: format!("Comandi a voce non scaricati: {e}") },
    };
    res
}

/// Tasto «parla» premuto: si comincia ad ascoltare
pub fn start() {
    if STATUS.lock().unwrap().state != "pronta" {
        crate::say_text("Per i comandi a voce scarica prima il riconoscimento nella scheda Voce");
        return;
    }
    if let Some(tx) = worker() {
        let _ = tx.send(Cmd::Start);
    }
}

/// Tasto «parla» lasciato: si riconosce quello che è stato detto
pub fn stop() {
    if let Some(tx) = WORKER.lock().unwrap().as_ref() {
        let _ = tx.send(Cmd::Stop);
    }
}

/// Frase riconosciuta → azione
pub fn action_of(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    FRASI.iter().find(|(f, _)| *f == t).map(|(_, a)| a.to_string()).or_else(|| CUSTOM.lock().unwrap().iter().find(|(f, _)| f == t).map(|(_, a)| a.clone()))
}

// ——— Microfono (cpal, WASAPI) ———

/// Microfoni collegati (riletti al massimo ogni 10 secondi: la finestra chiede lo stato ogni secondo)
fn mics() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    static CACHE: Mutex<Option<(std::time::Instant, Vec<String>)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((t, v)) = c.as_ref() {
        if t.elapsed() < std::time::Duration::from_secs(10) {
            return v.clone();
        }
    }
    let v: Vec<String> = cpal::default_host().input_devices().map(|d| d.filter_map(|x| x.name().ok()).collect()).unwrap_or_default();
    *c = Some((std::time::Instant::now(), v.clone()));
    v
}

fn worker() -> Option<Sender<Cmd>> {
    let mut w = WORKER.lock().unwrap();
    if w.is_none() {
        let (tx, rx) = channel::<Cmd>();
        std::thread::spawn(move || {
            let mut engine: Option<Engine> = None;
            let mut rec: Option<(cpal::Stream, Arc<Mutex<Vec<f32>>>, u32)> = None;
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    Cmd::Start => {
                        if rec.is_some() {
                            continue;
                        }
                        match open_mic(&MIC.lock().unwrap().clone()) {
                            Ok(r) => {
                                rec = Some(r);
                                LISTENING.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                            Err(e) => {
                                *LAST.lock().unwrap() = format!("Microfono non disponibile: {e}");
                                crate::say_text("Microfono non disponibile");
                            }
                        }
                    }
                    Cmd::Check(phrase, reply) => {
                        if engine.is_none() || RELOAD.swap(false, std::sync::atomic::Ordering::Relaxed) {
                            engine = None;
                            let dir = DIR.lock().unwrap().clone().unwrap_or_default();
                            if !installed(&dir) {
                                let _ = reply.send(Err("Prima scarica i comandi a voce (qui sopra).".into()));
                                continue;
                            }
                            match Engine::load(&dir) {
                                Ok(e) => engine = Some(e),
                                Err(e) => {
                                    let _ = reply.send(Err(format!("Riconoscimento non partito: {e}")));
                                    continue;
                                }
                            }
                        }
                        let e = engine.as_ref().unwrap();
                        let _ = reply.send(Ok(phrase.split_whitespace().filter(|w| !e.knows(w)).map(|w| w.to_string()).collect()));
                    }
                    Cmd::Stop => {
                        let Some((stream, buf, rate)) = rec.take() else { continue };
                        if RELOAD.swap(false, std::sync::atomic::Ordering::Relaxed) {
                            engine = None; // frasi del pilota cambiate: si ricarica l'elenco
                        }
                        drop(stream);
                        LISTENING.store(false, std::sync::atomic::Ordering::Relaxed);
                        let audio = resample(&buf.lock().unwrap(), rate);
                        if audio.len() < (RATE as usize) / 4 {
                            continue; // meno di un quarto di secondo: tasto premuto per sbaglio
                        }
                        if engine.is_none() {
                            let dir = DIR.lock().unwrap().clone().unwrap_or_default();
                            match Engine::load(&dir) {
                                Ok(e) => engine = Some(e),
                                Err(e) => {
                                    *LAST.lock().unwrap() = format!("Riconoscimento non partito: {e}");
                                    continue;
                                }
                            }
                        }
                        let (text, action) = engine.as_ref().map(|e| e.understand(&audio)).unwrap_or_default();
                        match action {
                            Some(a) => {
                                *LAST.lock().unwrap() = format!("«{text}» → {}", if a.starts_with("nota:") { "commento sull'assetto" } else { &a });
                                if let Some(app) = crate::APP.get() {
                                    crate::controls::run(app, &a);
                                }
                            }
                            None => {
                                // idea 45: cosa ha detto davvero, per aggiungere la frase ai comandi
                                let heard = text;
                                *LAST.lock().unwrap() = if heard.is_empty() { "Non ho sentito niente".into() } else { format!("«{heard}»: non ho capito") };
                                if !heard.is_empty() {
                                    if let Some(app) = crate::APP.get() {
                                        crate::log_unheard(app, &heard);
                                    }
                                }
                                crate::say_text("Non ho capito");
                            }
                        }
                    }
                }
            }
        });
        *w = Some(tx);
    }
    w.clone()
}

/// Apre il microfono (scelto o quello di Windows) e raccoglie l'audio in mono
fn open_mic(name: &str) -> Result<(cpal::Stream, Arc<Mutex<Vec<f32>>>, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let dev = if name.is_empty() {
        host.default_input_device()
    } else {
        host.input_devices().ok().and_then(|mut d| d.find(|x| x.name().ok().as_deref() == Some(name))).or_else(|| host.default_input_device())
    }
    .ok_or("nessun microfono")?;
    let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
    let rate = cfg.sample_rate().0;
    let ch = cfg.channels() as usize;
    let buf = Arc::new(Mutex::new(Vec::<f32>::with_capacity(rate as usize * 6)));
    let b = buf.clone();
    let err = |e| eprintln!("microfono: {e}");
    let stream = match cfg.sample_format() {
        cpal::SampleFormat::F32 => dev.build_input_stream(&cfg.into(), move |d: &[f32], _: &_| push(&b, d.iter().copied(), ch), err, None),
        cpal::SampleFormat::I16 => dev.build_input_stream(&cfg.into(), move |d: &[i16], _: &_| push(&b, d.iter().map(|x| *x as f32 / 32768.0), ch), err, None),
        cpal::SampleFormat::U16 => dev.build_input_stream(&cfg.into(), move |d: &[u16], _: &_| push(&b, d.iter().map(|x| (*x as f32 - 32768.0) / 32768.0), ch), err, None),
        f => return Err(format!("formato audio non gestito ({f:?})")),
    }
    .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok((stream, buf, rate))
}

fn push(buf: &Arc<Mutex<Vec<f32>>>, data: impl Iterator<Item = f32>, ch: usize) {
    let mut b = buf.lock().unwrap();
    if b.len() > 16_000 * 3 * 15 {
        return; // al massimo ~15 secondi
    }
    let v: Vec<f32> = data.collect();
    for frame in v.chunks(ch.max(1)) {
        b.push(frame.iter().sum::<f32>() / frame.len() as f32);
    }
}

/// Porta l'audio a 16 kHz, 16 bit (quello che vuole il modello)
pub fn resample(x: &[f32], rate: u32) -> Vec<i16> {
    if x.is_empty() {
        return vec![];
    }
    let n = (x.len() as u64 * RATE as u64 / rate as u64) as usize;
    let step = rate as f64 / RATE as f64;
    (0..n)
        .map(|i| {
            let p = i as f64 * step;
            let j = p as usize;
            let f = (p - j as f64) as f32;
            let a = x[j.min(x.len() - 1)];
            let b = x[(j + 1).min(x.len() - 1)];
            ((a + (b - a) * f).clamp(-1.0, 1.0) * 32767.0) as i16
        })
        .collect()
}

// ——— Motore Vosk (libvosk.dll caricata solo quando serve) ———

type ModelNew = unsafe extern "C" fn(*const c_char) -> *mut c_void;
type RecNewGrm = unsafe extern "C" fn(*mut c_void, c_float, *const c_char) -> *mut c_void;
type RecNew = unsafe extern "C" fn(*mut c_void, c_float) -> *mut c_void;
type Accept = unsafe extern "C" fn(*mut c_void, *const c_short, c_int) -> c_int;
type Final = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type RecFree = unsafe extern "C" fn(*mut c_void);
type LogLevel = unsafe extern "C" fn(c_int);
type FindWord = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;

pub struct Engine {
    _lib: libloading::Library,
    model: *mut c_void,
    rec_new: RecNewGrm,
    rec_free_text: RecNew,
    accept: Accept,
    fin: Final,
    free: RecFree,
    find: FindWord,
    grammar: CString,
    /// S1: parole dei commenti sull'assetto
    notes: CString,
}
// il modello si usa da un solo thread alla volta (quello dell'ascolto)
unsafe impl Send for Engine {}

impl Engine {
    pub fn load(dir: &Path) -> Result<Engine, String> {
        #[cfg(windows)]
        let lib: libloading::Library = unsafe {
            // le altre DLL (libstdc++, libgcc…) sono nella stessa cartella
            libloading::os::windows::Library::load_with_flags(lib_path(dir), libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH).map_err(|e| e.to_string())?.into()
        };
        #[cfg(not(windows))]
        let lib: libloading::Library = unsafe { libloading::Library::new(lib_path(dir)).map_err(|e| e.to_string())? };
        unsafe {
            let log: libloading::Symbol<LogLevel> = lib.get(b"vosk_set_log_level\0").map_err(|e| e.to_string())?;
            log(-1);
            let model_new: libloading::Symbol<ModelNew> = lib.get(b"vosk_model_new\0").map_err(|e| e.to_string())?;
            let rec_new = *lib.get::<RecNewGrm>(b"vosk_recognizer_new_grm\0").map_err(|e| e.to_string())?;
            let rec_free_text = *lib.get::<RecNew>(b"vosk_recognizer_new\0").map_err(|e| e.to_string())?;
            let accept = *lib.get::<Accept>(b"vosk_recognizer_accept_waveform_s\0").map_err(|e| e.to_string())?;
            let fin = *lib.get::<Final>(b"vosk_recognizer_final_result\0").map_err(|e| e.to_string())?;
            let free = *lib.get::<RecFree>(b"vosk_recognizer_free\0").map_err(|e| e.to_string())?;
            let find = *lib.get::<FindWord>(b"vosk_model_find_word\0").map_err(|e| e.to_string())?;
            let path = CString::new(model_path(dir).to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            let model = model_new(path.as_ptr());
            if model.is_null() {
                return Err("modello italiano non caricato".into());
            }
            let custom = custom();
            let mut words: Vec<&str> = FRASI.iter().map(|(f, _)| *f).collect();
            // frasi del pilota: solo quelle con parole che il modello conosce
            for (f, _) in &custom {
                let ok = f.split_whitespace().all(|w| CString::new(w).map(|c| find(model, c.as_ptr()) >= 0).unwrap_or(false));
                if ok && !words.contains(&f.as_str()) {
                    words.push(f);
                }
            }
            words.push("[unk]");
            let grammar = CString::new(serde_json::to_string(&words).unwrap_or_default()).unwrap_or_default();
            // solo le parole che il modello conosce
            let mut words: Vec<String> = crate::assetto::grammar();
            words.retain(|f| f.split_whitespace().all(|w| CString::new(w).map(|c| find(model, c.as_ptr()) >= 0).unwrap_or(false)));
            words.push("[unk]".into());
            let notes = CString::new(serde_json::to_string(&words).unwrap_or_default()).unwrap_or_default();
            Ok(Engine { _lib: lib, model, rec_new, rec_free_text, accept, fin, free, find, grammar, notes })
        }
    }

    /// Il modello italiano conosce questa parola?
    pub fn knows(&self, word: &str) -> bool {
        CString::new(word).map(|c| unsafe { (self.find)(self.model, c.as_ptr()) } >= 0).unwrap_or(false)
    }

    /// Cosa ha detto il pilota e che azione vuole: prima le frasi in elenco, poi la lettura libera con le parole chiave
    pub fn understand(&self, audio: &[i16]) -> (String, Option<String>) {
        let text = self.recognize(audio);
        if let Some(a) = action_of(&text) {
            return (text, Some(a));
        }
        let free = self.recognize_free(audio);
        // S1: commento sull'assetto: si rilegge con le sole parole dei commenti, più preciso su curva e problema
        if crate::assetto::hint(&free) {
            let t = self.recognize_with(audio, &self.notes);
            if let Some(t) = [t, free.clone()].into_iter().find(|t| crate::assetto::parse(t).is_some()) {
                return (t.clone(), Some(format!("nota:{t}")));
            }
        }
        let action = action_of(&free).or_else(|| keywords(&free));
        (if free.is_empty() { text } else { free }, action)
    }

    /// Idea 45: lettura libera (senza l'elenco delle frasi), per sapere cosa ha detto il pilota quando non capisce
    pub fn recognize_free(&self, audio: &[i16]) -> String {
        unsafe {
            let rec = (self.rec_free_text)(self.model, RATE as c_float);
            if rec.is_null() {
                return String::new();
            }
            for c in audio.chunks(4000) {
                (self.accept)(rec, c.as_ptr(), c.len() as c_int);
            }
            let out = CStr::from_ptr((self.fin)(rec)).to_string_lossy().to_string();
            (self.free)(rec);
            serde_json::from_str::<serde_json::Value>(&out).ok().and_then(|v| v["text"].as_str().map(|s| s.trim().to_string())).unwrap_or_default()
        }
    }

    /// Testo riconosciuto (una delle frasi, o vuoto)
    pub fn recognize(&self, audio: &[i16]) -> String {
        self.recognize_with(audio, &self.grammar)
    }
    fn recognize_with(&self, audio: &[i16], grammar: &CStr) -> String {
        unsafe {
            let rec = (self.rec_new)(self.model, RATE as c_float, grammar.as_ptr());
            if rec.is_null() {
                return String::new();
            }
            for c in audio.chunks(4000) {
                (self.accept)(rec, c.as_ptr(), c.len() as c_int);
            }
            let out = CStr::from_ptr((self.fin)(rec)).to_string_lossy().to_string();
            (self.free)(rec);
            serde_json::from_str::<serde_json::Value>(&out).ok().and_then(|v| v["text"].as_str().map(|s| s.replace("[unk]", "").trim().to_string())).unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frasi() {
        assert_eq!(action_of("quanta benzina ho").as_deref(), Some("benzina"));
        assert_eq!(action_of("chi ho dietro").as_deref(), Some("dietro"));
        assert_eq!(action_of("e quello davanti").as_deref(), Some("davanti"));
        assert_eq!(action_of("box questo giro").as_deref(), Some("box_giro"));
        assert_eq!(action_of("cambia delta").as_deref(), Some("delta"));
        assert_eq!(action_of("delta compagno").as_deref(), Some("delta_mate"));
        assert_eq!(action_of("delta di sempre").as_deref(), Some("delta_alltime"));
        assert_eq!(action_of("delta ultimo giro").as_deref(), Some("delta_last"));
        assert_eq!(action_of("pizza"), None);
        set_custom(vec![("dimmi la benzina".into(), "benzina".into())]);
        assert_eq!(action_of("dimmi la benzina").as_deref(), Some("benzina"));
        set_custom(vec![]);
        assert_eq!(normalize("  Quanta BENZINA, ho? "), "quanta benzina ho");
        assert_eq!(normalize("chi è davanti"), "chi è davanti");
        assert_eq!(resample(&[0.0; 48_000], 48_000).len(), 16_000);
    }

    #[test]
    fn parole_chiave() {
        for (f, a) in [
            ("senti quanta benza mi rimane", "benzina"),
            ("mi sta prendendo quello dietro", "dietro"),
            ("secondo te riesco a prendere quello davanti", "prendere"),
            ("va bene entro ai box questo giro", "box_giro"),
            ("no aspetta resto fuori ancora un giro", "box_annulla"),
            // le domande non cambiano il piano
            ("devo entrare ai box questo giro", "consiglio_box"),
            ("se mi fermo adesso ai box dove esco", "box"),
            ("non mi fermo questo giro", "box_annulla"),
            ("ok passiamo al piano due", "piano_due"),
            ("va bene cambiamo strategia", "cambia_piano"),
            ("conviene cambiare strategia", "strategia"),
            ("passa al piano risparmio", "piano_risparmio"),
        ] {
            assert_eq!(keywords(f).as_deref(), Some(a), "{f}");
        }
        assert_eq!(keywords("che bella giornata oggi"), None);
        // ogni azione delle parole chiave esiste davvero
        for (a, _) in CHIAVI {
            assert!(FRASI.iter().any(|(_, x)| x == a), "{a}");
        }
        // le frasi in elenco, lette in modo libero, non devono finire su un comando che cambia il piano
        for (f, a) in FRASI {
            if let Some(k) = keywords(f).filter(|k| k != a) {
                assert!(!["box_giro", "box_annulla", "piano_risparmio", "piano_attacco", "piano_uno", "piano_due", "cambia_piano", "silenzio"].contains(&k.as_str()), "{f}: {k} invece di {a}");
            }
        }
    }

    /// Prova vera: PROVA_DIR con «frasi.tsv» (azione, frase) e «w16/NN-voce.wav» a 16 kHz mono
    #[test]
    #[ignore]
    fn frasi_libere() {
        let e = Engine::load(&PathBuf::from(std::env::var("VOSK_DIR").unwrap())).unwrap();
        let dir = PathBuf::from(std::env::var("PROVA_DIR").unwrap());
        let list = std::fs::read_to_string(dir.join("frasi.tsv")).unwrap();
        let (mut ok, mut wrong, mut n) = (0, 0, 0);
        for (i, line) in list.lines().enumerate() {
            let (want, phrase) = line.split_once('\t').unwrap();
            for v in ["serena", "elsa", "cosimo", "rumore"] {
                let Ok(wav) = std::fs::read(dir.join(format!("w16/{:02}-{v}.wav", i + 1))) else { continue };
                let at = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
                let pcm: Vec<i16> = wav[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                let (text, a) = e.understand(&pcm);
                let a = a.unwrap_or_else(|| "-".into());
                n += 1;
                if a == want {
                    ok += 1;
                } else {
                    wrong += (a != "-") as i32;
                    println!("ERR {v}: «{phrase}» sentito «{text}» → {a}, giusto {want}");
                }
            }
        }
        println!("TOT {ok} giuste su {n}, {wrong} comandi sbagliati");
    }

    /// S1 · prova vera dei commenti sull'assetto: PROVA_DIR con «frasi.tsv» (testo atteso o «!azione», frase) e «NN-voce.wav»
    #[test]
    #[ignore]
    fn commenti_assetto() {
        let e = Engine::load(&PathBuf::from(std::env::var("VOSK_DIR").unwrap())).unwrap();
        let dir = PathBuf::from(std::env::var("PROVA_DIR").unwrap());
        let list = std::fs::read_to_string(dir.join("frasi.tsv")).unwrap();
        let rows: Vec<&str> = list.lines().collect();
        let (mut ok, mut n) = (0, 0);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().filter_map(|f| f.ok()).map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect();
        files.sort();
        for f in files {
            let name = f.file_stem().unwrap().to_string_lossy().to_string();
            let (want, phrase) = rows[name[..2].parse::<usize>().unwrap() - 1].split_once('\t').unwrap();
            let wav = std::fs::read(&f).unwrap();
            let at = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
            let pcm: Vec<i16> = wav[at..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            let (text, a) = e.understand(&pcm);
            let got = match a.as_deref() {
                Some(x) if x.starts_with("nota:") => crate::assetto::parse(&x[5..]).map(|s| s.text()).unwrap_or_default(),
                Some(x) => format!("!{x}"),
                None => "-".into(),
            };
            n += 1;
            ok += (got == want) as i32;
            if got != want {
                println!("ERR {name}: «{phrase}» sentito «{text}» → {got} · libero «{}»", e.recognize_free(&pcm));
            }
        }
        println!("TOT {ok} giuste su {n}");
    }

    /// Prova manuale: Vosk scrive «Ignoring word missing in vocabulary» per le parole che il modello non conosce
    #[test]
    #[ignore]
    fn parole_nel_dizionario() {
        let dir = PathBuf::from(std::env::var("VOSK_DIR").unwrap());
        let e = Engine::load(&dir).unwrap();
        unsafe {
            let log: libloading::Symbol<LogLevel> = e._lib.get(b"vosk_set_log_level\0").unwrap();
            log(0);
            let rec = (e.rec_new)(e.model, RATE as c_float, e.grammar.as_ptr());
            assert!(!rec.is_null());
            (e.free)(rec);
        }
    }

    /// Prova vera: il modello conosce le parole italiane e non quelle inventate (frasi del pilota)
    #[test]
    #[ignore]
    fn conosce_parole() {
        let dir = PathBuf::from(std::env::var("VOSK_DIR").unwrap());
        let e = Engine::load(&dir).unwrap();
        for w in ["benzina", "quanto", "carburante", "gomme", "davanti"] {
            assert!(e.knows(w), "{w}");
        }
        for w in ["xqzt", "lupinazzo"] {
            assert!(!e.knows(w), "{w}");
        }
        println!("box: {} pit: {} stint: {}", e.knows("box"), e.knows("pit"), e.knows("stint"));
    }

    /// Prova vera con Vosk: VOSK_DIR = cartella con vosk-win64-0.3.45 e il modello, VOSK_WAV = frase registrata a 16 kHz mono
    #[test]
    #[ignore]
    fn riconosce() {
        let dir = PathBuf::from(std::env::var("VOSK_DIR").unwrap());
        let wav = std::fs::read(std::env::var("VOSK_WAV").unwrap()).unwrap();
        let pcm: Vec<i16> = wav[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let e = Engine::load(&dir).unwrap();
        let t = e.recognize(&pcm);
        println!("riconosciuto: {t:?}");
        assert!(action_of(&t).is_some());
    }
}
