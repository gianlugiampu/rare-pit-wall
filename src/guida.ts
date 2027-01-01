// Scheda Guida (4/12/2026, bozza wiki-v1 approvata da Gianluca): la wiki del programma.
// Argomenti brevi con immagine, passi e consigli; ricerca; «?» in ogni scheda e nel popup di ogni overlay.
// Testi e immagini sono dentro il programma (funziona senza internet). Le pagine degli overlay prendono nome,
// descrizione e impostazioni da overlay-defs.ts e i comandi di Serena dal programma (guide_voice): restano aggiornate da sole.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { DEFS } from "./overlay-defs";

const IMGS = import.meta.glob("./assets/guida/*.jpg", { eager: true, query: "?url", import: "default" }) as Record<string, string>;
const img = (name: string) => IMGS[`./assets/guida/${name}.jpg`];

type Page = { id: string; group: string; title: string; words: string; body: () => string | Promise<string> };
type VoiceCmd = { id: string; name: string; phrases: string[]; button: boolean };

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const esc = (s: string) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!);

// ——— pezzi delle pagine ———
const shot = (name: string, cap: string) => (img(name) ? `<figure class="gd-shot"><img src="${img(name)}" alt=""><figcaption>${cap}</figcaption></figure>` : "");
const steps = (title: string, list: string[]) => `<div class="gd-sec"><h3 class="d">${title}</h3><ol class="gd-steps">${list.map((x) => `<li>${x}</li>`).join("")}</ol></div>`;
const kv = (title: string, rows: [string, string][]) =>
  rows.length ? `<div class="gd-sec"><h3 class="d">${title}</h3><div class="gd-kv">${rows.map(([k, v]) => `<div><b>${k}</b></div><div>${v}</div>`).join("")}</div></div>` : "";
const tip = (t: string) => `<div class="gd-tip"><b>Consiglio ·</b> ${t}</div>`;
const also = (ids: string[]) => `<div class="gd-also">${ids.map((i) => `<a data-go="${i}">${esc(PAGES.find((p) => p.id === i)?.title ?? i)}</a>`).join("")}</div>`;
const head = (group: string, title: string, intro: string) => `<p class="gd-crumb">${group}</p><h2 class="d">${title}</h2><p class="gd-intro">${intro}</p>`;
const kbd = (t: string) => `<span class="kbd">${t}</span>`;

// ——— overlay: consigli e collegamenti scritti a mano (il resto viene da overlay-defs.ts) ———
const OV: Record<string, { tip?: string; also?: string[]; note?: string }> = {
  relative: { tip: "Il colore del nome ti dice chi è un giro avanti (rosa) o doppiato (azzurro): con i doppiati non serve difendersi. «+1 G» e «−1 G» a destra dicono di quanti giri. I quadratini sono gli ultimi 3 giri: viola il più veloce della classe, verde il suo migliore, giallo più lento, rosso con un'uscita.", also: ["ov-classifica", "ov-radar"] },
  classifica: { tip: "La freccia verde/rossa accanto alla posizione dice quante posizioni hai guadagnato o perso dal via. In gara l'ordine cambia nel momento del sorpasso (non più al traguardo) e la piccola freccia accanto al nome resta 4 secondi dopo un sorpasso fatto o subito. Con «Stint» vedi chi ha gomme vecchie e deve ancora fermarsi.", also: ["ov-relative", "ov-stratega"] },
  stratega: { tip: "Guarda «tra quanti giri vi prendete»: se è più dei giri che mancano, puoi gestire.", also: ["ov-classifica", "ov-benzina"], note: "Si vede solo in gara. L'immagine in pista arriverà con la prossima versione della Guida." },
  strategia: { tip: "Guardalo in rettilineo: se il secondo piano è verde conviene cambiare, dillo a voce («cambia piano») o con un tasto. Controlla nella scheda Voce le soste obbligatorie: iRacing non le dice al programma.", also: ["ov-stratega", "ov-benzina"], note: "Si vede solo in gara." },
  bandiere: { tip: "Serena dice la bandiera a voce: l'overlay serve per vederla anche con la radio spenta.", also: ["ov-incidenti"] },
  frenata: { tip: "Funziona meglio dopo qualche giro pulito: il riferimento è il tuo giro migliore o quello del compagno (scheda Voce → Coach).", also: ["ov-curva", "ov-tracce", "serena-coach"] },
  tracce: { tip: "Se la tua linea del freno parte prima di quella tratteggiata, stai frenando troppo presto.", also: ["ov-frenata", "ov-pedali"] },
  delta: { tip: "I giri con tagli o uscite di pista non contano come riferimento: il delta resta affidabile anche dopo un errore. Il riferimento si cambia anche a voce («delta migliore», «delta compagno»…).", also: ["ov-tempi", "ov-deltabar", "ov-lanciato"] },
  box: { tip: "Il team scrive dal sito, nella pagina Live della gara. Il messaggio arriva anche in cuffia.", also: ["tab-pista"] },
  radar: { tip: "Se usi lo spotter di Serena, spegni quello di iRacing per non sentire due voci.", also: ["ov-relative", "serena-spotter"] },
  mappa: { tip: "I pallini viola sono le auto Rare. Bordo giallo = primo della tua classe, verde = chi ti precede, rosso = chi ti segue; il cerchio tratteggiato «BOX» è dove rientreresti fermandoti adesso. Dopo il tuo primo giro pulito la mappa si tara da sola sulla tua traiettoria. Lo stile «nastro» disegna la pista larga con i settori colorati sopra; la vista «gira con te» tiene la tua auto sempre verso l'alto. La freccia azzurra in basso è il vento: punta dove soffia.", also: ["ov-relative"] },
  meteo: { tip: "Si può scegliere in orizzontale o in verticale. La freccia del vento è girata rispetto alla tua auto: punta dove soffia.", also: ["ov-sessione"] },
  cartello: { tip: "Compare da solo dopo il traguardo: non serve guardarlo in curva.", also: ["ov-stratega", "ov-classifica"] },
  countdown: { tip: "Quando diventa rosso non c'è più tempo per un giro intero: quello che stai facendo potrebbe essere l'ultimo.", also: ["ov-sessione"] },
  benzinamini: { tip: "La versione piccola dell'overlay Benzina: utile se vuoi solo il numero dei giri.", also: ["ov-benzina"] },
  tempi: { tip: "Il giro ideale è la somma dei tuoi settori migliori: ti dice quanto potresti fare mettendo insieme il meglio.", also: ["ov-delta", "ov-lanciato"] },
  lanciato: { tip: "Viola vuol dire che stai battendo il migliore della sessione: è il giro da non sbagliare.", also: ["ov-delta", "ov-tempi"] },
  bias: { tip: "Compare solo quando cambi la ripartizione: il resto del tempo non occupa spazio.", also: ["ov-sessione"] },
  deltabar: { tip: "Mettila in basso al centro: la vedi con la coda dell'occhio senza staccare lo sguardo dalla pista.", also: ["ov-delta"] },
  curva: { tip: "Ottima per imparare una pista nuova insieme alla modalità Scoperta di Serena.", also: ["ov-frenata", "serena-coach"] },
  incidenti: { tip: "Compare da solo quando ti avvicini al limite: se lo vedi, guida con prudenza.", also: ["ov-sessione", "ov-bandiere"] },
  sessione: { tip: "Una riga sola con le cose che guardi spesso: puoi aggiungere temperature, bandiera e ora.", also: ["ov-meteo", "ov-incidenti"] },
  benzina: { tip: "Servono 2–3 giri puliti per calcolare bene il consumo: nei primi giri i numeri si aggiustano.", also: ["ov-benzinamini", "tab-pista"] },
  forzag: { tip: "Il picco ti dice quanta aderenza hai usato: se in una curva resti molto dentro la linea tratteggiata, lì puoi spingere di più. Per azzerarlo assegna un tasto a «Azzera il picco della Forza G» nella scheda Comandi.", also: ["ov-pedali"] },
  grafico: { tip: "Se i punti salgono giro dopo giro le gomme stanno calando o stai sbagliando di più: è il momento di gestire.", also: ["ov-tempi", "ov-delta"] },
  linea: { tip: "Mettila in basso: si legge con la coda dell'occhio più della mappa. I pallini sopra la linea sono ai box.", also: ["ov-mappa", "ov-relative"] },
  arriva: { tip: "Nelle gare multiclasse tieni la tua linea e lascia spazio: chi arriva sa che ci sei. Non frenare all'improvviso.", also: ["ov-relative", "ov-radar"] },
  aibox: { tip: "Mettilo al centro dello schermo: in corsia box guardi solo quello. Le gomme si leggono quando riparti: blu fredde, verdi giuste, gialle e rosse calde.", also: ["ov-box", "ov-benzina"] },
  distacchi: { tip: "Guarda la pendenza delle linee, non il numero: se la verde scende stai chiudendo, se la rossa sale verso il centro devi spingere o difenderti.", also: ["ov-stratega", "ov-relative"] },
  direzione: { tip: "Tienilo in alto al centro: compare solo quando c'è un messaggio e sparisce da solo. La bandiera grande resta nell'overlay Bandiere.", also: ["ov-bandiere", "ov-incidenti"] },
  deltagiro: { tip: "Guardalo nei rettilinei o a fine giro: i rettangoli rossi sono le curve dove perdi di più rispetto al riferimento del Delta.", also: ["ov-delta", "ov-mappa"] },
  velcurve: { tip: "Se in una curva la minima è più bassa del riferimento, prova a frenare un po' meno o a rilasciare prima. Serve il Coach acceso.", also: ["ov-curva", "ov-frenata"] },
  luci: { tip: "Cambia quando diventano tutte blu: i giri giusti sono quelli che iRacing indica per la tua auto.", also: ["ov-pedali"] },
  dato: { tip: "Ne hai tre (Dato a scelta 1, 2 e 3): mettili dove ti servono con «Sposta». Le soglie colorano il numero di giallo e rosso.", also: ["ov-sessione"] },
  dato2: { tip: "Come «Dato a scelta 1», con un altro valore.", also: ["ov-dato"] },
  dato3: { tip: "Come «Dato a scelta 1», con un altro valore.", also: ["ov-dato"] },
  testa: { tip: "In gara guarda il settore verde verso chi ti precede: è lì che puoi preparare il sorpasso.", also: ["ov-relative"] },
  incontro: { tip: "Serve il cronometro del programma: i calcoli partono dopo un giro. Le curve sono quelle del Coach; senza riferimento dice i metri dal traguardo.", also: ["ov-arriva", "ov-relative"] },
  sosta: { tip: "Il «meglio» è quello della sessione: la prima sosta diventa il riferimento. Serena dice lo stesso a voce (scheda Voce → Ingresso e uscita box).", also: ["ov-aibox"] },
  garage: { tip: "Puoi cambiare più valori e premere Apply una volta sola: le voci giuste spariscono tutte insieme. Con i tasti «Assetto ai box: su e giù» salti una voce o riprendi quella saltata.", also: ["tab-assetto", "ov-assetto"], note: "Il programma legge i valori solo dopo Apply. I click passano sotto." },
  assetto: { tip: "Assegna tre tasti del volante ad «Assetto ai box: su, giù, conferma» in Voce → Comandi rapidi. Se non rispondi non succede niente.", also: ["tab-assetto", "serena-tasti"], note: "In gara non compare." },
  segui: { tip: "Assegna un tasto a «Spotter: View» nella scheda Comandi. Se inquadri un compagno da iRacing, gli overlay lo seguono da soli.", also: ["muretto", "ov-benzina"] },
  giroveloce: { tip: "Con «Solo Rare» compare solo quando tu o un compagno fate il giro più veloce.", also: ["ov-classifica"] },
  pedali: { tip: "Utile in allenamento per vedere se freni a fondo o se dai gas troppo presto in uscita.", also: ["ov-tracce"] },
};

function overlayPage(id: string): string {
  const d = DEFS[id];
  const x = OV[id] ?? {};
  const fields: [string, string][] = d.fields.map((f) => [f.label, f.def ? "acceso di base" : "spento di base"]);
  for (const c of d.choices ?? []) fields.unshift([c.label, c.options.map(([, l]) => l).join(" · ")]);
  for (const r of d.ranges ?? []) fields.push([r.label, `da ${r.min} a ${r.max}${r.unit ? ` ${r.unit}` : ""}`]);
  return (
    head("Overlay", esc(d.name), esc(d.desc)) +
    (x.note ? `<p class="gd-note">${x.note}</p>` : "") +
    shot(`ov-${id}`, `${esc(d.name)} in pista (immagine con dati di esempio)`) +
    steps("Come si usa", [
      `Scheda <b>Overlay</b> → nell'elenco clicca <b>${esc(d.name)}</b> e accendilo.`,
      `Premi <b>Sposta gli overlay</b> (o ${kbd("Ctrl+Maiusc+M")} dentro iRacing) e trascinalo dove vuoi; tira l'angolo viola per cambiare la grandezza.`,
      `Con il <b>tasto destro</b> sull'overlay (in «Sposta») si apre il popup con le sue impostazioni, quelle qui sotto.`,
    ]) +
    kv("Cosa puoi cambiare", fields) +
    (x.tip ? tip(x.tip) : "") +
    also([...(x.also ?? []), "ov-sposta"])
  );
}

// ——— Serena: comandi presi dal programma ———
let voiceCache: VoiceCmd[] | null = null;
const voice = async () => (voiceCache ??= await invoke<VoiceCmd[]>("guide_voice").catch(() => []));

async function commandsPage(): Promise<string> {
  const list = (await voice()).filter((c) => c.phrases.length);
  const rows = list
    .map((c) => `<div><q>${esc(c.phrases[0])}</q><span>${esc(c.name.replace(/^Chiedi: /, ""))}${c.phrases.length > 1 ? `<em>Anche: ${c.phrases.slice(1).map((p) => `«${esc(p)}»`).join(", ")}</em>` : ""}</span></div>`)
    .join("");
  return (
    head("Serena", `Comandi a voce <span class="gd-auto">● sempre aggiornata dal programma</span>`, `Tieni premuto il tasto ${kbd("Tieni premuto e parla")}, dì una di queste frasi, o chiedi con parole tue, e lascia il tasto: Serena risponde in cuffia. Funziona senza internet.`) +
    steps("Per iniziare", [
      "Scheda <b>Voce</b> → <b>Comandi a voce</b> → <b>Scarica i comandi a voce</b> (65 MB, una volta sola).",
      "Scegli il <b>microfono</b> (quello delle cuffie).",
      "In <b>Comandi rapidi</b> assegna un tasto del volante a <b>Tieni premuto e parla</b>.",
    ]) +
    `<div class="gd-sec"><h3 class="d">Le frasi</h3><div class="gd-cmd">${rows || "<p>Elenco non disponibile.</p>"}</div></div>` +
    tip("Parla dopo aver premuto il tasto e lascialo quando hai finito. Con parole tue conta la parola chiave: benzina, gomme, dietro, sosta, posizione. I nomi dei piloti non li capisce: dì «compagno». Se dice «Non ho capito», usa una delle frasi in elenco.") +
    also(["serena-tasti", "tab-voce", "faq"])
  );
}

async function buttonsPage(): Promise<string> {
  const list = (await voice()).filter((c) => c.button);
  return (
    head("Serena", "Tasti sul volante", "Ogni comando si può mettere su un tasto del volante, della button box o della tastiera: Serena risponde subito, anche in gara.") +
    steps("Come si assegna un tasto", [
      "Scheda <b>Voce</b> → <b>Comandi rapidi</b>.",
      "Accanto al comando premi <b>Assegna</b>, poi premi il tasto sul volante (o la combinazione sulla tastiera).",
      "Prova con <b>Prova</b>: Serena deve rispondere in cuffia.",
    ]) +
    kv("Comandi che puoi mettere su un tasto", list.map((c) => [esc(c.name), c.id === "delta" ? "A ogni pressione cambia riferimento: tuo migliore → migliore della sessione → ultimo giro." : c.id === "parla" ? "Il tasto per i comandi a voce: tienilo premuto mentre parli." : ""])) +
    tip("Se premi più tasti di fila, Serena dice solo l'ultima risposta: non si accumulano.") +
    also(["serena-comandi", "tab-voce"])
  );
}

// ——— tutte le pagine ———
const PAGES: Page[] = [
  {
    id: "start", group: "Primi passi", title: "Collegare il programma", words: "codice collega account sito profilo avvio windows",
    body: () =>
      head("Primi passi", "Collegare il programma", "Rare Pit Wall si collega una volta sola al tuo account del sito: da lì manda giri, risultati e impostazioni.") +
      steps("Come si collega", [
        "Sul sito apri <b>Profilo</b> → <b>Rare Pit Wall</b> e premi per avere il <b>codice di 6 caratteri</b>.",
        "Nel programma scrivi il codice e premi <b>Collega</b>.",
        "Fatto: il programma resta vicino all'orologio di Windows anche quando chiudi la finestra.",
      ]) +
      tip("In <b>Collegamento</b> spunta «Parti con Windows»: così è sempre acceso quando entri in iRacing.") +
      also(["tour", "prima-gara", "tab-coll"]),
  },
  {
    id: "tour", group: "Primi passi", title: "Le schede in un minuto", words: "schede menu in pista overlay voce cruscotto replay collegamento",
    body: () =>
      head("Primi passi", "Le schede in un minuto", "La finestra ha una scheda per ogni cosa. Clicca un nome per aprire la sua pagina.") +
      kv("Le schede", [
        [`<a data-go="tab-pista">In pista</a>`, "Cosa succede adesso, ultima sessione, pit wall, box automatico, allenamento, controllo prima della gara."],
        [`<a data-go="tab-overlay">Overlay</a>`, "Accendi, sposta e regola le grafiche sopra iRacing; grafiche per le dirette (OBS)."],
        [`<a data-go="tab-voce">Voce</a>`, "Serena: cosa dice da sola, tasti del volante e comandi a voce."],
        [`<a data-go="tab-cruscotto">Cruscotto</a>`, "Il telefono come cruscotto dell'auto, con il codice QR."],
        [`<a data-go="tab-replay">Replay</a>`, "I momenti della gara, le clip video e gli highlight per i social."],
        [`<a data-go="tab-coll">Collegamento</a>`, "Account, avvio con Windows, copia delle impostazioni, segnala un problema."],
        [`<a data-go="faq">Guida</a>`, "Questa scheda: spiegazioni e domande frequenti."],
      ]) +
      also(["start", "prima-gara"]),
  },
  {
    id: "prima-gara", group: "Primi passi", title: "Prima di una gara", words: "controlla gara pronto borderless finestra checklist",
    body: () =>
      head("Primi passi", "Prima di una gara", "Un minuto per essere sicuri che sia tutto pronto.") +
      steps("La lista", [
        "Scheda <b>In pista</b> → <b>Controlla</b>: verifica sito, iRacing, overlay, voce, microfono e volante. Le righe con ✗ dicono cosa sistemare.",
        "In iRacing la grafica deve essere in <b>finestra a schermo intero</b> («Borderless»), altrimenti gli overlay non si vedono.",
        "Scheda <b>Voce</b> → profilo <b>Gara</b>: Serena dice solo le cose importanti.",
        "Se il team segue la gara dal sito, accendi <b>Pit wall in diretta</b> (o lascia «Accendi da solo nelle gare del calendario»).",
      ]) +
      tip("Se usi lo spotter di Serena, spegni quello di iRacing.") +
      also(["tab-pista", "ov-sposta", "faq"]),
  },
  {
    id: "tab-pista", group: "Schede", title: "In pista", words: "live giro posizione benzina pit wall diretta box automatico allenamento obiettivo frenata classifica controlla ultima sessione",
    body: () =>
      head("Schede", "In pista", "Quello che succede adesso, più gli strumenti per la gara e l'allenamento. Apri iRacing ed entra in una sessione: il resto parte da solo.") +
      shot("tab-pista", "La scheda In pista") +
      kv("Cosa trovi", [
        ["Ultima sessione", "Giri, giri puliti, migliore, costanza e il consiglio del Coach della sessione appena finita."],
        ["Pit wall in diretta", "Il team vede dal sito benzina, giri, posizione e distacchi e ti può scrivere (overlay Box e voce)."],
        ["Box automatico", "In gara, entrando in corsia box, imposta da solo in iRacing la benzina per arrivare in fondo e le gomme. Serena dice cosa ha preparato."],
        ["Allenamento", "Un obiettivo (giri puliti sotto un tempo, giri costanti) e l'allenamento di frenata su una curva. Classifica del team per pista e auto."],
        ["Controllo prima della gara", "Un clic per vedere se è tutto pronto."],
      ]) +
      also(["prima-gara", "ov-box", "ov-benzina"]),
  },
  {
    id: "tab-overlay", group: "Schede", title: "Overlay", words: "overlay attivi accendi grafiche obs diretta regia banco telecomando streaming leggera notte aspetto sfondo",
    body: () =>
      head("Schede", "Overlay", "Le grafiche sopra iRacing: delta, classifica, radar, benzina e tutte le altre. Ognuna ha la sua pagina in questa Guida.") +
      shot("tab-overlay", "La scheda Overlay") +
      kv("Le impostazioni generali", [
        ["Quando si vedono", "Solo in macchina, con iRacing aperto (anche nei replay) o sempre."],
        ["Ricorda per auto / per sessione", "Overlay accesi diversi per ogni auto o per prova, qualifica e gara."],
        ["Modalità streaming", "Stratega, Benzina e Box non si vedono nella diretta (tu li vedi)."],
        ["Modalità leggera", "Overlay più leggeri per i PC meno potenti."],
        ["Aspetto e sfondo", "Rare (viola) o neutro (grigio), trasparenza di tutti gli sfondi, modalità notte."],
        ["Per la diretta (OBS)", "Indirizzi da mettere in OBS come sorgente browser: torre, battaglia e altre grafiche. Il primo le contiene tutte e si comanda con la regia."],
        ["Regia", "In OBS aggiungi una sola sorgente browser, 1920 × 1080, con l'indirizzo «Tutte insieme, con la regia». Poi <b>Apri il banco</b> sul secondo schermo, o inquadra il codice con il telefono (stessa Wi-Fi). Scene pronte: Attesa, Gara, Battaglia, Classifica, Solo immagine. Puoi accendere una grafica alla volta, mandare una scritta di 10 secondi e scegliere l'auto inquadrata (da spettatore o nel replay). L'ora per il conto alla rovescia arriva dal calendario, o la scegli tu. La regia non avvia e non ferma la diretta."],
      ]) +
      also(["ov-sposta", "ov-delta", "ov-classifica"]),
  },
  {
    id: "ov-sposta", group: "Overlay", title: "Spostare gli overlay e i preset", words: "sposta preset snap specchietto copia da tasto destro popup posizione grandezza gt formula preferito",
    body: () =>
      head("Overlay", "Spostare gli overlay e i preset", "Con «Sposta» metti ogni overlay dove vuoi e salvi disposizioni diverse per GT e Formula.") +
      steps("Spostare", [
        `Scheda <b>Overlay</b> → <b>Sposta gli overlay</b>, oppure ${kbd("Ctrl+Maiusc+M")} dentro iRacing.`,
        "Clicca un overlay per selezionarlo, trascinalo; tira l'<b>angolo viola</b> per ingrandirlo. Si aggancia ai bordi, al centro e agli altri overlay.",
        "<b>Tasto destro</b> su un overlay: popup con le sue impostazioni (acceso, sfondo, grandezza, cosa mostrare).",
        "Premi <b>Blocca e salva</b>.",
      ]) +
      kv("Preset", [
        ["Cosa sono", "Disposizioni con un nome (per esempio «GT3 gara»), per GT o per Formula."],
        ["★ Preferito", "Il preset con la stella è quello usato da solo in iRacing quando guidi un'auto di quella categoria."],
        ["Copia da…", "Copia la disposizione di un altro preset in quello in uso (per esempio da Formula a GT3), oppure una di quelle condivise dal team («Dal team»)."],
        ["Condividi col team", "Manda al sito la disposizione del preset in uso: i compagni la prendono da «Copia da…» o dal sito (pagina Pit wall → «Usa»)."],
        ["Fuori da iRacing", "Si vede una foto di riferimento (abitacolo GT3 o Formula) e lo specchietto virtuale, per capire gli spazi."],
      ]) +
      tip(`${kbd("Ctrl+Maiusc+O")} mostra o nasconde tutti gli overlay dentro iRacing.`) +
      also(["tab-overlay", "ov-delta"]),
  },
  ...Object.keys(DEFS)
    .sort((a, b) => DEFS[a].name.localeCompare(DEFS[b].name, "it"))
    .map((id): Page => ({ id: `ov-${id}`, group: "Overlay", title: DEFS[id].name, words: `${DEFS[id].desc} ${DEFS[id].fields.map((f) => f.label).join(" ")}`, body: () => overlayPage(id) })),
  {
    id: "tab-voce", group: "Schede", title: "Voce (Serena)", words: "serena voce volume velocità uscita audio cuffie profilo gara allenamento frasi corte carattere calmo secco radio rettilinei",
    body: () =>
      head("Schede", "Voce (Serena)", "Serena è l'ingegnere in cuffia: dice da sola tempi, benzina, distacchi e bandiere, e risponde quando le chiedi qualcosa.") +
      shot("tab-voce", "La scheda Voce") +
      kv("Cosa trovi", [
        ["Voce, volume, velocità", "Scarica la voce Serena la prima volta, poi regola volume e velocità. «Prova la voce» per sentirla."],
        ["Uscita audio", "Cuffie o casse, per la voce e i bip."],
        ["Carattere", "<b>Calmo e professionale</b>: frasi complete, sempre in modi diversi, ogni tanto il tuo nome. <b>Secco tipo F1</b>: poche parole («Box box», «P6», «Gialla»)."],
        ["Effetto radio", "<b>Radio leggera</b>: voce filtrata come la radio del box, con il click del tasto. <b>Nessuno</b>: voce pulita. Gli avvisi di pericolo sono un po' più forti."],
        ["Parla sui rettilinei", "I messaggi normali aspettano gas pieno e volante dritto (al massimo 7 secondi), così non ti distrae in frenata. Spotter e pericoli arrivano subito."],
        ["Profili veloci", "<b>Gara</b>: solo le cose importanti. <b>Allenamento</b>: tutto."],
        ["Cosa dire", "Tempo di ogni giro, benzina, distacchi, bandiere, info gara, Stratega, Coach, bip di frenata, modalità Scoperta."],
        ["Spotter Rare", "«Macchina a sinistra», «libero»… (spegni quello di iRacing)."],
        ["Muretto box", "Briefing un minuto prima del via, undercut e overcut quando un rivale vicino si ferma, riassunto dello stint quando rientri ai box (con Stratega e Coach accesi)."],
        ["Primo e doppiaggi", "In gara, ogni 10 giri, quanto è lontano il primo della tua classe. Se sta per doppiarti: «Il primo, il 7, ti doppia tra circa 2 giri», con il giro e la benzina in meno. Se doppi tu: «Doppiato davanti, il 45 a 5 secondi: lo prendi nel settore 3». A voce: «quanto è il primo», «doppiati»."],
        ["Cambio pilota (gare a squadre)", "Serve il piano dei turni salvato sul sito, pagina Strategia, e il pit wall dal vivo acceso. A chi guida: «Tra 10 minuti cambio pilota: sale Nader». A chi aspetta, con iRacing aperto nella sessione: «Tocca a te tra 15 minuti» e quando il compagno ha poca benzina. A chi sale: posizione, distacchi, benzina, incidenti della squadra, danni e passo del compagno. A voce: «cambio pilota», «quando tocca a me», «chi guida»."],
        ["Box dei compagni", "In gara, per i piloti Rare sulle altre auto: «Nader, davanti a te, è ai box», poi «Nader è fuori dai box: fermo 28 secondi, 40 litri. È P7, a 12 secondi dietro di te». Litri e «Nader si ferma entro 2 giri» arrivano solo se il compagno ha il pit wall dal vivo acceso. A voce: «box dei compagni». Con «Poche informazioni» parla solo se lo chiedi."],
        ["Duello e squadra", "Con un'auto entro un secondo Serena tace, tranne pericoli e cose importanti; se è affiancata aspettano anche quelle. Dopo 3 giri insieme: «Battaglia con il 7: attacca in curva 4, difenditi in curva 9». Se chi è davanti sbaglia più volte: «lì puoi provarci». Con un compagno vicino: «Nader dietro è più veloce di 4 decimi: se vi accordate, fai strada e resta in scia»."],
        ["Coach in gara", "Se per un giro intero non hai nessuno entro 5 secondi davanti e 3 dietro, Serena ti dice la curva dove perdi di più: al massimo ogni 4 giri, mai con bandiere, piano risparmio o negli ultimi 3 giri."],
        ["Errori che si ripetono", "Dalla seconda uscita nella stessa curva: «Terza volta fuori alla curva 6: hai frenato 15 metri dopo il riferimento». Serve il riferimento del Coach."],
        ["Danni, pioggia e impostazioni a voce", "Danni: «45 secondi di riparazione obbligatoria, ti resta una riparazione veloce»; dopo un giro «con i danni perdi 8 decimi a giro» e se conviene ripararla (a voce: «danni»). Pioggia: «pista bagnata, con le slick perdi molto: box per le gomme da bagnato», con il giro e i litri. Impostazioni a voce: «non dirmi i tempi», «dimmi solo le cose importanti», «parla di più in gara», «radio più forte / più piano», «parla corto», «parlami anche in curva». Si salvano come nella scheda Voce."],
        ["Partenza, qualifica e memoria", "Giro di formazione: «parti P8, al via tieni la tua linea». Primo giro: «da P8 a P6, davanti il 7 a 8 decimi». Qualifica: «giro di lancio» all'uscita dai box, poi «Sei P5, il primo è a 4 decimi. C'è tempo per un altro giro». Memoria: nel briefing l'ultima gara su questa pista (dal sito) e la curva dove esci più spesso (salvata sul tuo PC); al giro 5 il confronto con il tuo miglior giro in gara qui."],
        ["Safety car, settori e pista", "Con la safety car: «box adesso, metti 18 litri e arrivi in fondo» se conviene, oppure «resta fuori». Ogni 4 giri, se hai qualcuno vicino: «Il 7 è più veloce di 3 decimi nel settore 2; tu guadagni nel settore 3: attaccalo lì» (a voce: «dove lo attacco», «settori»). Quando la pista si scalda o si raffredda di 3 gradi o più: cosa cambia per l'aderenza."],
        ["Messaggi dal muretto", "Sul sito, pagina Pit wall → «Messaggi per Serena»: il team sceglie gara, pilota (o tutti), giro e testo. In gara, all'inizio di quel giro, Serena dice «Dal muretto, …». Arrivano con il pit wall dal vivo (acceso da solo nelle gare del calendario)."],
        ["Incidenti e obiettivi", "Contatti detti subito con il conto («Contatto, più 4: sei a 8 su 17»), avvisi a metà del limite, a 5 e a 2. «Ce la faccio a prenderlo?»: in quanti giri prendi chi è davanti, o che tempo devi fare per prenderlo prima della fine. Dopo la bandiera a scacchi il debrief: incidenti, soste, consumo medio, passo medio e costanza."],
        ["Consiglio sosta", "A 10 e 5 giri di benzina: «Box tra 5 giri: metti 32 litri. Gomme: cambiale, sei 8 decimi più lento…». I litri bastano per arrivare in fondo con il margine del box automatico; se non entrano nel serbatoio dice «metti il pieno». Le gomme si consigliano se il tempo che recuperi supera quello in più per cambiarle (circa 15 secondi, meno se il rifornimento è lungo). A voce: «cosa faccio al box», «quanti litri metto», «cambio le gomme»."],
        ["Strategia dal vivo", "In gara due piani di sosta sempre pronti (per esempio una o due soste), dal quarto giro pulito. «Le gomme calano. Con due soste guadagni 4 secondi. Box al prossimo giro. Decidi tu»: lo dice solo se conviene per due giri di fila, almeno 3 secondi o una posizione. Rispondi «piano due», «piano uno» o «cambia piano» (anche su un tasto); se non rispondi resta il piano di prima. «Strategia» per sentirlo quando vuoi. Le soste obbligatorie si scelgono qui nella scheda Voce. Con safety car o pioggia i piani si fermano. Dove le gomme non calano, come in F4, parla quasi mai."],
        ["Dialogo", "Chiedi «e quello davanti?», «e quello dietro?», «e poi?». Comandi: «box questo giro», «resto fuori», «piano risparmio» (piano B), «piano attacco» (piano A). Serena conferma sempre: «Ricevuto, …»."],
        ["Macchina e gara", "Allarmi del motore, consumo delle gomme ai box, bandiera blu con chi arriva, bandiera bianca, sorpassi col numero («Passato il 7»), chi hai dietro alla ripartenza, quanto ti è costato un errore."],
        ["Comandi", "Tasti del volante e comandi a voce: hanno le loro pagine."],
      ]) +
      also(["serena-comandi", "serena-tasti", "serena-coach", "serena-spotter"]),
  },
  {
    id: "tab-assetto", group: "Schede", title: "Assetto (diario, diagnosi e consiglio)", words: "partenza base scheda valori pista nuova qualifica sicura consiglio cosa cambio modifica prova garage telemetria diagnosi ibt gomme temperature pressioni altezza bloccaggi pattinamento assetto setup sottosterzo sovrasterzo commento diario molle ali barre box curva bilanciamento",
    body: () =>
      head("Schede", "Assetto (diario, diagnosi e consiglio)", "Racconta cosa fa l'auto: il programma controlla nella telemetria e propone una modifica al setup alla volta.") +
      steps("Come si usa", [
        "Fai almeno un <b>giro pulito</b>: da quello il programma riconosce le curve.",
        "Scheda <b>Assetto</b> → tocca la curva, scegli quando, cosa fa e quanto, poi <b>Salva nel diario</b>.",
        "Puoi farlo anche dopo la sessione, con iRacing chiuso: vale per l'ultima pista e l'ultimo setup usati.",
      ]) +
      kv("Tre modi per dirlo", [
        ["Nella scheda", "Con la mappa della pista. I numeri seguono le frenate, come nel Coach: non sono quelli ufficiali delle curve."],
        ["A voce", "Con il tasto per parlare: «curva 5, sottosterza in uscita», «sovrasterza dappertutto, tanto», «cancella l'ultimo commento». Serena ripete quello che ha capito."],
        ["Ai box", "Con il riquadro «Com'è l'auto?» sopra iRacing: si accende dalla scheda Assetto e si risponde con tre tasti del volante."],
      ]) +
      kv("Cosa dice la telemetria", [
        ["Come si accende", "Con l'interruttore «Accendi da solo la telemetria di iRacing» in fondo alla scheda, oppure con <b>Alt+L</b> in iRacing. La diagnosi arriva pochi secondi dopo che esci dall'auto."],
        ["Cosa serve", "Almeno 3 giri puliti: senza uscite, senza box e di passo simile. Con 5 o più, i primi due non contano perché le gomme sono fredde."],
        ["Cosa guarda", "Sottosterzo e sovrasterzo curva per curva, bloccaggi, pattinamento, altezza da terra, temperature e pressioni delle gomme."],
        ["I tuoi commenti", "Accanto a ogni commento: verde se si vede in almeno metà dei giri, giallo se si vede in parte, grigio se non si vede. Se capita solo in alcuni giri può essere la guida e non l'assetto."],
        ["I file", "La telemetria occupa circa 80 MB ogni 20 minuti. «Tieni i riassunti e cancella i file» libera lo spazio in una volta; «Cancella da solo i file già letti» lo fa dopo ogni uscita. I file cancellati non si recuperano: non usarlo se li apri con altri programmi."],
        ["Cosa non fa", "Non controlla i salti sui cordoli."],
      ]) +
      steps("Cosa cambio? (FIA F4, Ligier JS P320, Super Formula Lights, otto GT3 e tre GTP)", [
        "Salva un commento e finisci l'uscita: il consiglio unisce quello che hai detto e la telemetria.",
        "Leggi la modifica proposta, il perché e cosa puoi perdere, poi <b>Provo questa</b>. Se nel garage non si può, <b>Non posso, è al limite</b>.",
        "Cambia solo quel valore nel garage: il programma lo legge da solo.",
        "Fai almeno 5 giri puliti (meglio 8, i primi due non contano), con benzina simile a prima, e di' com'è andata: <b>Meglio</b>, <b>Uguale</b> o <b>Peggio</b>.",
        "Esci dall'auto: il programma confronta i giri prima e dopo e dice <b>Meglio</b>, <b>Peggio</b>, <b>Dipende</b> o <b>Non si può dire</b>. Poi scegli tu: <b>Tengo la nuova</b> o <b>Torno a prima</b>.",
      ]) +
      kv("Il consiglio", [
        ["Le otto GT3", "Ferrari 296, Porsche 911 GT3 R (992), Lamborghini Temerario, BMW M4 EVO, Mercedes-AMG 2020, Ford Mustang, McLaren 720S EVO e Acura NSX EVO 22."],
        ["Le tre GTP", "Porsche 963, BMW M Hybrid V8 e Ferrari 499P."],
        ["A voce", "«Cosa cambio?», «perché?», «meglio», «uguale», «peggio», «com'è andata», «la tengo», «torno a prima». Puoi anche assegnare un tasto del volante in Voce → Comandi rapidi."],
        ["Quando non c'è", "Se la telemetria non conferma il commento o i giri puliti sono meno di 3: può essere la guida e non l'auto."],
        ["Setup fisso", "Propone solo la ripartizione dei freni, l'unica che puoi cambiare guidando."],
        ["Come confronta", "Guarda in quanti giri si vede il problema, il tempo in quella curva e il tuo parere: per dire meglio o peggio ne servono almeno due d'accordo e nessuno contrario. Il tempo sul giro da solo non basta: varia di qualche decimo anche con lo stesso setup."],
        ["Confronto non valido", "Meno di 5 giri puliti per parte, oltre 5 gradi di pista o 5 litri di benzina di differenza, o pista bagnata in una sola uscita."],
        ["Da dove viene", "Il verso di ogni regolazione viene dal manuale iRacing dell'auto. L'ordine e la grandezza dei passi li ha scelti il team."],
        ["Il valore subito sopra o sotto", "Per la Ligier il manuale non dice di quanto si muovono ali, barre e molle; per la Ferrari barre, molle e precarico; per la Porsche ala, molle e precarico; per le altre GT3 molle e precarico, e per Mustang e McLaren anche l'ala. Sposta la voce di uno scatto nel garage: il programma legge il valore nuovo da solo."],
      ]) +
      kv("Setup di partenza (FIA F4, Ligier JS P320, Super Formula Lights, otto GT3 e tre GTP, a setup libero)", [
        ["La scheda", "Apri <b>Setup di partenza</b> in cima alla scheda: i valori sono nell'ordine del garage. Mettili e premi <b>Apply</b>: verde è giusto, giallo da correggere, viola è una modifica in prova."],
        ["Sopra il garage", "<b>Mostra sopra il garage</b> apre un riquadro su iRacing con una regolazione alla volta: il valore da mettere e quello di adesso. Dopo <b>Apply</b> passa alla voce dopo, alla fine si chiude. Se una voce non si può mettere, <b>Salta questa voce</b>: torna in fondo. Si chiude anche quando sali in auto. C'è anche per la modifica in prova."],
        ["Da dove viene", "Dai setup con cui hai già girato, letti nei file di telemetria sul PC: prima quello libero che hai usato di più su quella pista, poi quello delle uscite a setup fisso. Le modifiche che hai tenuto entrano da sole."],
        ["Tre versioni", "<b>Gara</b> è la base. <b>Qualifica</b> cambia solo la benzina, per i giri che scegli. <b>Sicura</b> toglie un grado di ala davanti (Ligier: un gradino di alette; Super Formula Lights: un grado di flap; GT3: un grado di ala dietro in più; Porsche 911 GT3 R, 963 e BMW M Hybrid V8: uno scatto di barra dietro in meno; Ferrari 499P: solo i freni) e porta mezzo punto di freno in avanti."],
        ["Pista nuova", "Prima cerca il setup di iRacing nel garage. Se non c'è, prova le due basi: 8 giri con una e 8 con l'altra, stessa benzina, telemetria accesa. Poi il programma dice quale è più veloce, o che non si può dire."],
        ["Le due basi di Ligier e GT3", "Finché sul PC c'è un solo tipo di setup, «Più scarico» lo calcola il programma: alette un gradino sotto e gurney tolto per la Ligier, due gradi di ala in meno per le GT3, Porsche esclusa. Appena giri con un setup più scarico vero, usa quello."],
        ["Le altezze delle GT3", "Si scrivono in mm in <b>Ride Height</b>, uguali a destra e a sinistra: se il valore preciso non c'è, usa il più vicino."],
        ["La Porsche 911 GT3 R", "Negli ammortizzatori un numero più basso è più rigido, al contrario della Ferrari. Su una pista nuova le due basi arrivano quando il programma conosce almeno due setup con ali diverse."],
        ["La Lamborghini Temerario", "Il manuale di iRacing non l'abbiamo trovato. Il consiglio usa ala, altezze, molle, freni, ABS, controllo di trazione e differenziale. Barre e ammortizzatori sono nella scheda ma senza consigli: su ogni GT3 i numeri possono andare in un verso diverso."],
        ["La BMW M4 EVO", "Il manuale di iRacing è della versione di prima, con altre scale: barre e ammortizzatori sono nella scheda ma senza consigli."],
        ["La Mercedes-AMG", "Nel controllo di trazione un numero più basso aiuta di più, al contrario delle altre. Per l'ABS non c'è consiglio: il manuale dice due cose opposte."],
        ["La McLaren 720S EVO", "Negli ammortizzatori un numero più basso è più rigido. Per la barra anteriore non c'è consiglio: il manuale dice due cose opposte."],
        ["Le GTP", "Il consiglio muove l'ala di un solo scatto: per avere molto più o meno carico è meglio ripartire da un altro setup iRacing. Le due basi arrivano quando il programma conosce due setup con ali diverse. Se una barra è staccata le sue lame non si consigliano."],
        ["La Porsche 963", "Davanti ha una molla di rollio: dopo averla cambiata riportala quasi senza precarico con <b>Roll Perch Offset</b>, se no il setup non passa i controlli."],
        ["La Ferrari 499P", "Il manuale di iRacing non c'è. Il consiglio usa ala, freni, controllo di trazione, differenziale, molle centrali, barre di torsione e puntone davanti. Barre antirollio, ammortizzatori e puntone dietro sono nella scheda ma senza consigli."],
        ["Le parole del garage", "Se usi iRacing in italiano, la scheda scrive comunque i valori in inglese: «High DF» è «DF alto», «Medium» è «Media», «Position 2» è «Posizione 2»."],
        ["Quando non c'è", "Con il setup fisso la scheda non compare: nel garage non puoi cambiare niente."],
      ]) +
      kv("Memoria del team (FIA F4, Ligier JS P320, Super Formula Lights, otto GT3 e tre GTP)", [
        ["Condividere un setup", "Dopo 5 giri puliti a setup libero il programma chiede di chi è. <b>È del team</b>: i compagni lo trovano con il tuo nome, senza la benzina. <b>Solo per me</b>: il programma non lo propone a nessuno. Puoi toglierlo dal team quando vuoi."],
        ["Setup comprati", "Premi <b>È comprato</b>: resta sul tuo PC, anche se lo ritocchi. Il programma non può riconoscerli da solo."],
        ["Setup dei compagni", "Se un compagno ne ha condiviso uno su quella pista lo trovi in cima al Setup di partenza, con i valori diversi dal tuo."],
        ["Ogni auto per conto suo", "Quello che funziona con un'auto non cambia i consigli delle altre."],
        ["Modifiche provate", "Nel consiglio vedi com'è andata agli altri piloti. Con due piloti «meglio» e nessuno «peggio» una modifica sale tra le prime. I risultati delle tue prove li vede il team, con il tuo nome."],
      ]) +
      kv("Cosa sapere", [
        ["Il setup", "Il programma lo legge da solo. Se cambi qualcosa ai box, il commento resta legato al setup con cui hai girato."],
        ["Setup fisso", "Il commento si salva lo stesso: serve a conoscere l'auto."],
        ["Senza internet", "I commenti restano sul PC e partono da soli appena il sito risponde."],
      ]) +
      also(["ov-garage", "ov-assetto", "serena-comandi", "tab-voce"]),
  },
  {
    id: "muretto", group: "Schede", title: "Modalità spotter e muretto", words: "spotter spettatore view compagno seguire telecamera muretto finestra secondo schermo benzina messaggi",
    body: () =>
      head("Schede", "Modalità spotter e muretto", "Quando guardi la gara di un compagno, vedi tutto dalla sua parte.") +
      steps("Come si usa", [
        "Entra nella sessione di iRacing come <b>spettatore</b>: gli overlay seguono da soli un compagno. Se sei in garage, premi <b>View</b>.",
        "Scheda <b>Comandi</b> → assegna un tasto a <b>Spotter: View</b>. A ogni pressione passi al compagno successivo e cambia anche la telecamera.",
        "Scheda <b>Overlay</b> → <b>Apri la finestra da muretto</b> per avere tutto in una finestra, sul secondo schermo.",
      ]) +
      kv("Cosa sapere", [
        ["Overlay", "Restano solo quelli utili per seguire un compagno (Classifica, Relative, Benzina, Sessione, Mappa…). Pedali, Delta e Radar tornano quando guidi."],
        ["Chi si può seguire", "I piloti del team in quella sessione con il numero cliente iRacing salvato sul sito."],
        ["Benzina e incidenti", "Arrivano dal PC del compagno: gli servono Rare Pit Wall aperto e il pit wall dal vivo acceso. Senza, vedi tutto il resto."],
        ["Messaggi al pilota", "Dalla finestra da muretto, pronti o scritti da te: li legge la sua Serena. La finestra ti dice quando sono arrivati."],
        ["Regia automatica", "Se è accesa la modalità spotter non parte da sola: si accende con View, e la regia si ferma."],
      ]) +
      also(["ov-segui", "ov-benzina", "tab-voce"]),
  },
  { id: "serena-comandi", group: "Serena", title: "Comandi a voce", words: "comandi voce frasi microfono parla benzina distacchi delta gomme meteo ripeti silenzio riassunto", body: commandsPage },
  { id: "serena-tasti", group: "Serena", title: "Tasti sul volante", words: "tasti volante pulsanti button box tastiera assegna comandi rapidi", body: buttonsPage },
  {
    id: "serena-coach", group: "Serena", title: "Coach, bip e Scoperta", words: "coach consiglio bip frenata 3 2 1 scoperta imparare pista curva riferimento",
    body: () =>
      head("Serena", "Coach, bip e Scoperta", "Gli aiuti per andare più forte, tutti nella scheda Voce.") +
      kv("Cosa fanno", [
        ["Coach", "In prova e qualifica, a fine giro ti dice la curva dove perdi di più rispetto al riferimento. Avvisa anche quando il passo cala."],
        ["Riferimento", "Il tuo giro migliore della sessione, quello del compagno più veloce (stessa pista e auto, dal sito) o quello «della settimana» scelto dal team sul sito per la serie official."],
        ["La causa vera", "Quando perdi in una curva, il Coach cerca da dove nasce (frenata presto, minimo lento) e dice quanto ti costa anche dopo, fino all'uscita. Si spegne nella scheda Voce."],
        ["Bip di frenata", "Tre bip a 50, 33 e 17 metri, uno lungo quando frenare e uno doppio quando rilasciare. Si scelgono per prova, qualifica e gara."],
        ["Modalità Scoperta", "Solo in prova: prima di ogni curva il verso, la marcia e se frenare. Per imparare una pista nuova."],
      ]) +
      tip("Per imparare una pista: Scoperta accesa, overlay «Prossima curva» e «Frenata», poi qualche giro tranquillo.") +
      also(["ov-frenata", "ov-curva", "tab-voce"]),
  },
  {
    id: "serena-spotter", group: "Serena", title: "Spotter", words: "spotter macchina sinistra destra libero affiancata",
    body: () =>
      head("Serena", "Spotter", "Serena ti avvisa delle auto affiancate: «macchina a sinistra», «due a destra», «libero».") +
      steps("Come si usa", [
        "Scheda <b>Voce</b> → spunta <b>Spotter Rare</b>.",
        "Premi <b>Prova lo spotter</b> per sentire le frasi.",
        "In iRacing spegni lo spotter di iRacing, così non senti due voci.",
      ]) +
      also(["ov-radar", "tab-voce"]),
  },
  {
    id: "tab-cruscotto", group: "Schede", title: "Cruscotto sul telefono", words: "telefono qr cruscotto caselle pagine stile rare realistic simple luci cambiata avvisi limitatore benzina bandiere gt formula coach frenata serena simhub esporta",
    body: () =>
      head("Schede", "Cruscotto sul telefono", "Il telefono diventa il cruscotto dell'auto: marcia, luci di cambiata e le caselle che scegli tu.") +
      shot("tab-cruscotto", "La scheda Cruscotto con l'anteprima") +
      steps("Collegare il telefono", [
        "Telefono e PC sulla <b>stessa Wi-Fi</b>.",
        "Inquadra il <b>codice QR</b> della scheda Cruscotto con la fotocamera del telefono e apri il link.",
        "Gira il telefono in orizzontale e tocca <b>Avvia il cruscotto</b> (schermo intero e sempre acceso).",
      ]) +
      kv("Cosa puoi scegliere", [
        ["GT e Formula", "Due cruscotti diversi: il telefono usa da solo quello della categoria dell'auto."],
        ["Stile", "Rare, Realistic (display GT3 o volante Formula) o Simple."],
        ["Caselle", "Clicca una casella nell'anteprima e scegli cosa mostra: delta, settori, benzina, distacchi, incidenti, ripartizione, TC, ABS, mappa…"],
        ["Pagine", "Più pagine da scorrere col dito sul telefono. Doppio clic sul nome per cambiarlo."],
        ["Luci di cambiata", "Barra, pallini o tutto lo schermo che lampeggia; colori Rare o alto contrasto."],
        ["Avvisi a tutto schermo", "Bandiere, limitatore dimenticato in corsia box, benzina quasi finita."],
        ["Pagina Coach", "Spunta «Pagina Coach» su una pagina: al centro la prossima curva con i metri alla frenata (la barra si riempie e diventa rossa quando frenare), in basso l'ultima frase di Serena. Tra le caselle ci sono anche delta del Coach, curva dopo, consiglio, chi ti raggiunge, benzina da mettere e nomi di chi è davanti e dietro."],
        ["Esporta su SimHub", "Crea in SimHub due cruscotti uguali a questi, «Rare Pit Wall - Il mio cruscotto GT» e «… Formula». Premi di nuovo dopo ogni modifica: si riscrivono solo questi due."],
      ]) +
      tip("Si salva da solo: il telefono si aggiorna entro 2 secondi, anche in pista.") +
      also(["simhub", "faq"]),
  },
  {
    id: "tab-replay", group: "Schede", title: "Replay e clip", words: "replay momenti clip video highlight social reel discord commento esporta",
    body: () =>
      head("Schede", "Replay e clip", "I momenti dell'ultima gara (sorpassi, giro veloce, incidenti…) per rivederli nel replay di iRacing e farne clip.") +
      shot("tab-replay", "La scheda Replay") +
      kv("Cosa trovi", [
        ["Momenti", "Premi «Vai»: il replay di iRacing salta 5 secondi prima del momento e inquadra la tua auto."],
        ["Clip video", "Spunta i momenti e premi «Esporta»: iRacing registra ogni momento. Si possono mandare sul canale Discord del team."],
        ["Momenti degli avversari", "Anche gli avversari vicini: fuori pista, danni, bandiera nera e un giro più veloce del team. Con i tasti Tutti / Solo team / Avversari scegli cosa vedere. Restano solo nel programma."],
        ["Commento del replay", "Guardando un replay, Serena commenta giro per giro: tempo, curve dove hai guadagnato o perso."],
        ["Highlight per i social", "Un video verticale 9:16 con le 3 clip migliori e la grafica Rare, pronto per Instagram e TikTok."],
      ]) +
      tip("Durante la gara puoi segnare un momento con il comando «segna questo momento» (a voce o con un tasto).") +
      tip("Etichette degli avversari: sul sito, pagina «Avversari», segni un pilota come pulito, pericoloso, veloce o attento, con una nota. Relative e Classifica le mostrano accanto al nome (si aggiornano a ogni nuova sessione).") +
      also(["serena-comandi"]),
  },
  {
    id: "tab-coll", group: "Schede", title: "Collegamento", words: "account sito scollega windows copia sicurezza backup ripristina segnala problema",
    body: () =>
      head("Schede", "Collegamento", "Account, avvio con Windows, copia delle impostazioni e segnalazioni.") +
      shot("tab-coll", "La scheda Collegamento") +
      kv("Cosa trovi", [
        ["Account", "Con chi è collegato il programma. «Scollega questo PC» per cambiare account."],
        ["Parti con Windows", "Il programma si accende da solo e resta vicino all'orologio."],
        ["Ricevi le versioni beta", "Ricevi le versioni di prova prima degli altri. Possono avere qualche errore: spegni la spunta per tornare alle versioni normali (arrivano alla prossima uscita)."],
        ["Copia di sicurezza", "Overlay, posizioni, tasti, voce, microfono e cruscotto in un file in Documenti\\Rare Pit Wall. Su un altro PC porta il file e premi «Scegli un file»."],
        ["SimHub", "Manda i numeri del programma a SimHub e installa i 6 cruscotti del team. Vedi la pagina «SimHub»."],
        ["Segnala un problema", "Scrivi cosa è successo: arriva a Gianluca con le informazioni tecniche."],
      ]) +
      also(["start", "simhub", "faq"]),
  },
  {
    id: "simhub", group: "Schede", title: "SimHub", words: "simhub volante schermo luci led moza fanatec simagic cruscotto cruscotti dash installa external proprietà",
    body: () =>
      head("Schede", "SimHub", "Rare Pit Wall manda a SimHub i suoi numeri, che puoi mettere in un cruscotto o sullo schermo del volante (Moza, Fanatec, Simagic…). Serve SimHub 9.13.9 o più nuovo, aperto sullo stesso PC; nessun plugin.") +
      kv("Come si accende", [
        ["Nel programma", "Scheda Collegamento → «Manda i dati a SimHub». La scritta sotto dice se è collegato."],
        ["In SimHub", "Nell'editor dei cruscotti cerca le proprietà «External.RarePitWall»: si usano come le altre. «External.RarePitWall.Connected» è vero quando il programma manda i dati."],
      ]) +
      kv("Cruscotti pronti", [
        ["Come si mettono", "Scheda Collegamento → «Installa i cruscotti in SimHub». Li trovi in SimHub, Dash Studio, con il nome «Rare Pit Wall - …». Se SimHub era aperto, chiudilo e riaprilo per il carattere Good Timing."],
        ["Le 6 versioni", "Rare, Realistic e Simple, come il Cruscotto sul telefono, ognuno per GT (10 luci) e Formula (15 luci, le ultime blu)."],
        ["Le 4 pagine", "Guida, Tempi, Strategia e Coach (prossima curva, metri alla frenata, chi ti raggiunge, frase di Serena). Le cambi con il tasto che scegli in SimHub per «pagina successiva»."],
        ["Avvisi", "Bandiere, limitatore dimenticato e benzina in riserva compaiono in una fascia al centro."],
        ["Un cruscotto tuo", "Preparalo nella scheda Cruscotto (stile, pagine, caselle, pagina Coach) e premi «Esporta su SimHub»: è più comodo che modificarlo dentro SimHub, ed è uguale a quello del telefono."],
      ]) +
      kv("Coach", [
        ["Coach.Delta", "Secondi sul riferimento del Coach (negativo = più veloce)."],
        ["Coach.DeltaBest", "Secondi sul tuo giro migliore (quello di iRacing)."],
        ["Coach.Corner, CornerDir, CornerGrade, CornerHow", "Prossima curva: numero, verso, nota da 1 a 6, cosa fare («frena forte»)."],
        ["Coach.CornerGear, CornerMinSpeed", "Marcia e velocità minima del riferimento in quella curva."],
        ["Coach.BrakeDistance, BrakeNow", "Metri alla frenata e vero nel momento in cui frenare (per una luce)."],
        ["Coach.NextCorner, Coach.Tip", "La curva dopo e l'ultimo consiglio di fine giro."],
      ]) +
      kv("Gara", [
        ["Race.Position, ClassPosition", "Posizione assoluta e di classe dal vivo."],
        ["Race.GapAhead, GapBehind", "Secondi da chi è davanti e dietro nella tua classe."],
        ["Race.AheadName, BehindName", "I loro nomi."],
        ["Race.CatchNumber, CatchLaps, CatchCorner", "Chi ti raggiunge (classe più veloce o doppiaggio): numero, tra quanti giri, in quale curva."],
      ]) +
      kv("Benzina e box", [
        ["Fuel.Liters, PerLap, LapsLeft", "Litri a bordo, consumo medio, giri che restano."],
        ["Fuel.ToAdd", "Litri da mettere per arrivare alla fine."],
        ["Box.Message, MessageCount", "Ultimo messaggio del pit wall dal sito e quanti ne sono arrivati (il numero cambia a ogni messaggio)."],
        ["Box.Called, OnPitRoad", "Hai chiamato il box (per 3 minuti) e sei nella corsia box."],
      ]) +
      kv("Serena", [["Serena.Text, Serena.Count", "L'ultima frase detta da Serena e quante ne ha dette."]]) +
      tip("Quando chiudi il programma o spegni l'opzione, in SimHub i valori tornano vuoti: un cruscotto può mostrare un trattino.") +
      also(["tab-coll", "serena-coach"]),
  },
  {
    id: "faq", group: "Aiuto", title: "Domande frequenti", words: "problemi non funziona aiuto telefono serena overlay benzina microfono aggiornamento",
    body: () =>
      head("Aiuto", "Domande frequenti", "I problemi più comuni e come si risolvono.") +
      `<div class="gd-faq">${[
        ["Non vedo gli overlay in iRacing", "La grafica di iRacing deve essere in «finestra a schermo intero» (Borderless), non schermo intero esclusivo. Controlla anche «Quando si vedono» nella scheda Overlay e il tasto Ctrl+Maiusc+O (mostra/nasconde). In VR gli overlay non si vedono."],
        ["Il telefono non si collega al cruscotto", "Telefono e PC devono essere sulla stessa rete. Se il PC è collegato col cavo, il telefono deve essere sulla Wi-Fi dello stesso router. Riprova inquadrando il QR nella scheda Cruscotto."],
        ["Serena non parla", "Scheda Voce: controlla che «Serena parla da sola» sia acceso, l'uscita audio (cuffie o casse) e il volume. Premi «Prova la voce». Se hai detto «silenzio», dopo 5 minuti torna a parlare (o dì «parla di più»)."],
        ["Serena non capisce i comandi a voce", "Controlla il microfono nella scheda Voce e tieni premuto il tasto mentre parli. Prova un'altra frase dello stesso comando (pagina Comandi a voce)."],
        ["La benzina stimata è sbagliata", "Servono 2–3 giri puliti per calcolare il consumo: nei primi giri il numero si aggiusta."],
        ["Il delta sembra strano", "Il riferimento è il tuo giro migliore pulito della sessione: all'inizio, senza giri puliti, non c'è riferimento. Controlla con quale giro confronti (overlay Delta → Confronta con)."],
        ["Ho cambiato PC", "Nel vecchio PC: Collegamento → Salva una copia. Copia il file in Documenti\\Rare Pit Wall del nuovo PC e premi Ripristina la copia. Poi collega il programma col codice del sito."],
        ["Come si aggiorna il programma?", "Da solo: quando esce una versione nuova il programma si aggiorna. Dopo l'aggiornamento compare «Cosa c'è di nuovo»."],
      ]
        .map(([q, a], i) => `<details${i === 0 ? " open" : ""}><summary>${q}</summary><p>${a}</p></details>`)
        .join("")}</div>` +
      `<p class="gd-note">Non trovi la risposta? Scheda <a data-go="tab-coll">Collegamento</a> → <b>Segnala un problema</b>.</p>`,
  },
];

const GROUPS = ["Primi passi", "Schede", "Overlay", "Serena", "Aiuto"];

let cur = "start";
async function show(id: string) {
  const p = PAGES.find((x) => x.id === id) ?? PAGES[0];
  cur = p.id;
  const page = $("gd-page");
  page.innerHTML = await p.body();
  page.scrollTop = 0;
  drawToc();
}

function drawToc() {
  const q = $<HTMLInputElement>("gd-q").value.trim().toLowerCase();
  const words = q.split(/\s+/).filter(Boolean);
  const hit = (p: Page) => words.every((w) => `${p.title} ${p.words}`.toLowerCase().includes(w));
  let html = "";
  for (const g of GROUPS) {
    const list = PAGES.filter((p) => p.group === g && hit(p));
    if (!list.length) continue;
    html += `<p class="gd-grp">${g}</p>` + list.map((p) => `<a data-go="${p.id}" class="${p.id === cur ? "sel" : ""}">${esc(p.title)}</a>`).join("");
  }
  $("gd-toc").innerHTML = html || `<p class="gd-none">Nessun argomento per «${esc(q)}».</p>`;
}

/** Apre la Guida su una pagina (dal «?» di una scheda o di un overlay) */
export function openGuide(id: string) {
  document.querySelector<HTMLElement>('.tab[data-tab="guida"]')?.click();
  show(id);
}

export function initGuida() {
  // i comandi a voce possono aggiungere frasi alla ricerca
  voice().then((list) => {
    const p = PAGES.find((x) => x.id === "serena-comandi");
    if (p) p.words += " " + list.flatMap((c) => c.phrases).join(" ");
  });
  $("gd-q").addEventListener("input", drawToc);
  $("gd-q").addEventListener("keydown", (e) => {
    if (e.key === "Enter") $("gd-toc").querySelector<HTMLElement>("[data-go]")?.click();
  });
  $("pane-guida").addEventListener("click", (e) => {
    const a = (e.target as HTMLElement).closest<HTMLElement>("[data-go]");
    if (a) show(a.dataset.go!);
  });
  // «?» accanto al titolo di ogni scheda
  const TAB_PAGE: Record<string, string> = { pista: "tab-pista", overlay: "tab-overlay", voce: "tab-voce", cruscotto: "tab-cruscotto", replay: "tab-replay", coll: "tab-coll" };
  for (const [tab, page] of Object.entries(TAB_PAGE)) {
    const h = document.querySelector(`#pane-${tab} > h2.d`);
    if (!h) continue;
    const b = document.createElement("button");
    b.type = "button";
    b.className = "help-q";
    b.textContent = "?";
    b.title = "Apri la Guida su questa scheda";
    b.addEventListener("click", () => openGuide(page));
    h.append(b);
  }
  // «?» degli overlay (scheda Overlay) e del popup del tasto destro
  window.addEventListener("guida", (e) => openGuide((e as CustomEvent<string>).detail));
  listen<string>("show-guide", (e) => openGuide(e.payload)).catch(() => {});
  show("start");
}
