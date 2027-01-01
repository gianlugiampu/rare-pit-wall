import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { initOverlaySettings } from "./overlay-settings";
import { pickBest, renderHighlight } from "./highlight";
import { initCruscotto } from "./cruscotto";
import { initGuida } from "./guida";
import { initAssetto } from "./assetto";

const SITE = "https://rareprojectmotorsport.com";

type Status = {
  iracing: boolean; onTrack: boolean; track: string; car: string; session: string;
  lap: number; position: number; fuelL: number; fuelLaps: number | null; incidents: number; speedKmh: number; gear: number;
  result: string | null;
  live: { on: boolean; manual: boolean; auto: boolean; text: string; messages: string[] };
};
type AppState = { paired: boolean; driver: string | null; version: string; status: Status; dashUrl: string | null; dashQr: string | null; liveAuto: boolean };

type Moment = { key: string; kind: string; car: string; carNumber: string; text: string; lap: number; t: number; opp?: boolean };
type RaceMoments = { subsession: number; sessionNum: number; track: string; moments: Moment[]; sessionType?: string };
const ICON: Record<string, string> = { start: "🚦", overtake: "⬆️", lost: "⬇️", offtrack: "⚠️", incident: "💥", fastlap: "⏱️", fastest: "🟣", battle: "⚔️", lastlap: "🏳️", finish: "🏁", mark: "📌" };

let lastRace: RaceMoments | null = null;
// B4: filtro dei momenti (tutti, solo team, avversari)
let momFilter = "all";
document.querySelectorAll<HTMLButtonElement>("#mom-filter button").forEach((b) =>
  b.addEventListener("click", () => {
    momFilter = b.dataset.f ?? "all";
    document.querySelectorAll("#mom-filter button").forEach((x) => x.classList.toggle("sel", x === b));
    loadMoments();
  }),
);
async function loadMoments() {
  const r = await invoke<RaceMoments | null>("get_moments");
  lastRace = r;
  $("clips").hidden = !r || !r.moments.length;
  $("hl").hidden = !r || !r.moments.length;
  const badge = $("tab-mom");
  badge.hidden = !r || !r.moments.length;
  badge.textContent = String(r?.moments.length ?? 0);
  const list = $("mom-list");
  if (!r || !r.moments.length) {
    $("mom-head").textContent = "Nessun momento ancora: in gara si segnano da soli; in prova e qualifica con «segna questo momento» (tasto o voce).";
    list.innerHTML = "";
    return;
  }
  const kind: Record<string, string> = { Race: "Gara", Practice: "Prova", "Open Qualify": "Qualifica", "Lone Qualify": "Qualifica", Qualify: "Qualifica", Warmup: "Warmup", "Offline Testing": "Test" };
  $("mom-head").textContent = `${kind[r.sessionType ?? "Race"] ?? r.sessionType ?? "Gara"} · ${r.track} · ${r.moments.length} moment${r.moments.length === 1 ? "o" : "i"}`;
  list.innerHTML = "";
  // P6b: momenti che hanno già la clip registrata → pulsante «Discord»
  const files = await invoke<Record<string, string>>("clip_files");
  const hasOpp = r.moments.some((m) => m.opp);
  $("mom-filter").hidden = !hasOpp;
  const shown = r.moments.filter((m) => !hasOpp || momFilter === "all" || (momFilter === "opp" ? m.opp : !m.opp));
  for (const m of shown) {
    const li = document.createElement("li");
    if (m.opp) li.className = "opp";
    // P6b: casella per scegliere i momenti da trasformare in clip
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.className = "clip-pick";
    cb.dataset.t = String(m.t);
    cb.dataset.car = m.carNumber;
    cb.dataset.key = m.key;
    li.append(cb);
    const span = document.createElement("span");
    span.innerHTML = `${ICON[m.kind] ?? "•"} giro ${m.lap} · <b></b> `;
    (span.querySelector("b") as HTMLElement).textContent = m.car;
    span.append(m.text);
    if (m.opp) span.insertAdjacentHTML("beforeend", ` <span class="opp-tag">avversario</span>`);
    const btn = document.createElement("button");
    btn.textContent = "Vai";
    btn.addEventListener("click", () => invoke("jump_to_moment", { sessionNum: r.sessionNum, t: m.t, carNumber: m.carNumber }));
    li.append(span, btn);
    if (files[m.key]) {
      const d = document.createElement("button");
      d.className = "ghost";
      d.textContent = "Discord";
      d.title = "Manda la clip di questo momento sul canale Discord del team";
      d.addEventListener("click", async () => {
        d.disabled = true;
        d.textContent = "Invio…";
        try {
          d.textContent = await invoke<string>("send_clip", { key: m.key, text: `🎬 **${m.car}** · giro ${m.lap} · ${m.text} · ${r.track}` });
        } catch (err) {
          d.textContent = "Riprova";
          d.disabled = false;
          $("clip-msg").textContent = String(err);
        }
      });
      li.append(d);
    }
    list.append(li);
  }
}

type EngSettings = { enabled: boolean; voice: string | null; volume: number; fuel: boolean; laptime: boolean; gaps: boolean; flags: boolean; race: boolean; strategy: boolean; coach: boolean; coachRef: string; beep: boolean; beepPractice: boolean; beepQuali: boolean; beepRace: boolean; autoPit: boolean; autoPitTyres: string; autoPitMargin: number; discover: boolean; rally: boolean; chain: boolean; pitAnalysis: boolean; matePits: boolean; plans: boolean; mustStops: string; handling: boolean; handlingRep: boolean; focus: string; outDevice: string; spotter: boolean; speed: number; short: boolean; info: number; simhub: boolean; style: string; radio: string; straights: boolean };
type VoiceStatus = { state: string; percent: number; message: string };
type EngState = { settings: EngSettings; voices: { id: string; name: string }[]; voiceStatus: VoiceStatus };
const FLAGS = ["enabled", "laptime", "fuel", "gaps", "flags", "race", "strategy", "coach", "beep", "discover", "rally", "chain", "pitAnalysis", "matePits", "plans", "handling", "handlingRep", "spotter", "short", "simhub", "straights"] as const;
const BEEPS = [["beepPractice", "e-beep-practice"], ["beepQuali", "e-beep-quali"], ["beepRace", "e-beep-race"]] as const;

const $ = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const num = (x: number, d = 1) => x.toFixed(d).replace(".", ",");

// idea 46 (3/12/2026): novità in italiano semplice, mostrate una volta dopo l'aggiornamento
const NOVITA: Record<string, string[]> = {
  "0.88.0": [
    "Assetto, nuovo tasto «Mostra sopra il garage»: un riquadro sopra iRacing ti dice una regolazione alla volta, con il valore da mettere e quello di adesso. Dopo Apply passa da solo alla voce dopo, e alla fine si chiude.",
    "Funziona con il Setup di partenza e con la modifica in prova. Se un valore non si può mettere, «Salta questa voce» lo manda in fondo.",
  ],
  "0.87.0": [
    "Tre GTP nella scheda Assetto: Porsche 963, BMW M Hybrid V8 e Ferrari 499P. Lasci un commento, la telemetria controlla e «Cosa cambio?» propone una modifica alla volta.",
    "Per le stesse auto ci sono il setup di partenza a setup libero e la memoria del team, con i setup dei compagni sulla stessa pista.",
    "Della Ferrari 499P il manuale di iRacing non c'è: niente consigli su barre antirollio, ammortizzatori e puntone dietro. Se in pista un consiglio va al contrario, dillo a Gianluca.",
  ],
  "0.86.0": [
    "Altre cinque GT3 nella scheda Assetto: Ford Mustang, Acura NSX EVO 22, Mercedes-AMG 2020, McLaren 720S EVO e BMW M4 EVO. Lasci un commento, la telemetria controlla e «Cosa cambio?» propone una modifica alla volta.",
    "Per le stesse auto ci sono il setup di partenza a setup libero e la memoria del team, con i setup dei compagni sulla stessa pista.",
    "Dove il manuale di iRacing è vecchio o si contraddice non c'è consiglio: barre e ammortizzatori della BMW, barra anteriore della McLaren, ABS della Mercedes. Se in pista capisci il verso, dillo a Gianluca.",
  ],
  "0.85.0": [
    "Ferrari 296 GT3 adattata al garage di oggi: «Cosa cambio?», setup di partenza e memoria del team leggono di nuovo tutti i valori. Le altezze si scrivono in mm, e nella scheda ci sono anche lo spazio dai tamponi e la misura delle barre.",
    "Porsche 911 GT3 R, Lamborghini Temerario e Ferrari 296: il setup di partenza impara anche dai file di telemetria già sul PC. Prima li saltava, al primo avvio li rilegge.",
    "Ferrari 296: iRacing ha cambiato gli ammortizzatori dopo il suo manuale. Se una modifica fa il contrario di quello che c'è scritto, scrivilo nel commento.",
  ],
  "0.84.0": [
    "Lamborghini Temerario GT3 nella scheda Assetto: lasci un commento, la telemetria controlla e «Cosa cambio?» propone una modifica alla volta tra ala, altezze, molle, freni, ABS, controllo di trazione e differenziale.",
    "Lamborghini Temerario, setup di partenza a setup libero e memoria del team: i valori da mettere nel garage, due basi da provare sulle piste nuove e i setup dei compagni sulla stessa pista.",
    "Per barre e ammortizzatori della Temerario non ci sono ancora consigli: se in garage hai visto se il numero più alto è più rigido o più morbido, dillo a Gianluca.",
  ],
  "0.83.0": [
    "Porsche 911 GT3 R (992) nella scheda Assetto: lasci un commento, la telemetria controlla e «Cosa cambio?» propone una modifica alla volta. Dopo la prova confronta i giri prima e dopo.",
    "Porsche 911 GT3 R, setup di partenza a setup libero e memoria del team: i valori da mettere nel garage, presi dai setup che hai già usato, e quelli dei compagni sulla stessa pista.",
    "Ferrari 296 GT3: iRacing ha cambiato il garage delle GT3 e la scheda Assetto della Ferrari va ancora adattata. Se ti propone valori di giugno 2025, non usarli.",
  ],
  "0.82.0": [
    "Ferrari 296 GT3, la prima GT3 nella scheda Assetto: lasci un commento, la telemetria controlla e «Cosa cambio?» propone una modifica alla volta, dall'ala all'ABS. Dopo la prova confronta i giri prima e dopo.",
    "Ferrari 296 GT3, setup di partenza a setup libero: i valori da mettere nel garage, presi dai setup che hai già usato. Su una pista nuova trovi due basi. Finché ne conosce una sola, la più scarica la calcola il programma: due gradi di ala in meno.",
    "Ferrari 296 GT3, memoria del team: condividi il tuo setup e trovi quelli dei compagni sulla stessa pista.",
  ],
  "0.81.0": [
    "Memoria del team anche per Ligier JS P320 e Super Formula Lights: condividi il tuo setup, trovi quelli dei compagni sulla stessa pista e nel consiglio vedi com'è andata agli altri. Ogni auto ha la sua memoria.",
    "Setup comprati più protetti: i valori restano sul tuo PC anche se li ritocchi in modo diverso tra destra e sinistra.",
  ],
  "0.80.0": [
    "Setup di partenza anche per la Super Formula Lights, a setup libero: i valori da mettere nel garage, presi dai setup che hai già usato. Su una pista nuova trovi due basi da provare, più carico e più scarico.",
    "iRacing in italiano: il programma ora legge anche le voci del garage scritte a parole («Media», «Posizione 2», «DF alto»). Prima, con la Super Formula Lights, mancava il consiglio sulla barra posteriore.",
  ],
  "0.79.0": [
    "Setup di partenza anche per la Ligier JS P320, a setup libero: nella scheda Assetto trovi i valori da mettere nel garage, e il programma controlla se sono giusti.",
    "Ligier su una pista nuova: due basi da provare, più carico e più scarico, e il programma confronta i giri. Finché non c'è un setup più scarico già usato, la seconda la calcola il programma seguendo il manuale: è da provare.",
  ],
  "0.78.0": [
    "Telemetria con Garage 61 acceso: Garage 61 cancella il file pochi secondi dopo l'uscita e la scheda Assetto restava senza dati. Ora Rare Pit Wall lo legge lo stesso.",
    "Commento lasciato prima di partire, per esempio in griglia: ora vale per l'uscita che segue, se il setup è lo stesso.",
    "Sul sito, nella pagina Setup, ora ci sono i commenti dei piloti, cosa dice la telemetria e la memoria del team.",
  ],
  "0.77.0": [
    "Consiglio di assetto anche per la Super Formula Lights: lasci un commento, la telemetria controlla e nella scheda Assetto «Cosa cambio?» propone una modifica alla volta, quasi sempre con il valore preciso da mettere.",
    "Super Formula Lights: tolto il falso avviso «Molto bassa davanti». Quest'auto corre sempre bassissima: il programma controlla l'altezza dietro, e davanti vale quello che senti tu.",
  ],
  "0.76.0": [
    "Consiglio di assetto anche per la Ligier JS P320: lasci un commento, la telemetria controlla e nella scheda Assetto «Cosa cambio?» propone una modifica alla volta. Dopo la prova confronta i giri prima e dopo.",
    "Ligier: quando il manuale non dice di quanto si muove una regolazione, il programma ti chiede di mettere il valore subito sopra o subito sotto e legge da solo quello nuovo. Setup di partenza e memoria del team restano per la FIA F4.",
  ],
  "0.75.0": [
    "Memoria del team, per ora solo FIA F4: puoi condividere il tuo setup con i compagni e partire dal loro. Nel consiglio vedi com'è andata la stessa modifica agli altri piloti, e quelle che funzionano salgono per prime. I setup comprati restano sul tuo PC. Si accende quando è pronta la parte sul sito: fino ad allora quello che condividi aspetta sul tuo PC.",
    "Setup di partenza, per ora solo FIA F4 a setup libero: nella scheda Assetto trovi tutti i valori nell'ordine del garage, il programma legge quelli che hai messo e ti dice quali correggere. Tre versioni: gara, qualifica e sicura. Su una pista nuova ti propone due basi da provare e poi le confronta.",
    "Confronto tra due setup, per ora solo FIA F4: dopo una modifica il programma mette a confronto i giri prima e dopo e dice se è servita, con il dettaglio curva per curva. Se le differenze sono quelle normali lo dice: «non si può dire». Anche a voce: «com'è andata?», «la tengo», «torno a prima».",
    "Consiglio di assetto, per ora solo FIA F4: nella scheda Assetto «Cosa cambio?» propone una modifica alla volta, con il perché e cosa puoi perdere. La provi, dici se va meglio, e se no passa alla strada dopo. Anche a voce: «cosa cambio?», «perché?», «meglio», «uguale», «peggio».",
    "Diagnosi dell'assetto: con la telemetria di iRacing accesa, quando esci dall'auto la scheda Assetto dice dove l'auto sottosterza o sovrasterza, dove blocca e pattina, le altezze e le gomme, e se i tuoi commenti si vedono anche nei dati. Servono almeno 3 giri puliti.",
    "File di telemetria: un tasto nella scheda Assetto legge quelli che hai sul PC, tiene un riassunto di ogni uscita e libera lo spazio. Può farlo anche da solo dopo ogni uscita.",
    "Coach: sottosterzo e sovrasterzo misurati meglio. Prima nelle curve lente diceva sovrasterzo quasi sempre.",
    "Nuova scheda Assetto: tocca la curva, di' cosa fa l'auto (sottosterza, sovrasterza, tocca il fondo…) e salva. Il commento resta legato al setup con cui hai girato e arriva sul sito, pagina Setup, appena quella parte è pronta. Anche a voce («curva 5, sottosterza in uscita») o dal nuovo riquadro ai box «Com'è l'auto?», con tre tasti del volante.",
    "Ingegnere: in gara usa le stesse posizioni e gli stessi distacchi della Classifica, aggiornati nel momento in cui parla. Prima a volte erano quelli del giro precedente.",
    "Classifica: posizioni giuste anche nei primi secondi di gara, quando la griglia è a cavallo del traguardo o si parte dai box, e quando fai ripartire una gara contro l'AI.",
    "Corretto: in gara la Classifica ordinava per giro migliore. Con l'ultimo aggiornamento di iRacing il programma credeva di essere in prova, anche per ingegnere, strategia e storia della gara.",
    "Regia per le dirette (scheda Overlay → Per la diretta): una sola sorgente in OBS e scegli tu cosa va in onda, dal secondo schermo o dal telefono. Scene pronte, auto inquadrata, scritta a mano e tre grafiche nuove: attesa con conto alla rovescia, classifica a tutto schermo e scritta.",
    "Strategia dal vivo: in gara due piani di sosta sempre pronti (per esempio una o due soste), ricalcolati a ogni giro. Serena parla solo se l'altro fa guadagnare almeno 3 secondi o una posizione, e decidi tu: «cambia piano», «piano uno», «piano due» o un tasto; «strategia» per sentire il piano. Li vedi in due righe nello Stratega oppure nel nuovo overlay «Strategia» (scheda Overlay). Le soste obbligatorie si scelgono nella scheda Voce.",
    "Ingegnere di pista più realistico (scheda Voce): effetto radio leggero con il click del tasto, carattere a scelta (Calmo e professionale o Secco tipo F1), frasi sempre diverse e ogni tanto il tuo nome.",
    "Serena aspetta i rettilinei per i messaggi normali (al massimo 7 secondi): niente chiacchiere in frenata. Spotter e pericoli restano immediati e gli avvisi urgenti sono un po' più forti.",
    "Distacchi oltre i 10 secondi detti in secondi interi («12 secondi»).",
    "Serena conosce meglio macchina e gara: allarmi del motore (acqua, olio, motore spento), consumo delle gomme quando ti fermi ai box, bandiera blu con il numero di chi arriva, bandiera bianca, chi hai dietro alla ripartenza, sorpassi col numero («Passato il 7») e quanto ti è costato un errore.",
    "Muretto box: briefing un minuto prima del via (partenza, giri, benzina, limite incidenti), avviso di undercut e overcut quando chi ti precede o ti segue si ferma, riassunto dello stint quando rientri ai box.",
    "Primo e doppiaggi: quanto è lontano il primo della tua classe, quando sta per doppiarti (e il giro in meno da fare), i doppiati davanti a te e il settore dove li prendi. A voce: «quanto è il primo», «doppiati».",
    "Gare a squadre: Serena segue il cambio pilota con il piano dei turni del sito (pagina Strategia). Avvisa chi guida e chi aspetta, e a chi sale riassume la gara. A voce: «cambio pilota», «quando tocca a me». Corretto: chi aspettava il turno scriveva sopra i dati dal vivo di chi guidava.",
    "Serena in gara: gioco di squadra con il compagno vicino (chi è più veloce, quando restare in scia), errori che si ripetono nella stessa curva con la causa, dove sbaglia chi hai davanti, un consiglio del Coach ogni tanto quando sei solo in pista, silenzio con un'auto affiancata e saluto di fine gara diverso per vittoria, podio, rimonta o gara storta.",
    "Comandi a voce liberi: non serve più la frase esatta. «Senti, quanta benzina mi rimane?» o «ma quello dietro mi sta prendendo?» funzionano, sempre senza internet.",
    "Storia della gara: il programma salva le posizioni di tutte le auto a ogni giro e le soste. Sul sito, nella pagina della gara, diventano un grafico. Basta un pilota del team con il programma acceso fino alla fine.",
    "Analisi della gara: a fine gara il sito ti dice dove hai lasciato secondi, quali posizioni erano alla portata e dove arrivavi fermandoti in un altro giro. È nella pagina della gara, in area piloti. Serve un pilota del team con il programma acceso fino alla fine.",
    "Muretto sul telefono: la pagina Pit wall del sito, aperta dal telefono, mostra classifica, distacchi e auto vicine dal vivo. Basta che chi guida abbia il pit wall dal vivo acceso.",
    "Copia delle impostazioni: ora c'è anche il cruscotto e puoi scegliere il file portato da un altro PC (scheda Collegamento).",
    "Box dei compagni: Serena dice quando un compagno entra ai box, quanto si è fermato e dove rientra; se è collegato al pit wall dal vivo anche i litri messi e quando sta per fermarsi. A voce: «box dei compagni».",
    "Modalità spotter: da spettatore Classifica, Relative, Benzina e Sessione sono viste dalla parte di un compagno. Con il tasto View (scheda Comandi) passi al compagno successivo e cambia anche la telecamera di iRacing. Nuova «Finestra da muretto» per il secondo schermo (scheda Overlay), con i messaggi che Serena legge al pilota.",
    "Danni: Serena dice i secondi di riparazione, le riparazioni veloci che restano e, dopo un giro, quanto perdi e se conviene ripararla. Pioggia: quando la pista si bagna o si asciuga ti dice quando cambiare gomme e quanti litri mettere. Impostazioni a voce: «non dirmi i tempi», «dimmi solo le cose importanti», «parla di più in gara», «radio più forte», «parla corto»… Serena conferma e se lo ricorda.",
    "Partenza: nel giro di formazione la tua posizione e il consiglio per il via; dopo il primo giro quante posizioni hai fatto e chi hai intorno. Qualifica: «giro di lancio» uscendo dai box, poi a ogni giro la posizione, il distacco dal primo e se c'è tempo per un altro tentativo. Memoria della pista: l'ultima gara qui (posizione e giro migliore), il confronto col passo di oggi e la curva dove esci più spesso.",
    "Safety car: Serena ti dice se conviene fermarti subito (la sosta costa meno), quanti litri e se cambiare le gomme. Settori: ogni 4 giri, se lotti con qualcuno, dove lui è più veloce e dove puoi attaccarlo; a voce «dove lo attacco». Pista più calda o più fresca: cosa cambia per l'aderenza.",
    "Messaggi del team preparati sul sito (pagina Pit wall → «Messaggi per Serena»): Serena li dice in gara al giro scelto («Dal muretto, …»). Serve il pit wall dal vivo acceso.",
    "Incidenti: Serena dice subito i contatti («Contatto, più 4: sei a 8 su 17»), avvisa a metà del limite, a 5 e a 2. A voce: «quanti incidenti ho». «Ce la faccio a prenderlo?»: quando prendi chi è davanti o che tempo ti serve. A fine gara il debrief: incidenti, soste, consumo, passo medio e costanza.",
    "Consiglio per la sosta: a 10 e 5 giri di benzina Serena ti dice quando fermarti, quanti litri mettere e se cambiare le gomme (calo del passo contro il tempo della sosta). Chiedilo quando vuoi: «cosa faccio al box», «quanti litri metto», «cambio le gomme».",
    "Dialogo con Serena: «e quello davanti?», «e quello dietro?», «e poi?» (continua dall'ultima domanda); conferma ogni comando («Ricevuto, …»).",
    "Comandi che cambiano il piano, a voce o su un tasto: «box questo giro» (te lo ricorda prima dell'entrata), «resto fuori», «piano risparmio» (piano B: consumo e obiettivo a ogni giro) e «piano attacco» (piano A).",
    "Nuovo nella scheda Collegamento: «Ricevi le versioni beta» per provare le novità prima degli altri.",
  ],
  "0.74.0": [
    "Gara riconosciuta di nuovo: dall'aggiornamento di iRacing dell'8 dicembre il programma scambiava la gara per una prova, quindi la Classifica ordinava per giro migliore invece che per posizione. Corretto; torna a funzionare anche il registro della gara.",
  ],
  "0.73.0": [
    "Classifica, Relativo e Mappa: in prova e in qualifica la posizione è il posto per giro migliore, quindi i numeri sono sempre in fila (prima si vedeva quella di iRacing, che non seguiva l'ordine).",
  ],
  "0.72.0": [
    "Registro della gara: durante la gara il programma annota ogni 5 secondi le posizioni della Classifica e quelle di iRacing. Se vedi posizioni strane, dopo la gara vai in Collegamento → «Mostra il registro dell'ultima gara» e manda il file a Gianluca su Discord.",
  ],
  "0.71.0": [
    "Cruscotto: la nuova pagina Coach (prossima curva, metri alla frenata, frase di Serena) e 10 caselle del Coach: chi ti raggiunge, benzina da mettere, consiglio, nomi di chi è davanti e dietro… La trovi in fondo alle pagine; puoi spuntare «Pagina Coach» su qualsiasi pagina.",
    "Cruscotto: «Esporta su SimHub» crea in SimHub due cruscotti uguali al telefono, «Rare Pit Wall - Il mio cruscotto GT» e «… Formula». Premi di nuovo dopo ogni modifica.",
  ],
  "0.70.0": [
    "Cruscotti SimHub del team: nella scheda Collegamento il pulsante «Installa i cruscotti in SimHub» mette in SimHub 6 cruscotti (Rare, Realistic e Simple, per GT e Formula) con le pagine Guida, Tempi, Strategia e la nuova Coach, insieme al carattere Good Timing. Come si usano nella Guida, pagina «SimHub».",
  ],
  "0.69.0": [
    "SimHub: nella scheda Collegamento la casella «Manda i dati a SimHub» (serve SimHub 9.13.9 o più nuovo). Coach, distacchi, chi ti raggiunge, benzina, messaggi del box e frasi di Serena diventano dati «External.RarePitWall» da mettere nei cruscotti e sullo schermo del volante. Elenco nella Guida, pagina «SimHub».",
  ],
  "0.68.0": [
    "Disposizioni del team: in «Sposta overlay» il pulsante «Condividi col team»; le disposizioni dei compagni sono in «Copia da… → Dal team» e sul sito (pagina Pit wall → «Usa»).",
    "Coach, la causa vera: quando perdi in una curva ti dice da dove nasce (frenata presto, minimo lento) e quanto ti costa fino all'uscita. Si spegne nella scheda Voce.",
    "Riferimento della settimana: per la serie official il team sceglie un giro sul sito e il Coach lo carica da solo (scheda Voce → Riferimento: della settimana).",
    "Overlay nuovi: «Ingresso e uscita box» (ingresso, corsia, fermo e uscita contro il tuo meglio, anche a voce) e «Dove ti raggiungono» (in quale curva ti prende la classe più veloce o prendi un doppiato, Serena lo dice un giro prima).",
    "Leghe: se il campionato ha le classi scritte sul sito (Pro, Am… per numero di gara), Classifica, Relative e Mappa le usano nelle gare di lega.",
  ],
  "0.67.0": [
    "Overlay nuovi (spenti di base, si accendono dal sito o da «Overlay»): Luci di cambiata, Dato a scelta (tre riquadri con il valore che vuoi: temperature, pressioni, freni, mappe…), Avviso giro più veloce e Testa a testa (i tuoi settori contro chi precede e chi segue).",
    "Prossima curva: nota della curva da 1 (tornante) a 6 (quasi dritta), disegno della curva e la curva dopo. Nella scheda Voce puoi sentire la nota anche nella modalità Scoperta.",
    "Frenata: cartelli 150-100-50 sulla barra, barra verticale a scelta.",
    "Coach: a fine giro dice anche dove hai sottosterzo o sovrasterzo (e se si ripete nella stessa curva, che può essere l'assetto).",
    "Coach: focus della sessione (frenata, velocità in curva, gas, marce o assetto) e giro di riferimento da un file CSV di Garage61.",
  ],
  "0.66.0": [
    "Relative, Classifica e Mappa rifatte con un cronometro nuovo: il programma segna quando ogni auto passa su 200 punti del giro, come il cronometraggio delle gare vere. Distacchi giusti anche ai box, nei giri di uscita e con più classi.",
    "Classifica dal vivo: in gara l'ordine cambia nel momento del sorpasso, non più solo al traguardo. Le auto si aggiornano 30–60 volte al secondo (prima 10).",
    "Colonne nuove: gomme montate, uscite di pista, ultimi 3 giri a quadratini colorati, giri di differenza, stint e freccia del sorpasso.",
    "Stima dell'iRating corretta: prima restava vuota prima del via e in ritardo di un giro, ora usa l'ordine dal vivo.",
    "Mappa: stile «nastro» con i settori sopra, mini mappa che gira con te e freccia del vento.",
    "Più precisi anche Stratega, Andamento dei distacchi, Cartello del box, «Arriva qualcuno» e le grafiche per la diretta (OBS).",
  ],
  "0.65.0": [
    "Pronto per la nuova stagione di iRacing (2027 Season 1): il programma legge il nuovo formato delle informazioni di sessione. A fine gara i risultati arrivano di nuovo da soli sul sito e i nomi con gli accenti (piloti e piste) si leggono giusti.",
  ],
  "0.64.0": [
    "Etichette degli avversari: dal sito (pagina «Avversari») il team segna un pilota come pulito, pericoloso, veloce o attento. Relative e Classifica le mostrano accanto al nome, con la nota del pilota più vicino.",
    "Momenti degli avversari nella scheda Replay: fuori pista, danni, bandiera nera e giri più veloci del team. Filtro Tutti / Solo team / Avversari.",
    "Il programma manda al sito la lunghezza della pista: serve per il contachilometri nella pagina del pilota.",
  ],
  "0.63.0": [
    "Cinque overlay nuovi (si accendono dalla scheda Overlay):",
    "Aiuto ai box: in corsia box i metri alla piazzola e la velocità sul limite; quando riparti temperatura e usura delle gomme.",
    "Andamento dei distacchi: giro dopo giro quanto sei lontano da chi ti precede e da chi ti segue, e quanto si guadagna a giro.",
    "Direzione gara: bandiere e avvisi scritti in chiaro (gialla con l'auto fuori pista, safety car, avvertimenti, incidenti).",
    "Delta lungo il giro: il delta disegnato su tutto il giro, con le curve dove perdi di più.",
    "Velocità in curva: la tua velocità minima in ogni curva contro il riferimento del Coach.",
  ],
  "0.62.0": [
    "Quattro overlay nuovi (si accendono dalla scheda Overlay):",
    "Forza G: la forza che senti in curva, in frenata e in accelerazione, con il picco. Si azzera con un tasto (scheda Comandi).",
    "Grafico dei tempi: un punto per ogni tuo giro della sessione, più in basso è più veloce.",
    "Pista in linea: la pista srotolata in una striscia con le auto come pallini.",
    "Avviso di chi arriva: compare quando dietro arriva una classe più veloce o chi ti sta per doppiare.",
  ],
  "0.61.0": [
    "Ogni overlay ha «Quando si vede»: sempre, solo quando sei in macchina o solo in garage.",
    "Relative: auto ai box sbiadite, «OUT» sul giro di uscita e, se vuoi, la distanza in metri.",
    "Classifica: righe minime sempre visibili, intestazione della classe con SOF, ultimo giro viola/verde per 5 secondi, ordine delle colonne e formato dei tempi a scelta.",
    "Benzina: scegli la media (ultimi 5, ultimi 10, tutti i giri o il peggiore); i giri con la safety car non contano.",
    "Delta e Tempi: al traguardo il giro appena fatto resta 5 secondi. Radar: i metri dell'auto più vicina.",
    "Pedali e Gas e freno: tratto giallo quando lavora l'ABS e quanta parte del giro fai a gas pieno. Tempo che resta: barra e giri o tempo.",
    "Soprannomi: nelle impostazioni degli overlay puoi dare un soprannome a qualsiasi pilota.",
  ],
  "0.60.0": [
    "Classifica e Relative: prima del via in gara mostrano la posizione in griglia vera. Prima comparivano posizioni sbagliate (l'ordine interno delle auto di iRacing).",
  ],
  "0.59.0": [
    "Classifica e Relative: ora c'è anche l'ultimo giro degli altri piloti quando è sporco (con un'uscita di pista). iRacing non dà quel tempo: lo cronometra il programma e lo mostra in rosso.",
  ],
  "0.58.0": [
    "Mappa più precisa: le auto stanno al centro della pista e non più sul bordo esterno. Dopo il tuo primo giro pulito la mappa si tara sulla tua traiettoria e capisce da sola il verso di percorrenza; il giro va sul sito e i compagni hanno la mappa già tarata.",
    "Mappa più chiara: colori di classe, bordo giallo sul primo della tua classe, verde su chi ti precede e rosso su chi ti segue, auto ai box sbiadite, auto ferma o fuori pista che lampeggia in giallo.",
    "Mappa: in gara il cerchio «BOX» mostra dove rientreresti fermandoti adesso; settori colorati del tuo ultimo giro; pallini più piccoli sulle piste lunghe; nuova vista «Mini mappa che ti segue» con lo zoom.",
    "Serena in gara: ti dice se chi ti precede o chi ti segue prende una penalità, un avvertimento o ha danni, e se va fuori pista (in quale curva).",
  ],
  "0.57.0": [
    "Classifica: quando entri in una sessione già iniziata vedi subito i tempi e le posizioni degli altri piloti, non solo quelli fatti da quando sei entrato.",
    "Bandiera blu: in partenza e nei primi giri non compare più per sbaglio. Esce solo se dietro di te c'è davvero chi ti doppia o un'auto di una classe più veloce.",
    "Scheda «Voce»: nuova scelta «Quanto parla Serena». Poco (solo le cose importanti), Normale, oppure Tanto, con i distacchi a ogni giro, lo scarto dal tuo giro migliore e i settori più spesso.",
  ],
  "0.56.0": [
    "Scheda «Voce»: nel riquadro «Le tue frasi» scrivi come diresti tu un comando (es. «quanto carburante mi resta») e Serena lo capisce. Il programma controlla subito che le parole siano riconosciute.",
    "«Sposta» fuori da iRacing: il nuovo pulsante «+ Aggiungi overlay» apre la lista degli overlay con l'interruttore, per accendere anche quelli spenti senza tornare alla scheda Overlay.",
  ],
  "0.55.0": [
    "Nuova scheda «Guida»: la wiki del programma, con un'immagine e i passi per ogni scheda, ogni overlay e Serena, più le domande frequenti. Si cerca per parola.",
    "Il pulsante «?» accanto al titolo di ogni scheda, nell'elenco degli overlay e nel popup del tasto destro apre la pagina giusta della Guida.",
    "La pagina «Comandi a voce» mostra tutte le frasi che Serena capisce, sempre aggiornata.",
  ],
  "0.54.0": [
    "Nuova scheda «Cruscotto»: scegli come appare il cruscotto sul telefono, con 3 stili (Rare, Realistic e Simple) e un'anteprima dal vivo.",
    "Scegli cosa mostra ogni casella (delta, settori, benzina, distacchi, incidenti, ripartizione, TC, ABS, mappa…) e crea più pagine: sul telefono si cambiano scorrendo col dito.",
    "Un cruscotto per le GT e uno per le Formula: il telefono usa da solo quello giusto per l'auto. Luci di cambiata a barra, a pallini o con tutto lo schermo che lampeggia.",
    "Avvisi a tutto schermo sul telefono: bandiere, limitatore dimenticato in corsia box e benzina quasi finita. Il codice QR ora è in questa scheda.",
  ],
  "0.53.0": [
    "In «Sposta», il pulsante «Copia da…»: la disposizione di un altro preset (overlay accesi, grandezze e posizioni) copiata in quello in uso, per esempio da Formula a GT3.",
    "In «Sposta», tasto destro su un overlay: compare un popup con le sue impostazioni, accanto all'overlay e sempre in primo piano.",
  ],
  "0.52.0": [
    "In «Sposta», tasto destro su un overlay: compare un popup con le sue impostazioni (acceso, sfondo, grandezza, cosa mostrare, nascondi in curva), accanto all'overlay e sempre in primo piano.",
    "Corretto: «Chiudi» in «Sposta» non blocca più il programma, il radar si aggancia come gli altri overlay e i settori del Delta senza sfondo si leggono anche sul cielo.",
  ],
  "0.51.0": [
    "«Sposta» rifatto: preset con nome per GT e Formula (il preferito ★ si usa da solo in iRacing), foto del cruscotto dietro gli overlay quando iRacing è chiuso, specchietto virtuale da non coprire.",
    "Gli overlay si agganciano ai bordi, al centro e agli altri overlay, e non escono mai dallo schermo. Si muove solo quello che clicchi.",
    "Overlay nuovi: «Cartello del box» dopo il traguardo e, per ogni overlay, la casella «Nascondi in curva».",
    "Serena: «Ultimi 3 giri» con quanto recuperare, il tuo nome sui record e a fine gara, la durata della sosta, e il «riassunto» a richiesta (anche da un tasto del volante).",
    "Nella scheda In pista c'è la tua ultima sessione: giri, puliti, migliore, costanza e il consiglio del Coach.",
    "I preset ricordano anche le impostazioni di Serena.",
    "Corretto: «Chiudi» in «Sposta» non blocca più il programma, il radar si aggancia come gli altri overlay e i settori del Delta senza sfondo si leggono anche sul cielo.",
  ],
};

const SESSION: Record<string, string> = {
  Race: "Gara", Practice: "Prove", "Open Qualify": "Qualifica", "Lone Qualify": "Qualifica", Qualify: "Qualifica", "Offline Testing": "Test", Warmup: "Warmup",
};

function showPaired(paired: boolean, driver: string | null) {
  $("pair").hidden = paired;
  $("main").hidden = !paired;
  $("pill").hidden = !paired;
  $("driver").textContent = driver || "pilota";
  $("driver2").textContent = driver || "pilota";
  if (!paired) $<HTMLInputElement>("code").focus();
}

let lastStatus: Status | null = null;
function render(s: Status) {
  lastStatus = s;
  // Pit wall dal vivo
  if (s.live) {
    $<HTMLInputElement>("live-manual").checked = s.live.on;
    $("live-text").textContent = s.iracing ? s.live.text : "Si attiva quando sei in una sessione di iRacing.";
    $("live-msgs").innerHTML = s.live.messages.map((m) => `<li>🔊 ${m.replace(/</g, "&lt;")}</li>`).join("");
  }
  const res = $("result");
  res.hidden = !s.result;
  res.textContent = s.result ?? "";
  res.className = s.result && !s.result.startsWith("✓") && !s.result.startsWith("Invio") ? "msg err" : "msg ok";
  const dot = $("dot");
  $("tab-live").hidden = !s.iracing;
  if (!s.iracing) {
    dot.style.background = "var(--ink600)";
    $("st-text").textContent = "In attesa di iRacing";
    $("waiting").hidden = false;
    $("live").hidden = true;
    return;
  }
  const where = [s.track, s.car, SESSION[s.session] ?? s.session].filter(Boolean).join(" · ");
  dot.style.background = s.onTrack ? "var(--pb)" : "var(--slow)";
  $("st-text").textContent = `${s.onTrack ? "In pista" : "Ai box"}${where ? " · " + where : ""}`;
  $("waiting").hidden = true;
  $("live").hidden = false;
  $("v-lap").textContent = s.lap > 0 ? String(s.lap) : "–";
  $("v-pos").textContent = s.position > 0 ? `P${s.position}` : "–";
  $("v-fuel").textContent = `${num(s.fuelL)} L${s.fuelLaps != null ? ` · ${num(s.fuelLaps)} giri` : ""}`;
  $("v-inc").textContent = `${s.incidents}x`;
  $("v-speed").textContent = `${s.speedKmh} km/h`;
  $("v-gear").textContent = s.gear === -1 ? "R" : s.gear === 0 ? "N" : String(s.gear);
}

/** P15 · schede della finestra unica */
function showTab(id: string) {
  document.querySelectorAll<HTMLElement>(".tab[data-tab]").forEach((t) => t.classList.toggle("sel", t.dataset.tab === id));
  document.querySelectorAll<HTMLElement>(".pane").forEach((p) => p.classList.toggle("sel", p.id === `pane-${id}`));
  if (id === "replay") loadMoments();
}

// Stabilità · errori della finestra nel registro del sito (al massimo 5 per avvio)
let errorsSent = 0;
const reportError = (m: string) => {
  if (errorsSent++ < 5) invoke("report_error", { message: m }).catch(() => {});
};
window.addEventListener("error", (e) => reportError(`${e.message} (${e.filename?.split("/").pop()}:${e.lineno})`));
window.addEventListener("unhandledrejection", (e) => reportError(String(e.reason)));

// impostazioni cambiate dal sito: la finestra si ricarica per mostrarle
listen("settings-from-site", () => location.reload()).catch(() => {});
// profilo di Serena cambiato dal tasto del volante: la scheda Voce mostra le caselle nuove
listen("engineer-changed", async () => {
  const e = await invoke<EngState>("get_engineer");
  for (const k of FLAGS) {
    const el = document.getElementById(`e-${k}`) as HTMLInputElement | null;
    if (el) el.checked = e.settings[k];
  }
}).catch(() => {});

window.addEventListener("DOMContentLoaded", async () => {
  document.querySelectorAll<HTMLElement>(".tab[data-tab]").forEach((t) => t.addEventListener("click", () => showTab(t.dataset.tab!)));
  document.querySelectorAll<HTMLButtonElement>(".subtabs button").forEach((b) =>
    b.addEventListener("click", () => {
      b.parentElement!.querySelectorAll("button").forEach((x) => x.classList.toggle("sel", x === b));
      b.closest(".pane")!.querySelectorAll<HTMLElement>(".sub").forEach((s) => s.classList.toggle("sel", s.id === b.dataset.sub));
    }),
  );
  // menu dell'icona vicino all'orologio («Overlay in gioco…») → si apre la scheda giusta
  listen<string>("show-tab", (e) => showTab(e.payload));
  const st = await invoke<AppState>("get_state");
  // idea 46: novità della versione, una volta sola
  {
    let seen = "";
    try {
      seen = localStorage.getItem("seenVersion") ?? "";
    } catch {
      /* niente */
    }
    const notes = NOVITA[st.version] ?? NOVITA[st.version.split("-")[0]];
    if (notes && seen !== st.version) {
      $("news-v").textContent = `Rare Pit Wall ${st.version}`;
      $("news-list").innerHTML = notes.map((n) => `<li>${n}</li>`).join("");
      $("news").hidden = false;
    }
    $("news-ok").addEventListener("click", () => {
      $("news").hidden = true;
      try {
        localStorage.setItem("seenVersion", st.version);
      } catch {
        /* niente */
      }
    });
  }
  // idea 41: ultima sessione
  type LastSession = { at: number; track: string; car: string; session: string; laps: number; clean: number; best: number | null; sd: number | null; coach: string | null };
  const lapT = (x: number) => `${Math.floor(x / 60)}:${(x % 60).toFixed(3).padStart(6, "0")}`;
  const showLast = async () => {
    const l = await invoke<LastSession | null>("last_session").catch(() => null);
    $("ls-box").hidden = !l;
    if (!l) return;
    const when = new Date(l.at * 1000).toLocaleString("it-IT", { dateStyle: "short", timeStyle: "short" });
    $("ls-head").textContent = `${when} · ${l.track} · ${l.car}${l.session ? ` · ${SESSION[l.session] ?? l.session}` : ""}`;
    $("ls-kv").innerHTML = [
      ["Giri", String(l.laps)],
      ["Puliti", String(l.clean)],
      ["Migliore", l.best ? lapT(l.best) : "–"],
      ["Costanza", l.sd != null ? `± ${l.sd.toFixed(2).replace(".", ",")} s` : "–"],
    ].map(([k, v]) => `<div>${k}<b>${v}</b></div>`).join("");
    $("ls-coach").textContent = l.coach ? `Coach: ${l.coach}` : "";
  };
  showLast();
  listen("last-session", showLast).catch(() => {});
  $("ver").textContent = `v${st.version}`;
  // Cruscotto sul telefono: QR code dell'indirizzo sulla rete di casa (SVG generato dal programma)
  initCruscotto(st.dashUrl);
  initGuida();
  initAssetto();
  if (st.dashUrl && st.dashQr) {
    $("dash").hidden = false;
    $("dash-off").hidden = true;
    $("qr").innerHTML = st.dashQr;
    $("dash-url").textContent = st.dashUrl;
  }
  showPaired(st.paired, st.driver);
  render(st.status);
  listen<Status>("status", (e) => render(e.payload));

  // Se il PC è stato scollegato dal sito, si torna all'abbinamento
  if (st.paired && !(await invoke<boolean>("check_pairing"))) showPaired(false, null);

  $("pair-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const code = $<HTMLInputElement>("code").value.trim();
    const msg = $("pair-msg");
    if (code.length !== 6) {
      msg.className = "msg err";
      msg.textContent = "Il codice ha 6 caratteri.";
      return;
    }
    const btn = $<HTMLButtonElement>("pair-btn");
    btn.disabled = true;
    msg.className = "msg";
    msg.textContent = "Collego…";
    try {
      const driver = await invoke<string>("pair", { code });
      msg.className = "msg ok";
      msg.textContent = "Collegato ✓";
      showPaired(true, driver);
    } catch (err) {
      msg.className = "msg err";
      msg.textContent = String(err);
    } finally {
      btn.disabled = false;
    }
  });
  // Ingegnere a voce: impostazioni salvate sul PC a ogni modifica
  const eng = await invoke<EngState>("get_engineer");
  const sel = $<HTMLSelectElement>("e-voice");
  sel.innerHTML = eng.voices.map((v) => `<option value="${v.id}">${v.name.replace(/^Microsoft /, "")}</option>`).join("") || "<option>Nessuna voce trovata</option>";
  sel.value = eng.settings.voice ?? "serena";
  // Stato della voce Serena (si scarica da sola la prima volta)
  const showVoice = (v: VoiceStatus) => {
    const wantsSerena = sel.value === "serena";
    $("v-status").textContent = !wantsSerena ? "" : v.state === "scarico" ? `${v.message} ${v.percent}%` : v.state === "pronta" ? "✓ Voce Serena pronta" : v.state === "errore" ? v.message : "La voce Serena non è ancora scaricata: intanto parla la voce di Windows.";
    $("v-install").hidden = !wantsSerena || v.state === "scarico" || v.state === "pronta";
  };
  showVoice(eng.voiceStatus);
  setInterval(async () => showVoice((await invoke<EngState>("get_engineer")).voiceStatus), 1000);
  $("v-install").addEventListener("click", () => invoke("install_voice"));
  $<HTMLInputElement>("e-volume").value = String(eng.settings.volume);
  const showSpeed = () => ($("e-speed-v").textContent = `${$<HTMLInputElement>("e-speed").value}%`);
  $<HTMLInputElement>("e-speed").value = String(eng.settings.speed ?? 100);
  showSpeed();
  $("e-speed").addEventListener("input", showSpeed);
  // dispositivo audio di Serena e dei bip
  const outSel = $<HTMLSelectElement>("e-out");
  const fillOut = async () => {
    const list = await invoke<string[]>("audio_outputs").catch(() => [] as string[]);
    const cur = eng.settings.outDevice || "";
    const names = cur && !list.includes(cur) ? [...list, cur] : list;
    outSel.innerHTML = `<option value="">Quello di Windows (segue le cuffie collegate)</option>` + names.map((n) => `<option value="${n.replace(/"/g, "&quot;")}">${n.replace(/</g, "&lt;")}${list.includes(n) ? "" : " (non collegato)"}</option>`).join("");
    outSel.value = cur;
  };
  fillOut();
  outSel.addEventListener("focus", fillOut);
  for (const k of FLAGS) $<HTMLInputElement>(`e-${k}`).checked = eng.settings[k];
  $<HTMLSelectElement>("e-coach-ref").value = eng.settings.coachRef || "mio";
  $<HTMLSelectElement>("e-focus").value = eng.settings.focus || "";
  // B3 · giro di riferimento da file (CSV di Garage61)
  const fileRow = $("e-file-row");
  const showFileRow = () => {
    fileRow.hidden = $<HTMLSelectElement>("e-coach-ref").value !== "file";
    $("e-week-row").hidden = fileRow.hidden;
  };
  // C4: il giro da file come riferimento della settimana del team (solo admin)
  $("e-week-series").addEventListener("change", (ev) => ev.stopPropagation());
  $("e-week-btn").addEventListener("click", async () => {
    const msg = $("e-week-msg");
    try {
      msg.textContent = await invoke<string>("week_ref_share", { series: $<HTMLInputElement>("e-week-series").value });
    } catch (e) {
      msg.textContent = String(e);
    }
  });
  showFileRow();
  $("e-coach-ref").addEventListener("change", showFileRow);
  invoke<string | null>("coach_ref_file_name").then((n) => {
    if (n) $("e-file-msg").textContent = `Caricato: ${n}`;
  });
  $("e-file-btn").addEventListener("click", () => $<HTMLInputElement>("e-file").click());
  $("e-file").addEventListener("change", async (ev) => {
    ev.stopPropagation();
    const f = $<HTMLInputElement>("e-file").files?.[0];
    if (!f) return;
    const msg = $("e-file-msg");
    try {
      msg.textContent = await invoke<string>("coach_ref_file", { name: f.name, text: await f.text() });
    } catch (e) {
      msg.textContent = String(e);
    }
    $<HTMLInputElement>("e-file").value = "";
  });
  $<HTMLSelectElement>("e-info").value = String(eng.settings.info || 2);
  $<HTMLSelectElement>("e-style").value = eng.settings.style || "calmo";
  $<HTMLSelectElement>("e-mustStops").value = eng.settings.mustStops || "auto";
  $<HTMLSelectElement>("e-radio").value = eng.settings.radio || "leggera";
  for (const [k, idEl] of BEEPS) $<HTMLInputElement>(idEl).checked = eng.settings[k];
  const saveEng = () => {
    const settings: EngSettings = {
      ...eng.settings,
      voice: sel.value || null,
      volume: Number($<HTMLInputElement>("e-volume").value),
      speed: Number($<HTMLInputElement>("e-speed").value),
      coachRef: $<HTMLSelectElement>("e-coach-ref").value,
      focus: $<HTMLSelectElement>("e-focus").value,
      info: Number($<HTMLSelectElement>("e-info").value),
      style: $<HTMLSelectElement>("e-style").value,
      mustStops: $<HTMLSelectElement>("e-mustStops").value,
      radio: $<HTMLSelectElement>("e-radio").value,
      outDevice: $<HTMLSelectElement>("e-out").value,
      autoPit: $<HTMLInputElement>("ap-on").checked,
      autoPitTyres: $<HTMLSelectElement>("ap-tyres").value,
      autoPitMargin: Number($<HTMLSelectElement>("ap-margin").value),
    };
    for (const k of FLAGS) settings[k] = $<HTMLInputElement>(`e-${k}`).checked;
    for (const [k, idEl] of BEEPS) settings[k] = $<HTMLInputElement>(idEl).checked;
    eng.settings = settings;
    return invoke("set_engineer", { settings });
  };
  $("eng").addEventListener("change", saveEng);
  // C1 · SimHub (scheda Collegamento): si salva con le impostazioni dell'ingegnere, la scritta dice se è collegato
  $("e-simhub").addEventListener("change", () => {
    saveEng();
    setTimeout(simhubMsg, 500);
  });
  const simhubMsg = () => invoke<string>("simhub_status").then((t) => ($("simhub-msg").textContent = t)).catch(() => {});
  simhubMsg();
  setInterval(simhubMsg, 3000);
  $("simhub-dash").addEventListener("click", async () => {
    const out = $("simhub-dash-msg");
    out.textContent = "Installo…";
    try {
      out.textContent = await invoke<string>("simhub_install_dashboards");
    } catch (e) {
      out.textContent = String(e);
    }
  });
  // F32 · box automatico (salvato con le impostazioni dell'ingegnere)
  $<HTMLInputElement>("ap-on").checked = !!eng.settings.autoPit;
  $<HTMLSelectElement>("ap-tyres").value = eng.settings.autoPitTyres || "iracing";
  $<HTMLSelectElement>("ap-margin").value = String(eng.settings.autoPitMargin ?? 1);
  $("ap").addEventListener("change", saveEng);
  // prova dello spotter: le frasi una dopo l'altra
  $("e-spot-test").addEventListener("click", async () => {
    const lines: [string, number][] = [["Macchina a sinistra", 1700], ["Libero", 1300], ["Macchina a destra", 1700], ["Sei in mezzo", 1500], ["Due a sinistra", 1500], ["Libero", 0]];
    for (const [text, wait] of lines) {
      await invoke("say_phrase", { text });
      if (wait) await new Promise((r) => setTimeout(r, wait));
    }
  });
  // profili veloci (2/12/2026): Gara = solo cose importanti; Allenamento = tutto
  const profile = (race: boolean) => {
    const on: Record<string, boolean> = race
      ? { enabled: true, laptime: true, fuel: true, gaps: false, flags: true, race: true, strategy: true, coach: false, beep: false, discover: false, rally: false, chain: false, pitAnalysis: true, matePits: true, plans: true, handling: false, handlingRep: true }
      : { enabled: true, laptime: true, fuel: true, gaps: true, flags: true, race: true, strategy: true, coach: true, beep: true, matePits: true, plans: true };
    for (const [k, v] of Object.entries(on)) {
      const el = document.getElementById(`e-${k}`) as HTMLInputElement | null;
      if (el) el.checked = v;
    }
    saveEng();
  };
  $("e-prof-race").addEventListener("click", () => profile(true));
  $("e-prof-train").addEventListener("click", () => profile(false));
  $("e-test").addEventListener("click", async () => {
    await saveEng();
    await invoke("test_voice");
  });
  // P9 · comandi a voce (Vosk): stato, scaricamento, microfono, ultima frase sentita
  type Listen = { install: VoiceStatus; listening: boolean; last: string; mics: string[]; mic: string };
  const mic = $<HTMLSelectElement>("vc-mic");
  let micsKey = "";
  const showListen = async () => {
    const l = await invoke<Listen>("listen_state");
    const i = l.install;
    $("vc-status").textContent = i.state === "scarico" ? `${i.message} ${i.percent}%` : i.state === "pronta" ? "✓ Comandi a voce pronti" : i.state === "errore" ? i.message : "Da scaricare una volta sola (gratis): motore Vosk e italiano.";
    $("vc-install").hidden = i.state === "pronta" || i.state === "scarico";
    $("vc-on").hidden = !l.listening;
    $("vc-last").textContent = l.last ? `Ultima frase: ${l.last}` : "";
    const key = l.mics.join("|");
    if (key !== micsKey) {
      micsKey = key;
      mic.innerHTML = "";
      mic.add(new Option("Quello di Windows", ""));
      for (const m of l.mics) mic.add(new Option(m, m));
    }
    if (document.activeElement !== mic) mic.value = l.mic;
  };
  showListen();
  setInterval(showListen, 1000);
  $("vc-install").addEventListener("click", () => {
    invoke("listen_install").catch(() => {});
    setTimeout(showListen, 300);
  });
  mic.addEventListener("change", () => invoke("listen_set_mic", { mic: mic.value }));
  // 0.56 · frasi scritte dal pilota per i comandi che esistono già
  type Cmd = { id: string; name: string; phrases: string[]; mine: string[] };
  let cmds: Cmd[] = [];
  const act = $<HTMLSelectElement>("vc-act");
  const vcMsg = (t: string, ok = false) => {
    $("vc-msg").textContent = t;
    $("vc-msg").style.color = ok ? "var(--pb)" : "var(--live)";
  };
  const drawMine = async () => {
    cmds = (await invoke<Cmd[]>("guide_voice").catch(() => [])).filter((c) => c.id !== "parla");
    if (!act.options.length) for (const c of cmds) act.add(new Option(c.name.replace(/^Chiedi: /, ""), c.id));
    const c = cmds.find((x) => x.id === act.value);
    $("vc-hint").textContent = c?.phrases.length ? `Serena capisce già: ${c.phrases.map((f) => `«${f}»`).join(", ")}` : "";
    const ul = $("vc-list");
    ul.innerHTML = "";
    for (const x of cmds)
      for (const f of x.mine) {
        const li = document.createElement("li");
        li.innerHTML = `<span>«${f}»</span><span class="small">${x.name}</span>`;
        const del = document.createElement("button");
        del.type = "button";
        del.className = "ghost";
        del.textContent = "✕";
        del.title = "Togli questa frase";
        del.addEventListener("click", async () => {
          await invoke("voice_custom_remove", { phrase: f }).catch(() => {});
          vcMsg("");
          drawMine();
        });
        li.appendChild(del);
        ul.appendChild(li);
      }
  };
  act.addEventListener("change", drawMine);
  const addPhrase = async () => {
    const inp = $<HTMLInputElement>("vc-phrase");
    if (!inp.value.trim()) return;
    $<HTMLButtonElement>("vc-add").disabled = true;
    vcMsg("Controllo le parole…", true);
    try {
      const f = await invoke<string>("voice_custom_add", { phrase: inp.value, action: act.value });
      inp.value = "";
      vcMsg(`✓ Aggiunta: «${f}». Vale dalla prossima volta che parli.`, true);
      drawMine();
    } catch (e) {
      vcMsg(String(e));
    }
    $<HTMLButtonElement>("vc-add").disabled = false;
  };
  $("vc-add").addEventListener("click", addPhrase);
  $("vc-phrase").addEventListener("keydown", (e) => {
    if ((e as KeyboardEvent).key === "Enter") addPhrase();
  });
  drawMine();
  // F15 · commento del replay
  $("rp-comment").addEventListener("change", (e) => invoke("set_commentary", { on: (e.target as HTMLInputElement).checked }));
  // F8 · highlight 9:16
  const hlMode = $<HTMLSelectElement>("hl-mode");
  try {
    hlMode.value = localStorage.getItem("hl-mode") ?? "tagliato";
  } catch {}
  hlMode.addEventListener("change", () => {
    try {
      localStorage.setItem("hl-mode", hlMode.value);
    } catch {}
  });
  let hlKey = "";
  $("hl-dir").addEventListener("click", () => invoke("open_videos"));
  $("hl-go").addEventListener("click", async () => {
    const r = lastRace;
    const msg = $("hl-msg");
    if (!r) return;
    const files = await invoke<Record<string, string>>("clip_files");
    const checked = new Set([...document.querySelectorAll<HTMLInputElement>(".clip-pick")].filter((c) => c.checked).map((c) => c.dataset.key));
    const chosen = r.moments.filter((m) => checked.has(m.key) && files[m.key]).slice(0, 5);
    const ms = chosen.length ? chosen : pickBest(r.moments, (k) => !!files[k], 3);
    if (!ms.length) {
      msg.textContent = "Prima esporta le clip dei momenti (qui sopra), poi crea l'highlight.";
      return;
    }
    const btn = $<HTMLButtonElement>("hl-go");
    btn.disabled = true;
    msg.textContent = "Disegno la grafica…";
    try {
      const fin = r.moments.find((m) => m.kind === "finish");
      const date = new Date().toLocaleDateString("it-IT");
      const images = await renderHighlight({ track: r.track, date, result: fin ? fin.text.toUpperCase() : "", moments: ms, mode: hlMode.value as "tagliato" | "intero" });
      msg.textContent = `Monto il video (${ms.length} clip)…`;
      const timer = window.setInterval(async () => (msg.textContent = (await invoke<{ message: string }>("clip_status")).message), 700);
      try {
        hlKey = await invoke<string>("make_highlight", { keys: ms.map((m) => m.key), images, mode: hlMode.value, name: `${r.track}-${r.subsession}` });
      } finally {
        clearInterval(timer);
      }
      msg.textContent = "✓ Highlight pronto nella cartella dei video di iRacing.";
      $("hl-discord").hidden = false;
    } catch (e) {
      msg.textContent = String(e);
    } finally {
      btn.disabled = false;
    }
  });
  $("hl-discord").addEventListener("click", async () => {
    if (!hlKey || !lastRace) return;
    const b = $<HTMLButtonElement>("hl-discord");
    b.disabled = true;
    try {
      b.textContent = await invoke<string>("send_clip", { key: hlKey, text: `🎬 Highlight · ${lastRace.track}` });
    } catch (e) {
      $("hl-msg").textContent = String(e);
      b.disabled = false;
    }
  });
  // P6b · clip video dei momenti scelti
  const picks = () => [...document.querySelectorAll<HTMLInputElement>(".clip-pick")];
  $("clip-all").addEventListener("click", (e) => { e.preventDefault(); picks().forEach((c) => (c.checked = true)); });
  $("clip-none").addEventListener("click", (e) => { e.preventDefault(); picks().forEach((c) => (c.checked = false)); });
  $("clip-dir").addEventListener("click", () => invoke("open_videos"));
  $("race-log").addEventListener("click", () => {
    $("race-log-msg").textContent = "";
    invoke("open_race_log").catch((e) => ($("race-log-msg").textContent = String(e)));
  });
  $("clip-stop").addEventListener("click", () => invoke("cancel_clips"));
  let clipTimer: number | undefined;
  const showClips = async () => {
    const s = await invoke<{ running: boolean; done: number; total: number; message: string; error: boolean }>("clip_status");
    const msg = $("clip-msg");
    msg.textContent = s.message;
    msg.style.color = s.error ? "var(--live)" : "";
    $<HTMLButtonElement>("clip-go").disabled = s.running;
    $("clip-stop").hidden = !s.running;
    if (!s.running && clipTimer) {
      clearInterval(clipTimer);
      clipTimer = undefined;
      loadMoments(); // compaiono i pulsanti «Discord» delle clip appena registrate
    }
  };
  $("clip-go").addEventListener("click", async () => {
    const jobs = picks().filter((c) => c.checked).map((c) => ({ key: c.dataset.key ?? "", t: Number(c.dataset.t), carNumber: c.dataset.car ?? "" }));
    if (!lastRace || !jobs.length) {
      $("clip-msg").textContent = "Spunta almeno un momento.";
      return;
    }
    await invoke("export_clips", { sessionNum: lastRace.sessionNum, jobs, camera: $<HTMLSelectElement>("clip-cam").value });
    clipTimer = window.setInterval(showClips, 500);
    showClips();
  });
  // Momenti dell'ultima gara: subito (per il numero sulla scheda) e ogni volta che si apre la scheda Replay
  loadMoments();
  initOverlaySettings();
  // Pit wall: interruttore a mano e accensione automatica nelle gare del calendario
  $<HTMLInputElement>("live-auto").checked = st.liveAuto;
  $("live-auto").addEventListener("change", (e) => invoke("set_live_auto", { on: (e.target as HTMLInputElement).checked }));
  $("live-manual").addEventListener("change", (e) => {
    const on = (e.target as HTMLInputElement).checked;
    invoke("set_live_manual", { on });
    // spento a mano mentre era acceso in automatico: si spegne anche l'automatico (si riaccende dalla casella sotto)
    const auto = $<HTMLInputElement>("live-auto");
    if (!on && auto.checked) {
      auto.checked = false;
      invoke("set_live_auto", { on: false });
    }
  });
  $("open-site").addEventListener("click", () => openUrl(`${SITE}/app`));
  // F10 · avvio con Windows
  const auto = $<HTMLInputElement>("autostart");
  auto.checked = await invoke<boolean>("get_autostart");
  auto.addEventListener("change", () => invoke("set_autostart", { on: auto.checked }));
  // Canale beta (21/12/2026): accendendolo il programma controlla subito se c'è una versione di prova
  const beta = $<HTMLInputElement>("beta");
  beta.checked = await invoke<boolean>("get_beta");
  beta.addEventListener("change", () => invoke("set_beta", { on: beta.checked }));
  // segnalazione di un problema: arriva a Gianluca (sito, pagina Admin)
  $("bug-send").addEventListener("click", async () => {
    const text = $<HTMLTextAreaElement>("bug-text").value.trim();
    if (text.length < 5) {
      $("bug-msg").textContent = "Scrivi cosa è successo.";
      return;
    }
    $("bug-msg").textContent = "Invio…";
    try {
      await invoke("send_bug", { message: text, tech: $<HTMLInputElement>("bug-tech").checked });
      $<HTMLTextAreaElement>("bug-text").value = "";
      $("bug-msg").textContent = "✓ Segnalazione inviata, grazie!";
    } catch (e) {
      $("bug-msg").textContent = String(e);
    }
  });
  // F44 · copia di sicurezza
  $("bk-save").addEventListener("click", async () => {
    try {
      $("bk-msg").textContent = `✓ Copia salvata in ${await invoke<string>("settings_backup")}`;
    } catch (e) {
      $("bk-msg").textContent = String(e);
    }
  });
  const restore = async (text: string | null) => {
    if (!confirm("Ripristinare le impostazioni dalla copia? Quelle di adesso vengono sostituite.")) return;
    try {
      $("bk-msg").textContent = `✓ ${await invoke<string>("settings_restore", { text })}. Riapri le schede per vederle.`;
    } catch (e) {
      $("bk-msg").textContent = String(e);
    }
  };
  $("bk-load").addEventListener("click", () => restore(null));
  $("bk-pick").addEventListener("click", () => $("bk-file").click());
  $("bk-file").addEventListener("change", async () => {
    const input = $<HTMLInputElement>("bk-file");
    const file = input.files?.[0];
    input.value = "";
    if (file) await restore(await file.text());
  });
  // Allenamento: obiettivo della sessione, curva per la frenata, classifica del team
  type GoalState = { goal: { kind: string; laps: number; value: number }; done: number; reached: boolean; train: number; board: [string, number][]; myBest: number | null; streak: number };
  const fmtLap = (s: number) => `${Math.floor(s / 60)}:${(s % 60).toFixed(3).padStart(6, "0")}`;
  const parseLap = (t: string) => {
    const m = t.trim().replace(",", ".").match(/^(?:(\d+):)?(\d+(?:\.\d+)?)$/);
    return m ? Number(m[1] ?? 0) * 60 + Number(m[2]) : NaN;
  };
  const glKind = $<HTMLSelectElement>("gl-kind");
  const setLabel = () => ($("gl-vlabel").textContent = glKind.value === "costanza" ? "Tolleranza ± s (es. 0.3)" : "Tempo (es. 1:46.0)");
  glKind.addEventListener("change", setLabel);
  const tr = $<HTMLSelectElement>("tr-corner");
  tr.add(new Option("Nessuna curva", "0"));
  for (let i = 1; i <= 25; i++) tr.add(new Option(`Curva ${i}`, String(i)));
  tr.addEventListener("change", () => invoke("train_set", { corner: Number(tr.value) }));
  $("gl-set").addEventListener("click", async () => {
    const kind = glKind.value;
    const raw = $<HTMLInputElement>("gl-value").value;
    const value = kind === "costanza" ? Number(raw.replace(",", ".")) : parseLap(raw);
    if (kind && !(value > 0)) {
      $("gl-state").textContent = kind === "costanza" ? "Scrivi la tolleranza, es. 0.3" : "Scrivi il tempo, es. 1:46.0";
      return;
    }
    await invoke("goal_set", { goal: { kind, laps: Number($<HTMLInputElement>("gl-laps").value) || 10, value: kind ? value : 0 } });
    showGoal();
  });
  let first = true;
  const showGoal = async () => {
    const g = await invoke<GoalState>("goal_state");
    if (first) {
      first = false;
      glKind.value = g.goal.kind;
      if (g.goal.laps) $<HTMLInputElement>("gl-laps").value = String(g.goal.laps);
      if (g.goal.value) $<HTMLInputElement>("gl-value").value = g.goal.kind === "costanza" ? String(g.goal.value) : fmtLap(g.goal.value);
      tr.value = String(g.train);
      setLabel();
    }
    $("gl-state").textContent = !g.goal.kind ? "" : g.reached ? `✓ Obiettivo raggiunto (${g.goal.laps} giri)` : `Fatti ${g.done} su ${g.goal.laps}`;
    $("bd-list").innerHTML = g.board.length
      ? g.board.map(([n, t], i) => `<li class="${i === 0 ? "rec" : ""}">${n.replace(/</g, "&lt;")}<span>${fmtLap(t)}</span></li>`).join("")
      : `<li>Nessun tempo del team con questa pista e auto (o non sei ancora in sessione).</li>`;
    $("bd-me").textContent = [g.myBest ? `Il tuo migliore in questa sessione: ${fmtLap(g.myBest)}` : "", g.streak ? `Giri puliti di fila: ${g.streak}` : ""].filter(Boolean).join(" · ");
  };
  showGoal();
  setInterval(showGoal, 2000);
  // F42 · controllo prima della gara
  $("pc-go").addEventListener("click", async () => {
    const list = $("pc-list");
    list.innerHTML = "<li>Controllo…</li>";
    const [paired, ov, engS, lis, ctl] = await Promise.all([
      invoke<boolean>("check_pairing").catch(() => false),
      invoke<{ settings: { enabled: boolean } }>("overlay_state"),
      invoke<EngState>("get_engineer"),
      invoke<{ install: VoiceStatus; mics: string[] }>("listen_state"),
      invoke<{ bindings: Record<string, { key?: string | null; button?: number | null }>; devices: string[] }>("controls_state"),
    ]);
    const talk = ctl.bindings["parla"];
    const rows: [boolean, string, string][] = [
      [paired, "Collegato al sito", "scheda Collegamento"],
      [lastStatus?.iracing ?? false, "iRacing aperto", "apri iRacing ed entra in sessione"],
      [ov.settings.enabled, "Overlay accesi", "scheda Overlay → «Overlay attivi»"],
      [engS.settings.enabled && (engS.voiceStatus.state === "pronta" || engS.settings.voice !== "serena"), "Serena pronta", "scheda Voce"],
      [lis.install.state === "pronta" && lis.mics.length > 0, "Comandi a voce e microfono", "scheda Voce → scarica e scegli il microfono"],
      [!!(talk && (talk.key || talk.button)), "Tasto per parlare assegnato", "scheda Voce → «Tieni premuto e parla»"],
      [ctl.devices.length > 0, "Volante collegato", "collega il volante e aspetta qualche secondo"],
      [$<HTMLInputElement>("live-auto").checked, "Pit wall automatico nelle gare", "scheda In pista"],
    ];
    list.innerHTML = rows.map(([ok, label, fix]) => `<li class="${ok ? "ok" : "no"}"><b>${ok ? "✓" : "✗"}</b><span>${label}</span>${ok ? "" : `<em>${fix}</em>`}</li>`).join("");
  });
  $("open-profile").addEventListener("click", (e) => {
    e.preventDefault();
    openUrl(`${SITE}/app/profilo#pitwall`);
  });
  $("unpair").addEventListener("click", async () => {
    if (!confirm("Scollegare questo PC dal tuo account? Potrai ricollegarlo con un nuovo codice.")) return;
    await invoke("unpair");
    showPaired(false, null);
  });
});
