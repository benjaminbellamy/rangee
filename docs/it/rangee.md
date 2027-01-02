# *rangée*

Il tuo programma di foto per importare, ordinare, condividere e salvare. Funziona solo sul tuo computer.

![La mascotte di rangée](../../bowerbird.svg)

## Indice

- [A che cosa serve *rangée*](#a-che-cosa-serve-rangée)
- [Le parole usate qui](#le-parole-usate-qui)
- [Primi passi](#primi-passi)
- [Un flusso di lavoro tipico](#un-flusso-di-lavoro-tipico)
- [Le proprie raccolte](#le-proprie-raccolte)
- [Copie di una raccolta](#copie-di-una-raccolta)
- [Portare a casa le foto di un viaggio](#portare-a-casa-le-foto-di-un-viaggio)
- [Account](#account)
- [Fare il backup online](#fare-il-backup-online)
- [Importare](#importare)
- [Le attività, e uscire mentre sono in corso](#le-attività-e-uscire-mentre-sono-in-corso)
- [Messaggi](#messaggi)
- [Ricordi](#ricordi)
- [Sfogliare](#sfogliare)
- [Fare la cernita delle foto](#fare-la-cernita-delle-foto)
- [Ciò che *rangée* calcola dalle foto](#ciò-che-rangée-calcola-dalle-foto)
- [Persone](#persone)
- [I luoghi e la mappa](#i-luoghi-e-la-mappa)
- [Fotocamere](#fotocamere)
- [Cercare](#cercare)
- [Altri programmi](#altri-programmi)
- [Script](#script)
- [Far entrare un assistente IA](#far-entrare-un-assistente-ia)
- [Condividere su Immich](#condividere-su-immich)
- [Condividere su Pixelfed](#condividere-su-pixelfed)
- [Condividere un album come pagina web](#condividere-un-album-come-pagina-web)
- [Licenza, testo e filigrana sulle foto condivise](#licenza-testo-e-filigrana-sulle-foto-condivise)
- [La verifica, e la salute dei dischi](#la-verifica-e-la-salute-dei-dischi)
- [Come sono archiviate le foto nella
  raccolta](#come-sono-archiviate-le-foto-nella-raccolta)
- [La riservatezza e la rete](#la-riservatezza-e-la-rete)
- [Impostazioni](#impostazioni)
- [Tastiera](#tastiera)
- [Che cosa funziona dove](#che-cosa-funziona-dove)
- [Non c'è ancora](#non-cè-ancora)
- [Nomi e marchi](#nomi-e-marchi)

## A che cosa serve *rangée*

![rangée: da dove vengono le foto, dove sono conservate e con che cosa lavora](overview.svg)

*rangée* è pensato per sostituire i servizi di foto online con qualcosa di tuo: un solo
programma che importa, ordina, condivide e salva, e che funziona sul tuo
computer, senza account e senza abbonamento.

![Una nuvola delle funzioni di rangée](features.svg)

*rangée* non è un servizio online (SaaS), e non c'è nessun server da installare,
proprio nessuno. Installalo sul tuo computer: è tutto. Solo se vuoi un backup
online, o condividere un album come pagina web, dagli le chiavi del **tuo**
bucket S3, o le credenziali del **tuo** server FTP. Li affitti dall'azienda che
scegli, o li gestisci tu. Nessun server di *rangée* contiene le tue foto.

Il backup cifrato va sul tuo spazio compatibile S3, che affitti o gestisci tu, o
sul tuo server via SFTP, FTPS o FTP, come quello del tuo sito. Un album si può
condividere come pagina web tramite gli stessi posti. Con la tua raccolta, una
copia sincronizzata su un secondo disco o un NAS, e quel backup altrove, le tue
foto seguono la [regola
3-2-1](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule): tre copie, su
due tipi di supporto, una delle quali fuori casa.

*rangée* prende le foto da una scheda di memoria, da un telefono o da una
fotocamera, le mette in una raccolta dell'utente, dimostra che ogni copia è
uguale al suo originale, e poi aiuta a ritrovarle, a farne la cernita e a
condividerle. Un telefono o una fotocamera che appare come un disco normale
viene letto come una scheda di memoria. Altrimenti viene letto tramite
[PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).

Si basa su poche scelte:

- **Le foto restano dell'utente, e restano leggibili.** Sono file normali
  in cartelle normali, denominate per data e per album. Non serve *rangée*
  per aprire, spostare o controllare qualcosa.
- **Una copia conta solo quando è dimostrata.** Ogni file viene riletto dalla
  raccolta e confrontato con il suo originale prima che *rangée* lo dica
  importato, e prima che qualcosa venga eliminato dalla scheda.
- **La raccolta è completa da sola.** Tutto ciò che *rangée* sa delle foto è
  conservato nella raccolta, accanto a esse. Il computer conserva solo le
  preferenze e, per la pagina iniziale, alcune piccole immagini e i numeri
  delle tue raccolte. Collegando il suo disco a un altro computer, vi si
  ritrova tutto.
- **Gli originali non vengono mai modificati.** Ciò che si dice di una foto
  va in un piccolo file standard accanto a essa.
- **Funziona senza internet.** In treno, in aereo o in mezzo al nulla, *rangée*
  importa, verifica, sfoglia, cerca, ordina, trova i volti, scrive le didascalie
  e copia su un altro disco, senza nessuna connessione. Ne hanno bisogno solo il
  backup online e la condivisione online, naturalmente. Anche la mappa del mondo
  e i nomi delle località sono forniti con *rangée*. Un LLM si scarica una
  volta, poi funziona offline.
- **Nulla esce dal computer se non su richiesta.** Volti, qualità e
  descrizioni vengono calcolati sul proprio computer. Le eccezioni sono
  indicate in [La riservatezza e la rete](#la-riservatezza-e-la-rete).
- **Nulla viene eliminato di nascosto.** Le foto vanno in un cestino da cui
  si possono riprendere; svuotarlo è l'unico modo in cui *rangée* elimina una
  foto.

*rangée* è in una fase iniziale: versione 0.1.0, sviluppata e provata su
Linux.

### Perché è importante che tutto sia locale

- **I dati restano dell'utente, e solo suoi.** Le foto, i volti di familiari e
  amici e i luoghi visitati sono sui propri dischi. Nessuna azienda li legge,
  li vende o li usa per addestrare un'IA.
- **Nessuna fuga di dati da *rangée*.** *rangée* non ha account né un server che
  conserva le foto: lì non c'è nulla da rubare. Il poco che passa per la
  rete è indicato in [La riservatezza e la
  rete](#la-riservatezza-e-la-rete).
- **I backup ci sono comunque.** Locale non vuol dire una sola copia: con la
  regola 3-2-1, una copia è fuori casa. Il backup online viene cifrato prima
  di partire, e chi lo conserva non può leggerlo.
- **Modelli di IA piccoli, non enormi.** Quelli che trovano i volti e
  leggono il testo pesano circa 70 MB. Un LLM, se lo si vuole, pesa pochi
  gigabyte. Funzionano sul computer, non in un centro dati, lavorano senza
  rete, e non si paga nulla per foto.
- **Poca elettricità.** Sul portatile che abbiamo misurato, tutte le analisi
  di 1000 foto consumano circa 80 Wh: 6 per la qualità, le foto simili e i
  volti, 15 per leggere il testo, e circa 61 per l'LLM che le descrive. È
  una lampadina da 10 W accesa per 8 ore. [Come è stato misurato, in
  inglese](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md#all-the-analyses-of-1000-photos)

### La libertà dell'utente

*rangée* è software libero, sotto la GNU GPL, versione 3 o successiva. Si ha
il diritto di:

- **usarlo**, gratis, quanto si vuole e per qualsiasi scopo;
- **studiarlo**: tutto il suo codice sorgente è pubblico;
- **modificarlo** come si vuole;
- **distribuirlo**, comprese le proprie versioni modificate, purché si dia
  il codice sorgente e si rispetti la GPL. Chi lo riceve ha allora gli
  stessi diritti.

## Le parole usate qui

- **Raccolta**: la raccolta di foto, cioè la cartella che le contiene. Può
  essere sul proprio computer, su un disco esterno o in rete.
- **Raccolta aperta**: una raccolta di cui si vedono e si modificano gli album.
  Se ne possono aprire diverse insieme.
- **Raccolta di importazione**: la raccolta aperta in cui vanno le foto nuove.
  Ce n'è una sola.
- **Copia sincronizzata**: una raccolta che contiene gli album di un'altra.
  **Sincronizzazione** la aggiorna.
- **Sorgente**: il posto da cui provengono le foto: una scheda di memoria,
  un telefono o una fotocamera collegati via USB, o una cartella qualsiasi.
- **Album**: un gruppo di foto con un nome, che è una cartella nella raccolta.
  Le foto senza album vengono archiviate per giorno.
- **Foto**: un'immagine con tutti i suoi file. Un file raw e il JPEG con lo
  stesso nome sono un'unica foto.
- **Somma di controllo**: un'impronta del contenuto di un file. Due file
  con la stessa somma di controllo sono uguali.
- **Cestino**: una cartella nascosta in cui le foto tolte aspettano finché
  non lo si svuota.
- **Attività**: il pannello in fondo alla finestra che mostra ciò che
  *rangée* sta facendo, ha fatto e ha in attesa.

### Copie e backup prendono album, la condivisione prende foto

![Dove sono gli album: raccolte, copie, backup e foto condivise](places.svg)

- **Una copia in un'altra raccolta prende album.** Ci vanno tutte le foto di un
  album, o nessuna.
- **Un backup online prende album.** Ci vanno tutte le foto di un album, o
  nessuna.
- **La condivisione prende le foto che si vogliono.** Una foto, più foto o un
  album intero.

Si sceglie album per album. Non esistono gruppi di album da copiare o da
mettere nel backup in blocco: ogni album ha la propria scelta, per ogni copia e
ogni backup. Per tenere una foto fuori da una copia o da un backup, la si sposta
in un altro album.

Un nome è un solo album in tutte le raccolte. *rangée* non crea un album con il
nome di un altro, anche se la sua raccolta non è connessa: dice quale raccolta
lo contiene. Quando due raccolte che non si erano mai incontrate hanno ciascuna
un album con lo stesso nome e altre foto, un messaggio chiede di rinominarne
uno.

## Primi passi

Alla prima apertura, *rangée* mostra **Primi passi**: nove passi che aiutano a
cominciare. Si può saltarne qualcuno, uscire in qualsiasi momento e riaprirli
dal menu in alto a destra o dalla pagina iniziale.

I passi, in ordine:

1. **Benvenuto**: che cosa fa *rangée*.
2. **Ollama**: serve solo per far scrivere titoli, didascalie, parole chiave,
   post e script. Il passo dice se c'è, e può installarlo. Vedere [Installare
   Ollama](ai.md#installare-ollama).
3. **Un modello**: otto tra cui scegliere, con le dimensioni e ciò che ciascuno
   fa bene. Ne basta uno.
4. **La mappa dettagliata**: una mappa semplice c'è già. Quella dettagliata
   serve solo se le foto contengono la loro posizione. Vedere [I luoghi e la
   mappa](#i-luoghi-e-la-mappa).
5. **La musica** per le presentazioni.
6. **La propria raccolta**: iniziarne una, poi importare le prime foto.
7. **Ciò che *rangée* fa poi da solo**: qualità, foto simili, volti.
8. **Copie e backup**, per non perdere mai una foto.
9. **La condivisione**, se si vuole.

Non viene scaricato nulla finché non si preme un pulsante. Un download continua
mentre si leggono i passi successivi: è mostrato nel pannello Attività, dove si
può fermare. Solo l'installazione di Ollama non si può fermare.

## Un flusso di lavoro tipico

![Un flusso di lavoro tipico](workflow.svg)

1. Collegare la scheda di memoria e il disco della raccolta di importazione.
2. Nella pagina Importa, spuntare i giorni da importare e dare un nome di
   album a quelli che vanno insieme.
3. Premere Importa. Ogni file viene copiato e verificato; poi, se è stato
   chiesto, la scheda viene svuotata di ciò che è stato verificato.
4. *rangée* calcola la qualità delle foto, raggruppa quelle che si
   somigliano, trova i volti e può scrivere le didascalie, secondo le
   caselle spuntate nella pagina Importa.
5. Aprire l'album. Le foto simili stanno insieme in una cornice: fare clic
   sulla sua etichetta per selezionarle, confrontarle fianco a fianco e
   contrassegnare quelle brutte per il cestino.
6. Dare stelle, etichette colore, un titolo, una didascalia e parole
   chiave. Dare un nome alle persone.
7. Sviluppare i file raw in darktable o in un altro programma; *rangée*
   mostra la copia modificata.
8. Condividere le foto scelte sul proprio server Immich, su Pixelfed o come
   pagina web.
9. Di tanto in tanto, verificare le raccolte: ogni file viene riletto e
   confrontato con la sua somma di controllo.

## Le proprie raccolte

La pagina iniziale elenca le raccolte che *rangée* conosce, le sorgenti
collegate e il luogo di condivisione, una volta impostato.

- **Apri una raccolta…** chiede una cartella. Se è una raccolta di *rangée*,
  viene aperta. Altrimenti *rangée* chiede se conservarvi le foto nuove: allora
  vi crea una cartella nascosta `.rangee`, non cambia nient'altro di ciò che
  c'è già, e quella raccolta diventa la raccolta di importazione.
- La scheda di una raccolta dice prima che cos'è: **Questo computer**, **Disco
  esterno** o **NAS**; poi il suo stato: raccolta di importazione, raccolta
  aperta, copia sincronizzata, collegata ma non aperta, non collegata, non
  connessa; e se è bloccata. Lo dice anche quando la raccolta è assente, con
  che cosa fare per vedere le sue foto. **Connessa, nessuna foto di *rangée***
  vuol dire che il disco c'è, ma non contiene una raccolta.
- L'interruttore sulla scheda di una raccolta la apre, accanto a quelle già
  aperte: si vedono allora insieme gli album, le date, i luoghi e le persone di
  tutte. Disattivarlo chiude la raccolta. Questo non cambia nulla al suo
  interno e non espelle il suo disco.
- **Importa qui**, sulla scheda di una raccolta aperta, vi manda da quel
  momento le foto nuove. Se si chiude la raccolta di importazione o si scollega
  il suo disco, nessun'altra prende il suo posto: *rangée* non sceglie mai da
  solo.
- La scheda di una raccolta mostra la dimensione e lo spazio libero del suo
  disco, le sue ultime foto e la sua salute. In basso, **Apri**, **Importa** o
  **Importa qui** fanno le cose abituali. **Altro** contiene il resto: i suoi
  rapporti di salute, **Chiudi questa raccolta**, o la rimozione dall'elenco
  (nulla viene eliminato dalla raccolta). Le foto restano sulla scheda, in
  grigio, quando la raccolta non è connessa.
- Una cartella di rete deve prima essere connessa nel gestore di file;
  *rangée* può poi connetterla di nuovo con un clic. È più lenta, e i suoi
  database possono danneggiarsi se la connessione cade mentre *rangée*
  scrive.
- Mentre lavora in una raccolta, *rangée* vi lascia un contrassegno con il nome
  del computer. Una raccolta contrassegnata da un altro computer non viene
  aperta automaticamente: *rangée* dice quale computer e da quando, e chiede
  prima di usarla comunque. Così due computer non lavorano nella stessa
  cartella di rete nello stesso momento.

### Che cosa permette ogni raccolta

- **Raccolta di importazione**: se ne vedono, modificano, condividono e copiano
  online gli album, e le foto nuove vanno lì.
- **Raccolta aperta**: lo stesso, senza le foto nuove.
- **Copia sincronizzata**: **Sincronizzazione** la riempie. Si può aprire al
  posto del suo originale.
- **Una raccolta non connessa**: i suoi album restano nell'elenco, in grigio.
  Una ricerca dice quale raccolta li contiene.
- **Una raccolta che hai bloccato**: se ne vedono, condividono e copiano online
  gli album, ma nulla vi cambia. Vedi [Bloccare una
  raccolta](#bloccare-una-raccolta).

Un backup online non è una raccolta: non si apre mai, si può solo
[sfogliare](#sfogliare-il-backup) e [ripristinare](#ripristinare-le-foto), per
intero o in parte.

I ricordi e l'assistente IA guardano solo la raccolta di importazione.

Ogni raccolta porta con sé anche l'elenco degli album delle altre raccolte, con
quattro piccole immagini di ciascuno, ma mai le chiavi né le password. Su un
computer nuovo, aprire l'ultima raccolta usata: *rangée* le conosce allora
tutte.

### Iniziare una nuova raccolta

Quando il disco è quasi pieno, premere **Inizia una nuova raccolta…** nella
pagina iniziale e scegliere una cartella vuota su quello nuovo. Le foto nuove
vanno lì da quel momento. La vecchia raccolta resta aperta e nulla viene
copiato: i suoi album restano dove sono.

La cartella deve essere vuota. Può essere un intero disco: ciò che il sistema vi
mette da solo, come il suo cestino o `lost+found`, non conta.

Un album sta in una sola raccolta. Per continuarne uno vecchio, dare un altro
nome a quello nuovo, come «Famiglia 2027» dopo «Famiglia 2026».

### Spostare foto in un'altra raccolta

Quando le due raccolte sono aperte, selezionare le foto, premere **Sposta** e
scegliere un album dell'altra raccolta. Le foto vi vengono copiate e
controllate. Le prime vanno poi nel cestino dell'album che lasciano.

### Bloccare una raccolta

Si può bloccare una raccolta per proteggerla: allora si guarda soltanto, e
nessun errore può modificarla. *rangée* non ne blocca mai una da solo. Conviene
bloccare una vecchia raccolta piena, o una che si presta: spuntare **Blocca
questa raccolta** nel menu **Altro** della sua scheda, nella pagina iniziale;
togliere la spunta per sbloccarla. Nel frattempo la scheda dice **Bloccata da
te**.

- Nulla può essere aggiunto, spostato, rinominato, segnato, messo nel cestino o
  eliminato. Cuori, didascalie, parole chiave, persone e luoghi restano come
  sono. *rangée* dice che la raccolta è bloccata quando si prova.
- Si può sempre guardare le foto, cercare, verificare i file, fare il backup e
  condividere. Di una foto condivisa, nella raccolta si scrive solo il link.
- La sincronizzazione viene rifiutata quando una delle due raccolte è bloccata.
- Le foto da analizzare aspettano che la raccolta venga sbloccata.
- Il blocco è conservato nella raccolta: vale su ogni computer. Non ferma gli
  altri programmi, né il gestore di file.

### I numeri della pagina iniziale

I riquadri in cima alla pagina iniziale dicono a che punto sono le tue foto.
Premine uno per saperne di più.

- **3 copie, 2 tipi di disco, 1 altrove** sono le tre parti della regola 3-2-1.
  Verde: tutte le tue foto la seguono. Rosso: nessuna la segue. Giallo: alcune
  la seguono, e *rangée* dice quanti album la seguono per intero, come **1 di 3
  album**; o quante foto non la seguono, quando non sono in nessun album o non
  sono nelle raccolte aperte. Due cartelle dello stesso disco contano come una
  sola copia, e un luogo di condivisione non è una copia.
- Il backup cifrato online conta come una copia conservata altrove, su un
  tipo di disco a sé. Le foto non ancora inviate fanno diventare gialla la
  regola.
- *rangée* non può sapere dove è conservato un disco. Per dirlo, spunta
  **Conservata altrove** nel menu **Altro** della sua scheda.
- **Foto** conta le foto delle raccolte aperte; poi quelle raggiungibili ora,
  in tutte le raccolte connesse; poi tutte quelle che *rangée* conosce, anche
  nelle raccolte assenti. Ogni foto conta una sola volta, anche se ha più
  copie.
- **Liberi** è lo spazio che resta su tutti i tuoi dischi, con quello che
  occupano le tue foto e gli altri file.
- **spazio online** è quanto costano davvero i tuoi spazi su OVH, questo
  mese finora e il mese precedente. Il riquadro c'è solo quando *rangée* ha
  potuto leggerlo: vedi [Quanto costa davvero](#quanto-costa-davvero).
- Album, fotocamere, obiettivi, paesi, volti e parole chiave sono quelli delle
  raccolte aperte.
- Premere il riquadro 3-2-1 dice a quante foto manca una copia, e premere
  **Liberi** dà lo spazio in dettaglio. **Foto** apre la Cronologia, i volti
  aprono la pagina delle persone, e gli altri mostrano la loro sezione del
  pannello sinistro.
- Una scheda **Cestino**, accanto alla prima raccolta, mostra quattro delle
  foto delle raccolte aperte contrassegnate per il cestino o già nel cestino
  del loro album. Dice quante sono, quanti album hanno foto nel cestino e lo
  spazio che occupano, o che il cestino è vuoto. Il suo pulsante è il passo
  successivo: **Sposta tutte nel cestino**, poi **Svuota il cestino…**, che
  prima chiede. **Rimuovi tutti i contrassegni** e **Ripristina tutte** sono in
  **Altro**. Un clic sulla scheda mostra tutte le foto nel cestino.
- Un clic su una raccolta aperta apre l'ultimo album guardato lì.
- Una scheda **Album condivisi** rappresenta ogni account da cui si
  condividono album come pagina web. Mostra quattro delle loro foto e dice
  quanti album e quante foto ci sono. Premendola si vede l'elenco.
- Un posto che non contiene nulla lo dice. Un punto interrogativo significa
  che *rangée* non conosce le sue foto, e la scheda dice perché.

Per le raccolte non connesse, i numeri sono quelli dell'ultima volta che lo
erano. *rangée* li conserva sul proprio computer, e li elimina quando rimuovi
la raccolta dall'elenco.

## Copie di una raccolta

Una copia è una seconda raccolta, o una cartella su un NAS, che contiene gli
stessi album di una delle proprie raccolte, il suo originale: le stesse
cartelle, leggibili senza *rangée* come le prime. Nulla passa dall'una
all'altra da solo: sei tu a chiedere ogni sincronizzazione.

- **Fai una copia sincronizzata…**, nella pagina iniziale, chiede una cartella
  vuota. Se sono aperte più raccolte, chiede prima quale copiare: una copia è
  quella di una sola raccolta. **Copia tutto** copia subito tutti gli album e,
  a ogni sincronizzazione, quelli che farai dopo. **Scegli gli album** non
  copia ancora nulla: prima dici quali.
- La scheda di una copia porta la dicitura **Copia sincronizzata**. Dice che
  cosa farebbe una sincronizzazione: file da portare, file da spostare nel
  cestino, cose dette delle foto da riportare; oppure che è uguale al suo
  originale.
- **Sincronizzazione**, su quella scheda, avvia una sincronizzazione. Gira come
  un'attività, mostra l'avanzamento e si può fermare; il resto viene fatto la
  volta dopo. **Fai tutti i backup adesso**, sotto **Altro** sulla scheda della
  prima raccolta, sincronizza una dopo l'altra tutte le copie collegate, poi
  invia i backup online.
- **Controlla**, sotto **Altro** su quella scheda, rilegge ogni foto della
  copia e la confronta con la sua somma di controllo. I file danneggiati o
  mancanti sono elencati nel Registro. Può richiedere ore e si può fermare;
  il controllo successivo riparte allora dall'inizio.
- Per aprire una copia al posto del suo originale, attiva l'interruttore della
  sua scheda, o scegli **Apri questa copia** sotto **Altro**. Se le due sono
  uguali, è fatto subito. Altrimenti *rangée* chiede, dicendo che cosa manca a
  ciascuna: **Sincronizza, poi cambia**, **Cambia ora** o **Annulla**. Una
  sincronizzazione interrotta o non riuscita lascia la raccolta aperta com'è.
- Quando la raccolta che lasci è assente, le due non possono essere
  confrontate: il cambio è fatto, e la scheda lo dice. La scheda di una copia
  dice quando è stata sincronizzata l'ultima volta.
- Una copia che contiene solo alcuni album si può aprire anch'essa: la sua
  scheda dice quanti ne contiene. Ciò che vi importi va, alla prossima
  sincronizzazione, in una raccolta che conserva tutti gli album.

Che cosa fa una sincronizzazione:

- Porta a ogni copia i file che l'altra ha in più. Ogni file viene riletto e
  confrontato con il suo checksum.
- Una foto buttata su una copia va nel cestino dell'altra, da dove si può
  riprendere.
- Ciò che si dice di una foto passa all'altra copia: stelle, etichetta,
  testi e parole chiave; il suo segno; la sua posizione; i nomi dei volti.
  Quando le due copie hanno cambiato lo stesso tipo di cosa, resta la più
  recente; due tipi diversi sono conservati entrambi.
- Ciò che è stato calcolato (qualità, volti, didascalie) e dove le foto sono
  state condivise viene riportato anch'esso.
- Una copia segnata come in uso da un altro computer non viene
  sincronizzata.

### Scegliere gli album di una copia

Una copia può contenere solo alcuni album, per un disco più piccolo o un
NAS. **Un album viene copiato intero o per niente**, mai solo alcune delle
sue foto.

Nessuna raccolta è al di sopra delle altre: ognuna contiene tutti gli album, o
solo alcuni. Nelle impostazioni, sotto Generale, **Ogni sincronizzazione porta
gli album mancanti anche in** ha un interruttore per ogni raccolta aperta.
Attivalo per quella che deve contenere tutto, come quella sul disco grande: ogni
sincronizzazione vi copia gli album che si trovano solo nelle sue copie.
All'inizio è attivo. Se lo disattivi, la raccolta conserva gli album che
contiene e riceve solo quelli che scegli.

Ogni album ha uno stato per ogni copia, come per ogni backup online:

- **Predefinito**: fa quello che dice la copia. **Copia tutti gli album in
  modo predefinito**, nelle impostazioni della copia, è sì o no, e vale anche
  per gli album che farai dopo.
- **Copia**: ci va, qualunque sia la scelta predefinita.
- **Non copiare**: non viene tenuto lì, qualunque sia la scelta predefinita.

Lo stato si sceglie negli stessi posti di quello del backup online: nella
pagina degli album; nel menu dell'album, sotto **Copie locali**; nel pannello
destro, quando l'album è aperto e nessuna foto è selezionata; e nella pagina
Importa, per un nuovo album. Si può scegliere da qualunque delle tue raccolte.
Nulla viene copiato né eliminato prima della prossima sincronizzazione.

**«Non copiare» elimina l'album dalla copia.** Il backup online è diverso:
lì un album di cui non fai più il backup resta online.

- Prima ti viene chiesto. Alla prossima sincronizzazione l'album viene
  sincronizzato, poi ogni foto viene riletta nella raccolta originale e
  confrontata. Una foto che lì manca o è danneggiata resta sulla copia, e
  *rangée* ti dice quale.
- Un album resta intero sulla copia, e *rangée* ti dice perché, quando il suo
  cestino lì contiene ancora foto, o quando contiene file che la raccolta
  originale non ha, come quelli di darktable.
- Quando disattivi **Copia tutti gli album in modo predefinito**, *rangée*
  chiede se tenere o eliminare gli album già sulla copia.
- Un album fatto sulla copia va nella raccolta originale se questa conserva
  tutti gli album, e resta sulla copia.
- Un album che deve lasciare entrambe le raccolte resta in una di esse.

**Impostazioni**, sotto **Altro** sulla scheda di una copia, apre una
finestra con la sua cartella, il suo spazio, che cosa farà la prossima
sincronizzazione, e se tutti gli album ci vanno per impostazione predefinita.
Una sincronizzazione non parte se lo spazio non basta. **Rimuovi da questo
elenco**, sempre sotto **Altro**, toglie una copia dalla pagina iniziale, e
ciò che contiene resta sul suo disco. Quando una copia non è collegata, gli
album mostrano che cosa vi è stato visto l'ultima volta, con la data, e per
quella copia non si può scegliere nulla.

Non ancora riportato: il contenuto del cestino, i file che altri programmi
scrivono accanto alle foto, e le copie modificate.

## Portare a casa le foto di un viaggio

In viaggio puoi lavorare in una raccolta del portatile, poi portare le sue foto
nella raccolta che usi a casa. Le due sono separate, non copie l'una
dell'altra.

1. Collega la raccolta di casa. Se non è la raccolta di importazione, premi
   **Importa qui** sulla sua scheda.
2. Sulla scheda della raccolta del portatile, apri **Altro**, poi **Porta le
   sue foto nella raccolta di importazione…**.
3. Seleziona gli album da portare. Ognuno dice quante delle sue foto sono
   nuove.
4. Segui l'avanzamento in **Attività**. Si può fermare; rifai la stessa cosa
   per portare il resto.
5. Alla fine, scegli se lasciare le foto sul portatile o spostarle nel suo
   cestino.

Che cosa viene portato, e come:

- Una foto si riconosce dal suo contenuto. Quella che la raccolta di casa ha
  già, anche in un altro album o con un altro nome, non viene copiata di nuovo.
  Quella che è nel suo cestino viene esclusa.
- Ogni file viene riletto e confrontato. Un file danneggiato sul portatile
  non viene copiato, e il **Registro** dice qual è.
- Quando le due raccolte hanno un album con lo stesso nome e altre foto, una
  finestra chiede: **Rinomina** quello del portatile, oppure **Unisci** i due.
  L'unione copia le foto del portatile nell'album di casa. Poi si sceglie che
  cosa succede sul portatile: non cambiare nulla, spostare le sue foto nel suo
  cestino, o copiarvi quelle che gli mancano.
- Una foto diversa con lo stesso nome riceve un numero, insieme al suo file
  raw.
- Ciò che si dice di una foto e ciò che è stato calcolato vengono con essa.
  Quando le due raccolte dicono lo stesso tipo di cosa, resta la più recente.
- Vengono anche le modifiche di darktable e le copie esportate. Quando sono
  diverse, quelle della raccolta di casa restano come sono.
- Nulla cambia sul portatile durante la copia. Solo le foto che sono nella
  raccolta di casa con tutto ciò che le accompagna possono andare nel cestino
  del portatile, da dove si possono ripristinare.

### Svuotare il portatile per il prossimo viaggio

Quando le foto sono nella raccolta di casa e nel cestino del portatile, il
portatile si può svuotare in una volta sola. La raccolta di casa deve essere
connessa ed essere la raccolta di importazione: lì le foto vengono prima
controllate.

- Sulla scheda della raccolta del portatile, apri **Altro**, poi **Svuota
  questa raccolta per il prossimo viaggio…**. Una finestra dice quante foto
  verrebbero eliminate e quanto spazio si libera, e prima chiede.
- Vengono eliminate solo le foto del cestino, e solo dopo che ogni file della
  loro copia nella raccolta di casa è stato letto e trovato identico. Una foto
  la cui copia manca o è danneggiata resta, come quella modificata in seguito
  sul portatile. Il **Registro** dice quali sono.
- Le foto che hai buttato in viaggio non sono mai andate nella raccolta di
  casa. Una casella, all'inizio non selezionata, elimina anche quelle.
- Un album rimasto senza foto va nel cestino della raccolta.
- Il portatile ricorda le foto eliminate così. Se al prossimo viaggio sono
  ancora sulla scheda, la pagina Importa le mostra come già importate.

La scheda della raccolta del portatile dice quante delle sue foto non sono
nella raccolta di importazione.

## Account

Un account è un posto online che *rangée* può raggiungere. Gli account si
aggiungono nelle impostazioni, sotto **Account**. All'inizio l'elenco è
vuoto: *rangée* non ne ha bisogno per importare, ordinare e annotare le foto.

Di quali album fare il backup si sceglie su ogni album. Che cosa accompagna
le foto condivise si imposta sotto **Condivisione**.

- **Il tuo S3**: uno spazio tuo, in affitto da OVH o altrove, o gestito da te.
  Per il backup e per gli album condivisi come pagina web.
- **SFTP**: file su un server, cifrati lungo il percorso, tramite SSH. Anche
  questo per entrambi.
- **FTPS**: file su un server, tramite FTP con cifratura. Anche questo per
  entrambi.
- **FTP**: file su un server, senza cifratura. Anche questo per entrambi.
- **Immich**: il proprio server di foto. Per condividere.
- **Pixelfed**: un social network per le foto. Per condividere.
- **Wikimedia Commons**: foto libere, per Wikipedia. Per condividere, non
  ancora finito.
- **OVH API**: la chiave che legge quanto costano davvero gli spazi
  online su OVH. Né per il backup né per condividere. Vedere [Quanto costa
  davvero](#quanto-costa-davvero).

Si possono avere più account di ogni tipo, e uno stesso account può servire
sia per il backup sia per gli album condivisi.

### Aggiungere un account

Premere **Aggiungi un account**, scegliere il tipo, poi compilare ciò che
serve. *rangée* prova l'account prima di aggiungerlo, e dice perché quando non
funziona. Si può correggere ciò che si è scritto, o premere **Conserva
comunque** per correggerlo più tardi. A ogni tipo di account si può dare un
nome a scelta.
**Prova** prova l'account in qualsiasi momento, così come è scritto, e non
salva nulla. Per un server con un indirizzo web, invia anche una pagina
minuscola, la guarda come farebbe chiunque, e la toglie.

- **Il tuo S3**: l'endpoint, cioè l'indirizzo che l'azienda dà per lo spazio; il
  nome del contenitore, che altri chiamano bucket; e le due chiavi. Per OVH, la
  finestra dice che cosa fare lì, passo dopo passo.
- **SFTP**: il server, l'utente, e una password o una chiave SSH. Per una
  chiave, scegliere il file di quella privata, il cui nome non finisce con
  `.pub`. *rangée* ricorda dove si trova il file e non lo copia mai. Il server
  mostra prima la propria chiave, e nessuna password viene inviata prima che
  sia accettata.
- **FTPS** e **FTP**: il server, l'utente e la password. L'azienda che
  ospita il proprio sito web fornisce questi tre dati, spesso sotto «Accesso
  FTP». **Con FTP, altri lungo il percorso possono leggere la password e i
  file.** Preferire SFTP o FTPS quando il server offre uno dei due.
- **La porta**, per SFTP, FTPS e FTP: lasciarla vuota per quella abituale, 22
  per SFTP, 21 per FTPS e FTP. Scriverne un'altra se l'azienda la dà. Un
  server che accetta FTPS solo sulla porta 990 non funziona con *rangée*.
- **L'indirizzo web e le due cartelle**, per SFTP, FTPS e FTP: un server ha
  spesso un indirizzo per inviare i file e un altro per vederli in un browser.
  Scriverli entrambi, ciascuno con la sua cartella. Le due cartelle sono lo
  stesso posto: spesso la cartella `www/photos` di `ftp.example.org` si vede
  su `https://www.example.org/photos`. Servono solo agli album condivisi come
  pagina web: un backup ne fa a meno.
- **Immich**: vedere [Configurazione](#configurazione).
- **Pixelfed**: vedere [Connettere il proprio
  account](#connettere-il-proprio-account).

Le password e le chiavi sono conservate nel portachiavi del computer, mai nella
raccolta.

### Modificare o rimuovere un account

L'elenco dice di ogni account che cosa lo usa, con un link per andarci.
**Modifica** ne cambia l'indirizzo, le chiavi o la password. **Rimuovi**
dice prima che cosa usa l'account, e chiede conferma. Ciò che contiene
online resta lì.

### Portare i propri account su un altro computer

Aggiungerli a mano su un nuovo portatile è lungo. In **Impostazioni**,
**Account**:

- **Esporta gli account…** crea un solo file con tutti: le chiavi, le password
  e i backup con le loro passphrase. Si sceglie una password principale, che
  cifra il file.
- **Importa account…**, sull'altro computer, chiede quel file e la sua
  password. Aggiunge gli account che non ci sono ancora.
- **Quando un account è da entrambe le parti ma è diverso**, *rangée* dice che
  cosa cambia e chiede quale tenere: quello sul proprio computer o quello nel
  file.

Se si dimentica la password principale, nessuno può aprire il file. Chi ha
entrambi può usare gli account: conservarli separati, ed eliminare il file una
volta importato. I file delle chiavi SSH non sono inclusi: vanno copiati a
parte. Wikimedia Commons può chiedere di connettersi di nuovo.

## Fare il backup online

*rangée* può inviare una copia degli album scelti, e di ciò che si dice delle
loro foto, al tuo spazio S3, o al tuo server via SFTP, FTPS o FTP. Tutto viene
cifrato sul computer prima di partire. L'azienda che lo conserva non vede né le
foto né i loro nomi; vede quanti file ci sono, la loro dimensione e quando
arrivano.

Il backup e il ripristino sono stati provati entrambi da OVH, sullo spazio S3
dell'autore, con un solo album di 20 foto, ma non ancora con una grande
raccolta. Il backup via SFTP, FTPS e FTP non è ancora stato provato con un vero
fornitore di hosting. Fino ad allora, non considerarlo l'unica copia.

### Configurare il backup

Nelle impostazioni, sotto Account, [aggiungere
l'account](#aggiungere-un-account) se non c'è. Poi premere **Modifica**
accanto, e **Fai il backup su questo account…**. Una finestra chiede:

1. Per un server, la cartella in cui va il backup. È meglio una cartella che
   nessun sito web mostra. Se non c'è, *rangée* la crea.
2. La passphrase, di 12 caratteri o più, scritta due volte. Oppure premere
   **Genera**: *rangée* estrae a caso sei parole inglesi e le mostra. Se
   l'account contiene già un backup di queste foto, scrivere la passphrase di
   quello.

Premere **Aggiungi questo backup**. Si riapre la finestra dell'account, con
il suo backup: scegliere da lì [quali album](#scegliere-gli-album) vi vanno.
Non viene ancora inviata nessuna foto: per questo, premere **Fai backup**.

Un contenitore, o una cartella di un server, contiene il backup di tutte le
raccolte, con una sola passphrase. Ciò che due raccolte contengono entrambe
viene inviato una volta sola.

Scrivere la passphrase su carta e conservarla lontano dal computer. Nessuno
può aprire il backup senza di essa, nemmeno chi l'ha scelta, e niente può
sostituirla.

**Copia** e **Salva come testo…** portano la passphrase altrove: in un
gestore di password, alla stampante, su una chiavetta USB. Sono accanto a
essa in questa finestra e in quella dell'account, finché il portachiavi la
conserva. Chiunque può leggere il file di testo: non lasciarlo sul computer.

La passphrase è conservata nel portachiavi del computer, mai nella raccolta.
**Dimentica** la toglie da lì. Il backup resta online, ma *rangée* non può
usarlo finché la passphrase non viene scritta di nuovo.

Un server non verifica ciò che riceve. Perciò *rangée* rilegge ogni file dopo
averlo inviato via SFTP, FTPS o FTP: è più lento del tuo spazio S3.

### Più backup

Ogni backup online ha la sua scheda nella pagina iniziale, accanto a quelle
delle copie: dice il tipo di spazio, quanti album contiene e a che punto è.

**Fai tutti i backup adesso**, sotto **Altro** sulla scheda della prima
raccolta, li esegue tutti: prima le copie collegate, poi i backup online, uno
dopo l'altro. Uno spazio che costa poco può contenere tutto, e uno più veloce
solo alcuni album: ognuno ha la sua passphrase e i suoi album.

**Impostazioni**, sotto **Altro** sulla scheda, apre la finestra dell'account,
dove si può cambiare tutto: la passphrase, se tutti gli album ci vanno per
impostazione predefinita e, sul tuo S3, il tipo di spazio e il suo prezzo.
**Rimuovi**, in fondo a quella finestra, ferma questo backup e ne dimentica la
passphrase. Ciò che contiene resta online, e il suo account resta sotto Account.
Nella regola 3-2-1 contano le foto inviate a ogni backup online.

### Scegliere gli album

**Un album va nel backup intero o non ci va affatto.** Vanno tutte le sue
foto e i suoi video, con ciò che se ne dice. Non è possibile fare il backup
solo di una parte delle foto di un album: per lasciarne fuori alcune,
spostarle in un altro album.

Ogni album ha uno stato per ogni spazio. Uno riempito da un altro contenitore
non è mostrato con gli album: contiene ciò che l'altro gli invia.

- **Predefinito**: fa come dice lo spazio. **Fai il backup di tutti gli album
  per impostazione predefinita**, nella finestra del suo account, è sì o no,
  e vale anche per gli album creati in seguito. All'inizio è no.
- **Fai il backup**: va lì, qualunque sia il valore predefinito.
- **Non fare il backup**: non va lì, qualunque sia il valore predefinito.

Lo stato si imposta in tre posti: nella pagina degli album, che si apre con
un clic su **Album** nel pannello sinistro e dice di ogni album a che punto
è il suo backup; nel menu dell'album, sotto **Backup online**; e nel
pannello destro, quando l'album è aperto e nessuna foto è selezionata.

Quando si importano foto in un nuovo album, la pagina Importa chiede la
stessa cosa sotto il nome dell'album, per ogni copia e ogni spazio online.

**Fai ora il backup di questo album**, nello stesso menu, invia questo album
senza gli altri. Se non doveva andare lì, il suo stato diventa **Fai il
backup**.

Un album tolto dal backup non viene più inviato. Ciò che ne è stato inviato
resta online, ed è ripristinato con il resto. Quando un backup viene
interrotto a metà di un album, il successivo invia ciò che ne manca.

### Il tipo di spazio

La pagina di un backup sul tuo S3 ne offre tre, per le foto inviate da quel
momento. **Standard** non ha condizioni. **Infrequent Access** e **Active
Archive** sono pensati per ciò che si legge di rado: OVH fa pagare il recupero
delle foto, e almeno 30 o 90 giorni. Non tutte le regioni li hanno. Confrontare
prima i prezzi. Il tipo più lento, Cold Archive, non è offerto: le sue foto
vanno richieste, e poi attese.

### Inviare le foto

Premere **Fai backup**, nella pagina iniziale o nelle impostazioni. Viene
inviato solo ciò che il backup non ha ancora. Le Attività mostrano quanti
file e quale quantità sono stati inviati, e il tempo rimanente. Si può
interrompere in qualsiasi momento: il backup successivo riprende da lì. Un
file che non è stato possibile inviare è indicato nel Registro, e viene
inviato la volta dopo.

La pagina iniziale ha una scheda **Backup online** per ogni spazio online.
Dice quante foto restano da inviare, quando è stato fatto l'ultimo backup e
quanto costa lo spazio al mese. *rangée* non fa mai il backup da solo: premere
il pulsante dopo ogni importazione. La scheda mostra quattro delle foto che
lo spazio contiene, dalle piccole immagini conservate sul proprio computer.

Un backup invia gli album di tutte le raccolte aperte, una raccolta dopo
l'altra. Una raccolta non connessa viene nominata alla fine: i suoi album
restano online come sono stati inviati l'ultima volta. Con più raccolte aperte,
la data sulla scheda è quella della raccolta il cui backup è più vecchio.

Se un album è stato modificato su una copia di una raccolta e il backup è stato
fatto da lì, *rangée* chiede di sincronizzare prima le due. Altrimenti i titoli
e i cuori più vecchi di questa raccolta sostituirebbero online quelli più
recenti.

Un'icona mostra a che punto è ogni backup: fatto, in attesa del prossimo
backup, in invio, interrotto, non riuscito, non nel backup, oppure non più
nel backup ma ancora online. Il puntatore sopra lo dice.

### Sfogliare il backup

Per ritrovare una foto non serve ripristinare un album. Nel menu **Altro**
della scheda del backup, premere **Sfoglia…**. Una finestra mostra gli album
che sono online, con le loro immagini piccole e i loro testi.

- **Quale backup** torna a un giorno precedente, per ritrovare una foto o un
  album eliminati da allora.
- Un doppio clic apre una foto a grandezza intera. Sinistra e Destra passano
  alla precedente e alla successiva, Esc torna all'elenco.
- Per riavere delle foto, spuntarle e premere **Riporta**. Vengono copiate nel
  loro album, nella raccolta da cui provengono se è aperta, altrimenti nella
  raccolta di importazione. Arrivano anche i file raw, i testi e i cuori, e
  ogni file viene controllato. Un album che non esiste più viene ricreato.

Una foto che è ancora nella raccolta non viene copiata due volte, e una che è
nel cestino del suo album ne esce. Quando un'altra foto dell'album ha lo stesso
nome, non viene sostituito nulla, e il **Registro** lo dice. Un file che è
nella raccolta ma danneggiato non viene riparato: ripristinare invece il suo
album in una cartella vuota.

Le immagini piccole e i testi restano sul proprio computer, così un album si
apre subito la volta dopo, anche senza rete. **Elimina le immagini piccole**
li cancella. Le foto viste a grandezza intera vengono eliminate alla chiusura
della finestra. Il backup non cambia mai.

Da OVH, con **Infrequent Access** e **Active Archive**, aprire una foto o
riportarla ha un costo. Guardare gli album e le immagini piccole no. Questa
finestra è stata provata solo con uno spazio di prova, non ancora da OVH.

### Ripristinare le foto

Premere **Ripristina…** sulla scheda del backup, nella pagina iniziale. Una
finestra chiede:

- **Quale raccolta**, quando lo spazio contiene il backup di più raccolte: un
  ripristino riporta gli album di una sola. Per un'altra, ripristinare di nuovo
  in un'altra cartella.
- **Quale backup**: l'ultimo, o uno precedente secondo la data.
- **Quali album**: tutti, o quelli spuntati. Ognuno mostra il numero di foto
  e le dimensioni.
- **Dove**: in una cartella vuota, o su un disco vuoto.

La finestra dice quanto c'è da ripristinare e quanto spazio è libero. Nulla
comincia se lo spazio non basta. Le foto vengono scaricate, decifrate e
confrontate con la loro somma di controllo una per una. Non cambia nulla nelle
raccolte, né online.

Le Attività mostrano l'avanzamento, ed è possibile interrompere. Per
continuare, ripristinare di nuovo gli stessi album nella stessa cartella:
ciò che c'è già non viene scaricato due volte. Alla fine *rangée* dice quante
foto sono tornate, e nomina ogni file che non è tornato, con il motivo.

La cartella è allora una raccolta di *rangée* come le altre: premere **Apri
questa raccolta** per vederne gli album. Se sono stati ripristinati solo alcuni
album, è una copia che contiene solo quelli. Può essere sincronizzata e se ne
può fare il backup online come per le altre.

L'azienda può far pagare il ritorno delle foto, soprattutto dai tipi di
spazio pensati per ciò che si legge di rado.

### Come funziona il tuo spazio S3, e che cosa si paga

![Come funziona il tuo spazio S3, e che cosa si paga](s3.svg)

S3 è un modo di conservare file sui computer di un'azienda e di pagare quello
che si usa. Amazon è stata la prima; molte altre aziende offrono oggi uno
spazio che funziona allo stesso modo, tra cui OVH. I file stanno in un
**contenitore**, detto anche «bucket». Non c'è una dimensione da scegliere:
cresce con quello che ci si mette. Due chiavi lo aprono, e il suo endpoint
dice dove si trova.

Non c'è un prezzo unico. La fattura somma più cose, e ogni azienda ha i suoi
prezzi:

- **Spazio**: quello che si conserva, per tutto il tempo in cui lo si
  conserva. Il prezzo è quello di 1 GB per un mese: 100 GB tenuti mezzo mese
  costano quanto 50 GB tenuti un mese intero. Con il **Versioning** attivo
  contano anche le vecchie versioni che un contenitore conserva.
- **Caricamento**, detto anche «ingress» o traffico in entrata: quello che si
  invia. La maggior parte delle aziende non lo fa pagare.
- **Scaricamento**, detto anche «egress» o traffico in uscita: tutto ciò che
  lascia il contenitore verso internet. È ciò che si legge quando si sfoglia o
  si ripristina un backup, e anche ogni foto vista da chi apre un album
  condiviso come pagina web. Alcune aziende fanno pagare ogni GB, e può
  costare più che conservare quel GB per un mese. È la solita sorpresa di una
  fattura.
- **Richieste**: ogni file inviato, letto o elencato è una richiesta. Alcune
  aziende le fanno pagare, a migliaia.
- **Spazio freddo**: i tipi pensati per ciò che si legge di rado costano meno
  da conservare. Ma ogni GB riletto ha un prezzo, oltre allo scaricamento, e
  un file eliminato presto si paga come se fosse rimasto un certo numero di
  giorni.

Da OVH, con il tipo **Standard**, si paga solo lo spazio: caricamento,
scaricamento e richieste sono gratuiti. **Infrequent Access** e **Active
Archive** aggiungono il prezzo della rilettura, e almeno 30 o 90 giorni. È
quanto diceva [la pagina di
OVH](https://www.ovhcloud.com/en-ie/public-cloud/object-storage/classes/) nel
dicembre 2026. Amazon, per esempio, fa pagare anche [lo scaricamento e le
richieste](https://aws.amazon.com/s3/pricing/). Conviene guardare i prezzi
della propria azienda prima di scegliere.

Un esempio, con prezzi inventati: a 0,01 € per 1 GB al mese, un backup di 500
GB costa 5 € ogni mese. Se lo scaricamento costa 0,05 € per 1 GB,
ripristinarlo tutto costa 25 €, una volta. Dove lo scaricamento è gratuito,
non costa niente di più.

### Quanto costa

*rangée* stima quanto costa al mese ogni spazio online: per ogni album nella
pagina degli album e nel pannello destro, e per ogni spazio nella pagina
iniziale. Di un album che non va in uno spazio, la pagina dice quanto
costerebbe lì.

La stima conta tutto ciò che deve trovarsi lì a backup completo. Per OVH,
*rangée* usa i suoi prezzi pubblici di dicembre 2026, tasse escluse. Per
un'altra azienda, scrivere il prezzo di 1 GiB per un mese nella finestra del
suo account; ciò che si scrive lì sostituisce anche il prezzo di OVH. Per un
server via SFTP, FTPS o FTP non viene stimato nulla.

Il recupero delle foto, le vecchie versioni che un contenitore conserva e i
giorni minimi addebitati da OVH non sono contati. Fa fede la fattura
dell'azienda.

### Quanto costa davvero

La stima è solo un calcolo. Se gli spazi online sono su OVH, *rangée* può
anche leggere quanto OVH conta davvero per loro. Non conosce ancora altre
aziende.

Le chiavi di uno spazio non possono leggere quanto costa: OVH chiede un'altra
chiave. Quando si aggiunge il proprio spazio S3 su OVH, *rangée* propone di
aggiungere anche quella chiave. Si può fare anche più tardi:

1. In **Impostazioni**, **Account**, premere **Aggiungi un account** e
   scegliere **OVH API**.
2. Premere **Apri la pagina di OVH** e accedere lì con l'account che
   contiene i propri contenitori.
3. Dare un nome alla chiave e scegliere per quanto tempo è valida. Lasciare
   come sono le due righe che iniziano con GET: con esse la chiave può solo
   leggere i progetti e il loro uso. Non può ordinare, modificare o
   eliminare nulla.
4. Se l'indirizzo Internet di casa non cambia mai, si può permettere solo
   quell'indirizzo. Altrove la chiave non serve allora a nessuno, ma neanche
   *rangée* può leggere i costi in viaggio.
5. Premere **Create keys** su OVH e copiare i tre codici in *rangée*. OVH li
   mostra una sola volta. Sono conservati nel portachiavi del computer.

Un riquadro della pagina iniziale mostra poi il totale di questo mese finora
e quello del mese precedente. Premerlo per vedere ogni contenitore, mese per
mese. Sono contati solo i contenitori che *rangée* usa, non gli altri che si
possono avere lì.

*rangée* chiede a OVH una volta al giorno. **Leggi i costi**, in quella
finestra, chiede di nuovo subito.

Gli importi sono quelli che conta OVH. Possono essere diversi dalla fattura,
per esempio per le imposte.

### Un contenitore che OVH copia in un'altra regione

OVH può copiare da solo un contenitore in un'altra regione, cosa che chiama
replica. Si attiva su OVH. Nella finestra dell'account, premere **Duplica**,
poi scrivere l'endpoint e il nome dell'altro contenitore. Diventa un account
in più. Tutto il resto viene copiato; le chiavi devono poter leggere l'altro
contenitore.

Il duplicato è uno spazio come gli altri, ma **OVH lo riempie da un altro
contenitore** è attivo: *rangée* non ci invia nulla. Dopo ogni backup, *rangée*
guarda quali foto sono arrivate lì, e guarda di nuovo ogni cinque minuti per
un'ora finché ci sono tutte. **Controlla** guarda subito. Una foto conta lì,
come una copia in più nella regola 3-2-1, quando tutti i suoi file sono
arrivati. I due contenitori dipendono sempre dallo stesso account su OVH.

Se il primo contenitore va perso, aprire la finestra dell'account del
duplicato e disattivare **OVH lo riempie da un altro contenitore**: i backup
continuano lì. Il primo non serve per questo.

OVH non copia da solo ciò che è stato inviato prima di attivare la replica:
chiedere lì di replicare gli oggetti esistenti. Quando si cambia la
passphrase del primo contenitore, scrivere quella nuova anche nel duplicato.

### Cambiare la passphrase

Scrivere o generare un'altra passphrase e premere **Cambia la passphrase**.
Le foto non vengono inviate di nuovo. Un contenitore che conserva le
versioni ha ancora la sua chiave precedente, che la passphrase precedente
apre: se qualcuno ha visto quella passphrase, ricominciare in un nuovo
contenitore.

## Importare

### Da una scheda o da una cartella

Una sorgente è un volume con una cartella `DCIM`, o una cartella qualsiasi
scelta dall'utente, sottocartelle comprese. Ogni file viene copiato, riletto
dalla raccolta e confrontato tramite la somma di controllo SHA-256 prima di
contare come importato. Un'importazione si interrompe non appena il disco
rifiuta un file, o quando tre copie di seguito risultano diverse dalla loro
sorgente.

![Che cosa fa un'importazione a un file](import.svg)

### Da un telefono o da una fotocamera via USB

Il dispositivo compare nella pagina iniziale e tra le sorgenti della pagina
Importa. Un telefono deve essere sbloccato, con «Trasferimento di immagini»
(PTP) scelto come uso dell'USB. Le sue cartelle di immagini sono elencate,
ciascuna con una casella: la cartella della fotocamera di un telefono è
inizialmente spuntata. Ciò che è stato preso da un dispositivo viene ricordato
nella raccolta di importazione, così la volta successiva viene mostrato solo
ciò che è nuovo. I file vengono copiati, verificati ed eliminati con le regole
di una scheda di memoria.

Non ancora: i filmati di un dispositivo non mostrano alcuna anteprima
prima di essere importati, e un'importazione da un dispositivo che è stata
interrotta non riparte da sola.

### Scegliere che cosa importare

- La sorgente è mostrata con **una riga per evento**, con alcune
  delle sue foto. Un evento è ciò che è stato scattato nello stesso luogo
  senza una pausa di più di un giorno: una serata che va oltre la mezzanotte
  resta su una sola riga. Le foto che non dicono dove sono state scattate
  vengono separate dopo sei ore senza foto. L'elenco può essere ordinato per data poi luogo, o per
  luogo poi data.
- Le caselle **JPEG/HEIF**, **Raw** e **Video** scelgono quali file
  importare; *rangée* le ricorda. Una foto che ha solo un JPEG viene lasciata
  fuori quando JPEG/HEIF non è spuntato, e la pagina dice quante sono.
  Quello che viene lasciato fuori resta sulla scheda e non viene mai
  eliminato. È possibile importarlo più tardi: un file raw si unisce allora
  alla sua foto.
- Spuntare le righe da importare facendo clic o trascinando su di esse.
- Digitare un **nome di album**, quindi fare clic sulle righe da
  inserirvi. Le righe con lo stesso nome condividono l'album; le righe
  senza album vengono archiviate per giorno.
- Sotto il nome dell'album, tre campi facoltativi accolgono un **titolo, una
  didascalia e parole chiave**. Vengono scritti su ogni foto importata in
  quell'album. Le foto già presenti nella raccolta vengono lasciate come sono.
- Le righe **già importate** lo indicano, e dicono quando. Un file il cui
  contenuto è già nella raccolta non viene copiato di nuovo, quindi importare
  due volte la stessa scheda non fa danni. Una foto nel cestino di un album
  conta come importata finché quel cestino non viene svuotato.
- Quando un'altra raccolta contiene le foto, la riga lo dice e all'inizio non è
  spuntata, anche se quella raccolta non è connessa. Spuntarla per averle anche
  in questa raccolta.

### Dopo l'importazione

Quattro caselle in cima alla pagina Importa dicono che cosa viene calcolato
dalle foto una volta importate: **Qualità e foto simili**, **Descrivere le
foto**, **Trovare le persone**, **Leggere il testo**. La descrizione ha
bisogno della prima. Il loro stato iniziale si sceglie nelle impostazioni.
Nulla viene calcolato se una casella non è spuntata; gli album più vecchi
vengono elaborati dal loro menù. Vedere [Ciò che *rangée* calcola dalle
foto](#ciò-che-rangée-calcola-dalle-foto).

### Copiare o spostare

In alto nella pagina Importa, scegliere **Copia** o **Sposta**:

- **Copia**: le foto restano anche dove sono. È la scelta iniziale; per una
  scheda, un telefono o una fotocamera si cambia nelle impostazioni.
- **Sposta** dallo stesso disco: le foto cambiano cartella e nulla viene
  riscritto. È più veloce e non occupa altro spazio. Ogni file viene letto una
  volta, per la sua somma di controllo.
- **Sposta** da un altro posto: ogni foto viene copiata. Una volta copiate e
  verificate tutte, vengono eliminate da dov'erano. Nulla viene eliminato dopo
  un'importazione interrotta o annullata, né un file cambiato nel frattempo, né
  uno che ha preso un altro nome perché il suo era occupato.

**Sposta** non viene proposto per una sorgente protetta da scrittura. Le
cartelle rimaste vuote restano dove sono. Se manca la corrente durante uno
spostamento, *rangée* ritrova le foto alla successiva apertura della raccolta e
rimette a posto quelle che non sono ancora in un album.

I file XMP, come quelli di darktable, seguono la loro foto. Quando la foto è
già nella raccolta, il suo file XMP resta dov'era.

### Le foto che si hanno già in cartelle

*rangée* non lavora in una cartella che contiene già foto: una nuova raccolta
inizia vuota. Per mettere ordine in vecchie cartelle:

1. Premere **Inizia una nuova raccolta…** e scegliere una cartella vuota, anche
   sullo stesso disco.
2. Nella pagina Importa, premere **Scegli una cartella…** e scegliere quella
   vecchia.
3. Scegliere **Sposta**, poi dare un nome agli album come per ogni importazione.

## Le attività, e uscire mentre sono in corso

Il pannello Attività, in fondo alla finestra, mostra ogni lavoro con il suo
avanzamento, il tempo trascorso, il tempo rimanente e l'ora prevista per la
fine. Un'attività può essere interrotta; ciò che ha fatto resta fatto. Il
Registro, lì accanto, elenca ciò che è successo file per file. Mentre
un'attività è in corso, un cerchio attorno all'icona del pulsante
**Attività** ne mostra l'avanzamento.

Gli album in attesa di elaborazione formano una coda nello stesso pannello, una
riga per album. Alcune frecce anticipano o posticipano un album, un pulsante lo
mette in pausa e un altro interrompe ciò che resta da fare per esso. La coda è
conservata nella raccolta.

![La coda degli album da elaborare](queue.svg)

Se si esce mentre un lavoro è in corso, *rangée* prima chiede:

- **Non uscire.**
- **Esci e interrompi le attività**: la volta successiva non riprende
  nulla, e la coda degli album viene svuotata.
- **Esci e riprendi al prossimo avvio**: un'importazione, una verifica e gli
  album in attesa ripartono da dove si erano fermati, alla prossima apertura
  della loro raccolta.

## Messaggi

La campana, in alto a destra nella finestra subito a sinistra del menù,
conserva ciò che serve sapere. Un punto su di essa dice che c'è un messaggio
non letto. Un clic sulla campana, o Ctrl+M, apre l'elenco, raggruppato per
tipo:

- **Problemi**: un'attività non è riuscita, o ci sono file da guardare.
  Viene detto anche quando l'attività era breve.
- **Da *rangée***: una nuova versione, o un messaggio importante, scritti sul
  sito di *rangée*. Vengono letti una volta al giorno. Non viene inviato nulla
  sull'utente né sulle foto; il sito vede l'indirizzo internet, come per
  ogni pagina. Un interruttore in **Impostazioni**, **Generale**, li
  disattiva.
- **Copie e backup in ritardo**: alcune foto aspettano da più di un mese di
  andare in una delle copie o in uno dei backup online.
- **Dischi quasi pieni**: resta meno del 5 % libero sul disco della raccolta di
  importazione o su una copia collegata.
- **Album ancora condivisi**: un album è stato condiviso come pagina web, o
  aggiornato, più di 6 mesi fa, e chi ha il link lo vede ancora. Un clic
  apre l'elenco in cui si può smettere di condividerlo.
- **Attività terminate**: le foto condivise sono arrivate, o un'altra
  attività avviata a mano è durata più di un minuto, ed è finita.
- **Sfida fotografica**: i temi che Wikimedia Commons, la raccolta di foto
  di Wikipedia, propone ogni mese. Tutti possono partecipare, con foto che
  non ci sono ancora. Un messaggio al mese; un clic apre la pagina della
  sfida nel browser. Un interruttore in **Impostazioni**, **Generale**, la
  disattiva.
- **Ricordi**: i ricordi del giorno. Un messaggio al giorno, che sostituisce
  quello del giorno prima.

Un clic su un problema apre il Registro; un clic su un altro messaggio apre la
pagina di cui parla. Un messaggio conta come nuovo finché non viene aperto o
segnato come letto; allora appare in grigio, e il suo primo pulsante lo segna
di nuovo come da leggere. I due pulsanti accanto a un messaggio lo segnano come
letto e lo eliminano; **Segna tutti come letti** e **Elimina tutti** lo fanno
per tutto l'elenco. Una notifica della scrivania ha gli stessi due pulsanti. I
messaggi restano finché non vengono eliminati, anche se nel frattempo *rangée*
è stato chiuso. Sono conservati sul proprio computer, non nelle raccolte.
Un'attività interrotta a mano non dà messaggi.

### I promemoria

Il mese parte dall'ultimo backup o dall'ultima sincronizzazione, o
dall'ultimo giorno in cui nulla era in attesa: una foto importata oggi non è
mai in ritardo oggi. Viene ricordata anche una copia che non è collegata.
Uno spazio online riempito da un altro container non dà promemoria: lì non
c'è nulla da fare.

Un promemoria sparisce da solo una volta fatto il backup o la sincronizzazione,
o quando il disco ha di nuovo spazio. Se viene rimosso prima, torna dopo un
mese. Il promemoria di un album condiviso come pagina web sparisce quando
l'album viene aggiornato o non è più condiviso. Rimosso prima, torna dopo 6
mesi.

### Sulla scrivania

Mentre si usa un altro programma, i problemi e le attività terminate
appaiono anche in una notifica della scrivania. Un clic su di essa riporta
*rangée* in primo piano e apre ciò di cui parla. *rangée* deve essere aperto:
una volta chiuso, non avvisa di nulla.

Nelle impostazioni, in **Generale**, si sceglie quali messaggi ricevere, se
la scrivania li mostra anch'essa, e quando una copia o un backup è in
ritardo: dopo 1, 3 o 6 mesi.

## Ricordi

Ogni giorno *rangée* riporta alcune vecchie foto, fino a quattro ricordi. Sono
schede nella pagina iniziale, e righe sotto **Ricordi** nel pannello
sinistro. Un clic mostra le foto di un ricordo, quindici al massimo, in un
mosaico scorrevole (vedi [Presentazione](#presentazione)). Esc mostra poi la
sua pagina, come le altre: si possono valutare le foto, condividerle o
vederle a schermo intero. Le impostazioni, sotto **Ricordi**, permettono di
scegliere un'altra presentazione, o solo la pagina.

Nessuna IA le sceglie. *rangée* si basa su ciò che sa già: le date, i luoghi,
le persone, gli album, i cuori, poi la propria valutazione. Con un po' di
caso ogni giorno è diverso, ma la scelta resta la stessa per tutta la
giornata.

Ritornano solo le foto migliori: quelle con quattro o cinque cuori, o quelle
a cui *rangée* ha dato quattro o cinque scintille quando non è stato dato
nessun cuore. Con tre cuori, una foto ha bisogno anche di quattro scintille,
se è stata analizzata. Quando un album non è stato analizzato, *rangée* non
può sapere quali sono le sue foto migliori e sceglie a caso: analizzarlo dà
ricordi migliori.

### Che cosa ritorna

- **In questo giorno**: foto scattate intorno alla stessa data, un anno fa o
  più. Bastano tre foto; per tutti gli altri ricordi serve un album, un
  luogo o un periodo che ne abbia otto.
- **Le persone nel corso degli anni**: una persona a cui è stato dato un
  nome, in almeno due anni diversi.
- **Persone spesso insieme**: due o più persone a cui è stato dato un nome,
  nelle stesse foto in almeno tre giorni diversi. Vengono prima quelle
  insieme da più anni.
- **Viaggi e album**: un album, o alcuni giorni in una stessa città, di
  almeno sei mesi fa.
- **Anni e stagioni**: un anno o una stagione che è finita. L'anno che si
  chiude conta dal 26 dicembre.

Un ricordo già mostrato riposa per tre mesi, finché ce ne sono altri. Quando
non c'è nulla da mostrare, non ci sono schede. I video, le foto che non
dicono quando sono state scattate e le foto contrassegnate per il cestino
non ritornano mai. Un ricordo non contiene mai due foto che mostrano quasi
la stessa cosa, né due scattate a meno di un minuto: meglio che sia breve.
Se restano meno di tre foto, non c'è nessun ricordo.

### Nascondere un ricordo o una persona

Alcune foto è meglio lasciarle in pace. Il pulsante con tre puntini di una
scheda propone **Non mostrare più questo ricordo** e, se si tratta di
qualcuno, di non mostrare più quella persona. Le foto di una persona
nascosta non tornano in nessun ricordo, ma restano nei loro album. Le
impostazioni, in **Ricordi**, elencano ciò che è stato nascosto; **Mostra di
nuovo** lo ripristina. Lì si scelgono anche i tipi di ricordi, o si
disattivano tutti.

Ciò che è stato mostrato e ciò che è stato nascosto sono conservati sul proprio
computer, non nelle raccolte.

### La piccola riga sotto il titolo

Indica le date o il numero di foto. Volendo, può scriverla un modello, per
ricordare che cosa mostrano le foto: basta attivare **Fai scrivere la
piccola riga al LLM** nelle impostazioni, in **Ricordi**. All'inizio è
disattivato, e richiede Ollama. Il modello dei post scrive la riga a partire
dalle didascalie, mai dalle foto. Un ricordo con meno di tre didascalie
diverse conserva la sua riga semplice. Passando il mouse su una scheda si
vede quale modello ha scritto la riga. Come tutto ciò che scrive un modello,
può essere sbagliata.

## Sfogliare

### Il pannello sinistro

Elenca la raccolta per album, date, ricordi, luoghi, persone, parole chiave e
fotocamere. Un clic su **Album** apre la pagina degli album, uno su **Date** la
Cronologia, uno su **Ricordi** le schede del giorno, uno su **Luoghi** la
mappa, e uno su **Parole chiave** la nuvola di parole chiave.

**Album** mostra gli album per anno, il più recente per primo. Questo è
aperto all'inizio, gli altri sono chiusi: la freccia li apre. Un clic su un
anno mostra tutte le sue foto. Un album di più anni sta sopra gli anni. Le
foto senza album sono alla fine del loro anno, per giorno. Un album che ha
più cartelle è un albero: l'album, poi i suoi anni, mesi e giorni.

Il piccolo pulsante a destra di **Album** li ordina: per data, per nome, per
numero di foto o per la media dei cuori dati, in un senso o nell'altro. Con
un ordine diverso dalla data gli anni spariscono: gli album formano un solo
elenco, e le foto senza album sono insieme alla fine, sotto **Nessun
album**. Le maiuscole e gli accenti di un nome non contano. Un album in cui
nessuna foto ha cuori viene per ultimo; lasciare il puntatore su un album
per leggerne la media. La valutazione automatica non viene proposta:
confronta tra loro le foto di uno stesso album, perciò tutti gli album hanno
più o meno la stessa media.

**Date** mostra gli anni, i loro mesi, poi i giorni di ogni mese. Il
pulsante alla sua destra mette per prime le più vecchie o le più recenti.

### Il campo dell'indirizzo

In cima alla finestra. Digitare parte di un nome di album, una data come
`2026-08`, una ricerca, o un comando come `import`, quindi premere Invio.
Indietro e avanti funzionano come in un browser web, e qualsiasi pagina può
essere aggiunta ai segnalibri. **Pagina iniziale** e **Cronologia** sono
alla sua sinistra, dopo Indietro e Avanti. Alla sua destra ci sono
**Segnalibri**, **Importa**, **Impostazioni**, la campana e il menù. Ciò che
è previsto e non ancora realizzato è mostrato in grigio, al suo futuro
posto.

**Documentazione**, nel menù e nella pagina iniziale, apre questo testo in
una finestra a parte, che resta sopra quella di *rangée*. L'indice è a
sinistra. L'elenco in alto cambia la lingua: **Automatico** è quella di
*rangée*.

Il campo in alto a sinistra, o Ctrl+F, cerca nel testo. Trova i testi che
contengono tutte le parole digitate; basta l'inizio di una parola, e accenti
e maiuscole non contano. Invio va al successivo, Maiusc+Invio al precedente.
L'indice conserva solo le parti in cui è stato trovato qualcosa.

### La Cronologia

Tutte le foto della raccolta in una sola pagina, le più vecchie per prime, o le
più recenti: lo sceglie il pulsante a destra di **Date**. La prima foto di ogni
giorno porta la sua data. Le miniature vengono lette man mano che la pagina le
raggiunge, così una raccolta con decine di migliaia di foto si apre velocemente
quanto una piccola.

### Il righello

Nella Cronologia, e nella pagina di un anno, di un mese o di un giorno, un
righello tra le foto e la barra di scorrimento mostra il tempo dalla prima
foto della pagina all'ultima.

- La data e l'ora della prima foto e dell'ultima sono sempre scritte, ai
  suoi due estremi. La più vecchia è in alto quando le foto più vecchie
  vengono per prime.
- Un segno indica la data delle foto che stai guardando, e avanza quando
  scorri. Attorno ad esso il tempo è allargato, per poter leggere i giorni e
  le ore. Altrove è uniforme: un anno occupa tanto spazio quanto un altro,
  con o senza foto.
- Le barre grigie dicono quando hai scattato foto: una barra per giorno, più
  lunga quando ci sono più foto. Nessuna barra: nessuna foto quel giorno. Su
  una pagina di pochi giorni c'è una barra per ogni ora.
- Fai clic su una data, o trascina lungo il righello, per andarci.

### La pagina degli album

Una tabella di tutti gli album: le date, le foto, la dimensione, quante foto
sono analizzate e quante sono contrassegnate per il cestino. Per ogni copia,
una colonna dice se l'album è lì; per ogni spazio online, una colonna dice a
che punto è il suo backup e quanto costa. Entrambe permettono di scegliere se
l'album va lì. Un clic su un album lo apre; un clic sul titolo di una delle
prime colonne ordina la tabella. La colonna **Regola 3-2-1** dice se ogni
album la segue.

### L'elenco delle foto

- Le foto sono mostrate come una griglia di immagini; un cursore in basso a
  destra ne regola la dimensione. Tutto a destra, ogni riga contiene una
  sola foto.
- Sinistra e Destra rimpiccioliscono o ingrandiscono le foto. Su e Giù
  salgono o scendono di una riga. Pag su e Pag giù vanno alla foto
  precedente o successiva, una per una.
- Sopra, la prima riga cambia ciò che si vede: foto, video o entrambi, foto
  simili insieme o separate, con o senza la qualità. Ogni scelta è una
  casella da spuntare; foto e video non si possono nascondere insieme. La
  seconda agisce sulle foto selezionate: valutazione, etichetta,
  **Confronta**, **Analizza**, **Condividi**, **Copia**, **Sposta**, **Apri
  con** e il cestino. Un clic destro su una foto propone le stesse cose.
- Puntando una foto se ne leggono la dimensione, la data, l'album e la
  data dell'ultima verifica.
- La spunta in basso a destra di una foto la seleziona insieme a quelle già
  selezionate. Quando ne sono selezionate più d'una, un clic su un'altra la
  aggiunge e un clic su una selezionata la toglie. Maiusc e un clic
  selezionano tutte le foto, dall'ultima selezionata a questa. Esc le
  deseleziona tutte.
- Un doppio clic apre la foto: in *rangée*, o nel programma scelto nelle
  impostazioni.

### Filtrare una pagina

**Filtra**, sulla prima riga sopra le foto, mostra solo alcune foto della
pagina: per la tua valutazione (tanti cuori o più, o nessuna), per la
valutazione automatica (tante scintille), per etichetta colore, fotocamera,
obiettivo, parola chiave e persona. Viene proposto ciò che hanno le foto
della pagina.

- Una foto deve soddisfare ogni tipo di cosa richiesta. Di più etichette,
  fotocamere, obiettivi, parole chiave o persone, ne basta uno.
- Le parole chiave formano un albero, come nel pannello di sinistra. Una
  freccia apre un ramo o un gruppo; la sua casella seleziona tutte le parole
  chiave che ci sono sotto, e mostra un trattino quando solo alcune sono
  selezionate.
- Quando sono più di dieci, le persone sono in gruppi di dieci al massimo,
  in ordine alfabetico. Un gruppo porta le prime lettere della sua prima
  persona e dell'ultima, come **BEN…CHL**. Si apre e si seleziona come un
  gruppo di parole chiave.
- Il titolo dice quante foto sono mostrate, come «12 di 340 foto». **Togli
  il filtro** le mostra di nuovo tutte; lo fa anche andare a un'altra pagina.
- Una foto che valuti o etichetti con il filtro attivo resta lì finché non
  cambi il filtro o la pagina.
- Ciò che agisce su tutta la pagina, come **Analizza** senza selezione o il
  cestino, agisce solo sulle foto mostrate.

### Una foto

Il visualizzatore mostra la foto grande quanto la finestra. Le frecce
portano alla foto precedente e a quella successiva; Ctrl e la rotellina, o
due dita su un touchpad, la ingrandiscono. Un video si apre allo stesso
modo, con un pulsante di riproduzione e una barra del tempo: Spazio avvia
la riproduzione o la mette in pausa.

Il pulsante dello schermo, o F11, mostra la foto da sola a tutto schermo;
dall'elenco, F11 apre così la foto selezionata, come fa l'icona dello
schermo in alto a destra sulla foto sotto il puntatore. Le frecce e i tasti
delle stelle vi funzionano; appena si preme un tasto delle stelle, i cuori e
le scintille restano visibili fino all'uscita dallo schermo intero. F11 o
Esc riporta alla finestra.

### Presentazione

**Presentazione**, nella barra in basso accanto al cursore della dimensione
delle immagini, mostra in sequenza le foto della pagina a tutto schermo. Se
ne sono selezionate più di una, si vedono solo quelle; se ne è selezionata
una, comincia da quella. I video sono lasciati fuori. Dopo l'ultima foto
ricomincia, e lo schermo non si spegne.

La piccola freccia accanto al pulsante propone tre modi; *rangée* ricorda
l'ultimo usato:

- **Foto**: ogni foto si vede intera e non si muove.
- **Foto in movimento**: ogni foto riempie lo schermo e si avvicina, si
  allontana o scorre, verso i volti se *rangée* ne ha trovati. I suoi bordi
  possono uscire dallo schermo.
- **Mosaico scorrevole**: foto di dimensioni diverse riempiono una griglia
  di tre caselle per tre. Altre scorrono al loro posto, quasi sempre una
  alla volta, qua e là. Con meno di dieci foto la griglia è più piccola,
  perché nessuna si veda due volte. I bordi di una foto possono essere
  tagliati; i volti restano visibili quando *rangée* li ha trovati.

Il titolo della pagina o del ricordo appare sulla prima foto, in tutti e tre
i modi. Sotto si legge quando sono state scattate le foto, o quante sono
quando il titolo è una data.

Il nome del luogo in cui è stata scattata una foto appare in basso a destra,
quando la foto contiene la sua posizione. Il mosaico non lo mostra: ha più foto
insieme.

Spazio mette in pausa. Le frecce sinistra e destra vanno alla foto
precedente e successiva, o fanno arrivare o uscire una foto del mosaico. 1,
2 e 3 cambiano modo, ed Esc torna alla pagina. Muovendo il mouse appare una
barra con le stesse scelte.

La durata di ogni foto, da 1 a 12 secondi, si sceglie nelle impostazioni,
sotto **Generale**. All'inizio è di 3 secondi. Il mosaico cambia più o meno
in fretta secondo questa scelta.

#### Musica

Le presentazioni suonano musica, in ordine casuale, una volta scaricata: sotto
**Generale** nelle impostazioni, **Scarica musica** elenca i brani, ciascuno
con il suo autore e la sua licenza, e attende che si accettino. Per ora ci
sono due brani per pianoforte, di pubblico dominio: altri arriveranno più avanti.

L'autore di ogni brano appare per un momento quando comincia. Riappare quando si
muove il mouse. Fare clic sul titolo, sull'autore o sulla licenza per aprirne la
pagina: la presentazione va allora in pausa. L'altoparlante nella barra, o M,
spegne e riaccende la musica; mettendo in pausa la presentazione si ferma anche
lei. L'elenco completo, con i suoi link, è in **Informazioni su rangée**, sotto
**Note legali**. Per tornare a presentazioni mute, premere **Elimina la musica**
nella finestra da cui è stata scaricata.

### Mosaico

**Mosaico**, accanto a **Presentazione**, riunisce più foto in una sola
immagine, per stamparla, inviarla o tenerla. Se sono selezionate due o più
foto, prende quelle; altrimenti le 30 migliori della pagina, secondo i
cuori, poi secondo la valutazione automatica, e una sola di quelle che si
somigliano. Se ne possono chiedere meno, o di più, fino a 200; se ne sono
selezionate di più, prende le 200 migliori. Funziona anche con un ricordo.
I video e le foto segnate per il cestino sono lasciati fuori.

Tutte le caselle della griglia sono uguali. Una foto ne occupa una, o due
affiancate o una sopra l'altra. È tagliata per riempirle, ma mai attraverso
gli occhi o la bocca di qualcuno: una foto che non si può tagliare così
tanto conserva una fascia vuota su due lati. Con **Disattiva tutta l'IA**,
*rangée* non sa dove sono i volti, e ogni foto è mostrata intera.

Il titolo va in una fascia sotto le foto, in un riquadro tra di esse, o da
nessuna parte. Si può cambiare, come la didascalia che lo segue. Questa
indica le date; con **Attiva gli LLM per tutto**, un modello ne propone
un'altra se abbastanza foto hanno una propria didascalia. Non vede nessuna
foto, e ciò che si scrive resta.

**Sfondo** è nero o bianco, tra le foto e attorno a esse. Il bianco è adatto
a un'immagine da stampare, e consuma meno inchiostro.

**Altra disposizione** colloca le stesse foto in altro modo. Poi:

- **Salva in un album…**: il mosaico diventa una foto dell'album scelto;
  così è mostrato, condiviso, copiato e salvato nel backup con esso. Prende
  la data della sua foto più recente. *rangée* non mette mai un suo mosaico
  in un altro, né in un ricordo.
- **Copia**: per incollarlo in un messaggio o in un documento.
- **Esporta…**: un file JPEG nella cartella scelta.

Le foto non vengono modificate.

### Il pannello destro

Ctrl+I mostra ciò che si sa delle foto selezionate: nome, formati,
dimensione, date, album, posizione con una piccola mappa e il nome del
luogo, ciò che ha scritto la fotocamera (fotocamera, obiettivo,
esposizione), ciò che *rangée* ha calcolato, e i campi che si possono
compilare.

Quando nessuna foto è selezionata, il pannello parla di tutta la pagina:
quante foto, quando sono state scattate, la loro dimensione, quante ne avete
valutate tu e *rangée*, i loro album, le loro fotocamere e le persone nominate.
Con un filtro, parla delle foto mostrate. Una mappa mostra dove sono state
scattate. Alla fine, immagini molto piccole mostrano le foto migliori per
prime: per la tua valutazione, poi per quella di *rangée*. Quelle simili a una
migliore vengono per ultime. Un clic su una porta a quella foto.

Per un album, il pannello dice anche, per ogni copia, se l'album è lì e, per
ogni spazio online, a che punto è il suo backup e quanto costa. In entrambi i
casi permette di scegliere se l'album va lì.

Il pannello ha nove sezioni: Annotazioni, Qualità, Persone, Testo nella foto,
Condivisione e descrizione, File, Fotocamera, Altri campi EXIF e Luogo. Un
clic su un titolo ripiega o apre la sua sezione, e ciascuna resta come è
stata lasciata. Una sezione che non ha nulla da dire non viene mostrata.
Senza foto selezionate, le sezioni sono Dettagli, Luoghi, Condivisione, Copie
e backup, Wikimedia Commons e Foto migliori.

### Obiettivi anamorfici

Un obiettivo di questo tipo comprime l'immagine nel senso della lunghezza.
In **Analisi**, le impostazioni hanno una tabella di questi obiettivi con il
loro rapporto; *rangée* mostra allora le loro foto come devono essere,
comprese le immagini piccole. Con 1,6, 7728×5152 diventa 7728×3220.
**Aggiungi un obiettivo…** propone gli altri obiettivi delle foto importate,
e il cestino toglie un obiettivo dalla tabella. Un obiettivo il cui nome
dice «anamorphic» e un numero viene aggiunto da solo.

I file non vengono mai modificati. I rapporti sono conservati nella raccolta,
in `.rangee/LENSES`. Immich riceve una copia corretta, un JPEG che mantiene la
data, la fotocamera e la posizione; i file raw sono inviati così come sono. Gli
altri programmi mostrano ancora l'immagine compressa. Un'immagine già lunga più
del doppio della sua larghezza è considerata corretta altrove.

### Foto che indicano l’obiettivo sbagliato

Un obiettivo senza contatti non dice nulla alla fotocamera: questa scrive
l'ultimo obiettivo scelto nel suo menu, che può non essere quello usato.
*rangée* guarda le foto che non indicano il diaframma, e solo quelle. Quando i
loro volti vengono analizzati, le giudica insieme alle foto scattate nello
stesso momento:

- i volti compressi o no distinguono un obiettivo anamorfico dagli altri;
- un volto che riempie l'immagine difficilmente viene da un grandangolo
  estremo;
- le foto scattate a pochi secondi di distanza hanno lo stesso obiettivo.

La foto stessa chiede allora **Obiettivo sbagliato?**, con l'obiettivo che
indica. Sotto, **Ignora** tiene quell'obiettivo e toglie il dubbio, il
pulsante seguente accetta quello che era probabilmente. **Altro** elenca gli
altri tuoi obiettivi senza contatti, poi **Nessun obiettivo**, per una foto
che non deve indicarne, e **Aggiungine uno nuovo…**. Un obiettivo aggiunto
può essere scelto subito per le altre foto. Una risposta può risolvere le
foto scattate nello stesso momento.

Il pannello destro dice anche **Probabilmente obiettivo sbagliato**, perché,
e offre le stesse scelte, per una foto o per tutte quelle selezionate. Su
una foto senza dubbi, **Scegli l’obiettivo** li propone tutti, compreso
quello scritto dalla fotocamera. Il filtro mostra solo le foto dubbie con
**Probabilmente obiettivo sbagliato**.

I file delle foto non vengono modificati. L'obiettivo scelto viene scritto
nel file XMP (`exifEX:LensModel` e `exif:FocalLength`) e usato ovunque:
elenchi, ricerca, filtro e rapporto di un obiettivo anamorfico. Nulla viene
detto delle foto senza un volto né una vicina con cui giudicarle, e *rangée*
può sbagliare: nulla cambia finché non accetti.

### Copiare una foto

**Copia**, sopra le foto o nel menù di una foto, propone due copie:

- **Immagine negli appunti** fa un JPEG della foto, qualunque sia il suo
  formato, da incollare in un messaggio o in un documento. In **Generale**, le
  impostazioni dicono come: la sua dimensione massima (2048 pixel all'inizio;
  le scelte sono quelle delle foto condivise), la sua qualità (85 %) e quali
  metadati porta con sé: tutti, tutti tranne la posizione, o nessuno, che è la
  scelta abituale. Dicono anche quanto pesa un'immagine del genere, in base ad
  alcune foto della raccolta.
- **File negli appunti** copia i file originali delle foto selezionate,
  così come sono, da incollare in un gestore di file.

## Fare la cernita delle foto

### Stelle ed etichette colore

Un clic su uno dei cinque cuori di una foto le dà altrettante stelle, senza
selezionarla prima; un clic sullo stesso le toglie. La riga sopra le foto e
il pannello destro lo fanno, anche con le etichette, per tutte le foto
selezionate. I tasti da 0 a 5 danno alle foto selezionate altrettante
stelle. I tasti da F1 a F5 danno un'etichetta colore (rosso, giallo, verde,
blu, viola); lo stesso tasto la toglie. Entrambi funzionano nell'elenco, nel
visualizzatore e durante il confronto.

### Titolo, didascalia e parole chiave

Il pannello destro ha un campo per ciascuno, salvato quando si preme Invio o
si lascia il campo, per una foto o per più foto insieme. Le parole chiave si
digitano separate da virgole. Il pannello sinistro elenca tutte le parole
chiave in uso. *rangée* conosce circa 11.000 parole comuni: le mostra nella
tua lingua e le scrive in inglese nei file, così che una cosa abbia una sola
parola, chiunque l'abbia scritta. «camicia» diventa «shirt». Una parola che
non conosce, come un nome, viene scritta così come è stata digitata.

### Le parole chiave in un albero

Le parole chiave sono ordinate in dieci rami: Persone, Attività ed evento,
Luogo e ambiente, Natura, Oggetto, Edificio e arte, Marchio e testo,
Aspetto, Atmosfera e Non ordinate. Tutti tranne l'ultimo hanno dei gruppi,
quindi una parola chiave sta al terzo livello: Oggetto, poi Arredamento, poi
`sedia`. Un clic su un ramo o su un gruppo mostra le sue foto; la sua
freccia lo apre.

Un clic su **Parole chiave**, nel pannello sinistro, le mostra tutte in una
sola nuvola, in ordine alfabetico. Più foto ha una parola chiave, più è
grande, e il suo colore è quello del suo ramo. Ci sono anche i rami e i
gruppi: i rami in lettere molto spesse, i gruppi in grassetto, le parole
chiave in lettere sottili. Un clic su una parola mostra le sue foto, e il
pannello sinistro si apre al posto di quella parola nell'albero.

- *rangée* conosce il posto delle 11.000 parole che può assegnare e le ordina
  da solo, senza modello. Le altre parole chiave, come i nomi digitati, le
  ordina il modello che scrive i testi, a partire dalle sole parole; senza
  modello restano in Non ordinate.
- Per spostare una parola chiave, trascinarla su un ramo o su un gruppo,
  oppure fare clic destro su di essa e scegliere **Sposta in…**, dove si può
  anche creare un gruppo. Il modello non la sposta più.
- L'albero è conservato una sola volta nella raccolta, in `.rangee/KEYWORDS`. I
  file XMP contengono le parole chiave semplici come prima e, accanto, quelle
  ordinate con i loro rami (`Object|Furniture|chair`), per i programmi che
  mostrano un albero. I nomi dei rami vi sono sempre in inglese.

### Confrontare fianco a fianco

Con da 2 a 16 foto selezionate, il tasto C o il pulsante Confronta le
mostra insieme.

- La rotellina, i tasti `+` e `-`, o i pulsanti in alto ingrandiscono e
  rimpiccioliscono; `*` mostra di nuovo le foto intere. Trascinando le si
  sposta.
- Con **Ingrandisci e sposta insieme** attivo, tutte le foto seguono
  quella su cui si agisce. Disattivarlo per manovrarne una da sola.
- Un clic sceglie una foto, indicata dalla sua cornice: stelle, etichette
  e Canc agiscono su di essa.
- Il pulsante dello schermo in alto a destra sulla foto sotto il puntatore
  mostra quella foto da sola a tutto schermo. Lì le frecce scorrono le foto
  confrontate; F11 o Esc riporta al confronto.
- Esc torna all'elenco.

### Buttare via, in due passaggi

**Perché prima contrassegnare?** Per smistare in fretta un grande servizio.
Con centinaia di foto da passare in rassegna, si contrassegnano quelle che
non si vogliono senza fermarsi a decidere con certezza su ognuna. Poi ci si
ripensa: le foto contrassegnate sono ancora lì, accanto alle altre, e un
tasto toglie il contrassegno. Si spostano nel cestino tutte insieme, a
decisione presa.

1. Canc o Backspace **contrassegna** le foto selezionate: una cornice rossa
   tratteggiata e un'icona del cestino. Lo stesso tasto toglie il
   contrassegno. Anche il pulsante **Segna per il cestino** lo fa, e dice
   **Togli il segno** per le foto già contrassegnate. Restano al loro posto,
   sbiadite.
2. **Sposta nel cestino** sposta tutte le foto contrassegnate, ciascuna con
   tutti i suoi file, nel cestino del loro album. **Rimuovi tutti i
   contrassegni** toglie invece tutti i contrassegni.

**Cestino di questo album…**, sopra le foto di un album, elenca ciò che il
cestino contiene, rimette le foto dove erano e lo svuota. Svuotare il cestino è
l'unico modo in cui *rangée* elimina una foto dalla raccolta.

I tre pulsanti hanno tre icone: un cestino chiuso contrassegna, una freccia
che entra in un cestino sposta, e una freccia che esce da un cestino apre il
cestino.

### Album

Un clic destro nell'elenco degli album crea un nuovo album, ne rinomina uno,
o ne elimina uno dopo aver chiesto conferma. Più sotto è spiegato che cosa
fanno la copia e l'eliminazione. Le foto trascinate dall'elenco su un album
vi si spostano con tutti i loro file; i file di immagine trascinati da
altrove su un album vi vengono importati.

**Sposta**, sopra le foto o nel loro menù, chiede in quale album vanno le
foto selezionate: scrivi una parte del nome, o il nome di un nuovo album.
**Nessun album** le rimette nelle cartelle per giorno. Una foto sta in un
solo album, quindi lascia quello in cui era. Ciò che tu e *rangée* sapete di
lei la segue. Una foto resta dov'è quando l'album ne contiene già una con
quel nome.

**Annulla l'azione**, in fondo alla finestra, rimette le foto al loro posto,
anche quelle trascinate. Resta lì finché *rangée* non ha altro da dire. Un
album creato per loro, ormai vuoto, va nel cestino della raccolta.

### Gli album e le altre raccolte

*rangée* ricorda gli album di ogni raccolta che ha aperto, con quattro piccole
immagini di ciascuno. Quelli che nessuna raccolta aperta contiene sono in
grigio, nel pannello sinistro e nella pagina degli album. L'occhio, accanto a
**Album**, li mostra o li nasconde.

Un clic su un album grigio apre una pagina che ne parla: le sue immagini, le
raccolte e i backup online che lo contengono, e se segue la regola 3-2-1. Se
una di queste raccolte è connessa, **Apri questa raccolta e l'album** lo
mostra; le foto nuove continuano ad andare nella raccolta di importazione. Il
pannello destro dice a che punto è la regola 3-2-1 per gli album delle raccolte
aperte.

Nel menù di un album, con un clic destro:

- **Copia in un'altra raccolta** lo copia su una copia connessa della raccolta.
  Su un album grigio, **Copia in questa raccolta** lo porta qui.
- **Elimina questo album…** chiede da dove. **Elimina solo da questa raccolta**
  rilegge ogni foto in un'altra raccolta connessa che contiene l'album, poi la
  elimina qui definitivamente. Una foto che lì manca o è danneggiata resta qui.
  **Elimina ovunque** sposta l'album nel cestino di questa raccolta e delle
  copie connesse. Poi si può riprendere solo a mano. Le copie scollegate
  seguono alla loro prossima sincronizzazione, e i backup online lo conservano.
- **Dimentica le raccolte scollegate che lo contengono…** fa sì che *rangée*
  non conti più quelle copie. Su un album grigio, **Dimentica questo album…**
  lo toglie dall'elenco. Nessuna foto viene eliminata, e ciò che è stato
  dimenticato torna quando la raccolta viene ricollegata.

Copiare un album, o eliminarlo solo da questa raccolta, sincronizza le due
raccolte per intero, non solo quell'album. **Elimina solo da questa raccolta**
è in grigio in una raccolta che conserva tutti gli album, e quando non è
connessa un'altra raccolta che contiene l'album.

## Ciò che *rangée* calcola dalle foto

Su un album si possono eseguire quattro lavori. Ciascuno si chiede nella
pagina Importa, o più tardi dal menù di un album.

### Qualità e foto simili

È un aiuto per la cernita quando le foto sono tante. Dopo una raffica, o una
giornata con centinaia di foto, dieci immagini possono sembrare uguali, e per
trovare quella nitida in cui nessuno chiude gli occhi bisogna aprirle una per
una. *rangée* le guarda tutte prima: raggruppa quelle che si somigliano, mette
la migliore per prima e mostra quali sono sfocate, troppo scure o con gli
occhi chiusi. È solo un aiuto. Non butta via niente: la scelta resta
all'utente, e una foto sfocata può essere proprio quella più cara.

Ogni foto viene misurata su un'immagine ridotta: quanto è nitida, quanta
parte è troppo chiara o troppo scura e, quando viene trovato un volto,
quanto sono nitidi i suoi occhi e quanto è ampio il suo sorriso. Le foto
di un album vengono poi confrontate tra loro e ricevono da 1 a 5 stelle,
la migliore sempre 5.

- Queste stelle sono disegnate come una fila di cinque scintille, piene poi
  vuote. Le stelle date dall'utente sono una fila di cinque cuori, al di
  sopra. Sono vuoti se non ne è stata data nessuna.
- Le foto di uno stesso album scattate a meno di un minuto l'una dall'altra,
  e le cui immagini coincidono salvo un piccolo spostamento, formano un
  gruppo di **foto simili**, e ciascuna indica quante sono (`≈ 7`).
- **Gruppo**, sopra le foto, mette le foto di un gruppo fianco a fianco,
  ciascuna in una cornice dello stesso colore. La prima dice quante sono. La
  migliore viene per prima. Nessun'altra foto sta sulla loro riga. Nulla è
  nascosto: si vedono tutte e si sceglie. Un clic sull'etichetta seleziona
  tutto il gruppo, poi C lo confronta. Senza spunta, ogni foto resta alla
  sua ora.
- Le impostazioni hanno un cursore per quanto le foto devono somigliarsi.

Ciò che è stato misurato si vede in due punti:

- La sezione **Qualità** del pannello destro ha un grafico a ragnatela e
  undici barre, poi un istogramma dei colori. Tre delle barre riguardano il
  volto, quando ce n'è uno: quanto sono nitidi gli occhi, quanto sono
  aperti, e il sorriso. In un gruppo contano gli occhi più chiusi: basta una
  persona che guarda in basso.
- **Qualità**, sopra le foto, mette le stesse cose su ogni foto dell'elenco,
  con i suoi colori sotto. Ogni clic, o Q, passa da niente alla ragnatela,
  poi alle barre, poi di nuovo a niente; la sua casella mostra quale. Su una
  foto aperta da sola, anche a schermo intero, si trova in basso a sinistra.

Ogni barra confronta la foto solo con il suo album. La peggiore dell'album
ha una piccolissima barra rossa, la migliore una barra verde e piena. Tra le
due, la barra si allunga e passa dal rosso al giallo, poi al verde. Una
barra non è un voto: in un album di foto nitide, la meno nitida ha comunque
una barra rossa.

Con la ragnatela o le barre, piccoli quadrati mostrano sulla foto ciò che è
stato misurato: uno attorno a ogni occhio, e uno attorno alla bocca del
volto principale. Il loro colore è quello della barra: rosso per gli occhi
più chiusi o il sorriso più piccolo dell'album, poi giallo, e verde per i
migliori. In una foto di gruppo, gli occhi di ogni volto abbastanza nitido
hanno i loro quadrati. Per le foto analizzate prima che *rangée* disegnasse
questi quadrati, scegli una volta **Analizza**, poi **Ciò che manca**.

Altre due barre vengono dalla foto a grandezza reale e dalla fotocamera.
**Poca grana** guarda le parti lisce dell'immagine. Non dice nulla quando la
fotocamera doveva aggiungere grana, come su pellicola. **Dritta** dice di
quanti gradi era inclinata la fotocamera. Solo alcune fotocamere lo
scrivono, come la Fujifilm X-T6. È solo mostrata, e non conta mai nelle
stelle.

La percentuale sulla foto, anche nel pannello destro, è il suo **punteggio
medio**: tutte le sue misure insieme, e contano di più la nitidezza del
soggetto e gli occhi. Le scintille vengono da lì.

Una foto che ha foto simili mostra anche il suo posto tra di esse: `#2/5 · 73 %` è la seconda migliore di cinque. La percentuale dice quanto vale solo
accanto a quelle cinque, con tutte le misure insieme.

### Trovare le persone

In ogni foto vengono cercati i volti, che vengono conservati per
raggrupparli per persona. Vedere [Persone](#persone).

### Leggere il testo

*rangée* legge ciò che è scritto sulle foto: insegne, menù, manifesti,
biglietti. Poi si ritrova una foto con una parola vista su di essa. Vedere
[Cercare](#cercare).

- Il pannello destro mostra ciò che è stato letto, in **Testo nella foto**,
  con un pulsante per copiarlo.
- Questo testo è conservato a parte. Non va mai nei titoli, nelle didascalie
  o nelle parole chiave, né nei file XMP.
- *rangée* legge le lingue scritte in lettere latine, il cinese e il
  giapponese. Non legge altre scritture, come il coreano, l'arabo o il
  russo.
- Fa errori: una lettera sbagliata, una parola spezzata in due, un testo
  piccolo o sfocato che gli sfugge. La ricerca accetta alcune lettere
  sbagliate.
- Ci vogliono circa 2 secondi per foto. Per questo la sua casella nella
  pagina Importa all'inizio non è spuntata. I video non vengono letti.
- Anche ciò che è scritto sulla foto di un passaporto o di una lettera si può
  cercare. Resta nelle raccolte e nelle copie.
- La lettura è fatta da un piccolo modello dentro *rangée*, PP-OCRv5, non da
  un LLM. Nelle nostre prove, gli LLM scrivevano a volte parole che non
  erano sulla foto.

### Descrivere le foto

Un modello in grado di vedere le immagini scrive un titolo (poche parole), una
didascalia (una frase fattuale) e fino a dodici parole chiave per ogni foto.
*rangée* non contiene un tale modello: interroga [Ollama](https://ollama.com),
un programma separato che esegue modelli sul proprio computer. Le impostazioni
elencano i modelli di Ollama in grado di guardare un'immagine. [Come
installarlo](ai.md#installare-ollama).

- Vengono riempiti solo un titolo vuoto, una didascalia vuota e parole
  chiave vuote: ciò che è stato digitato a mano non viene mai sostituito. Le
  foto descritte prima che *rangée* scrivesse titoli ne ricevono uno
  scegliendo **Analizza › Ciò che manca**.
- Le foto che sono quasi la stessa immagine ricevono una sola descrizione,
  scritta per la più nitida. È più severo che per le foto simili.
- Il modello può usare solo parole della lista di Open Images: «belts»
  diventa «belt», e una parola che non è nella lista viene scartata. Una
  parola senza traduzione è mostrata in inglese.
- Il pannello destro indica il modello che ha scritto un testo. Un testo
  modificato dall'utente è suo da quel momento in poi.

### Scegliere che cosa fa l'IA

L'IA fa quattro cose in *rangée*. Scegli tu quali.

- **Riconoscere i volti**: trova i volti nelle foto, raggruppa le foto della
  stessa persona, e vede i sorrisi e gli occhi aperti. Fa parte di *rangée*:
  non c'è nulla da installare.
- **Leggere**: legge ciò che è scritto sulle foto, come un'insegna o un
  menù, per ritrovarle con quel testo. Anche questo fa parte di *rangée*.
- **Capire**: guarda una foto e ne trova le parole chiave, ordina le parole
  chiave digitate a mano, capisce le frasi scritte nella barra degli
  indirizzi, aiuta a scrivere gli script, e risponde alle domande degli
  script.
- **Scrivere testi**: scrive didascalie, titoli e il testo dei post, li
  traduce, e può scrivere una riga sui ricordi. Un'IA che capisce e scrive
  si chiama LLM. Funziona in Ollama, un programma separato da installare.

Le impostazioni, in IA, offrono quattro scelte:

- **Disattiva tutta l'IA**: l'IA non riconosce i volti, non legge il testo
  sulle foto e non scrive nulla. Didascalie, parole chiave e post si
  scrivono a mano.
- **Disattiva gli LLM**: l'IA riconosce i volti e legge il testo sulle foto,
  ma non scrive nulla. Didascalie, parole chiave e post si scrivono a mano.
  Ollama non viene usato.
- **Attiva gli LLM, ma non per scrivere testi**: L'IA riconosce i volti e
  legge il testo sulle foto. L'LLM trova e ordina le parole chiave, capisce
  ciò che si scrive nella barra degli indirizzi, e aiuta con gli script.
  Didascalie, titoli e post si scrivono a mano. Ollama deve essere
  installato.
- **Attiva gli LLM per tutto**: Lo stesso, e l'LLM scrive anche testi:
  didascalie, titoli, post e le righe dei ricordi. Ollama deve essere
  installato.

![Che cosa fa l’IA in rangée, secondo la scelta fatta](ai.svg)

Nitidezza, luce, valutazione automatica e foto simili funzionano in tutti e
quattro i casi: sono calcolate, senza IA. Disattivare l'IA non cancella
nulla: nomi, didascalie e parole chiave restano.

Ciò che ha bisogno dell'IA disattivata si spegne anch'esso. Un piccolo testo
sotto dice perché, con un link a questa scelta. Quando l'IA viene
riattivata, tutto torna com'era impostato, e gli album in attesa proseguono.

In tutti e quattro i casi, l'IA funziona solo sul proprio computer. Nessuna
foto e nessun testo viene inviato a un'IA online. Solo tu puoi cambiarlo,
scrivendo sotto Ollama l'indirizzo di un altro computer. L'unica altra
eccezione è [un proprio assistente IA](#far-entrare-un-assistente-ia), se
gli si consente di guardare le foto.

[Strumenti di IA per *rangée*](ai.md) spiega come installare Ollama, tra quali
modelli scegliere, quali lingue scrivono e che cos'è la temperatura.

### Chiedere, rifare, cancellare

- **Analizza**, poi **Ciò che manca**, sopra le foto, o il tasto A, avvia i
  quattro lavori sulle foto selezionate, o su tutte quelle mostrate se
  nessuna è selezionata. Viene calcolato solo ciò che manca.
- Una foto non ancora analizzata mostra cinque scintille grigie: un clic su
  di esse analizza quella foto. Quando la qualità è nota prendono il colore
  d'accento, e da una a cinque sono piene.
- Un album intero attende nella coda del pannello Attività; poche foto
  vengono elaborate subito.
- **Analizza** è anche nel menù di un album e di una foto. **Tutto di
  nuovo** e **Cancella i risultati** chiedono di quale dei quattro lavori si
  tratta. **Tutto di nuovo** prende tutte le foto mostrate quando nessuna è
  selezionata; **Cancella i risultati** agisce solo su foto selezionate.
- **Tutti e quattro**, sotto **Tutto di nuovo**, rifà i quattro lavori in una
  volta. Quelli che richiedono un'IA disattivata vengono tralasciati.
- **Cancella i risultati** toglie ciò che *rangée* ha calcolato e conserva
  ciò che ha detto l'utente: le sue stelle, i testi digitati, i volti a cui
  ha dato un nome.
- Il pannello destro ha una riga per ogni lavoro: il suo risultato, «Non
  analizzato», «In attesa di analisi», «In pausa», o «In corso di analisi»
  con l'ora prevista per la fine. Un clic destro su una riga in attesa
  propone **Analizza prima questo album**.

## Persone

Il pannello sinistro ha una sezione Persone: le persone a cui è stato dato
un nome, poi i gruppi di volti che sembrano una stessa persona e che
nessuno ha ancora nominato, poi i volti senza simili, poi quelli scartati.

Una riga apre una pagina con i volti:

- **Salva nome** assegna il nome digitato ai volti selezionati, o a tutti
  i volti della pagina se nessuno è selezionato. Dare il nome di qualcun
  altro fa delle due una sola persona.
- I volti che somigliano a qualcuno che ha già un nome sono mostrati nella
  pagina di quella persona con un «?». Nessun nome viene dato senza
  l'utente: **Sì, è lei** assegna loro il nome, **No, non è lei** li
  rimanda indietro definitivamente.
- **Scarta** serve per ciò che non è un volto, o per le persone a cui non
  si vuole dare un nome; **Riprendi** annulla l'operazione.
- **Foto** mostra le foto della persona.
- Un clic destro su un volto propone le stesse cose, più **Mostra la
  foto** e **Contrassegna la foto per il cestino**.
- Un clic destro su una riga della sezione Persone propone **Rinomina…**,
  **Unisci con…** e il resto per tutti i suoi volti.

Lo fa anche la sezione Persone del pannello destro, per la foto selezionata:
accanto a ogni volto trovato, scrivere il nome e premere Invio. I nomi già
usati vengono proposti durante la digitazione; un nome vuoto lo toglie.
Quando *rangée* crede di conoscere il volto, lo chiede.

Ciò che si dice viene usato subito:

- Ogni volto nominato o confermato aiuta *rangée* a conoscere quella persona.
  Da cinque volti in su, gli altri devono somigliare ai suoi quanto i suoi si
  somigliano tra loro.
- Un volto rifiutato tiene lontani anche i volti che somigliano più a lui che
  a quella persona.

Limiti: due persone che si somigliano possono finire in un solo gruppo; un
volto lontano, nascosto o visto da dietro non viene trovato; una foto
spostata in un altro album viene esaminata di nuovo lì, e i nomi dei suoi
volti vanno persi.

## I luoghi e la mappa

- Quando una foto dice dove è stata scattata, *rangée* la archivia sotto il suo
  paese e la sua città. Li trova da solo, tra le 160.000 località fornite con il
  programma: non viene inviato nulla e non serve alcuna connessione.
- Anche una mappa semplice è fornita con *rangée*: paesi, città più grandi,
  strade principali e fiumi, nella propria lingua. Nessuno viene a sapere quali
  luoghi si guardano.
- Per vedere più località e strade, premere **Scarica la mappa dettagliata**,
  sotto **Luoghi** nelle impostazioni. Pesa circa 65 MB, poi funziona anche
  senza internet. Molte fotocamere non scrivono dove è stata scattata una foto:
  in questo caso la mappa dettagliata non serve. **Elimina la mappa
  dettagliata** riporta a quella semplice.
- Per vedere le strade e dare il nome del quartiere o del paese, attivare
  **Usare la mappa e i nomi dei luoghi online** nelle impostazioni. La mappa
  viene allora da OpenStreetMap, e un servizio di nomi dei luoghi dà i nomi. I
  luoghi che hanno già un nome lo conservano.
- La **Mappa** mostra le foto dove sono state scattate. Le foto vicine tra
  loro condividono un cerchio che dice quante sono; un clic apre il
  luogo.
- Una foto **senza posizione** prende, quando viene importata, la
  posizione della foto più vicina nel tempo (al massimo un'ora, se non si
  cambia l'impostazione), ed è contrassegnata come foto che l'ha presa in
  prestito.
  Perché: molte fotocamere ricevono la posizione dal telefono, via
  Bluetooth. Questo collegamento a volte cade per un po': alcune foto
  restano allora senza posizione, anche se quelle scattate subito prima e
  subito dopo hanno quella giusta. Il prestito colma questi vuoti.
- Le foto già presenti nella raccolta che potrebbero prenderne una in prestito
  sono elencate sotto **Possono prenderla in prestito**: accettare per tutte o
  una per una, rifiutare, o impostare la posizione digitando delle coordinate o
  un nome di luogo.
- Le posizioni sono scritte nei file di *rangée*, mai nelle foto.

## Fotocamere

All'importazione *rangée* conserva ciò che ogni foto dice della fotocamera,
dell'obiettivo, della lunghezza focale, dell'apertura, del tempo di
esposizione, dell'ISO e del flash. Il pannello sinistro ha una sezione
Fotocamere: ogni fotocamera con le sue foto, ed è così che le foto di un
telefono si distinguono da quelle di una fotocamera. Sotto ogni fotocamera ci
sono i suoi obiettivi. Gli album importati prima che questi dati venissero
conservati vengono letti una volta, all'apertura della loro raccolta.

## Cercare

Digitare nel campo dell'indirizzo. Più termini restringono il risultato:
una foto deve corrispondere a tutti.

- `stars:4` (esattamente 4), `stars:4+` (4 o più), `stars:0` (nessuna).
- `label:red`, oppure `yellow`, `green`, `blue`, `purple`, `none`.
- `person:Lou`, oppure `person:"Sarah B."`.
- `camera:x-t4`, `camera:none`, `lens:23mm`, `lens:none`.
- `iso:400`, `iso:3200+`, `iso:100-400`.
- `focal:23-35`, `aperture:2.8`, `exposure:1/250`, `flash:yes`.
- `date:2024`, `date:2024-07`, `date:2024-07-14`, o dall'una all'altra:
  `date:2023-2024`, `date:2024-06..2024-08`.
- `place:Paris`: il paese, la città o il quartiere, o una parte del nome.
- `text:miyako`: solo ciò che è scritto sulla foto stessa. Le maiuscole e
  gli accenti non contano. Una parola di 6 lettere o più può avere una
  lettera letta male, e da 9 lettere in su due. Le virgolette tengono
  insieme più parole: `text:"mon cher Watson"`.
- `kind:video` per i soli video, `kind:photo` per tutto il resto.
- Le parole semplici trovano le foto che hanno la parola come parola chiave,
  o nel titolo, nella didascalia, nel nome di una persona che vi compare o
  nel testo scritto sulla foto. Le virgolette tengono insieme più parole.
  Una parola chiave si trova nella tua lingua e in inglese.

Le maiuscole e gli accenti non contano: `heloise` trova le foto di Héloïse,
e `citta` quelle di una città. Se hanno un nome sia una Zoe sia una Zoé,
`person:` le distingue.

Una ricerca è una pagina come un'altra: può essere aggiunta ai segnalibri.

### Scrivere una frase

Con gli LLM attivati, la barra degli indirizzi legge anche le frasi: quattro
parole o più, o una domanda che finisce con un punto interrogativo. **Chiedi
all'IA** compare allora per primo nell'elenco, e Invio lo sceglie. Un
interruttore nelle impostazioni, in IA, lo disattiva.

«foto di Amélie a Parigi nel 2024» diventa la ricerca `person:Amélie
date:2024 place:Parigi`. La barra degli indirizzi la mostra: si vede che
cosa è stato capito e lo si può correggere. Le parole che nessuna foto ha
vengono tralasciate, e la barra in basso le nomina.

«come creo un backup?» riceve una risposta breve, scritta in base a questa
documentazione, con un pulsante che apre la pagina giusta di *rangée* e un
altro che apre la documentazione in quel punto. Il modello fa errori: nel
dubbio, leggere la documentazione.

La frase la legge il modello dei post. Funziona sul proprio computer, come
tutta l'IA di *rangée*.

## Altri programmi

### Aprire una foto altrove

Le impostazioni scelgono che cosa fa un doppio clic, e quale programma
installato sviluppa un file raw, modifica una foto o la visualizza.

### File XMP

Ciò che si dice di una foto (stelle, etichetta colore, titolo, didascalia,
parole chiave, nomi delle persone) è conservato in un file XMP standard
accanto a essa, che altri programmi leggono. Quando un altro programma
tiene un proprio file XMP per una foto, il pannello destro mostra ciò che
dice, e un'impostazione decide che cosa ne fa *rangée*: completare ciò che
manca alla foto, far prevalere il file più recente, o mostrare soltanto.
*rangée* non scrive mai nel file dell'altro programma.

### Copie modificate

Una copia esportata da un altro programma viene raggruppata con la sua
foto quando si trova in `exported/` o `darktable_exported/` dentro la
cartella della foto e ha il nome della foto. Il visualizzatore mostra per
prima la copia modificata; il tasto E passa alla versione successiva, e la
foto della fotocamera è l'ultima.

### Genera con darktable

Quando darktable conserva delle modifiche per una foto e nessuna copia è
stata esportata, il visualizzatore ha un pulsante che chiede a darktable
un JPEG a piena dimensione con quelle modifiche. Il darktable dell'utente,
le sue impostazioni e i suoi file restano intatti.

## Script

Uno script è un piccolo programma, scritto da sé nel linguaggio Lua, per
fare la stessa cosa a molte foto. Può cambiarne i cuori, l'etichetta, il
titolo, la didascalia, le parole chiave e l'album, e contrassegnarle per il
cestino. Non elimina mai una foto e non modifica mai il file di una foto.

![Che cosa può fare uno script in rangée, e come](scripts.svg)

### Usare uno script

**Impostazioni**, **Script** elenca gli script. Per cominciare ci sono tre
esempi. **Nuovo script** ne crea uno, e **Modifica** lo apre: vedere
[L'editor di script](#leditor-di-script).

- Attivare uno script, poi selezionare delle foto, fare clic destro e
  sceglierlo sotto **Script**.
- **Tasto** gli dà un tasto: F7, F9 o F12, da solo o con Maiusc o Ctrl.
- **Dopo ogni importazione** lo esegue sulle foto appena importate.

*rangée* mostra prima l'elenco di ciò che cambierebbe. Nulla viene scritto
finché non si sceglie **Modifica le foto**. **Annulla**, nella barra in
basso, riporta tutto com'era, finché non si cambia altro.

Uno script che dura troppo può essere fermato nel pannello Attività. I suoi
errori vanno nel Registro e nella campana.

### Scrivere uno script

Uno script viene eseguito una volta per ogni foto, che si chiama `image`:

```lua
if image.rating == 5 then
    image.green = true
    image:attach_tag("best")
end
```

I nomi sono quelli di darktable ovunque darktable abbia la stessa cosa. Uno
script fatto per darktable non funziona qui così com'è.

Il [riferimento Lua](lua-reference.md) spiega ogni parola che uno script può
usare, con un esempio. Nell'applicazione si trova accanto a questo manuale, in
alto nella finestra.

- Da leggere e scrivere: `image.rating`, `image.title`, `image.description`
  (la didascalia), e le etichette `image.red`, `image.yellow`,
  `image.green`, `image.blue`, `image.purple`.
- Solo da leggere: `image.filename`, `image.album`, `image.people`,
  `image.country`, `image.city`, `image.latitude`, `image.longitude`,
  `image.exif_datetime_taken`, `image.exif_model`, `image.exif_lens`,
  `image.marked`.
- Parole chiave: `image:attach_tag("…")`, `image:detach_tag("…")`,
  `image:has_tag("…")`, `image:get_tags()`.
- Album e cestino: `image:move_to("…")`, `image:mark()`, `image:unmark()`.
- Una domanda all'LLM: `image:ask("…", {"…", "…"})`.
- `print("…")` scrive una riga nel Registro.

### L'editor di script

**Nuovo script** e **Modifica** aprono lo script in una finestra a sé.

- Da un lato, tutto ciò che uno script può usare è elencato in un albero: la
  foto, le sue parole chiave, il suo album e il linguaggio Lua. Un clic su
  una parola la spiega, con un esempio. Un doppio clic la scrive nello
  script.
- **Prova** elenca ciò che lo script cambierebbe nelle foto selezionate in
  *rangée*. Nulla viene scritto, e nessun altro programma viene eseguito. Un
  errore è mostrato con la sua riga.
- **Salva** conserva lo script. Nessuna foto cambia.
- Ci sono anche **Annulla l’azione**, **Ripeti** e una ricerca. **Apri in un
  altro editor** apre lo script nell'editor di testo del proprio computer.

Un LLM può aiutare, se è stato [attivato](#scegliere-che-cosa-fa-lia):

- **Chiedi**: dire con parole proprie che cosa deve fare lo script, o che
  cosa cambiarvi.
- **Correggi**: corregge l'errore dell'ultima prova.
- **Spiega**: dice con parole semplici che cosa fa lo script.

Si vede ciò che cambierebbe nello script, poi si preme **Accetta** o
**Rifiuta**. L'LLM non esegue né salva mai uno script, e non vede mai le
foto. Fa errori: una volta accettato, provare lo script. Un modello più
grande scrive spesso script migliori: sceglierlo sotto **Impostazioni**,
**IA**, **Modello per gli script**.

### Fare all'LLM una domanda su una foto

Uno script può fare una domanda su una foto, e usare la risposta:

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
image.description = image:ask("Describe this photo in one sentence.") or image.description
```

- **Con un elenco di risposte**, la risposta è sempre una dell'elenco. Dare
  risposte di cui una sola può essere vera: per una casa in un campo,
  «edificio» e «paesaggio» lo sono entrambe.
- **Senza elenco**, la risposta è un testo, nella lingua della domanda.
- **Per un video**, la risposta è `nil`, cioè niente: non c'è un'immagine da
  mostrare. Nell'esempio, `or image.description` lascia allora la didascalia
  com'è.

L'LLM deve essere [attivato](#scegliere-che-cosa-fa-lia). Con **Attiva gli
LLM, ma non per scrivere testi**, ottengono una risposta solo le domande con
un elenco.

Risponde il modello che guarda le foto. Riceve una piccola copia della foto.
Ogni domanda richiede qualche secondo: per 1.000 foto, mezz'ora o più. Lo
script si può fermare in qualsiasi momento nel pannello Attività. Se Ollama
non risponde più, lo script si ferma, e non viene scritto nulla.

Un LLM fa errori: leggere l'elenco delle modifiche prima di accettare.

### Eseguire altri programmi

Uno script può chiedere di eseguire un altro programma, una volta attivato
**Consentigli di eseguire altri programmi** per quello script:

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

Il programma riceve una copia della foto, mai la foto stessa, e la copia
viene poi eliminata. *rangée* non può impedire né annullare ciò che un
programma fa altrove sul computer: consentirlo solo a uno script di cui ci
si fida. Nel Flatpak, uno script trova solo i programmi che sono al suo
interno.

### Da un terminale

Uno script può essere eseguito anche senza la finestra:

```
rangee --run green-label --on "date:2026 stars:5"
```

Uno script si indica con il suo file o con il suo nome. Dopo `--on` viene una
ricerca, come in [Cercare](#cercare). `--library FOLDER` prende un'altra
raccolta al posto della raccolta di importazione. Le modifiche vengono
elencate, e viene posta una domanda prima di fare qualsiasi cosa. *rangée* deve
essere chiuso, e queste modifiche non si possono annullare in *rangée*.

## Far entrare un assistente IA

Un assistente IA è un programma proprio, con cui si parla. Può guardare in
*rangée* per rispondere: «mostrami le mie foto migliori dell'estate scorsa».
Deve conoscere MCP, il linguaggio comune tra gli assistenti e gli altri
programmi.

**MCP è disattivato per impostazione predefinita.** Bisogna prima attivarlo,
in **Impostazioni**, **IA**: fino ad allora nessun assistente vede nulla.

[Strumenti di IA per *rangée*](ai.md#configurare-mcp) spiega come attivare MCP,
che cosa l'assistente può vedere e modificare, che cosa chiedergli e come
usarne uno che resta sul proprio computer.

## Condividere su Immich

*rangée* può inviare delle foto a un proprio server
[Immich](https://immich.app/). Nulla viene inviato se non si preme
Condividi e non si conferma.

La condivisione è cosa a parte dall'archiviazione. Un luogo in cui si
condividono le foto tiene copie da mostrare: non è né una delle proprie
raccolte né un backup, e *rangée* non riprende mai le foto da lì.

### Configurazione

Nelle impostazioni, sotto Account, premere **Aggiungi un account** e
scegliere Immich. Indicare l'indirizzo del server e una chiave creata in
Immich, nelle impostazioni del proprio account. Dare alla chiave questi
permessi e nessun altro:

- `asset.upload`: chiede al server quali file possiede già, e invia gli
  altri.
- `album.read`: trova l'album indicato.
- `album.create`: crea quell'album quando nessuno ha quel nome.
- `albumAsset.create`: mette nell'album le foto inviate.
- `stack.create`: impila il file raw sotto la sua immagine.
- `asset.read`, `asset.view`, `asset.statistics`: facoltativi, perché la
  pagina iniziale mostri le ultime foto del server e le conti.

*rangée* chiede al server se accetta la chiave, poi la mette nel portachiavi
del computer, mai nella raccolta delle foto.

Si possono aggiungere più account, su più server o sullo stesso. Due account
sullo stesso server devono avere nomi diversi, e *rangée* non può sapere quale
dei due ha ricevuto una foto. La pagina iniziale ha una scheda per ogni
account. Ciò che viene proposto quando si condivide si imposta sotto
Condivisione, in **Immich**.

### Condividere le foto

Selezionare delle foto, premere **Condividi** e scegliere l'account sotto
Immich. Oppure fare lo stesso da **Condividi** nel menù di un album. Senza
foto selezionate, la condivisione su Immich prende tutte le foto mostrate. La
finestra elenca gli album di Immich, l'ultimo creato per primo: sceglierne
uno, scrivere il nome di uno nuovo, o «Nessun album» per la sola cronologia.
Chiede anche se inviare i file raw: le impostazioni, in Condivisione, dicono
se quella casella è inizialmente spuntata. Con ogni file va ciò che è stato
detto della foto: la didascalia, le stelle, le parole chiave e i nomi delle
persone.

Le foto contrassegnate per il cestino, o già nel cestino, non vengono mai
condivise.

Un file che il server possiede già non viene inviato di nuovo. Con una
filigrana, ogni condivisione invia nuove copie. Se una foto è stata modificata
dopo la condivisione, la nuova versione viene impilata sulla vecchia, e sul
server non viene eliminato nulla. Una foto condivisa porta un «↑», e il
pannello destro ha un collegamento alla foto sul server. Ogni collegamento
viene conservato. Una foto condivisa in più posti, o più volte nello stesso, li
mostra tutti nel pannello destro, il più recente per primo.

Limiti: i video non vengono inviati; la didascalia, le stelle, le parole
chiave e i nomi cambiati dopo l'invio di una foto non vengono inviati di
nuovo; una foto rimossa da una parte non viene rimossa dall'altra.

## Condividere su Pixelfed

*rangée* può condividere alcune foto in un post su
[Pixelfed](https://pixelfed.org/), dove ognuno segue le foto degli altri.
Nessuna foto e nessun testo viene inviato se non si preme Condividi e si
conferma. Solo il nome della città parte all'apertura della finestra, per
cercarla sul server.

### Connettere il proprio account

Nelle impostazioni, sotto Account, premere **Aggiungi un account** e
scegliere Pixelfed. Scrivere l'indirizzo del proprio server Pixelfed, come
`https://pixelfed.social`, e premere **Connetti**. Il browser si apre su
quel server. Accettare: *rangée* si connette allora da solo. *rangée* non vede
mai la password. La chiave data dal server è tenuta nel portachiavi del
computer. **Rimuovi**, sotto Account, la toglie.

Si possono aggiungere più account. Per un secondo account sullo stesso
server, uscire prima dal primo nel browser: altrimenti il server dà di nuovo
lo stesso account, e *rangée* lo dice.

### Condividere foto in un post

Selezionare delle foto, poi premere **Condividi** e scegliere l'account sotto
Pixelfed. Una finestra chiede:

- Il testo. Un modello ne scrive uno breve a partire dalle didascalie delle
  foto e dal nome del loro album. Senza modello, sono i loro titoli e le
  loro didascalie. Le parole chiave seguono come hashtag: togliere la spunta
  a quelle non volute.
- Una descrizione di ogni foto, per le persone cieche. Comincia con la
  didascalia. Le frecce cambiano l'ordine delle foto.
- Con che cosa è stata scattata ogni foto: fotocamera, obiettivo, focale,
  apertura, tempo, ISO, esposizione, flash e programma di modifica. È
  compilato a partire dal file. Cambiare o svuotare ciò che si vuole, o
  togliere la spunta a **Dire la fotocamera e le sue impostazioni**.
- Il luogo. Quando le foto dicono dove sono state scattate, e *rangée* conosce
  il nome della città, viene cercato sul server e compilato. Scegliere
  **Nessun luogo** per non dire nulla.
- Chi può vedere il post: tutti, chiunque abbia il link, o solo chi segue
  l'account. Un post per chiunque abbia il link non è privato: si vede senza
  account.
- Se il post resta solo sul proprio server, la sua lingua, chi può citarlo,
  se è sensibile, e se i commenti sono permessi o protetti. I commenti
  protetti sono mostrati solo una volta accettati.

Il modello scrive il testo all'apertura della finestra. La **freccia in
senso orario** gliene fa scrivere un altro, tutte le volte che si vuole. La
**freccia in senso antiorario** torna al testo di prima, senza limiti. Dopo,
la freccia in senso orario ripassa prima per i testi già scritti, e ne
chiede uno nuovo solo dopo l'ultimo. Il **quadrato** interrompe l'attesa e
lascia i testi come sono. Leggere e correggere ciò che un modello ha scritto
prima di condividere.

Le impostazioni, in Condivisione, hanno una **Lingua dei tuoi post**. Se non
è quella delle didascalie, il modello traduce anche le descrizioni.
Scegliendo un'altra lingua nella finestra, i testi vengono riscritti in
quella. Se il modello non risponde, i testi restano come sono e la finestra
dice perché. Le foto conservano le loro didascalie.

Il server riceve una copia JPEG di ogni foto, ridotta quando è troppo
pesante per lui. La copia non dice né dove, né quando, né chi, né quale
fotocamera: si invia solo ciò che si vede nella finestra, e il proprio nome
se lo si chiede. A un server meno recente mancano alcune di queste scelte:
sono in grigio. I file non vengono modificati.

Ogni server dice quante foto e quanti caratteri accetta per post: la
finestra lo dice prima di ogni invio. Un post è fatto con tutte le sue foto
o non è fatto.

Una foto condivisa porta un «↑», e il pannello di destra porta al post. Ogni
collegamento viene conservato. Una foto condivisa in più posti, o più volte
nello stesso, li mostra tutti nel pannello destro, il più recente per primo.

Limiti: i video non vengono inviati; *rangée* non modifica né elimina un post.
Finora è stato provato su un solo vero server Pixelfed.

## Condividere un album come pagina web

*rangée* può fare una pagina web di un album, o di alcune foto scelte, e dare
un link da inviare. Chi lo apre vede le foto in un browser, senza account e
senza app.

- **Chi ha il link vede le foto.** Non c'è una password. Il link non si può
  indovinare, a meno di togliere le sue lettere a caso. Ma chi lo ha può
  passarlo ad altri e salvare le foto.
- **Queste foto non sono cifrate**, a differenza del backup: l'azienda che
  le conserva potrebbe guardarle.
- **Il link funziona finché non viene fermato.** Allora vengono eliminate le
  copie che *rangée* ha messo online, non quelle salvate da altri.

### Scegliere dove vanno gli album condivisi

Non c'è nulla da scegliere in anticipo. **Condividi** elenca tutti i posti in
cui si può condividere, sotto Pagina web, Immich, Pixelfed e Wikimedia Commons:
se ne sceglie uno ogni volta. Tutti i tuoi account S3, SFTP, FTPS e FTP possono
contenere album condivisi, anche quello del backup. Si aggiungono sotto Account.

- **Il tuo S3**: i link iniziano con l'indirizzo che dà l'azienda. È meglio un
  contenitore solo per gli album condivisi, con Versioning disattivato: ciò che
  si smette di condividere viene allora eliminato davvero. Un backup ha bisogno
  di Versioning attivato: nello stesso contenitore, ciò che si smette di
  condividere non si vede più, ma viene conservato e si continua a pagarlo. Su
  OVH, lasciare che l'utente delle chiavi amministri il contenitore: altrimenti
  nessuno può aprire le foto. Il nome del contenitore si vede nei link:
  sceglierne uno che non dica nulla di privato.
- **SFTP, FTPS e FTP**: i link iniziano con l'indirizzo web dell'account. Per
  cambiarlo, modificare l'account.

Per provare un account su un server, modificarlo e premere **Prova**: *rangée*
invia una pagina minuscola, la guarda come farebbe chiunque, e la toglie. Un
server non dice quanto permette l'abbonamento: scriverlo in **Spazio permesso
dal tuo abbonamento**, per esempio 100 MB. *rangée* toglie ciò che ci ha messo
lui stesso, dice quanto resta, e avvisa prima di un backup o di un album
condiviso che non ci starebbe. Non conta gli altri file del sito.

### Condividere un album o alcune foto

Nel menù di un album, aprire **Condividi** e scegliere l'account sotto Pagina
web. Oppure selezionare delle foto e fare lo stesso con il pulsante
**Condividi**: se nessuna foto è selezionata, vengono prese tutte le foto
mostrate. Una finestra chiede:

- Il titolo della pagina, e una riga di testo se si vuole.
- L'indirizzo della pagina: le parole di cui è fatto il link. **Aggiungi
  lettere a caso** mette dieci lettere in fondo, ed è spuntato all'inizio.
  Senza queste lettere, chiunque può indovinare il link e vedere le foto.
- Che cosa mostra la pagina: le date, i titoli e le didascalie, e i luoghi.
  All'inizio è tutto spuntato. I luoghi possono mostrare dove si abita:
  togliere la spunta se si preferisce.
- **Aggiungi una mappa**, perché si veda a colpo d'occhio dove si è stati. Viene
  dopo le foto, con un segnaposto per ogni città, e i nomi delle città sotto.
  All'inizio non è spuntato. Se la casella è grigia, nessuna foto dice dove è
  stata scattata, o nessuna città è vicina. La finestra mostra la mappa prima
  della condivisione.
- Se la pagina ha pulsanti per scaricare una foto, o tutte in un file ZIP.
  Quel file lo fa il browser di chi guarda: non occupa spazio sul sito.
  All'inizio non è spuntato.
- La licenza, il testo, la filigrana, la dimensione massima e la qualità del
  JPEG: vedere [Licenza, testo e filigrana sulle foto
  condivise](#licenza-testo-e-filigrana-sulle-foto-condivise). La licenza
  appare anche in fondo alla pagina.

La finestra dice quanto pesano le copie, e quanto spazio resta quando si è
scritto quanto permette l'abbonamento, prima che si prema **Condividi**. Poi
*rangée* le invia e mostra il link, con un pulsante per copiarlo e uno per
aprirlo. Vengono inviate solo copie JPEG. I file non dicono né dove né quando
sono stati scattati, né con quale fotocamera: lo dice solo la pagina, se
richiesto.

Nella pagina si può aprire una foto in grande e avviare una presentazione. Il
titolo, la didascalia, la data e il luogo di una foto sono nascosti
all'inizio: il pulsante **i**, sulla foto in grande, li mostra, al passaggio
del mouse o con un clic. La pagina è nella lingua di chi la guarda se è una
delle sei di *rangée*, altrimenti in inglese. Non carica nulla da altri siti e
non conta le visite. Chiede ai motori di ricerca di non elencarla. In fondo,
un link porta al sito di *rangée*.

La pagina non dice mai il luogo esatto di una foto: solo il nome della città, o
del paese se nessuna città è vicina. I segnaposto della mappa sono al centro
delle città. *rangée* disegna la mappa da sé, come un'immagine conservata accanto
alle foto: nulla viene da un altro sito. Un clic sulla mappa, o sul nome di una
città, apre OpenStreetMap. Nelle impostazioni, sotto **Luoghi**, si può scaricare
una mappa dettagliata: l'immagine mostra allora più strade e città.

Limiti: i video e i file raw non vengono inviati. Le foto contrassegnate per
il cestino, o che vi si trovano, non vengono mai condivise.

### Aggiornare un album, e smettere di condividerlo

Gli album condivisi si trovano in tre posti:

- Nella pagina iniziale, ogni account che contiene album condivisi ha una
  scheda, con quattro delle sue foto. Premendola si vede l'elenco di tutti gli
  album condivisi lì, qualunque sia la raccolta che ha le loro foto.
- Il pannello destro di un album dice dove è condiviso, anche quando la sua
  raccolta non è connessa.
- Le impostazioni, sotto Condivisione, in **Pagina web**, elencano gli album
  condivisi dalle raccolte aperte.

Un altro computer conosce questi album dopo aver letto una raccolta in cui sono
annotati. Ci sono tre pulsanti:

- **Modifica…** cambia il titolo, il testo, l'indirizzo e ciò che la pagina
  mostra, o toglie delle foto. Non serve la raccolta delle foto. Dopo un cambio
  di indirizzo, il vecchio link non mostra più nulla, a meno di spuntare
  **Porta dal vecchio link al nuovo**.
- **Aggiorna…** invia ciò che è cambiato da allora, come nuove foto, e permette
  di cambiare la licenza, il testo, la filigrana e la dimensione. Serve la
  raccolta delle foto. Il link resta lo stesso. Nulla si aggiorna da solo.
- **Smetti di condividere…** elimina la pagina e le copie online. Il link
  non mostra più nulla.

Per tutte e tre le cose, *rangée* deve poter raggiungere l'account in cui si
trova l'album. Se le chiavi o la password sono andate perse, eliminare le
foto direttamente lì, sul sito dell'azienda.

## Licenza, testo e filigrana sulle foto condivise

Le foto condivise su Immich, su Pixelfed o come pagina web possono dire chi le
ha scattate, che cosa gli altri possono farne e dove ogni copia è stata
condivisa. Le impostazioni, in Condivisione, hanno queste scelte per ogni
posto. All'inizio la licenza, il testo e la filigrana sono disattivati. Le foto
mantengono la loro dimensione, tranne negli album condivisi come pagina web:
2048 pixel. La finestra di condivisione parte da queste, permette di cambiarle
per quella volta e mostra la foto come sarà condivisa. Le foto della raccolta
non vengono mai segnate.

- **Licenza**: tutti i diritti riservati, CC0 o una delle sei licenze
  Creative Commons, con il nome dell'autore. È scritta nei file JPEG inviati
  e, su Pixelfed, anche alla fine del testo. I siti tolgono spesso ciò che è
  scritto nei file. Non si può ritirare una licenza dalle copie già
  condivise.
- **Testo sulla foto**: ciò che si scrive, come «Per Anna», «Bozza» o il
  proprio nome. Lasciare vuoto per non scrivere nulla. Tutte le foto condivise
  insieme ricevono lo stesso testo.
- **Posizione, carattere, dimensione, colore e opacità** del testo. Ci sono sei
  posizioni, in alto o in basso. Il carattere è uno di quelli del computer. La
  dimensione è la larghezza del testo, in percentuale della larghezza della
  foto. Il colore all'inizio è automatico: chiaro su una foto scura, scuro su
  una chiara. La foto nella finestra di condivisione mostra ogni cambiamento.
- **Filigrana invisibile**: nessuno la vede, e dice dove una copia è stata
  condivisa. C'è ancora nella maggior parte delle copie rimpicciolite,
  ritagliate o prese da una schermata. Ogni foto ne riceve una nuova a ogni
  condivisione.
- **Dimensione massima**: il numero massimo di pixel del lato più lungo. Si
  sceglie dall'elenco, oppure **Altro** per scrivere il proprio. Una foto
  più piccola non viene mai ingrandita.
- **Qualità del JPEG**, in percentuale: una più bassa pesa meno e mostra più
  difetti. All'inizio è 95 su Immich, 90 su Pixelfed e 88 per una pagina web. Su
  Immich conta solo quando vengono inviate copie al posto dei file. Dopo un
  cambiamento, il prossimo aggiornamento di un album condiviso invia di
  nuovo tutte le sue foto.

Il nome che accompagna la licenza è quello che la fotocamera o un'altra
applicazione ha scritto in ogni foto. Una foto che non ne contiene riceve il
nome scritto nelle impostazioni, o nella finestra di condivisione. Quando le
foto condivise insieme hanno più autori, la pagina web o il testo del post li
nomina tutti. Su Wikimedia Commons, l'autore si scrive a mano.

Con un testo, una filigrana o una dimensione ridotta, Immich riceve copie JPEG
al posto dei file, senza i file raw. Con una filigrana, una foto condivisa di
nuovo viene inviata di nuovo, come una nuova copia. In un album condiviso come
pagina web, ogni foto conserva la sua filigrana.

### Controllare una filigrana

Una delle proprie foto compare su un sito, e ci si chiede da dove sia stata
presa. Premere **Condividi**, poi **Controlla una filigrana…**.

Dare l'immagine a *rangée*, o una sua schermata:

- trascinarla nella finestra;
- oppure copiarla altrove, poi premere **Incolla**;
- oppure salvarla, poi premere **Scegli un'immagine…**.

*rangée* mostra di quale foto si tratta, dove quella copia è stata condivisa e
quando. Tutto avviene sul computer.

Limiti: si cerca solo tra le foto condivise dalle raccolte aperte. Anche una
copia senza filigrana viene riconosciuta, ma allora *rangée* può dire solo
tutti i posti in cui la foto è stata condivisa. Un pezzo molto piccolo di una
foto, o una copia molto modificata, può non essere riconosciuto.

## La verifica, e la salute dei dischi

### Verificare

**Verifica le raccolte**, nella pagina iniziale, rilegge ogni file e lo
confronta con la somma di controllo registrata al momento dell'importazione.
Scegliere tutte le raccolte aperte, una di esse o un album. I file danneggiati,
mancanti e sconosciuti sono elencati nel Registro. Una raccolta intera richiede
ore; un controllo può essere interrotto e ripreso.

### Salute del proprio disco

All'apertura di una raccolta, poi ogni ora, *rangée* legge ciò che il suo disco
dice di sé e lo mostra sulla scheda della raccolta. Avvisa quando il disco
segnala che si sta guastando, quando ha più aree danneggiate di prima, o quando
il suo ultimo autotest ha rilevato un difetto, e di nuovo prima di
un'importazione in quella raccolta.

### Rapporti di salute

**Rapporti di salute…**, in **Altro** sulla scheda di una raccolta, apre i suoi
rapporti e ne crea uno nuovo. Per una raccolta è il rapporto completo del disco
(il sistema richiede la password di amministratore). Una scheda di memoria non
fornisce dati di salute, quindi viene invece letta: tutti i suoi file, o
l'intera scheda. Il rapporto indica ciò che non è stato possibile leggere e la
velocità di lettura. Nulla viene scritto sulla scheda.

### Test di velocità

**Test di velocità**, in **Altro** sulla scheda di una raccolta o di una scheda
di memoria, misura quanto è veloce. Ogni risultato è conservato con i rapporti
di salute e dice quanto tempo richiederebbero 64 GB di foto. Quando la velocità
si è dimezzata dal primo test, il rapporto lo dice: il disco o la scheda forse
si sta consumando.

- **Una raccolta**: *rangée* scrive un file temporaneo di 1 GB al massimo, lo
  rilegge e lo elimina, in 30 secondi al massimo. Le foto non vengono toccate.
  Servono 5 GB liberi. Su un NAS conta anche la rete.
- **Una scheda di memoria**: *rangée* legge soltanto delle foto, per 15
  secondi al massimo. Conta anche il lettore della scheda: vanno confrontati
  test fatti con lo stesso.
- **Scrivere su una scheda di memoria**: **Prova anche la scrittura…**, nei
  rapporti di salute della scheda, prima chiede, poi scrive un file
  temporaneo e lo elimina. Da evitare se delle foto sono state eliminate per
  errore e si spera ancora di recuperarle. Il pulsante è grigio quando la
  scheda è bloccata o troppo piena.

Alcune schede non hanno un numero che permetta di riconoscerle. I loro
rapporti stanno insieme a quelli di altre schede simili della stessa
dimensione.

## Come sono archiviate le foto nella raccolta

![Com'è organizzata una raccolta](drive.svg)

Le foto sono archiviate secondo la data in cui sono state scattate:

- Nessun album: `2026/2026-06/2026-06-22/`
- Album scattato in un solo giorno: `2026/2026-06 Concert Paris/`
- Album su più giorni di uno stesso mese:
  `2026/2026-06 Concert Paris/2026-06-22/`
- Album su più mesi di uno stesso anno:
  `2026/Concert Paris/2026-06/2026-06-22/`
- Album su più anni: `Concert Paris/2026/2026-06/2026-06-22/`

Un nome è un solo album in tutte le proprie raccolte. Un album che guadagna un
giorno, un mese o un anno cambia cartella da solo. I nomi dei file della
fotocamera vengono conservati.

In ogni cartella, i file raw vanno in una sottocartella `raw/`, così la
cartella stessa mostra i JPEG quando la si sfoglia senza *rangée*:

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    DSCF1234.xmp
    raw/
        DSCF1234.RAF
    .rangee/
        SHA256SUMS
```

### Senza *rangée*

Ogni cartella di foto contiene una cartella nascosta `.rangee` con il
proprio database e un file `SHA256SUMS`. Una cartella può essere
controllata senza alcun altro strumento:

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

Ogni cartella si legge con strumenti comuni. Tutti i comandi qui sotto si
eseguono dalla cartella delle foto; nessuno scrive nulla.

Elencare i file con dimensione, checksum e momento dell'importazione. Il
database è un file SQLite:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, size, sha256, imported_at FROM files ORDER BY name"
```

Elencare le foto per ora di scatto, con il luogo:

```
sqlite3 -readonly .rangee/folder.db "SELECT stem, taken_at, latitude, longitude FROM photos ORDER BY taken_at"
```

Stelle, etichetta colore, titolo e didascalia delle foto con quattro stelle
o più, poi le parole chiave di ogni foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, a.stars, a.label, a.title, a.caption FROM annotations a JOIN photos p ON p.id = a.photo_id WHERE a.stars >= 4"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, group_concat(k.word, ', ') FROM keywords k JOIN photos p ON p.id = k.photo_id GROUP BY p.stem"
```

Fotocamera, obiettivo e impostazioni di ogni foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, h.camera, h.lens, h.focal_length, h.aperture, h.exposure_time, h.iso FROM how_taken h JOIN photos p ON p.id = h.photo_id"
```

Chi c'è in ogni foto, e che cosa ne ha scritto un modello:

```
sqlite3 -readonly .rangee/folder.db "SELECT DISTINCT p.stem, f.person FROM faces f JOIN photos p ON p.id = f.photo_id WHERE f.person <> ''"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, d.title, d.caption, d.keywords FROM described d JOIN photos p ON p.id = d.photo_id"
```

Nitidezza e zone bruciate o chiuse, la meno nitida per prima:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, m.sharpness, m.blown, m.crushed FROM measures m JOIN photos p ON p.id = m.photo_id ORDER BY m.sharpness"
```

Dove è stata condivisa ogni foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, s.service, s.at, s.link FROM published s JOIN photos p ON p.id = s.photo_id"
```

Che cosa c'è nel cestino della cartella, e da quando. I file stessi sono
in `.rangee/trash/`:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, trashed_at FROM trashed ORDER BY name"
ls .rangee/trash
```

Scrivere l'anteprima di ogni foto come file JPEG in `/tmp/small`:

```
mkdir -p /tmp/small
sqlite3 -readonly .rangee/thumbs.db "SELECT writefile('/tmp/small/' || stem || '.jpg', jpeg) FROM thumbs"
```

Ciò che si dice di una foto è anche nel suo file XMP, che ogni programma
che legge XMP mostra. Con ExifTool:

```
exiftool -Rating -Label -Title -Description -Subject -PersonInImage *.xmp
```

Ciò che dicono le foto stesse, per un'intera cartella:

```
exiftool -T -FileName -Model -LensModel -DateTimeOriginal .
```

Non modificare `folder.db` a mano mentre *rangée* è in esecuzione. *rangée* vi
annota ciò che sa; le foto e i file XMP non ne dipendono mai.

La cartella `.rangee` nella radice della raccolta contiene un indice di tutte
le cartelle. È solo una copia: *rangée* la ricostruisce a partire dalle
cartelle quando differiscono.

## La riservatezza e la rete

*rangée* funziona senza rete, con queste eccezioni:

- **La mappa e i nomi dei luoghi online**, solo se li si attiva. Le posizioni
  delle foto, arrotondate a circa un chilometro, vengono allora inviate a un
  servizio di nomi dei luoghi (OpenStreetMap Nominatim, se non lo si cambia),
  che risponde con il nome di ciascun luogo. Ogni luogo viene richiesto una sola
  volta. Le immagini della mappa vengono scaricate dal server di tasselli di
  OpenStreetMap, che viene così a sapere quali zone vengono guardate.
- **Ciò che si scarica da sé**, premendo il pulsante: la mappa dettagliata e la
  musica, dal sito di *rangée*; Ollama e i suoi modelli, da Ollama. Ciascuno
  vede l'indirizzo internet. Non viene inviato nulla sulle foto.
- **I messaggi di *rangée*.** Una volta al giorno viene letto un file sul sito
  di *rangée*, che vede l'indirizzo internet. Non viene inviato nulla. Un
  interruttore nelle impostazioni li disattiva.
- **La sfida fotografica.** Una volta al giorno viene letta una pagina su
  Wikimedia Commons, che vede l'indirizzo internet. Non viene inviato nulla.
  Un interruttore nelle impostazioni la disattiva.
- **La condivisione**, quando la si chiede.
- **Il backup**, quando lo si chiede: tutto viene cifrato prima di essere
  inviato.
- **I costi su OVH**, solo se si è aggiunto un account per questo: una volta
  al giorno *rangée* chiede a OVH quanto costano gli spazi online. Non viene
  inviato nulla sulle foto.
- **La descrizione**, solo se come indirizzo di Ollama si indica un altro
  computer: le foto vengono allora inviate lì, ridotte.
- **Un assistente IA**, solo se lo si fa entrare: ciò che vede va dove
  funziona, spesso sui computer di un'azienda. Vedere [Far entrare un
  assistente IA](#far-entrare-un-assistente-ia).

I volti vengono trovati, e il testo viene letto, da modelli compilati dentro
*rangée*: nulla viene inviato da nessuna parte e nulla viene scaricato.
Nessuna foto viene mai inviata per dare un nome a un luogo o per disegnare
una mappa.

## Impostazioni

- **Generale**: tema chiaro o scuro; il colore di accento, quello del sistema o
  uno dei nove; se i pulsanti mostrano un'icona, il testo o entrambi (quelli
  della barra in alto sono sempre icone, quelli della barra in basso e i link
  della pagina iniziale mostrano sempre entrambi); la lingua (inglese, francese,
  tedesco, spagnolo, italiano, olandese), applicata al prossimo avvio; che cosa
  fare di ciò che hanno scritto altri programmi; che cosa fa un doppio clic e
  quali programmi aprono le foto; come viene fatta un'immagine copiata; quanto
  resta ogni foto di una presentazione, e la musica da scaricare; quali raccolte
  aperte tengono tutti gli album; quali messaggi dà la campana, compresi quelli
  del sito di *rangée* e la sfida fotografica, e se anche la scrivania li
  mostra; e un pulsante che ricostruisce l'indice delle raccolte aperte.
- **Importa**: se un'importazione inizia conservando o eliminando i file
  della sorgente; i suoni quando un'importazione è terminata o quando
  un'attività incontra un problema.
- **Account**: i posti online che *rangée* può raggiungere: il tuo S3, SFTP,
  FTPS, FTP, Immich, Pixelfed e Wikimedia Commons, con i loro indirizzi, chiavi
  e password, che cosa usa ognuno di essi e, per il backup, la passphrase, se
  tutti gli album ci vanno per impostazione predefinita e, sul tuo S3, il tipo
  di spazio e il suo prezzo; e un file per portarli tutti su un altro computer.
- **Condivisione**: prima il proprio nome; poi, nella stessa pagina, tutto ciò
  che si imposta per **Pagina web**, **Immich**, **Pixelfed** e **Wikimedia
  Commons**: la licenza, il testo, la filigrana, la dimensione massima e la
  qualità del JPEG delle foto condivise. Pagina web ha anche l'elenco degli
  album condivisi.
- **Luoghi**: la mappa dettagliata da scaricare; se la mappa e i nomi dei luoghi
  vengono da internet, all'inizio disattivato; poi il servizio di nomi dei
  luoghi, con un pulsante che ripristina quello abituale; se le foto senza
  posizione ne prendono una in prestito, ed entro quanti minuti.
- **Analisi**: quali caselle sono inizialmente spuntate nella pagina
  Importa; quanto le foto devono somigliarsi per stare insieme; la tabella
  degli obiettivi anamorfici.
- **Ricordi**: se le vecchie foto ritornano, di quali tipi, come si apre un
  ricordo, e se la campana le segnala; se un modello scrive la loro piccola
  riga; ciò che è stato nascosto.
- **Script**: gli script e il loro editor; per ciascuno, se viene eseguito
  dopo ogni importazione, il suo tasto e se può eseguire altri programmi.
- **IA**: che cosa può fare l'IA; l'indirizzo di Ollama, i suoi tre modelli,
  la lingua delle didascalie, la temperatura, e che cosa un assistente IA
  può vedere e proporre.

### Ricominciare da zero

**Reimposta le impostazioni…**, in fondo a **Generale**, **non cancella mai le
foto**. Le raccolte, con i loro album, cuori, parole chiave e nomi, non vengono
toccate, e nemmeno il backup online e ciò che è stato condiviso.

Cancella ciò che *rangée* conserva sul proprio computer: le impostazioni, i
messaggi, l'elenco delle raccolte, i backup con le loro passphrase, e gli
account con le loro chiavi e password.

**Esportare prima gli account**, con **Esporta gli account…**: la finestra che
pone la domanda ha un pulsante per farlo. Il file contiene gli account e le
passphrase dei backup, e si può importare in seguito. Senza la sua passphrase,
nessuno potrà riaprire il backup online.

*rangée* pone la domanda due volte, e la seconda volta bisogna scrivere `RESET`.
Poi si chiude, e si riapre come il primo giorno.

## Tastiera

- Ctrl+L: campo dell'indirizzo.
- Alt+Sinistra, Alt+Destra: indietro e avanti.
- Ctrl+I: il pannello destro.
- Ctrl+M: i messaggi.
- F11: la foto a tutto schermo, e ritorno.
- Maiusc+F11: mostrare in sequenza le foto della pagina. Poi, Spazio: pausa, o
  continua. Sinistra, Destra: foto precedente, successiva. 1, 2, 3: foto, foto
  in movimento, mosaico. M: la musica, o no. Esc: ritorno alla pagina.
- Ctrl+Maiusc+M: riunire le foto della pagina in un mosaico.
- Da 0 a 5: stelle. Da F1 a F5: etichetta colore.
- Canc o Backspace: contrassegna per il cestino, o toglie il contrassegno.
- P: foto o no. V: video o no. G: foto simili insieme o separate. Q: qualità
  a ragnatela, a barre o no. F: il filtro. Maiusc+F: toglierlo.
- C: confronta. A: analizza. E: versione successiva di una foto modificata.
- Ctrl+D: sviluppa il file raw della foto selezionata.
- F7, F9, F12: gli script a cui sono stati dati questi tasti.
- Tra le foto: Sinistra, Destra: più piccole, più grandi. Su, Giù: una riga
  più su, più giù. Pag su, Pag giù: foto precedente, successiva.
- Una foto aperta: Sinistra, Destra: foto precedente e successiva.
- Esc: torna all'elenco, o deseleziona.
- Durante il confronto: `+`, `-` e `*`.

## Che cosa funziona dove

Oggi *rangée* funziona solo su Linux. Ciò che può fare dipende da come è
installato.

- **Compilato dai sorgenti o installato dal `.deb`**: tutto ciò che è
  descritto qui, purché il sistema abbia ciò su cui poggia ogni funzione:
  libgphoto2 per telefoni e fotocamere, un servizio di portachiavi per la
  condivisione, `smartmontools` e `pkexec` per i rapporti di salute
  completi, darktable per generare le immagini, i plugin di GStreamer per
  i video.
- **Flatpak**: si avvia e apre una raccolta. Non può importare da un telefono o
  da una fotocamera, creare rapporti di salute completi, leggere un'intera
  scheda di memoria, elencare i programmi del computer, né generare immagini
  con darktable. Il resto non è ancora stato provato in questo modo.
- **macOS e Windows**: ancora nessuna versione. Un adattamento è previsto.

## Non c'è ancora

![Le proprie raccolte, le loro copie e dove le foto sono condivise](copies.svg)

Queste funzioni sono previste e non ancora realizzate:

- La condivisione su Wikimedia Commons.

## Opinioni e idee

Ogni opinione conta: l'open source vive di ciò che dice chi lo usa. Ma
questo progetto è fatto gratis e nessuno lo finanzia. È bene tenerlo a mente
quando si scrive.

[Scrivere un messaggio su GitHub](https://github.com/benjaminbellamy/rangee/issues/new)

- Tutte le idee sono benvenute: nessuna è cattiva.
- Le pull request sono benvenute.
- I messaggi aggressivi vengono eliminati senza alcun avviso.
- I messaggi generati da un'IA su un problema di sicurezza vengono ignorati,
  a meno che portino una correzione completa, verificata da una persona.

## Nomi e marchi

*rangée* è un progetto indipendente. Non ha alcun rapporto con le aziende, i
progetti e i marchi nominati nella sua documentazione. Nessuno di loro l'ha
fatto, lo paga, lo approva o ne risponde. I loro nomi e marchi appartengono ai
rispettivi proprietari, e sono citati solo per dire con che cosa funziona
*rangée*, che cosa usa o su che cosa è stato provato:

- **Servizi online**: [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org), [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [Protomaps](https://protomaps.com),
  [GeoNames](https://www.geonames.org), [Unicode](https://home.unicode.org),
  [GitHub](https://github.com), [Creative Commons](https://creativecommons.org).
- **IA**: [Ollama](https://ollama.com), [OpenCode](https://opencode.ai),
  [Model Context Protocol](https://modelcontextprotocol.io),
  [Qwen](https://qwen.ai),
  [Gemma](https://deepmind.google/models/gemma/),
  [Mistral AI](https://mistral.ai), [Prism ML](https://prismml.com),
  [Xiaomi MiMo](https://mimo.xiaomi.com), [Liquid AI](https://www.liquid.ai),
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR),
  [OpenCV](https://opencv.org),
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker),
  [Open Images](https://storage.googleapis.com/openimages/web/index.html),
  [Google](https://about.google).
- **Programmi**: [darktable](https://www.darktable.org),
  [GIMP](https://www.gimp.org), [ExifTool](https://exiftool.org),
  [Lua](https://www.lua.org), [SQLite](https://www.sqlite.org),
  [GNOME](https://www.gnome.org), [GTK](https://www.gtk.org),
  [GStreamer](https://gstreamer.freedesktop.org),
  [Flatpak](https://flatpak.org), [Flathub](https://flathub.org).
- **Computer e fotocamere**: [Linux](https://www.kernel.org),
  [Ubuntu](https://ubuntu.com), [Debian](https://www.debian.org),
  [Windows](https://www.microsoft.com/windows),
  [macOS](https://www.apple.com/macos), [NVIDIA](https://www.nvidia.com),
  [AMD](https://www.amd.com), [Fujifilm](https://www.fujifilm.com),
  [Bluetooth](https://www.bluetooth.com).

*rangée* usa anche risorse create da altri. Grazie ai loro autori:

- **Carattere**: [Montserrat](https://github.com/JulietaUla/Montserrat), per i
  titoli delle presentazioni, i mosaici e la nuvola di parole chiave ([SIL Open
  Font License 1.1](https://openfontlicense.org)).
- **Parole chiave**: le parole di [Open
  Images](https://storage.googleapis.com/openimages/web/index.html), di Google
  (Apache 2.0 e [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), e
  le loro traduzioni da [Wikidata](https://www.wikidata.org)
  ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Modelli che trovano i volti**:
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker),
  di Google, e SFace, di [OpenCV](https://opencv.org) (Apache 2.0).
- **Modelli che leggono il testo**: PP-OCRv5, di
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache 2.0).
- **Mappe e nomi dei luoghi**: © i collaboratori di
  [OpenStreetMap](https://www.openstreetmap.org/copyright)
  ([ODbL](https://opendatacommons.org/licenses/odbl/)), in tasselli di
  [Protomaps](https://protomaps.com). L'elenco delle località è quello di
  [GeoNames](https://www.geonames.org) ([CC BY
  4.0](https://creativecommons.org/licenses/by/4.0/)), e alcuni nomi di paesi
  sono quelli del [CLDR di Unicode](https://cldr.unicode.org).
- **Parole delle passphrase**: l'elenco inglese di [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
