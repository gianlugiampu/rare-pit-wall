"""Voce personale (21/12/2026): prepara l'elenco delle frasi da leggere per allenare la voce dell'ingegnere.

Tre gruppi:
1. le frasi vere dell'ingegnere prese dal programma (src-tauri/src), quelle senza parti variabili;
2. frasi da gara con numeri, distacchi, tempi e posizioni (come le dice il programma, numeri scritti in lettere);
3. frasi italiane varie, per avere tutti i suoni della lingua (domande, esclamazioni, gn, gl, sc, z, doppie).

Scrive `frasi.js` (usato da registra.html) e `frasi.txt` (da leggere o stampare).
Uso: python voce-personale/genera_frasi.py  (dalla cartella rare-pit-wall)
"""

import json
import random
import re
from pathlib import Path

random.seed(2026)
QUI = Path(__file__).resolve().parent
SRC = QUI.parent / "src-tauri" / "src"

# ——— numeri in lettere ———
UNI = ["zero", "uno", "due", "tre", "quattro", "cinque", "sei", "sette", "otto", "nove", "dieci",
       "undici", "dodici", "tredici", "quattordici", "quindici", "sedici", "diciassette", "diciotto", "diciannove"]
DECINE = ["", "", "venti", "trenta", "quaranta", "cinquanta", "sessanta", "settanta", "ottanta", "novanta"]


def lettere(n: int) -> str:
    if n < 20:
        return UNI[n]
    if n < 100:
        d, u = divmod(n, 10)
        base = DECINE[d]
        if u == 0:
            return base
        if u in (1, 8):
            base = base[:-1]
        return base + ("tré" if u == 3 else UNI[u])
    if n < 1000:
        c, r = divmod(n, 100)
        testa = "cento" if c == 1 else UNI[c] + "cento"
        if r == 0:
            return testa
        coda = lettere(r)
        if coda.startswith("o"):  # centottanta
            testa = testa[:-1]
        return testa + coda
    return str(n)


def numeri(testo: str) -> str:
    """Tutte le cifre in lettere («P5» → «P cinque» si scrive come si dice: «pi cinque»)."""
    testo = re.sub(r"\bP(\d+)", lambda m: "pi " + lettere(int(m.group(1))), testo)
    testo = re.sub(r"\d+", lambda m: lettere(int(m.group(0))), testo)
    return re.sub(r"\buno (minut|decim|second|giro|litr)", r"un \1", testo)


# ——— 1. frasi vere del programma ———
ESCLUDI = re.compile(r"Chiedi|Serena:|overlay|Overlay|Preset|GitHub|copia|Copia|sessione chiusa|riconoscimento|"
                     r"Aggiornament|file|cartella|SimHub|iRacing|programma|Impostazioni|registro|sito|Discord|"
                     r"backup|scaricat|mandat|salvat|Analisi|microfono|Prova|preset|tasto|volante|finestra|scheda")


SCARTA = {"Per non fermarti", "La causa: come al solito", "Comando non valido", "Risposta non valida", "Scrivi la frase",
          "Frase troppo lunga: al massimo 8 parole", "Cerca aggiornamenti", "Sito non raggiungibile",
          "Entra prima in pista con l'auto e la pista di questo giro", "Si accende da solo nelle gare del calendario"}


def frasi_programma() -> list[str]:
    viste = set()
    for f in ["engineer.rs", "frasi.rs", "strategia.rs", "coach.rs", "allenamento.rs", "lib.rs"]:
        s = (SRC / f).read_text(encoding="utf-8")
        for m in re.finditer(r'"((?:[^"\\]|\\.){14,170})"', s):
            t = m.group(1).replace("\\'", "'")
            if "{" in t or "\\" in t or not t[0].isupper() or ESCLUDI.search(t):
                continue
            if not re.search(r"[a-zàèéìòù]{3,} [a-zàèéìòù]{2,}", t) or re.search(r"[_/<>=|#]|::", t):
                continue
            t = re.sub(r"\s*\([^)]*\)", "", t).strip().rstrip(",:;")
            if re.search(r"\b(a|il|mancano|recupera|davanti a)$", t) or t.rstrip(".!") in SCARTA:
                continue
            if not t.endswith(("!", "?", ".")):
                t += "."
            viste.add(numeri(t))
    return sorted(viste)


# ——— 2. frasi da gara con numeri ———
PISTE = ["Monza", "Spa", "Imola", "Mugello", "Silverstone", "Suzuka", "Laguna Seca", "Road Atlanta", "Watkins Glen",
         "Le Mans", "Nürburgring", "Barcellona", "Zandvoort", "Interlagos", "Red Bull Ring", "Daytona", "Sebring",
         "Hockenheim", "Brands Hatch", "Okayama", "Tsukuba", "Vallelunga", "Misano", "Bathurst"]
NOMI = ["Gianluca", "Lupini", "Nader", "Edoardo", "Gigi", "Marco", "Luca", "Andrea", "Matteo", "Giorgio"]


def tempo(sec: float) -> str:
    dec = round(sec * 10)
    m, s, d = dec // 600, (dec % 600) // 10, dec % 10
    corpo = f"{lettere(s)} e {lettere(d)}"
    if m == 0:
        return corpo
    return ("un minuto " if m == 1 else f"{lettere(m)} minuti ") + corpo


def distacco(g: float) -> str:
    t = round(abs(g) * 10)
    if t < 10:
        return "un decimo" if t <= 1 else f"{lettere(t)} decimi"
    if t >= 100:
        return f"{lettere(round(t / 10))} secondi"
    if t % 10 == 0:
        return "un secondo" if t == 10 else f"{lettere(t // 10)} secondi"
    return f"{lettere(t // 10)} e {lettere(t % 10)}"


def r(a, b):
    return random.randint(a, b)


def pos():
    return "pi " + lettere(r(1, 30))


def auto():
    return lettere(r(1, 99))


def giro():
    return tempo(random.uniform(78, 138))


def gap():
    return distacco(random.uniform(0.1, 25))


MODELLI = [
    lambda: f"Giro in {giro()}. Sei {pos()}.",
    lambda: f"Ultimo giro {giro()}, il tuo migliore è {giro()}.",
    lambda: f"Sei {pos()}, davanti a te il {auto()} a {gap()}.",
    lambda: f"Dietro hai il {auto()} a {gap()}, recupera {lettere(r(1, 9))} decimi a giro.",
    lambda: f"Box tra {lettere(r(2, 15))} giri: metti {lettere(r(8, 60))} litri. Gomme: cambiale.",
    lambda: f"Box tra {lettere(r(2, 15))} giri: metti {lettere(r(8, 60))} litri. Gomme: lasciale, reggono.",
    lambda: f"Box questo giro per la benzina: metti {lettere(r(5, 50))} litri.",
    lambda: f"Hai benzina per {lettere(r(2, 30))} giri, ne mancano {lettere(r(2, 30))}.",
    lambda: f"Risparmia {lettere(r(1, 9))} decimi di litro a giro e arrivi in fondo.",
    lambda: f"Bandiera blu: arriva il {auto()}.",
    lambda: f"Passato il {auto()}, ora sei {pos()}.",
    lambda: f"Ti ha passato il {auto()}. Sei {pos()}.",
    lambda: f"Mancano {lettere(r(2, 40))} giri. Gap dal primo {gap()}.",
    lambda: f"Mancano {lettere(r(2, 59))} minuti alla fine.",
    lambda: f"Per prenderlo in {lettere(r(3, 12))} giri devi recuperare {lettere(r(1, 9))} decimi a giro.",
    lambda: f"Recuperi {lettere(r(1, 9))} decimi a giro su chi ti precede: ce l'hai, attacca.",
    lambda: (lambda a, b: f"Il {auto()} è più veloce nel settore {lettere(a)}, tu nel settore {lettere(b)}.")(*random.sample([1, 2, 3], 2)),
    lambda: f"Difendi all'uscita del settore {lettere(r(1, 3))}.",
    lambda: f"Incidenti: {lettere(r(1, 16))} su {lettere(r(17, 25))}. Pulito da qui alla fine.",
    lambda: f"Contatto: più {lettere(r(2, 4))}. Ora sei a {lettere(r(4, 14))} incidenti.",
    lambda: f"Danni: {lettere(r(5, 90))} secondi di riparazione obbligatoria.",
    lambda: f"Con i danni perdi {lettere(r(2, 9))} decimi a giro.",
    lambda: f"Gomme: la più consumata ha perso il {lettere(r(5, 60))} per cento.",
    lambda: f"Gomme a {lettere(r(60, 110))} gradi, la pista è a {lettere(r(18, 50))}.",
    lambda: f"Sosta prevista circa {lettere(r(25, 70))} secondi.",
    lambda: f"Se ti fermi ora rientri {pos()} nel traffico, meglio aspettare.",
    lambda: f"Safety car: box adesso, metti {lettere(r(5, 40))} litri.",
    lambda: f"Benvenuto a {random.choice(PISTE)}. Ultima volta qui eri {pos()}, migliore {giro()}.",
    lambda: f"Qui a {random.choice(PISTE)} esci più spesso alla curva {lettere(r(1, 18))}.",
    lambda: f"Curva {lettere(r(1, 18))}: freni {lettere(r(5, 60))} metri prima.",
    lambda: f"Curva {lettere(r(1, 18))}: velocità minima {lettere(r(60, 220))} all'ora, porta più velocità.",
    lambda: f"Parti {pos()}. Giro di formazione, scalda le gomme.",
    lambda: f"Primo giro fatto: hai guadagnato {lettere(r(2, 6))} posizioni.",
    lambda: f"Qualifica: sei {pos()}, il primo è a {gap()}. C'è tempo per un altro giro.",
    lambda: f"Bella gara, {random.choice(NOMI)}! Arrivo {pos()}, giro migliore {giro()}.",
    lambda: f"Ricevuto, {random.choice(NOMI)}. Box questo giro.",
    lambda: f"Dal muretto, {random.choice(NOMI)}: spingi, il {auto()} è in difficoltà.",
    lambda: f"Settore {lettere(r(1, 3))} più lento di {distacco(random.uniform(0.1, 0.9))} rispetto al tuo migliore.",
    lambda: f"Media degli ultimi cinque giri: {giro()}.",
    lambda: f"La pista si asciuga: chi ha le slick gira {gap()} più forte.",
    lambda: f"Auto ferma in pista alla curva {lettere(r(1, 18))}, occhio.",
    lambda: f"Il {auto()} è ai box: spingi adesso.",
    lambda: f"Hai {lettere(r(2, 9))} decimi a giro di margine su chi ti segue.",
    lambda: f"Ultimi {lettere(r(2, 10))} giri, tieni il passo.",
    lambda: f"Stint di {lettere(r(8, 40))} giri, media {giro()}.",
]


def frasi_gara(n: int) -> list[str]:
    fuori, viste = [], set()
    while len(fuori) < n:
        t = random.choice(MODELLI)()
        if t not in viste:
            viste.add(t)
            fuori.append(t)
    return fuori


# ——— 3. frasi italiane varie (scritte apposta, libere da diritti) ———
VARIE = """
Buongiorno a tutti, oggi il cielo è sereno e la pista è perfetta.
Ho dimenticato le chiavi della macchina sul tavolo della cucina.
Gli gnocchi della nonna erano i migliori di tutto il paese.
Il cielo si è coperto all'improvviso e sono cadute grosse gocce di pioggia.
Mi passi il cacciavite che sta nella cassetta degli attrezzi?
Lo sciatore è sceso velocissimo lungo la pista nera.
Abbiamo guardato la partita insieme fino a tarda notte.
Che bella sorpresa vederti qui stamattina!
Ieri sera ho cucinato una pizza margherita con la mozzarella fresca.
La zia Giulia ci ha regalato un vaso di ceramica azzurra.
Quanto costa il biglietto del treno per Bologna?
Il gatto dorme tranquillo sul divano accanto alla finestra.
Domani mattina partiamo presto, la sveglia suona alle sei.
Questa strada di montagna è piena di curve strette.
Il meccanico ha cambiato l'olio e controllato i freni.
Non ho capito bene, puoi ripetere più lentamente?
Le foglie gialle cadono dagli alberi del viale.
Il pescatore è uscito con la barca prima dell'alba.
Ho comprato un chilo di pane, due etti di prosciutto e una bottiglia d'acqua.
Silenzio, per favore: sta per iniziare la riunione.
La biblioteca chiude alle sette, sbrighiamoci.
Il treno delle otto e un quarto è in ritardo di dieci minuti.
Guarda che tramonto meraviglioso sopra il mare!
Il bambino ha costruito un castello di sabbia gigante.
Mi piace ascoltare la musica mentre lavoro.
Sei sicuro di aver chiuso bene la porta di casa?
La squadra ha vinto il campionato all'ultima giornata.
Il caffè è pronto, chi ne vuole una tazza?
Ogni mattina faccio una passeggiata nel parco vicino a casa.
Il vento soffia forte e sbatte le persiane.
Abbiamo prenotato un tavolo per quattro persone alle nove.
Il professore ha spiegato la lezione con molta pazienza.
Questo è il mio sogno fin da quando ero piccolo.
Lo scoiattolo ha nascosto le ghiande sotto le radici della quercia.
Gli ingegneri hanno lavorato tutta la notte sulla macchina.
Il traffico in tangenziale oggi è davvero insopportabile.
Hai visto dove ho messo gli occhiali?
La giraffa allunga il collo per mangiare le foglie più alte.
Abbiamo fatto una gita in bicicletta lungo il fiume.
Il ghiaccio sul lago è troppo sottile, non salirci sopra.
Ci vediamo davanti alla stazione tra mezz'ora.
Il pasticcere ha preparato una torta al cioccolato enorme.
Che tempo farà questo fine settimana?
Ho studiato tutta la sera per l'esame di domani.
La fabbrica produce pezzi di ricambio per le automobili.
Il cane abbaia ogni volta che passa il postino.
Questa canzone mi ricorda l'estate di tanti anni fa.
Il medico mi ha detto di bere più acqua e dormire di più.
Aspettami, arrivo subito!
Sul tetto della chiesa c'è un nido di cicogne.
Il pubblico applaude e i piloti salgono sul podio.
La segretaria ha spedito le lettere questa mattina.
Il fuoco nel camino scalda tutta la stanza.
Vorrei un gelato al pistacchio e alla nocciola.
Il vecchio orologio della piazza segna sempre l'ora sbagliata.
La giornata è stata lunga, adesso mi riposo.
Ho perso il portafoglio, l'hai visto per caso?
Il cuoco taglia le zucchine a fette sottili.
Gli spettatori hanno riempito le tribune già dalla mattina.
Scusa il ritardo, c'era una coda lunghissima.
La luna piena illumina la campagna silenziosa.
Il giornale di oggi parla soltanto di politica.
Mio fratello fa il pompiere da più di dieci anni.
Questa valigia pesa troppo, togliamo qualcosa.
Il sole è sorto dietro le colline coperte di nebbia.
Ricordati di comprare il latte quando torni.
Il vigile ha fermato la macchina all'incrocio.
In inverno qui la neve arriva fino alle ginocchia.
Le api volano di fiore in fiore nel giardino.
Il ragazzo ha segnato un gol bellissimo di testa.
Il negozio sotto casa vende frutta e verdura fresca.
Abbiamo dipinto le pareti della camera di verde chiaro.
Non preoccuparti, andrà tutto bene.
Il ponte sul fiume è stato chiuso per lavori.
La gara di ciclismo passa proprio sotto casa nostra.
Il cielo stellato d'agosto è uno spettacolo unico.
Ho letto un libro bellissimo durante le vacanze.
Il fornaio apre la bottega alle cinque del mattino.
Attenzione, il pavimento è bagnato!
Giovanni e Chiara si sposano a settembre.
La nave è partita dal porto di Genova all'alba.
Hai già fatto colazione o vuoi qualcosa?
Il computer si è bloccato di nuovo, che disastro.
Il ristorante in fondo alla via fa una carbonara strepitosa.
Le montagne sono ancora coperte di neve a maggio.
Prendi l'ombrello, sta per piovere.
Il nonno racconta sempre le stesse storie della guerra.
Abbiamo piantato i pomodori e il basilico nell'orto.
Lo spettacolo inizia tra cinque minuti, prendete posto.
Il cielo diventa arancione al tramonto.
La macchina nuova consuma pochissimo.
Ho sentito un rumore strano provenire dal garage.
Le lezioni di chitarra sono il martedì e il giovedì.
Il gelataio ha aperto anche quest'anno a marzo.
Questo inverno è stato più freddo del solito.
Hai voglia di andare al cinema stasera?
La farfalla si è posata su un fiore giallo.
Il rumore del motore si sente da lontano.
Il paese è famoso per il suo vino rosso.
La maestra ha portato i bambini al museo.
Sbrigati, il pullman sta partendo!
Il ghiacciaio si ritira ogni anno di più.
Ho prenotato le vacanze in Sicilia per luglio.
Il ladro è scappato dalla finestra del bagno.
Questo formaggio stagionato ha un sapore molto deciso.
La gru solleva i container nel porto.
Gli zaini sono pronti, possiamo partire.
Il circo arriva in città la settimana prossima.
Il vento di scirocco porta caldo e umidità.
Non so se riesco a venire, ti faccio sapere.
La nebbia in pianura padana è fittissima stamattina.
Il fotografo ha scattato centinaia di foto alla cerimonia.
Il bosco è pieno di funghi dopo la pioggia.
Vuoi che ti accompagni a casa?
La sirena dell'ambulanza ha svegliato tutto il quartiere.
Il calciatore si è infortunato al ginocchio.
Il pane appena sfornato ha un profumo irresistibile.
Il fiume è uscito dagli argini dopo il temporale.
Domenica andiamo tutti a pranzo dalla zia.
Lo zio Franco aggiusta qualsiasi cosa con il nastro adesivo.
Che fatica salire tutte queste scale!
La scuola riapre a metà settembre.
Il pilota ha fatto un testacoda all'ultima curva.
Ho dimenticato di spegnere la luce in cantina.
Il sindaco ha inaugurato la nuova piazza.
Queste scarpe sono comodissime, le porto sempre.
Il temporale ha fatto saltare la corrente in tutto il paese.
Le rondini tornano ogni primavera sotto il tetto.
Il violinista ha suonato un pezzo difficilissimo.
Smettila di ridere, sono serio!
Il traghetto per la Sardegna parte stasera alle dieci.
Mio cugino lavora in un'officina vicino a Modena.
La pasta va scolata al dente, mi raccomando.
Il bambino ha paura del buio e dorme con la luce accesa.
Abbiamo visto un'aquila volare sopra la valle.
Il cantiere fa rumore dalle otto del mattino.
Sono rimasto senza batteria nel telefono.
La strada è ghiacciata, guida piano.
Ogni estate il paese organizza la festa del patrono.
Il professore di storia è severo ma giusto.
La torta è nel forno, mancano venti minuti.
Ho trovato una conchiglia bellissima sulla spiaggia.
Gli amici ci aspettano al bar della piazza.
Il cielo è grigio, ma non dovrebbe piovere.
Le chiavi erano nella tasca della giacca.
Il cavallo galoppa libero nel prato.
Il campanile suona mezzogiorno.
Non vedo l'ora che arrivi il fine settimana.
L'aereo atterra a Fiumicino alle quattro e mezza.
Hai sentito l'ultima notizia?
Il motore gira bene, la macchina è pronta.
Le gomme nuove fanno tutta la differenza sul bagnato.
Il freno anteriore si blocca troppo presto.
Gira il volante con dolcezza e accompagna la macchina.
La traiettoria giusta è larga in entrata e stretta all'apice.
Esci dalla curva con il gas pieno e la macchina dritta.
Il sottosterzo ti porta largo, aspetta a dare gas.
In scia guadagni velocità, poi esci al momento giusto.
La pioggia rende la pista viscida come il sapone.
Il muretto controlla i dati in tempo reale.
L'ingegnere parla poco ma dice sempre la cosa giusta.
Concentrati sul prossimo giro, il passato non conta.
Respira, rilassa le mani e guarda lontano.
Una gara si vince anche con la testa.
Il pit stop è stato perfetto, bravi ragazzi!
Abbiamo cambiato strategia all'ultimo momento.
La partenza è il momento più delicato della gara.
Le gomme fredde non hanno aderenza nei primi giri.
Il cordolo alto può rompere la sospensione.
Ottimo lavoro, continua così.
Perfetto, siamo dentro la finestra della sosta.
No, no, resta fuori!
Sì, adesso, box!
Calma, ci sono ancora tanti giri.
Spingi, spingi, spingi!
Attento alla macchina alla tua sinistra.
Auto alla tua destra, tieni la linea.
Libero, libero.
Ancora uno, è ancora affiancato.
Ottimo, ottimo, ottimo.
Che sorpasso, complimenti!
Hai capito? Rispondi quando puoi.
Ricevuto, nessun problema.
Va bene, aspettiamo il prossimo giro.
Ok, lo teniamo d'occhio.
Negativo, non serve fermarsi.
Confermo, la strategia non cambia.
Bene, bene, hai trovato il ritmo.
Qui è tutto sotto controllo.
Tranquillo, il distacco è stabile.
Occhio ai doppiati nell'ultimo settore.
Gestisci le gomme, il finale è lungo.
Ti aggiorno appena ho i dati.
Domanda: senti vibrazioni dall'anteriore?
Dimmi come va la macchina.
Come sono i freni? Tutto a posto?
Grande, grandissimo! Che gara!
Peccato, ci rifaremo la prossima volta.
Sei stato bravissimo a tenere la posizione.
Siamo sul podio, siamo sul podio!
"""


def main():
    a = frasi_programma()
    b = frasi_gara(520)
    c = [numeri(t.strip()) for t in VARIE.strip().splitlines() if t.strip()]
    tutte, viste = [], set()
    # mescolate, così ogni sessione ha un po' di tutto
    mix = a + b + c
    random.shuffle(mix)
    for t in mix:
        t = re.sub(r"\s+", " ", t).strip()
        if t.lower() not in viste:
            viste.add(t.lower())
            tutte.append(t)
    righe = [{"id": f"{i + 1:04d}", "testo": t} for i, t in enumerate(tutte)]
    (QUI / "frasi.js").write_text("// Generato da genera_frasi.py: non modificare a mano\nconst FRASI = "
                                  + json.dumps(righe, ensure_ascii=False, indent=0) + ";\n", encoding="utf-8")
    (QUI / "frasi.txt").write_text("\n".join(f"{x['id']}  {x['testo']}" for x in righe) + "\n", encoding="utf-8")
    parole = sum(len(x["testo"].split()) for x in righe)
    print(f"programma {len(a)} · gara {len(b)} · varie {len(c)} · totale {len(righe)} frasi, {parole} parole "
          f"(circa {parole / 140:.0f} minuti di lettura)")


if __name__ == "__main__":
    main()
