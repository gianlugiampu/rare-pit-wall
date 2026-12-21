# Voce personale dell'ingegnere: come registrare

Servono circa **840 frasi lette ad alta voce** (circa 1 ora di audio, 2–3 ore di lavoro in tutto).
Con queste registrazioni si allena una voce nuova per Rare Pit Wall, gratis, sul PC.

> Le registrazioni restano sul tuo PC: **non metterle mai in questa cartella** (il progetto su GitHub è pubblico).

## 1. Prepara

- **Stanza silenziosa**: finestre chiuse, niente TV, ventilatori, condizionatore o lavatrice. Meglio una stanza con tende, divano o tappeti (meno eco). Telefono in silenzioso.
- **Microfono**: sempre lo stesso per tutte le sessioni (va bene quello delle cuffie da gara, meglio se buono).
  Stessa distanza ogni volta: **15–20 cm dalla bocca, un po' di lato** (così le «p» e le «b» non soffiano).
- **Volume del microfono**: mentre parli la barra deve stare **verde**, mai **rossa**. Se la pagina dice «troppo forte», abbassa il volume del microfono in Windows; se dice «bassa», avvicinati o alzalo. Poi non toccarlo più.
- **Cartella**: crea una cartella fuori dal progetto, per esempio `Documenti\Voce Gianluca`. Usa sempre quella.

## 2. Apri la pagina

1. In questa cartella fai **doppio clic su `APRI REGISTRAZIONE.bat`**: la pagina si apre in Edge.
   (In alternativa: tasto destro su `registra.html` → Apri con → Chrome o Edge.)
2. Consenti il microfono quando il browser lo chiede.
3. Scegli il microfono dall'elenco.
4. Premi «Scegli la cartella dove salvare», scegli `Documenti\Voce Gianluca` e consenti la modifica.

La pagina riprende sempre dalla prima frase non ancora registrata.

## 3. Registra

- **Spazio** → inizia. Aspetta mezzo secondo, leggi la frase, aspetta mezzo secondo → **Spazio** per fermare.
  La frase si salva da sola e compare la successiva.
- **R** → rifai la frase appena salvata (se hai sbagliato, tossito o c'è stato un rumore).
- **P** → riascolta. **← →** → cambia frase. **Esc** → annulla la registrazione in corso.

## 4. Come leggere

- **Leggi esattamente quello che è scritto**, parola per parola. «pi cinque» si legge «pi cinque» (è P5).
- **Tono**: come un ingegnere alla radio: **calmo, chiaro, sicuro**, ma naturale. Non recitare, non urlare.
  Le frasi con «!» un po' più vive, le domande con il tono della domanda.
- **Velocità**: normale, come parli al muretto. Pronuncia bene le fine delle parole.
- **Sempre la stessa voce**: stessa distanza, stesso tono. Non registrare con raffreddore o mal di gola,
  né appena sveglio.
- Se sbagli anche una sola parola, o c'è un rumore (clacson, cane, sedia) → **R** e rifai.

## 5. Quanto alla volta

- Sessioni da **30–45 minuti**, poi pausa. Tieni un bicchiere d'acqua vicino (niente bevande gassate o latte).
- Puoi fare tutto in più giorni: la pagina riparte da dove eri rimasto.
- Ogni tanto riascolta una frase con **P**: deve essere pulita, senza eco e senza rumori.

## 6. Alla fine

Nella cartella ci sono `wavs\` (un file per frase) e `metadata.csv` (l'elenco delle frasi registrate).
Dillo a Claude: da lì si prepara l'allenamento della voce sulla scheda video del PC.

---

Per rigenerare l'elenco delle frasi (solo Claude): `python voce-personale/genera_frasi.py`.
