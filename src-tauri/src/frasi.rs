//! I1 (21/12/2026) · Serena parla come un ingegnere vero: più modi di dire la stessa cosa (mai la stessa frase
//! due volte di fila), due caratteri a scelta e ogni tanto il nome del pilota.
//! - «calmo»: professionale, tipo endurance GT; frasi complete e tono tranquillo.
//! - «secco»: tipo F1; pochissime parole, numeri e ordini («Box box», «P6», «Gialla»).
//! Le frasi del programma restano quelle di sempre: qui si riconoscono e si rivestono.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

/// (frase intera o inizio della frase, varianti «calmo», varianti «secco»). `{}` = il resto della frase.
const REGOLE: &[(&str, bool, &[&str], &[&str])] = &[
    // (testo, è solo l'inizio della frase, calmo, secco)
    ("Box questo giro per la benzina", true, &["Box questo giro per la benzina{}", "Box, box. Rientra questo giro per la benzina{}", "Questo giro dentro ai box per la benzina{}"], &["Box box{}", "Box box, benzina{}"]),
    ("Box tra ", true, &["Box tra {}", "Sosta tra {}", "Ci fermiamo tra {}"], &["Box tra {}"]),
    ("Un minuto al via", false, &["Un minuto al via", "Manca un minuto, concentrati", "Un minuto alla partenza"], &["Un minuto"]),
    ("Giro di formazione: gomme fredde, attenzione alla prima curva", false, &["Giro di formazione: gomme fredde, attenzione alla prima curva", "Giro di formazione. Scalda le gomme, prima curva con calma"], &["Formazione, gomme fredde"]),
    ("Bandiera verde, si riparte", false, &["Bandiera verde, si riparte", "Verde, verde, verde!", "Si riparte, bandiera verde"], &["Verde verde"]),
    ("Safety car in pista", false, &["Safety car in pista", "Safety car, safety car", "È entrata la safety car"], &["Safety car"]),
    ("Ultimo giro di safety car, ripartenza al prossimo giro", true, &["Ultimo giro di safety car, ripartenza al prossimo giro{}", "La safety car rientra, preparati a ripartire{}"], &["Safety in, si riparte{}"]),
    ("Bandiera blu: arriva il ", true, &["Bandiera blu: arriva il {}", "Blu, arriva il {}"], &["Blu, il {}"]),
    ("Bandiera bianca, ultimo giro: portala a casa", false, &["Bandiera bianca, ultimo giro: portala a casa", "Ultimo giro! Concentrato, portala a casa", "Bandiera bianca, ultimo giro"], &["Ultimo giro"]),
    ("Briefing: ", true, &["Briefing: {}", "Ultime cose prima del via: {}"], &["Via: {}"]),
    ("Stint di ", true, &["Stint di {}", "Fine stint: {}"], &["Stint {}"]),
    ("Passato il ", true, &["Passato il {}", "Fatto, passato il {}", "Bel sorpasso sul {}"], &["Passato il {}"]),
    ("Ti ha passato il ", true, &["Ti ha passato il {}", "Il {} è passato"], &["Passato dal {}"]),
    ("Motore spento, riaccendi", false, &["Motore spento, riaccendi", "Motore spento! Riaccendi"], &["Motore, riaccendi"]),
    ("Temperatura dell'acqua alta: cerca aria pulita", false, &["Temperatura dell'acqua alta: cerca aria pulita", "L'acqua scalda, togliti dalla scia"], &["Acqua alta, aria pulita"]),
    ("Traffico davanti", false, &["Traffico davanti", "Occhio, traffico davanti"], &["Traffico"]),
    ("Togli il limitatore", false, &["Togli il limitatore", "Fuori dai box, via il limitatore"], &["Limitatore"]),
    ("La benzina basta fino alla fine", false, &["La benzina basta fino alla fine", "Benzina a posto fino alla bandiera", "Con la benzina ci siamo fino alla fine"], &["Benzina ok"]),
    ("5 giri alla fine", false, &["5 giri alla fine", "Mancano 5 giri, tieni duro", "Ultimi 5 giri, concentrato"], &["5 alla fine"]),
    ("Ultimo giro utile", false, &["Ultimo giro utile", "Questo è l'ultimo giro buono, dacci dentro"], &["Ultimo giro"]),
    ("Bandiera gialla, rallenta", false, &["Bandiera gialla, rallenta", "Gialla, gialla. Rallenta"], &["Gialla"]),
    ("Bandiera blu: lascia passare", false, &["Bandiera blu: lascia passare", "Bandiera blu, lascia strada", "Blu, fai passare"], &["Blu"]),
    ("Bandiera nera: passa ai box", false, &["Bandiera nera: passa ai box", "Bandiera nera, devi rientrare ai box"], &["Nera, box"]),
    ("Penalità scontata", false, &["Penalità scontata", "Penalità fatta, ora spingi"], &["Penalità fatta"]),
    ("Ultimo giro di benzina", false, &["Ultimo giro di benzina", "Sei all'ultimo giro di benzina"], &["Ultimo giro benzina"]),
    ("La pista si sta bagnando", false, &["La pista si sta bagnando", "Inizia a bagnarsi, occhio all'aderenza"], &["Si bagna"]),
    ("La pista si sta asciugando", false, &["La pista si sta asciugando", "La pista va asciugandosi"], &["Si asciuga"]),
    ("Giro migliore! ", true, &["Giro migliore! {}", "Ottimo giro: {}", "Questo è il tuo migliore, {}", "Bel giro, {}"], &["Migliore, {}"]),
    ("Sei P", true, &["Sei P{}", "Posizione {}", "Sei in P{}"], &["P{}"]),
    ("Fuori pista, ", true, &["Fuori pista, {}", "Sei uscito, {}"], &["Fuori, {}"]),
    ("Attenzione, auto ferma davanti a ", true, &["Attenzione, auto ferma davanti a {}", "Auto ferma in pista tra {}, occhio"], &["Auto ferma, {}"]),
    ("Auto più veloci in arrivo, a ", true, &["Auto più veloci in arrivo, a {}", "Arrivano auto più veloci, a {}"], &["Veloci dietro, {}"]),
    ("Metà gara, mancano ", true, &["Metà gara, mancano {}", "Siamo a metà, mancano {}"], &["Metà gara, {}"]),
    ("L'auto dietro recupera ", true, &["L'auto dietro recupera {}", "Quello dietro ti prende {}", "Da dietro recuperano {}"], &["Dietro recupera {}"]),
    ("Recuperi ", true, &["Recuperi {}", "Vai più forte di chi ti precede: recuperi {}"], &["Recuperi {}"]),
];

struct Stato {
    seme: u32,
    /// (regola, carattere) → ultima variante detta (per non ripeterla)
    ultima: HashMap<(usize, bool), usize>,
    nome_detto: Option<Instant>,
}

static STATO: Mutex<Option<Stato>> = Mutex::new(None);

/// I4: carattere scelto (per le conferme dei comandi, che non passano dalla coda dell'ingegnere)
pub static SECCO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// I4 · conferma di un comando, come alla radio: «Ricevuto, box questo giro»
pub fn ricevuto(testo: &str) -> String {
    let secco = SECCO.load(std::sync::atomic::Ordering::SeqCst);
    let mut g = STATO.lock().unwrap();
    let seme = g.as_mut().map(|st| caso(&mut st.seme)).unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0));
    let mut c = testo.chars();
    let primo = c.next().map(|f| f.to_lowercase().collect::<String>()).unwrap_or_default();
    let minuscolo = format!("{primo}{}", c.as_str());
    if secco {
        format!("Ricevuto. {testo}")
    } else {
        let testa = ["Ricevuto", "Ok", "Va bene"][(seme % 3) as usize];
        format!("{testa}, {minuscolo}")
    }
}

fn caso(seme: &mut u32) -> u32 {
    *seme ^= *seme << 13;
    *seme ^= *seme >> 17;
    *seme ^= *seme << 5;
    *seme
}

/// Riveste una frase: variante a caso (diversa dall'ultima), carattere scelto e, ogni tanto, il nome del pilota
pub fn veste(testo: &str, secco: bool, nome: &str, importante: bool) -> String {
    let mut g = STATO.lock().unwrap();
    let st = g.get_or_insert_with(|| Stato {
        seme: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() | 1).unwrap_or(7),
        ultima: HashMap::new(),
        nome_detto: None,
    });
    let mut out = testo.to_string();
    for (i, (chiave, inizio, calmo, sec)) in REGOLE.iter().enumerate() {
        let resto = if *inizio { testo.strip_prefix(chiave) } else { (testo == *chiave).then_some("") };
        let Some(resto) = resto else { continue };
        let scelte = if secco { *sec } else { *calmo };
        let mut k = (caso(&mut st.seme) as usize) % scelte.len();
        if scelte.len() > 1 && st.ultima.get(&(i, secco)) == Some(&k) {
            k = (k + 1) % scelte.len();
        }
        st.ultima.insert((i, secco), k);
        out = scelte[k].replace("{}", resto);
        break;
    }
    // il nome: solo col carattere calmo, sulle cose importanti, ogni tanto e non più di una volta ogni 2 minuti
    let libero = st.nome_detto.map_or(true, |t| t.elapsed().as_secs() >= 120);
    if !secco && importante && !nome.is_empty() && libero && !out.contains(nome) && caso(&mut st.seme) % 3 == 0 {
        st.nome_detto = Some(Instant::now());
        out = con_nome(&out, nome);
    }
    out
}

/// «Box questo giro» → «Gianluca, box questo giro» (la P delle posizioni resta maiuscola)
fn con_nome(testo: &str, nome: &str) -> String {
    let mut c = testo.chars();
    let primo = c.next().unwrap_or(' ');
    let secondo = c.clone().next().unwrap_or(' ');
    let resto: String = c.collect();
    let primo = if secondo.is_uppercase() || secondo.is_ascii_digit() { primo.to_string() } else { primo.to_lowercase().to_string() };
    format!("{nome}, {primo}{resto}")
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn mai_la_stessa_due_volte_di_fila() {
        let mut prima = String::new();
        for _ in 0..30 {
            let f = veste("Box questo giro per la benzina", false, "", false);
            assert_ne!(f, prima);
            prima = f;
        }
    }

    #[test]
    fn tiene_il_resto_della_frase() {
        let f = veste("Giro migliore! 1 minuto 45 e 6, sei P4", false, "", false);
        assert!(f.ends_with("1 minuto 45 e 6, sei P4"), "{f}");
        assert_eq!(veste("Giro migliore! 45 e 6", true, "", false), "Migliore, 45 e 6");
        assert_eq!(veste("Sei P6", true, "", false), "P6");
    }

    #[test]
    fn secco_e_frasi_sconosciute() {
        assert!(["Box box", "Box box, benzina"].contains(&veste("Box questo giro per la benzina", true, "", false).as_str()));
        assert_eq!(veste("Settore 2 è il tuo punto debole", true, "", false), "Settore 2 è il tuo punto debole");
    }

    #[test]
    fn conferma() {
        let r = ricevuto("Box questo giro");
        assert!(r.ends_with(", box questo giro"), "{r}");
    }

    #[test]
    fn nome_davanti() {
        assert_eq!(con_nome("Box questo giro", "Gianluca"), "Gianluca, box questo giro");
        assert_eq!(con_nome("P6", "Gianluca"), "Gianluca, P6");
        // mai col carattere secco
        for _ in 0..20 {
            assert!(!veste("Safety car in pista", true, "Gianluca", true).contains("Gianluca"));
        }
    }
}
