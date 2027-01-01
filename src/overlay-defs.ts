// P8 · Elenco degli overlay e delle informazioni che ognuno può mostrare (scelte di Gianluca del 23/11/2026).
// Usato sia dalla pagina dell'overlay sia dalla finestra delle impostazioni.

export type Field = { key: string; label: string; def: boolean };
export type Choice = { key: string; label: string; options: [string, string][]; def: string };
export type Range = { key: string; label: string; min: number; max: number; step: number; def: number; unit: string };
/** `defOn`: acceso di base (se manca: sì); `noLook`: niente sfondo e grandezza (radar); `ranges`: cursori propri */
export type Def = { name: string; desc: string; fields: Field[]; choices?: Choice[]; ranges?: Range[]; defOn?: boolean; noLook?: boolean };
export type Item = { on: boolean; opacity: number; scale: number; opts: Record<string, boolean | string | number> };
export type Config = { edit: boolean; items: Record<string, Item> };

export const DEFS: Record<string, Def> = {
  relative: {
    name: "Relative",
    desc: "Le auto davanti e dietro a te in pista, con il distacco in secondi. Rosa = un giro avanti, azzurro = doppiato, viola = Rare.",
    fields: [
      { key: "header", label: "Intestazione (SOF e auto)", def: true },
      { key: "lic", label: "Patente con SR e iRating", def: true },
      { key: "classColor", label: "Colore di classe", def: true },
      { key: "last", label: "Ultimo giro", def: false },
      { key: "flag", label: "Bandierina della nazionalità", def: true },
      { key: "team", label: "Nome del team", def: false },
      // B4: etichette del team sugli avversari (si scrivono sul sito, pagina Avversari)
      { key: "tags", label: "Etichette del team (pulito, pericoloso…)", def: true },
      { key: "tagNote", label: "Nota del team sul pilota più vicino", def: true },
      { key: "irDelta", label: "iRating guadagnato/perso (stima, in gara)", def: false },
      { key: "otherClass", label: "Multiclasse: etichetta per le auto di altre classi", def: true },
      { key: "trend", label: "Freccia: verde se guadagni su quell'auto, rossa se perdi", def: true },
      { key: "compact", label: "Compatto: solo posizione, numero e distacco", def: false },
      // B1 (8/12/2026, idee da RaceLab)
      { key: "pitFade", label: "Auto ai box sbiadite", def: true },
      { key: "out", label: "«OUT» sul giro di uscita dai box", def: true },
      { key: "meters", label: "Distanza in metri (oltre ai secondi)", def: false },
      // R0 (10/12/2026, bozze approvate)
      { key: "tyre", label: "Gomme montate (solo auto con più mescole)", def: true },
      { key: "l3", label: "Ultimi 3 giri a quadratini colorati", def: true },
      { key: "lapdn", label: "Giri di differenza (+1 G / −1 G)", def: true },
      { key: "offs", label: "Uscite di pista nella sessione", def: false },
    ],
    choices: [
      { key: "rows", label: "Auto davanti e dietro", options: [["1", "1 + 1"], ["2", "2 + 2"], ["3", "3 + 3"], ["4", "4 + 4"], ["5", "5 + 5"]], def: "3" },
    ],
  },
  classifica: {
    name: "Classifica",
    desc: "La classifica della tua classe: in gara l'ordine cambia nel momento del sorpasso. Distacchi, giri e posizioni guadagnate. Giro viola = il più veloce, verde = il tuo.",
    fields: [
      { key: "header", label: "Intestazione (giro e ora)", def: true },
      { key: "chg", label: "Posizioni guadagnate / perse", def: true },
      { key: "last", label: "Ultimo giro", def: true },
      { key: "best", label: "Giro migliore", def: true },
      { key: "classColor", label: "Colore di classe", def: true },
      { key: "interval", label: "Distacco da chi precede", def: false },
      { key: "flag", label: "Bandierina della nazionalità", def: true },
      { key: "lic", label: "Patente con SR e iRating", def: false },
      { key: "pits", label: "Soste ai box", def: false },
      { key: "tags", label: "Etichette del team (pulito, pericoloso…)", def: true },
      { key: "irDelta", label: "iRating guadagnato/perso (stima, in gara)", def: false },
      // B1 (8/12/2026, idee da RaceLab)
      { key: "clsHead", label: "Intestazione della classe con SOF e numero di auto", def: false },
      { key: "lastFlash", label: "Ultimo giro colorato per 5 secondi (viola il più veloce, verde il suo migliore)", def: true },
      // R0 (10/12/2026, bozze approvate)
      { key: "move", label: "Freccia del sorpasso appena fatto o subito", def: true },
      { key: "tyre", label: "Gomme montate (solo auto con più mescole)", def: true },
      { key: "stint", label: "Giri dall'ultima sosta (stint)", def: false },
      { key: "offs", label: "Uscite di pista nella sessione", def: false },
    ],
    choices: [
      { key: "rows", label: "Righe", options: [["top", "Primi 3 + intorno a te"], ["all", "Tutta la classe"]], def: "top" },
      { key: "classes", label: "Classi", options: [["mine", "Solo la tua classe"], ["all", "Tutte le classi (le altre: primi 3)"]], def: "mine" },
      { key: "around", label: "Auto intorno a te", options: [["2", "2 + 2"], ["3", "3 + 3"], ["4", "4 + 4"], ["5", "5 + 5"]], def: "3" },
      { key: "minRows", label: "Righe sempre visibili (almeno)", options: [["0", "Nessun minimo"], ["10", "10"], ["15", "15"], ["20", "20"]], def: "0" },
      { key: "order", label: "Ordine delle colonne", options: [["gaps", "Distacchi, poi tempi"], ["times", "Tempi, poi distacchi"]], def: "gaps" },
      { key: "fmt", label: "Tempi", options: [["auto", "1:23.45 (3 decimali sotto il minuto)"], ["3", "1:23.456"], ["1", "1:23.4"], ["sec", "83.456 (solo secondi)"]], def: "auto" },
    ],
  },
  stratega: {
    name: "Stratega",
    desc: "Solo in gara: auto davanti e dietro con quanto si recupera a giro e tra quanti giri vi prendete, il compagno, l'auto ferma davanti e, negli ultimi giri, il tempo che basta per tenere la posizione.",
    defOn: false,
    fields: [
      { key: "names", label: "Nomi dei piloti", def: true },
      { key: "bars", label: "Barrette degli ultimi giri", def: true },
      { key: "mate", label: "Compagno di squadra", def: true },
      { key: "alert", label: "Auto ferma davanti", def: true },
      { key: "plans", label: "I due piani di sosta (si nascondono se accendi l'overlay «Strategia»)", def: true },
    ],
  },
  strategia: {
    name: "Strategia",
    desc: "Solo in gara: due piani di sosta sempre pronti (per esempio una o due soste), ricalcolati a ogni giro con passo, gomme, benzina e distacchi. In viola quello che segui, in verde l'altro quando conviene cambiare. È la versione grande delle due righe dello Stratega.",
    defOn: false,
    fields: [{ key: "line", label: "Linea della gara con i giri delle soste", def: true }],
  },
  bandiere: {
    name: "Bandiere",
    desc: "La bandiera grande quando compare, senza scritte (la dice Serena a voce); dopo qualche secondo resta piccola finché è esposta.",
    defOn: false,
    fields: [
      { key: "blue", label: "Blu", def: true },
      { key: "yellow", label: "Gialla", def: true },
      { key: "black", label: "Nera", def: true },
      { key: "repair", label: "Danni (nera con cerchio arancione)", def: true },
      { key: "white", label: "Bianca (ultimo giro)", def: true },
      { key: "checkered", label: "Scacchi", def: true },
      { key: "green", label: "Verde", def: false },
    ],
    choices: [
      { key: "big", label: "Resta grande", options: [["3", "3 secondi"], ["4", "4 secondi"], ["6", "6 secondi"], ["10", "10 secondi"]], def: "4" },
    ],
  },
  frenata: {
    name: "Frenata",
    desc: "Coach: prima di ogni curva la barra si riempie fino al punto di frenata del riferimento, poi «Frena ora». I bip 3-2-1 si scelgono nella scheda Voce.",
    defOn: false,
    fields: [
      { key: "info", label: "Marcia e velocità minima del riferimento, frenata del giro scorso", def: true },
      // T5 (10/12/2026)
      { key: "boards", label: "Cartelli 150-100-50 sulla barra", def: true },
      { key: "meters", label: "Metri scritti", def: true },
    ],
    choices: [
      { key: "from", label: "Mostra da", options: [["100", "100 m"], ["150", "150 m"], ["200", "200 m"], ["300", "300 m"]], def: "200" },
      { key: "vert", label: "Barra", options: [["orizzontale", "Orizzontale"], ["verticale", "Verticale (si riempie verso l'alto)"]], def: "orizzontale" },
    ],
  },
  tracce: {
    name: "Gas e freno",
    desc: "Coach: le tue tracce di gas e freno degli ultimi 4 secondi sopra quelle tratteggiate del riferimento.",
    defOn: false,
    fields: [
      { key: "legend", label: "Legenda", def: true },
      // B1 (8/12/2026)
      { key: "abs", label: "ABS: tratto giallo sulla traccia del freno quando lavora", def: true },
      { key: "full", label: "Quanta parte del giro fai a gas pieno", def: false },
    ],
  },
  delta: {
    name: "Delta",
    desc: "Il tempo stimato del giro, quanto sei avanti o indietro sul riferimento che scegli e la barra verde/rossa, senza sfondo. I tempi e i settori sono nell'overlay «Tempi».",
    fields: [
      { key: "bar", label: "Barra del delta", def: true },
      { key: "bg", label: "Sfondo", def: false },
      { key: "estimate", label: "Tempo stimato del giro", def: true },
      { key: "title", label: "Scritta in alto: quale delta stai guardando", def: false },
      { key: "ref", label: "Tempo di riferimento", def: false },
      { key: "current", label: "Giro in corso", def: false },
      { key: "last", label: "Ultimo giro", def: false },
      { key: "sector", label: "Delta del settore", def: false },
      { key: "sectors", label: "Settori colorati (verde tuo migliore, giallo più lento)", def: false },
      { key: "curves", label: "Curve del Coach, solo colori (verde guadagni, rosso perdi, viola la migliore)", def: false },
      { key: "hold", label: "Al traguardo il giro appena fatto resta 5 secondi", def: true },
    ],
    choices: [
      {
        key: "reference",
        label: "Confronta con",
        options: [
          ["best", "Il tuo migliore pulito della sessione (senza uscite)"],
          ["session", "Il migliore della sessione (tutti)"],
          ["last", "Il tuo ultimo giro"],
          ["mate", "Il compagno più veloce (dal sito)"],
          ["alltime", "Il tuo migliore di sempre (dal sito)"],
        ],
        def: "best",
      },
    ],
  },
  box: {
    name: "Box del pit wall",
    desc: "I messaggi che il team ti manda dal pit wall, a schermo (oltre alla voce). Compare solo quando arriva un messaggio.",
    defOn: false,
    fields: [{ key: "author", label: "Chi lo manda", def: true }],
    choices: [{ key: "duration", label: "Resta a schermo", options: [["5", "5 secondi"], ["8", "8 secondi"], ["12", "12 secondi"]], def: "8" }],
  },
  radar: {
    name: "Radar",
    desc: "Barre ai lati della tua auto (il segmento mostra dove si trova l'auto affiancata: in alto davanti, in basso dietro) e/o luci ai bordi dello schermo. Arancio = vi sovrapponete in parte, rosso = affiancati.",
    noLook: true,
    // B1 (8/12/2026)
    fields: [{ key: "meters", label: "Barre: metri dell'auto più vicina (▲ davanti, ▼ dietro)", def: true }],
    choices: [{ key: "style", label: "Tipo", options: [["barre", "Barre (si spostano con Ctrl+Maiusc+M)"], ["luci", "Luci ai bordi dello schermo"], ["entrambe", "Tutte e due"]], def: "barre" }],
    ranges: [
      { key: "barHeight", label: "Barre: altezza", min: 120, max: 480, step: 10, def: 240, unit: " px" },
      { key: "barGap", label: "Barre: distanza", min: 60, max: 600, step: 10, def: 200, unit: " px" },
      { key: "width", label: "Luci: larghezza", min: 15, max: 150, step: 5, def: 45, unit: " px" },
      { key: "glow", label: "Luci: intensità", min: 10, max: 100, step: 5, def: 50, unit: "%" },
    ],
  },
  mappa: {
    name: "Mappa",
    desc: "Il tracciato con le auto come pallini, dal disegno ufficiale di iRacing (scaricato e aggiornato da solo). Dopo il tuo primo giro pulito il disegno si tara sulla tua traiettoria: auto al punto giusto e verso di percorrenza capito da solo. Se una pista non si trova, si disegna dal tuo primo giro pulito.",
    fields: [
      { key: "finish", label: "Linea del traguardo", def: true },
      { key: "corners", label: "Numeri delle curve (gli stessi del Coach e di Serena)", def: true },
      { key: "loss", label: "Tratti colorati: dove guadagni (verde) e perdi (rosso) sul riferimento del Coach", def: false },
      // M3–M5 (richiesta di Gianluca del 4/12/2026, spunti da RaceLab)
      { key: "classColor", label: "Colore di classe (gare multiclasse)", def: true },
      { key: "leader", label: "Segno sul primo della tua classe", def: true },
      { key: "near", label: "In gara: chi ti precede (verde) e chi ti segue (rosso) in classifica", def: true },
      { key: "pitFade", label: "Auto ai box sbiadite", def: true },
      { key: "warn", label: "Auto ferma o fuori pista in giallo", def: true },
      { key: "rejoin", label: "In gara: dove rientri se ti fermi adesso al box", def: true },
      { key: "sectors", label: "Settori: linee e colore del tuo ultimo giro (verde tuo migliore, giallo più lento)", def: false },
      // A8 (R0, 10/12/2026)
      { key: "wind", label: "Vento: freccia (dove soffia) e velocità", def: true },
    ],
    choices: [
      // R0 (10/12/2026, bozze approvate): stile della pista e mini mappa che gira con te
      { key: "style", label: "Stile", options: [["linea", "Linea sottile"], ["nastro", "Nastro: pista larga con i settori sopra"]], def: "linea" },
      { key: "view", label: "Vista", options: [["intera", "Pista intera"], ["segue", "Mini mappa che ti segue"], ["ruota", "Mini mappa che ti segue e gira con te (vai sempre in su)"]], def: "intera" },
      { key: "zoom", label: "Mini mappa: zoom", options: [["2", "2×"], ["3", "3×"], ["4", "4×"], ["6", "6×"]], def: "3" },
      { key: "size", label: "Pallini e pista", options: [["auto", "Da soli (più sottili sulle piste lunghe)"], ["small", "Piccoli"], ["normal", "Normali"], ["big", "Grandi"]], def: "auto" },
      { key: "direction", label: "Verso di percorrenza", options: [["auto", "Lo capisce da solo"], ["normale", "Normale"], ["invertito", "Invertito"]], def: "auto" },
      { key: "label", label: "Nel pallino", options: [["pos", "La posizione"], ["num", "Il numero di gara"]], def: "pos" },
      { key: "cars", label: "Auto", options: [["all", "Tutte"], ["mine", "Solo la tua classe"]], def: "all" },
      { key: "rotate", label: "Ruota", options: [["0", "No"], ["90", "90°"], ["180", "180°"], ["270", "270°"]], def: "0" },
      { key: "mirror", label: "Specchia", options: [["no", "No"], ["si", "Sì"]], def: "no" },
    ],
  },
  meteo: {
    name: "Meteo e pista",
    desc: "Vento (con la bussola rispetto alla tua auto), temperature di pista e aria, umidità, cielo e pioggia, pista asciutta o bagnata e quanto è gommata. In una striscia orizzontale o in colonna.",
    fields: [
      { key: "wind", label: "Vento rispetto alla tua auto", def: true },
      { key: "track", label: "Temperatura della pista", def: true },
      { key: "air", label: "Temperatura dell'aria", def: true },
      { key: "humidity", label: "Umidità", def: true },
      { key: "sky", label: "Cielo e pioggia", def: true },
      { key: "wet", label: "Pista asciutta o bagnata", def: true },
      { key: "usage", label: "Uso della pista (gommatura)", def: true },
      { key: "trend", label: "Freccia della temperatura (ultimi 10 minuti)", def: true },
    ],
    choices: [{ key: "layout", label: "Disposizione", options: [["vert", "Verticale (colonna)"], ["oriz", "Orizzontale (striscia)"]], def: "vert" }],
  },
  cartello: {
    name: "Cartello del box",
    desc: "Come il cartello del muretto: dopo il traguardo compare per qualche secondo con posizione, distacco da chi è davanti e da chi è dietro e giri che mancano.",
    defOn: false,
    fields: [],
    choices: [
      { key: "secs", label: "Resta a schermo", options: [["4", "4 secondi"], ["6", "6 secondi"], ["8", "8 secondi"]], def: "4" },
      { key: "when", label: "Quando", options: [["gara", "Solo in gara"], ["sempre", "In tutte le sessioni"]], def: "gara" },
    ],
  },
  countdown: {
    name: "Tempo che resta",
    desc: "Il tempo che manca alla fine della sessione, grande. Giallo sotto i 5 minuti, rosso quando non c'è più tempo per un giro intero.",
    defOn: false,
    // B1 (8/12/2026): barra di avanzamento; giri o tempo
    fields: [{ key: "bar", label: "Barra di avanzamento della sessione", def: true }],
    choices: [
      { key: "when", label: "Quando si vede", options: [["quali", "Solo in qualifica"], ["prova", "In prova e qualifica"], ["sempre", "In tutte le sessioni"]], def: "quali" },
      { key: "show", label: "Mostra", options: [["auto", "Giri nelle gare a giri, altrimenti il tempo"], ["time", "Sempre il tempo"], ["laps", "Sempre i giri"]], def: "auto" },
    ],
  },
  benzinamini: {
    name: "Benzina mini",
    desc: "Solo i giri di benzina che restano, grandi. Verde se arrivi in fondo, giallo se ti serve una sosta, rosso sotto i 2 giri.",
    defOn: false,
    fields: [],
  },
  tempi: {
    name: "Tempi",
    desc: "I tuoi tempi in colonna, come la blackbox di iRacing: stimato, ultimo giro, migliore pulito, giro ideale (somma dei settori migliori), migliore della sessione, tuo migliore di sempre e i settori.",
    fields: [
      { key: "estimate", label: "Stimato (giro in corso, sullo stesso riferimento del Delta)", def: true },
      { key: "last", label: "Ultimo giro", def: true },
      { key: "best", label: "Tuo migliore pulito della sessione", def: true },
      { key: "optimal", label: "Giro ideale (somma dei tuoi settori migliori)", def: true },
      { key: "session", label: "Migliore della sessione (tutti)", def: true },
      { key: "alltime", label: "Tuo migliore di sempre (dal sito)", def: true },
      { key: "sectors", label: "Settori: ultimo e migliore", def: true },
      { key: "hold", label: "Al traguardo il giro appena fatto resta 5 secondi (al posto dello stimato)", def: true },
    ],
  },
  lanciato: {
    name: "Giro lanciato",
    desc: "Il tempo previsto del giro in corso, grande, e quanto sei rispetto al tuo migliore pulito e al migliore della sessione. Verde: migliori il tuo; viola: batti tutti.",
    defOn: false,
    fields: [
      { key: "mine", label: "Distacco dal tuo migliore pulito", def: true },
      { key: "session", label: "Distacco dal migliore della sessione (tutti)", def: true },
    ],
    choices: [{ key: "when", label: "Quando si vede", options: [["quali", "Solo in qualifica"], ["sempre", "In tutte le sessioni"]], def: "quali" }],
  },
  bias: {
    name: "Ripartizione di frenata",
    desc: "Quando cambi la ripartizione di frenata dal volante, il valore compare grande per un attimo.",
    defOn: false,
    fields: [],
    choices: [{ key: "secs", label: "Resta a schermo", options: [["2", "2 secondi"], ["3", "3 secondi"], ["5", "5 secondi"]], def: "2" }],
  },
  deltabar: {
    name: "Barra del delta",
    desc: "Una striscia sottile, larga quanto vuoi: verde verso sinistra se guadagni, rossa verso destra se perdi. Per vedere il delta con la coda dell'occhio.",
    defOn: false,
    noLook: true,
    fields: [{ key: "number", label: "Numero del delta al centro", def: false }],
    choices: [
      {
        key: "reference",
        label: "Confronta con",
        options: [
          ["best", "Il tuo migliore pulito della sessione"],
          ["session", "Il migliore della sessione (tutti)"],
          ["last", "Il tuo ultimo giro"],
          ["mate", "Il compagno più veloce (dal sito)"],
          ["alltime", "Il tuo migliore di sempre (dal sito)"],
        ],
        def: "best",
      },
      { key: "full", label: "Barra piena a", options: [["0.5", "mezzo secondo"], ["1", "1 secondo"], ["2", "2 secondi"]], def: "1" },
    ],
  },
  curva: {
    name: "Prossima curva",
    desc: "La curva che arriva: numero, verso, marcia e velocità del riferimento del Coach, e quanto manca alla frenata. Come la modalità Scoperta, ma da guardare.",
    defOn: false,
    fields: [
      { key: "dir", label: "Verso della curva (a destra, esse…)", def: true },
      { key: "gear", label: "Marcia", def: true },
      { key: "speed", label: "Velocità minima", def: true },
      { key: "how", label: "Cosa fare (frena forte, alza il piede…)", def: true },
      { key: "grade", label: "Nota della curva da 1 (tornante) a 6 (quasi dritta)", def: true },
      { key: "shape", label: "Disegno della curva", def: true },
      { key: "then", label: "La curva dopo", def: true },
    ],
    choices: [{ key: "gstyle", label: "Nota", options: [["numero", "Numero (1-6)"], ["parole", "Parole (stretta, veloce…)"]], def: "numero" }],
  },
  incidenti: {
    name: "Incidenti",
    desc: "Un contatore grande degli incidenti che compare da solo quando sei vicino al limite della squalifica. Giallo quando mancano pochi incidenti, rosso quando ne mancano 2 o meno.",
    defOn: false,
    fields: [],
    choices: [{ key: "show", label: "Compare quando mancano", options: [["3", "3 incidenti o meno"], ["5", "5 incidenti o meno"], ["8", "8 incidenti o meno"], ["sempre", "Sempre (anche senza limite)"]], def: "5" }],
  },
  sessione: {
    name: "Sessione",
    desc: "Una riga con gli incidenti e la ripartizione di frenata. Si possono aggiungere giri alla fine, temperature, bandiera e ora.",
    fields: [
      { key: "incidents", label: "Incidenti (x / limite)", def: true },
      { key: "bias", label: "Ripartizione di frenata (auto che la regolano dall'abitacolo)", def: true },
      { key: "end", label: "Giri o tempo alla fine", def: false },
      { key: "track", label: "Temperatura della pista", def: false },
      { key: "air", label: "Temperatura dell'aria", def: false },
      { key: "flag", label: "Bandiera", def: false },
      { key: "clock", label: "Ora", def: false },
    ],
  },
  // ——— B2 (idee RaceLab, bozze approvate da Gianluca l'8/12/2026) ———
  forzag: {
    name: "Forza G",
    desc: "Il pallino mostra la forza che senti adesso (ai lati in curva, in alto in frenata, in basso in accelerazione) con una scia corta. La linea tratteggiata è il picco raggiunto in ogni direzione: si azzera con un comando rapido (scheda Comandi).",
    defOn: false,
    fields: [
      { key: "trail", label: "Scia del pallino", def: true },
      { key: "peak", label: "Linea del picco", def: true },
      { key: "nums", label: "Numeri sotto (laterale e frenata/accelerazione)", def: true },
    ],
    choices: [{ key: "max", label: "Scala", options: [["3", "Fino a 3 G (GT, turismo)"], ["5", "Fino a 5 G (Formula, prototipi)"]], def: "3" }],
  },
  grafico: {
    name: "Grafico dei tempi",
    desc: "Un punto per ogni tuo giro della sessione: più in basso è più veloce. Viola il tuo migliore, verde quando ti migliori, cerchio rosso per i giri sporchi. Giro di uscita, giri ai box e primo giro della gara non compaiono.",
    defOn: false,
    fields: [
      { key: "sbest", label: "Linea del migliore della sessione (tutti)", def: true },
      { key: "dirty", label: "Giri sporchi (cerchio rosso)", def: true },
      { key: "legend", label: "Legenda", def: true },
    ],
    choices: [{ key: "n", label: "Giri", options: [["10", "Ultimi 10"], ["20", "Ultimi 20"], ["all", "Tutti"]], def: "20" }],
  },
  linea: {
    name: "Pista in linea",
    desc: "La pista srotolata in una striscia, dal traguardo al traguardo, con le auto come pallini. Il tuo è più grande; in gara verde chi ti precede, rosso chi ti segue, giallo il primo. Auto ai box sbiadite sopra la linea.",
    defOn: false,
    fields: [
      { key: "sectors", label: "Tacche dei settori", def: true },
      { key: "near", label: "In gara: chi ti precede (verde), chi ti segue (rosso), il primo (giallo)", def: true },
      { key: "classColor", label: "Colore di classe (gare multiclasse)", def: true },
    ],
    choices: [
      { key: "label", label: "Nel pallino", options: [["pos", "La posizione"], ["num", "Il numero di gara"]], def: "pos" },
      { key: "cars", label: "Auto", options: [["all", "Tutte"], ["mine", "Solo la tua classe"]], def: "all" },
    ],
  },
  arriva: {
    name: "Avviso di chi arriva",
    desc: "Compare quando dietro di te arriva un'auto di una classe più veloce (giallo) o chi ti sta per doppiare (azzurro): chi è, quanto manca e da che lato. Sparisce quando ti ha passato.",
    defOn: false,
    fields: [
      { key: "sound", label: "Suono quando compare", def: false },
      { key: "voice", label: "Serena lo dice a voce", def: false },
    ],
    choices: [{ key: "secs", label: "Avvisa da", options: [["2", "2 secondi"], ["3", "3 secondi"], ["5", "5 secondi"]], def: "3" }],
  },
  // ——— B3 (idee RaceLab, bozze approvate da Gianluca l'8/12/2026) ———
  aibox: {
    name: "Aiuto ai box",
    desc: "Compare da solo nella corsia box: metri alla tua piazzola con una barra, velocità verde sotto il limite e rossa sopra. Quando riparti mostra per qualche secondo temperatura e usura delle 4 gomme.",
    defOn: false,
    fields: [
      { key: "tyres", label: "Gomme all'uscita (temperatura e usura)", def: true },
      { key: "sound", label: "Suono quando superi il limite", def: false },
    ],
  },
  distacchi: {
    name: "Andamento dei distacchi",
    desc: "Solo in gara: giro dopo giro il distacco da chi ti precede (verde) e da chi ti segue (rosso) nella tua classe; tu sei la linea viola al centro. Sotto, quanto si guadagna o si perde a giro.",
    defOn: false,
    fields: [
      { key: "mate", label: "Anche il compagno di squadra (viola chiaro)", def: false },
      { key: "trend", label: "Quanto guadagni o perdi a giro", def: true },
    ],
    choices: [{ key: "n", label: "Giri", options: [["5", "Ultimi 5"], ["10", "Ultimi 10"], ["20", "Ultimi 20"]], def: "10" }],
  },
  direzione: {
    name: "Direzione gara",
    desc: "Bandiere e avvisi scritti in chiaro: gialla con l'auto fuori pista, safety car, avvertimenti, penalità, danni, incidenti. L'ultimo messaggio è in alto; i vecchi si sbiadiscono e spariscono.",
    defOn: false,
    fields: [
      { key: "inc", label: "Incidenti (con il limite della squalifica)", def: true },
      { key: "sound", label: "Suono a ogni messaggio", def: false },
    ],
    choices: [
      { key: "secs", label: "Resta a schermo", options: [["5", "5 secondi"], ["10", "10 secondi"], ["20", "20 secondi"]], def: "10" },
      { key: "max", label: "Messaggi", options: [["1", "Solo l'ultimo"], ["3", "Gli ultimi 3"]], def: "3" },
    ],
  },
  deltagiro: {
    name: "Delta lungo il giro",
    desc: "Il delta disegnato lungo tutto il giro: dove la linea sale perdi tempo, dove scende guadagni. Le curve del Coach dove perdi di più sono in rosso con quanto ci perdi. Stesso riferimento del Delta.",
    defOn: false,
    fields: [{ key: "prev", label: "Il giro precedente in grigio", def: true }],
    choices: [{ key: "worst", label: "Curve evidenziate", options: [["1", "1"], ["2", "2"], ["3", "3"]], def: "2" }],
  },
  velcurve: {
    name: "Velocità in curva",
    desc: "Per le ultime curve: la tua velocità minima e quella del riferimento del Coach (il tuo migliore o il compagno, si sceglie nella scheda Voce), con la differenza. Rosso se sei più lento di 3 km/h o più, verde se più veloce. Serve il Coach acceso.",
    defOn: false,
    fields: [{ key: "exit", label: "Velocità massima prima della frenata dopo", def: true }],
    choices: [{ key: "rows", label: "Curve", options: [["3", "Ultime 3"], ["5", "Ultime 5"]], def: "3" }],
  },
  // ——— Novità del 10/12/2026 (bozze approvate da Gianluca) ———
  luci: {
    name: "Luci di cambiata",
    desc: "Le luci di cambiata come nel cruscotto del telefono: verdi, gialle e rosse salendo di giri, tutte blu quando è il momento di cambiare. I giri giusti li dà iRacing per ogni auto.",
    defOn: false,
    fields: [
      { key: "info", label: "Marcia, giri e velocità", def: true },
      { key: "blink", label: "Lampeggio quando sei al limitatore", def: true },
    ],
    choices: [{ key: "style", label: "Forma", options: [["pallini", "Pallini"], ["barra", "Barra"]], def: "pallini" }],
  },
  dato: {
    name: "Dato a scelta 1",
    desc: "Un riquadro con un solo valore di iRacing scelto da te (temperature, pressioni, ripartizione dei freni, mappe…). Giallo e rosso oltre le soglie che scegli (0 = niente colore). Le gomme iRacing le misura solo al box.",
    defOn: false,
    fields: [{ key: "name", label: "Nome del dato", def: true }],
    choices: [{ key: "what", label: "Dato", options: [["water","Temp. acqua"],["oil","Temp. olio"],["oilp","Pressione olio"],["fuelp","Pressione benzina"],["volt","Batteria"],["boost","Pressione collettore (turbo)"],["fuel","Benzina nel serbatoio"],["fuelh","Consumo all'ora"],["bias","Ripartizione freni"],["tc","Controllo trazione"],["tc2","Controllo trazione 2"],["abs","ABS"],["arbf","Barra antirollio anteriore"],["arbr","Barra antirollio posteriore"],["map","Mappa motore"],["track","Temp. pista"],["air","Temp. aria"],["hum","Umidità"],["tlf","Gomma ant. sx (letta al box)"],["trf","Gomma ant. dx (letta al box)"],["tlr","Gomma post. sx (letta al box)"],["trr","Gomma post. dx (letta al box)"],["plf","Pressione ant. sx a freddo"],["prf","Pressione ant. dx a freddo"],["inc","Incidenti"],["rpm","Giri motore"],["speed","Velocità"],["gear","Marcia"],["brake","Freno"],["thr","Gas"],["latg","Forza G laterale"]], def: "water" }],
    ranges: [
      { key: "warn", label: "Giallo da", min: 0, max: 400, step: 1, def: 0, unit: "" },
      { key: "alarm", label: "Rosso da", min: 0, max: 400, step: 1, def: 0, unit: "" },
    ],
  },
  dato2: {
    name: "Dato a scelta 2",
    desc: "Un riquadro con un solo valore di iRacing scelto da te (temperature, pressioni, ripartizione dei freni, mappe…). Giallo e rosso oltre le soglie che scegli (0 = niente colore). Le gomme iRacing le misura solo al box.",
    defOn: false,
    fields: [{ key: "name", label: "Nome del dato", def: true }],
    choices: [{ key: "what", label: "Dato", options: [["water","Temp. acqua"],["oil","Temp. olio"],["oilp","Pressione olio"],["fuelp","Pressione benzina"],["volt","Batteria"],["boost","Pressione collettore (turbo)"],["fuel","Benzina nel serbatoio"],["fuelh","Consumo all'ora"],["bias","Ripartizione freni"],["tc","Controllo trazione"],["tc2","Controllo trazione 2"],["abs","ABS"],["arbf","Barra antirollio anteriore"],["arbr","Barra antirollio posteriore"],["map","Mappa motore"],["track","Temp. pista"],["air","Temp. aria"],["hum","Umidità"],["tlf","Gomma ant. sx (letta al box)"],["trf","Gomma ant. dx (letta al box)"],["tlr","Gomma post. sx (letta al box)"],["trr","Gomma post. dx (letta al box)"],["plf","Pressione ant. sx a freddo"],["prf","Pressione ant. dx a freddo"],["inc","Incidenti"],["rpm","Giri motore"],["speed","Velocità"],["gear","Marcia"],["brake","Freno"],["thr","Gas"],["latg","Forza G laterale"]], def: "bias" }],
    ranges: [
      { key: "warn", label: "Giallo da", min: 0, max: 400, step: 1, def: 0, unit: "" },
      { key: "alarm", label: "Rosso da", min: 0, max: 400, step: 1, def: 0, unit: "" },
    ],
  },
  dato3: {
    name: "Dato a scelta 3",
    desc: "Un riquadro con un solo valore di iRacing scelto da te (temperature, pressioni, ripartizione dei freni, mappe…). Giallo e rosso oltre le soglie che scegli (0 = niente colore). Le gomme iRacing le misura solo al box.",
    defOn: false,
    fields: [{ key: "name", label: "Nome del dato", def: true }],
    choices: [{ key: "what", label: "Dato", options: [["water","Temp. acqua"],["oil","Temp. olio"],["oilp","Pressione olio"],["fuelp","Pressione benzina"],["volt","Batteria"],["boost","Pressione collettore (turbo)"],["fuel","Benzina nel serbatoio"],["fuelh","Consumo all'ora"],["bias","Ripartizione freni"],["tc","Controllo trazione"],["tc2","Controllo trazione 2"],["abs","ABS"],["arbf","Barra antirollio anteriore"],["arbr","Barra antirollio posteriore"],["map","Mappa motore"],["track","Temp. pista"],["air","Temp. aria"],["hum","Umidità"],["tlf","Gomma ant. sx (letta al box)"],["trf","Gomma ant. dx (letta al box)"],["tlr","Gomma post. sx (letta al box)"],["trr","Gomma post. dx (letta al box)"],["plf","Pressione ant. sx a freddo"],["prf","Pressione ant. dx a freddo"],["inc","Incidenti"],["rpm","Giri motore"],["speed","Velocità"],["gear","Marcia"],["brake","Freno"],["thr","Gas"],["latg","Forza G laterale"]], def: "oil" }],
    ranges: [
      { key: "warn", label: "Giallo da", min: 0, max: 400, step: 1, def: 0, unit: "" },
      { key: "alarm", label: "Rosso da", min: 0, max: 400, step: 1, def: 0, unit: "" },
    ],
  },
  testa: {
    name: "Testa a testa",
    desc: "I tuoi settori contro chi ti precede e chi ti segue nella tua classe: verde dove sei più veloce tu (lì puoi attaccare), rosso dove è più veloce lui (lì difenditi). I settori sono quelli di iRacing.",
    defOn: false,
    fields: [
      { key: "mate", label: "Anche il compagno di squadra più veloce", def: false },
      { key: "legend", label: "Spiegazione dei colori", def: true },
    ],
    choices: [
      { key: "laps", label: "Confronta", options: [["1", "L'ultimo giro"], ["3", "La media degli ultimi 3 giri"]], def: "1" },
      { key: "when", label: "Quando", options: [["race", "Solo in gara"], ["always", "Sempre"]], def: "race" },
    ],
  },
  incontro: {
    name: "Dove ti raggiungono",
    desc: "In multiclasse: in quale curva ti prenderà il primo di una classe più veloce (o chi ti doppia) e in quale prenderai tu un'auto più lenta, calcolato con i distacchi e il passo di ognuno. Compare quando mancano 1-2 giri all'incontro.",
    defOn: false,
    fields: [],
    choices: [
      { key: "laps", label: "Quando compare", options: [["1", "Manca 1 giro"], ["2", "Mancano 2 giri"], ["3", "Mancano 3 giri"]], def: "2" },
      { key: "who", label: "Chi", options: [["both", "Chi ti prende e chi prendi"], ["them", "Solo chi ti prende"]], def: "both" },
      { key: "voice", label: "A voce", options: [["on", "Sì, un giro prima"], ["off", "No"]], def: "on" },
      { key: "when", label: "In quali sessioni", options: [["race", "Solo in gara"], ["always", "Sempre"]], def: "race" },
    ],
  },
  sosta: {
    name: "Ingresso e uscita box",
    desc: "Dopo ogni sosta, per qualche secondo: il tempo in ingresso (ultimi 300 m prima della corsia), in corsia, da fermo e in uscita (primi 300 m dopo), confrontato con il tuo meglio della sessione, e dove freni per il limitatore.",
    defOn: false,
    fields: [],
    choices: [
      { key: "secs", label: "Per quanto", options: [["10", "10 secondi"], ["20", "20 secondi"], ["30", "30 secondi"]], def: "20" },
      { key: "stop", label: "Tempo da fermo", options: [["on", "Sì"], ["off", "No"]], def: "on" },
    ],
  },
  giroveloce: {
    name: "Avviso giro più veloce",
    desc: "Compare per qualche secondo quando qualcuno fa il giro più veloce della sessione: chi è e il tempo. Viola come nei tempi.",
    defOn: false,
    fields: [],
    choices: [
      { key: "cls", label: "Di quale classe", options: [["mine", "La tua"], ["all", "Tutte"]], def: "mine" },
      { key: "who", label: "Di chi", options: [["all", "Tutti"], ["rare", "Solo Rare (e tu)"]], def: "all" },
      { key: "secs", label: "Per quanto", options: [["4", "4 secondi"], ["6", "6 secondi"], ["10", "10 secondi"]], def: "6" },
    ],
  },
  assetto: {
    name: "Com'è l'auto?",
    desc: "Compare quando sei fermo ai box in prova o qualifica, dopo almeno un giro: cosa fa l'auto, quando e dove. Si risponde con tre tasti del volante e sparisce quando riparti. I commenti finiscono nella scheda Assetto.",
    fields: [{ key: "keys", label: "Mostra i tasti da usare", def: true }],
    defOn: false,
  },
  garage: {
    name: "Da cambiare nel garage",
    desc: "Una regolazione alla volta sopra il garage di iRacing: il valore da mettere, quello di adesso e la voce che viene dopo. Si apre con «Mostra sopra il garage» nella scheda Assetto, anche se qui è spento. Dopo Apply passa alla voce dopo, e alla fine si chiude da solo. Accendilo qui solo per vederlo in «Sposta».",
    fields: [{ key: "next", label: "Mostra la voce che viene dopo", def: true }],
    defOn: false,
  },
  segui: {
    name: "Spotter: chi segui",
    desc: "Compare solo quando segui un compagno da spettatore: nome, posizione e numero. Con il tasto View (scheda Comandi) passi al compagno successivo.",
    fields: [{ key: "key", label: "Mostra il tasto View", def: true }],
  },
  benzina: {
    name: "Benzina",
    desc: "Litri, consumi e quanto mettere al box per arrivare in fondo.",
    fields: [
      { key: "head", label: "Intestazione (gara e giro)", def: true },
      { key: "fuel", label: "Litri nel serbatoio", def: true },
      { key: "laps", label: "Giri rimasti con questa benzina", def: true },
      { key: "avg", label: "Consumo medio (i giri con la safety car non contano)", def: true },
      { key: "lastLap", label: "Consumo dell'ultimo giro", def: true },
      { key: "add", label: "Da mettere al box", def: true },
      { key: "target", label: "Consumo per arrivare in fondo", def: false },
      { key: "stops", label: "Soste ancora da fare", def: true },
      { key: "window", label: "Finestra box (giri buoni per fermarsi)", def: true },
      { key: "save", label: "Per non fermarti (consumo e risparmio)", def: true },
      { key: "left", label: "Litri che restano all'arrivo", def: true },
      { key: "bar", label: "Barra del serbatoio", def: true },
    ],
    // B1 (8/12/2026): quale media usare per i calcoli
    choices: [{ key: "avgMode", label: "Media per i calcoli", options: [["5", "Ultimi 5 giri"], ["10", "Ultimi 10 giri"], ["all", "Tutti i giri (fino a 20)"], ["max", "Il giro che ha consumato di più"]], def: "5" }],
  },
  pedali: {
    name: "Pedali",
    desc: "Gas e freno degli ultimi secondi, barre, marcia e velocità.",
    fields: [
      { key: "trace", label: "Tracce gas / freno", def: true },
      { key: "bars", label: "Barre verticali", def: true },
      { key: "gear", label: "Marcia e velocità", def: true },
      { key: "steer", label: "Sterzo", def: false },
      { key: "clutch", label: "Frizione", def: false },
      { key: "pct", label: "Percentuali di gas, freno e frizione", def: false },
      // B1 (8/12/2026)
      { key: "abs", label: "ABS: tratto giallo sulla traccia del freno quando lavora", def: true },
      { key: "full", label: "Quanta parte del giro fai a gas pieno", def: false },
    ],
  },
};

export const ITEM_DEFAULT: Item = { on: true, opacity: 86, scale: 100, opts: {} };

export function item(cfg: Config | undefined, id: string): Item {
  return { ...ITEM_DEFAULT, on: DEFS[id]?.defOn ?? true, ...(cfg?.items?.[id] ?? {}) };
}

/** B1 (8/12/2026): per ogni overlay, quando si vede (in macchina, in garage o sempre) */
export const VIS_OPTIONS: [string, string][] = [["sempre", "Sempre"], ["pista", "Solo quando sei in macchina"], ["garage", "Solo in garage"]];

/** Valore di una casella o di una scelta, con il valore di base se non è mai stata toccata */
export function opt(it: Item, id: string, key: string): boolean | string | number {
  const v = it.opts?.[key];
  if (v !== undefined) return v;
  const d = DEFS[id];
  return d?.fields.find((f) => f.key === key)?.def ?? d?.choices?.find((c) => c.key === key)?.def ?? d?.ranges?.find((r) => r.key === key)?.def ?? false;
}
