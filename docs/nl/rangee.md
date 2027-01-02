# *rangée*

Uw eigen fotoprogramma om te importeren, sorteren, delen en back-uppen. Het draait alleen op uw computer.

![De mascotte van rangée](../../bowerbird.svg)

## Inhoud

- [Waarvoor *rangée* dient](#waarvoor-rangée-dient)
- [Gebruikte woorden](#gebruikte-woorden)
- [Eerste stappen](#eerste-stappen)
- [Een typische werkwijze](#een-typische-werkwijze)
- [Uw fotoverzamelingen](#uw-fotoverzamelingen)
- [Kopieën van een verzameling](#kopieën-van-een-verzameling)
- [De foto’s van een reis naar huis brengen](#de-fotos-van-een-reis-naar-huis-brengen)
- [Accounts](#accounts)
- [Online een back-up maken](#online-een-back-up-maken)
- [Importeren](#importeren)
- [Taken, en afsluiten terwijl ze lopen](#taken-en-afsluiten-terwijl-ze-lopen)
- [Berichten](#berichten)
- [Terugblikken](#terugblikken)
- [Bladeren](#bladeren)
- [Foto’s sorteren](#fotos-sorteren)
- [Wat *rangée* uit foto’s berekent](#wat-rangée-uit-fotos-berekent)
- [Personen](#personen)
- [Plaatsen en de landkaart](#plaatsen-en-de-landkaart)
- [Camera’s](#cameras)
- [Zoeken](#zoeken)
- [Andere software](#andere-software)
- [Scripts](#scripts)
- [Een AI-assistent binnenlaten](#een-ai-assistent-binnenlaten)
- [Delen op Immich](#delen-op-immich)
- [Delen op Pixelfed](#delen-op-pixelfed)
- [Een album delen als webpagina](#een-album-delen-als-webpagina)
- [Licentie, tekst en watermerk op gedeelde foto’s](#licentie-tekst-en-watermerk-op-gedeelde-fotos)
- [Verifiëren, en de gezondheid van schijven](#verifiëren-en-de-gezondheid-van-schijven)
- [Hoe foto’s in de verzameling worden opgeborgen](#hoe-fotos-in-de-verzameling-worden-opgeborgen)
- [Privacy en het netwerk](#privacy-en-het-netwerk)
- [Instellingen](#instellingen)
- [Toetsenbord](#toetsenbord)
- [Wat waar werkt](#wat-waar-werkt)
- [Nog niet aanwezig](#nog-niet-aanwezig)
- [Namen en merken](#namen-en-merken)

## Waarvoor *rangée* dient

![rangée: waar de foto’s vandaan komen, waar ze staan en waarmee het werkt](overview.svg)

*rangée* is bedoeld om online fotodiensten te vervangen door iets van uzelf: één
programma dat importeert, sorteert, deelt en back-upt, en dat op uw eigen
computer draait, zonder account en zonder abonnement.

![Een wolk van de functies van rangée](features.svg)

*rangée* is geen onlinedienst (SaaS), en er hoeft geen server te worden
geïnstalleerd, helemaal geen. Installeer het op uw computer: dat is alles.
Alleen als u een online back-up wilt, of een album als webpagina wilt delen,
geeft u de sleutels van **uw** S3-bucket op, of de inloggegevens van **uw**
FTP-server. U huurt die bij het bedrijf van uw keuze, of beheert ze zelf. Geen
enkele server van *rangée* bevat uw foto’s.

De versleutelde back-up gaat naar uw eigen S3-compatibele opslag, die u huurt of
zelf beheert, of naar uw server via SFTP, FTPS of FTP, zoals die van uw website.
Een album kan via dezelfde plaatsen als webpagina worden gedeeld. Met uw
fotoverzameling, een gesynchroniseerde kopie op een tweede schijf of een NAS, en
die back-up elders, volgen uw foto’s de
[3-2-1-regel](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule): drie
kopieën, op twee soorten opslag, waarvan één buitenshuis.

*rangée* haalt de foto’s van een geheugenkaart, een telefoon of een camera, zet
ze in een fotoverzameling van u, bewijst dat elke kopie gelijk is aan het
origineel, en helpt u daarna om ze terug te vinden, te sorteren en te delen.
Een telefoon of camera die als gewone schijf verschijnt, wordt gelezen als een
geheugenkaart. Anders wordt hij gelezen via
[PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).

Het berust op een paar keuzes:

- **Uw foto’s blijven van u, en blijven leesbaar.** Het zijn gewone
  bestanden in gewone mappen, genoemd naar datum en album. U hebt *rangée*
  niet nodig om iets te openen, te verplaatsen of te controleren.
- **Een kopie telt pas als ze bewezen is.** Elk bestand wordt opnieuw uit de
  verzameling gelezen en met het origineel vergeleken voordat *rangée* zegt dat
  het is geïmporteerd, en voordat er iets van de kaart wordt verwijderd.
- **De verzameling is op zichzelf compleet.** Alles wat *rangée* over uw foto’s
  weet, wordt in de verzameling bewaard, naast de foto’s. De computer bewaart
  alleen voorkeuren en, voor de startpagina, enkele kleine afbeeldingen en de
  cijfers van uw verzamelingen. Sluit de schijf ervan op een andere computer
  aan en alles is er.
- **Originelen worden nooit gewijzigd.** Wat u over een foto zegt, komt in
  een klein standaardbestand ernaast.
- **Het werkt zonder internet.** In een trein, in een vliegtuig of midden in de
  natuur: *rangée* importeert, controleert, bladert, zoekt, sorteert, vindt
  gezichten, schrijft bijschriften en kopieert naar een andere schijf, zonder
  enige verbinding. Alleen de online back-up en online delen hebben er
  natuurlijk een nodig. Zelfs de wereldkaart en de plaatsnamen worden met
  *rangée* meegeleverd. Een LLM wordt één keer gedownload en werkt daarna
  offline.
- **Niets verlaat de computer tenzij u erom vraagt.** Gezichten, kwaliteit
  en beschrijvingen worden op uw computer berekend. De uitzonderingen staan
  onder [Privacy en het netwerk](#privacy-en-het-netwerk).
- **Niets wordt achter uw rug verwijderd.** Foto’s gaan naar een prullenbak
  waaruit u ze kunt terughalen; die legen is de enige manier waarop *rangée*
  een foto verwijdert.

*rangée* staat nog aan het begin: versie 0.1.0, ontwikkeld en getest op Linux.

### Waarom het belangrijk is dat alles lokaal is

- **Uw gegevens blijven van u, en alleen van u.** Uw foto’s, de gezichten
  van uw familie en vrienden en de plaatsen waar u komt, staan op uw eigen
  schijven. Geen bedrijf leest ze, verkoopt ze of traint er een AI mee.
- **Geen datalek bij *rangée*.** *rangée* heeft geen account en geen server die
  uw foto’s bewaart: daar valt niets te stelen. Het weinige dat over het
  netwerk gaat, staat onder [Privacy en het
  netwerk](#privacy-en-het-netwerk).
- **U hebt toch back-ups.** Lokaal betekent niet één enkele kopie: met de
  3-2-1-regel is één kopie buitenshuis. De online back-up wordt versleuteld
  voordat hij vertrekt, en wie hem opslaat kan hem niet lezen.
- **Kleine AI-modellen, geen enorme.** De modellen die gezichten vinden en
  tekst lezen, zijn samen ongeveer 70 MB. Een LLM, als u er een wilt, is
  enkele gigabytes groot. Ze draaien op uw computer, niet in een
  datacentrum, werken zonder netwerk, en er wordt niets per foto betaald.
- **Weinig stroom.** Op de laptop die we hebben gemeten, kosten alle
  analyses van 1000 foto’s ongeveer 80 Wh: 6 voor kwaliteit, gelijkende
  foto’s en gezichten, 15 voor het lezen van tekst, en ongeveer 61 voor het
  LLM dat ze beschrijft. Dat is een lamp van 10 W die 8 uur brandt. [Hoe dit
  is gemeten, in het
  Engels](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md#all-the-analyses-of-1000-photos)

### Uw vrijheid

*rangée* is vrije software, onder de GNU GPL, versie 3 of later. U hebt het
recht om:

- **het te gebruiken**, gratis, zoveel u wilt en waarvoor u wilt;
- **het te bestuderen**: alle broncode is openbaar;
- **het aan te passen** zoals u wilt;
- **het te verspreiden**, ook uw aangepaste versies, zolang u de broncode
  meegeeft en de GPL respecteert. Wie het ontvangt, heeft dan dezelfde
  rechten als u.

## Gebruikte woorden

- **Fotoverzameling**, of kortweg verzameling: de map die uw foto’s bevat. Die
  kan op uw computer, op een externe schijf of op het netwerk staan.
- **Open verzameling**: een verzameling waarvan u de albums ziet en wijzigt. Er
  kunnen er meer tegelijk open zijn.
- **Importverzameling**: de open verzameling waar uw nieuwe foto’s naartoe
  gaan. Er is er maar één.
- **Gesynchroniseerde kopie**: een verzameling met de albums van een andere.
  **Synchronisatie** werkt haar bij.
- **Bron**: waar foto’s vandaan komen: een geheugenkaart, een telefoon of
  een camera die via USB is aangesloten, of een willekeurige map.
- **Album**: een groep foto’s met een naam, die een map in de verzameling is.
  Foto’s zonder album worden per dag opgeborgen.
- **Foto**: een afbeelding met al haar bestanden. Een raw-bestand en de
  JPEG met dezelfde naam zijn één foto.
- **Controlesom**: een vingerafdruk van de inhoud van een bestand. Twee
  bestanden met dezelfde controlesom zijn gelijk.
- **Prullenbak**: een verborgen map waarin verwijderde foto’s wachten tot u
  die leegt.
- **Taken**: het paneel onderaan het venster dat toont wat *rangée* doet,
  heeft gedaan en nog te doen heeft.

### Kopieën en back-ups nemen albums, delen neemt foto’s

![Waar uw albums zijn: verzamelingen, kopieën, back-ups en gedeelde foto’s](places.svg)

- **Een kopie in een andere verzameling neemt albums.** Alle foto’s van een
  album gaan erheen, of geen enkele.
- **Een online back-up neemt albums.** Alle foto’s van een album gaan erheen, of
  geen enkele.
- **Delen neemt de foto’s die u wilt.** Eén foto, meerdere of een heel album.

U kiest album per album. Er is geen groep albums die als één geheel wordt
gekopieerd of in een back-up gaat: elk album heeft zijn eigen keuze, voor elke
kopie en elke back-up. Om een foto buiten een kopie of een back-up te houden,
verplaatst u die naar een ander album.

Eén naam is één album in al uw verzamelingen. *rangée* maakt geen album met de
naam van een ander, ook niet als de verzameling daarvan niet verbonden is: het
zegt welke verzameling het heeft. Hebben twee verzamelingen die elkaar nooit
hebben ontmoet elk een album met dezelfde naam en andere foto’s, dan vraagt een
bericht u er een te hernoemen.

## Eerste stappen

De eerste keer dat het opent, toont *rangée* **Eerste stappen**: negen stappen
die u op weg helpen. U kunt elke stap overslaan, op elk moment weggaan en ze
opnieuw openen via het menu rechtsboven of via de startpagina.

De stappen, op volgorde:

1. **Welkom**: wat *rangée* doet.
2. **Ollama**: alleen nodig om titels, bijschriften, trefwoorden, berichten en
   scripts voor u te laten schrijven. De stap zegt of het er is, en kan het
   installeren. Zie [Ollama installeren](ai.md#ollama-installeren).
3. **Een model**: acht om uit te kiezen, met hun grootte en waar elk goed in is.
   Eén is genoeg.
4. **De gedetailleerde kaart**: een eenvoudige kaart is er al. De gedetailleerde
   heeft alleen zin als uw foto’s hun positie bevatten. Zie [Plaatsen en de
   landkaart](#plaatsen-en-de-landkaart).
5. **Muziek** voor de diavoorstellingen.
6. **Uw verzameling**: begin er een, en importeer dan uw eerste foto’s.
7. **Wat *rangée* daarna vanzelf doet**: kwaliteit, gelijkende foto’s,
   gezichten.
8. **Kopieën en back-up**, zodat er nooit een foto verloren gaat.
9. **Delen**, als u dat wilt.

Er wordt niets gedownload voordat u op een knop drukt. Een download gaat door
terwijl u de volgende stappen leest: hij staat in het paneel Taken, waar u hem
kunt stoppen. Alleen de installatie van Ollama kan niet worden gestopt.

## Een typische werkwijze

![Een typische werkwijze](workflow.svg)

1. Sluit de geheugenkaart aan, en de schijf van de importverzameling.
2. Vink op de pagina Importeren de dagen aan die u wilt importeren en geef
   een albumnaam aan de dagen die bij elkaar horen.
3. Druk op Importeren. Elk bestand wordt gekopieerd en geverifieerd;
   daarna wordt, als u dat hebt gevraagd, van de kaart verwijderd wat is
   geverifieerd.
4. *rangée* berekent de kwaliteit van de foto’s, groepeert de foto’s die op
   elkaar lijken, zoekt gezichten en kan bijschriften schrijven, zoals
   aangevinkt op de pagina Importeren.
5. Open het album. Gelijkende foto’s staan samen in een kader: klik op het
   label ervan om ze te selecteren, vergelijk ze naast elkaar, en markeer de
   slechte voor de prullenbak.
6. Geef sterren, kleurlabels, een titel, een bijschrift en trefwoorden.
   Geef de personen een naam.
7. Ontwikkel de raw-bestanden in darktable of een ander programma; *rangée*
   toont de bewerkte kopie.
8. Deel de gekozen foto’s op uw Immich-server, op Pixelfed, of als webpagina.
9. Verifieer de verzamelingen af en toe: elk bestand wordt opnieuw gelezen en
   met zijn controlesom vergeleken.

## Uw fotoverzamelingen

De startpagina toont de fotoverzamelingen die *rangée* kent, de aangesloten
bronnen, en de plaats om te delen zodra er een is ingesteld.

- **Een verzameling openen…** vraagt om een map. Is het een fotoverzameling van
  *rangée*, dan wordt ze geopend. Anders vraagt *rangée* of uw nieuwe foto’s
  daar moeten komen: het maakt er dan een verborgen map `.rangee` in aan,
  wijzigt verder niets van wat er al staat, en die verzameling wordt de
  importverzameling.
- De kaart van een verzameling zegt eerst wat ze is: **Deze computer**,
  **Externe schijf** of **NAS**; daarna haar toestand: importverzameling, open
  verzameling, gesynchroniseerde kopie, verbonden maar niet open, niet
  aangesloten, niet verbonden; en of ze vergrendeld is. Dat zegt ze ook als de
  verzameling er niet is, met wat u moet doen om haar foto’s te zien.
  **Verbonden, geen foto’s van *rangée*** betekent dat de schijf er is, maar
  geen verzameling bevat.
- De schakelaar op de kaart van een verzameling opent haar, naast de
  verzamelingen die al open zijn: u ziet dan de albums, datums, plaatsen en
  personen van allemaal samen. Uitzetten sluit de verzameling. Dat verandert er
  niets in en werpt haar schijf niet uit.
- **Hierheen importeren**, op de kaart van een open verzameling, stuurt uw
  nieuwe foto’s voortaan daarheen. Als u de importverzameling sluit of haar
  schijf loskoppelt, neemt geen andere haar plaats in: *rangée* kiest nooit
  voor u.
- De kaart van een verzameling toont de grootte en de vrije ruimte van haar
  schijf, haar nieuwste foto’s en haar gezondheid. Onderaan doen **Openen**,
  **Importeren** of **Hierheen importeren** de gewone dingen. **Meer** bevat de
  rest: de gezondheidsrapporten, **Deze verzameling sluiten**, of de
  verzameling uit de lijst verwijderen (er wordt niets in de verzameling
  verwijderd). De foto’s blijven op de kaart staan, in grijs, zolang de
  verzameling niet verbonden is.
- Een netwerkmap moet eerst in het bestandsbeheer worden verbonden; *rangée*
  kan die daarna met één klik opnieuw verbinden. Een netwerkmap is trager,
  en de databases erin kunnen beschadigd raken als de verbinding wegvalt
  terwijl *rangée* schrijft.
- Zolang *rangée* in een verzameling werkt, laat het daar een markering achter
  met de naam van de computer. Een verzameling die door een andere computer is
  gemarkeerd, wordt niet vanzelf geopend: *rangée* zegt welke computer en sinds
  wanneer, en vraagt het voordat de verzameling toch wordt gebruikt. Zo kunnen
  twee computers niet tegelijk in dezelfde netwerkmap werken.

### Wat elke verzameling kan

- **Importverzameling**: u bekijkt, wijzigt en deelt haar albums en maakt er
  een back-up van, en uw nieuwe foto’s gaan erheen.
- **Open verzameling**: hetzelfde, zonder de nieuwe foto’s.
- **Gesynchroniseerde kopie**: **Synchronisatie** vult haar. U kunt haar
  openen in plaats van haar origineel.
- **Een verzameling die niet verbonden is**: haar albums blijven in de lijst,
  in grijs. Een zoekopdracht zegt in welke verzameling ze staan.
- **Een verzameling die u hebt vergrendeld**: u bekijkt en deelt haar albums en
  maakt er een back-up van, maar er verandert niets in. Zie [Een verzameling
  vergrendelen](#een-verzameling-vergrendelen).

Een online back-up is geen verzameling: hij wordt nooit geopend. U kunt er
alleen [door bladeren](#door-de-back-up-bladeren) en hem
[terugzetten](#de-fotos-terugzetten), helemaal of voor een deel.

De herinneringen en uw AI-assistent kijken alleen naar de importverzameling.

Elke verzameling draagt ook de lijst van de albums in uw andere verzamelingen,
met van elk vier kleine afbeeldingen, maar nooit uw sleutels of wachtwoorden.
Open op een nieuwe computer de verzameling die u het laatst gebruikte: *rangée*
kent ze dan allemaal.

### Een nieuwe verzameling beginnen

Is uw schijf bijna vol, druk dan op de startpagina op **Een nieuwe verzameling
beginnen…** en kies een lege map op de nieuwe schijf. Uw nieuwe foto’s gaan
voortaan daarheen. De oude verzameling blijft open en er wordt niets
gekopieerd: haar albums blijven waar ze zijn.

De map moet leeg zijn. Het mag een hele harde schijf zijn: wat het systeem daar
zelf neerzet, zoals de prullenbak of `lost+found`, telt niet.

Een album staat in één verzameling. Wilt u een oud album voortzetten, geef het
nieuwe dan een andere naam, zoals “Familie 2027” na “Familie 2026”.

### Foto’s naar een andere verzameling verplaatsen

Zijn beide verzamelingen open, selecteer dan de foto’s, druk op **Verplaatsen**
en kies een album van de andere verzameling. De foto’s worden daar gekopieerd
en gecontroleerd. De eerste gaan daarna naar de prullenbak van het album dat ze
verlaten.

### Een verzameling vergrendelen

U kunt een verzameling vergrendelen om haar te beschermen: ze wordt dan alleen
bekeken, en geen vergissing kan haar wijzigen. *rangée* vergrendelt er nooit een
uit zichzelf. Vergrendel een oude verzameling die vol is, of een verzameling die
u uitleent: zet een vinkje bij **Deze verzameling vergrendelen** in het menu
**Meer** van haar kaart, op de startpagina; haal het weg om haar te
ontgrendelen. Zolang staat op de kaart **Door u vergrendeld**.

- Niets kan worden toegevoegd, verplaatst, hernoemd, gemarkeerd, in de
  prullenbak gelegd of verwijderd. Hartjes, bijschriften, trefwoorden, personen
  en plaatsen blijven zoals ze zijn. *rangée* zegt dat de verzameling
  vergrendeld is wanneer u het probeert.
- U kunt nog steeds foto’s bekijken, zoeken, de bestanden controleren, een
  back-up maken en delen. Van een gedeelde foto wordt alleen de link in de
  verzameling geschreven.
- Synchroniseren wordt geweigerd als een van de twee verzamelingen vergrendeld
  is.
- Foto’s die nog geanalyseerd moeten worden, wachten tot de verzameling
  ontgrendeld is.
- De vergrendeling staat in de verzameling: ze geldt op elke computer. Andere
  programma’s en de bestandsbeheerder houdt ze niet tegen.

### De cijfers op de startpagina

De tegels boven aan de startpagina vertellen hoe uw foto’s ervoor staan.
Druk op een tegel om meer te zien.

- **3 kopieën, 2 soorten schijven, 1 op een andere plaats** zijn de drie delen
  van de 3-2-1-regel. Groen: al uw foto’s volgen die. Rood: geen enkele volgt
  die. Geel: sommige volgen die, en *rangée* vertelt hoeveel albums die
  helemaal volgen, zoals **1 van 3 albums**; of hoeveel foto’s die niet volgen,
  als ze in geen album zitten of niet in de open verzamelingen staan. Twee
  mappen op dezelfde schijf tellen als één kopie, en een plaats om te delen is
  er geen.
- De versleutelde online back-up telt als een kopie op een andere plaats, op
  een eigen soort schijf. Foto’s die nog niet zijn verstuurd, maken de regel
  geel.
- *rangée* kan niet weten waar een schijf wordt bewaard. Vink **Op een andere
  plaats bewaard** aan in het menu **Meer** van de kaart om dat aan te
  geven.
- **Foto’s** telt de foto’s in de open verzamelingen; daarna de foto’s die nu
  bereikbaar zijn, in alle verbonden verzamelingen; daarna alle foto’s die
  *rangée* kent, ook in verzamelingen die er nu niet zijn. Elke foto telt één
  keer, hoeveel kopieën er ook zijn.
- **Vrij** is de ruimte die op al uw schijven overblijft, met wat uw foto’s
  en wat andere bestanden innemen.
- **online opslag** is wat uw opslag bij OVH echt kost, deze maand tot nu
  toe en de maand ervoor. De tegel staat er pas als *rangée* het heeft kunnen
  lezen: zie [Wat het echt kost](#wat-het-echt-kost).
- Albums, camera’s, objectieven, landen, gezichten en trefwoorden zijn die van
  de open verzamelingen.
- Een druk op de 3-2-1-tegel vertelt hoeveel foto’s een kopie missen, een
  druk op **Vrij** geeft de ruimte in detail. **Foto’s** opent de Tijdlijn,
  gezichten openen de pagina met personen, en de andere tonen hun deel van
  het linkerpaneel.
- Een kaart **Prullenbak** naast de eerste verzameling toont vier van de foto’s
  van de open verzamelingen die voor de prullenbak gemarkeerd zijn of in de
  prullenbak van hun album liggen. Ze zegt hoeveel het er zijn, hoeveel albums
  foto’s in de prullenbak hebben en hoeveel ruimte ze innemen, of dat de
  prullenbak leeg is. De knop is de volgende stap: **Alles naar de
  prullenbak**, dan **Prullenbak legen…**, dat eerst een vraag stelt. **Alle
  markeringen opheffen** en **Alles terugzetten** staan onder **Meer**. Een
  klik op de kaart toont alle foto’s in de prullenbak.
- Een klik op een open verzameling opent het album dat u er het laatst bekeek.
- Een kaart **Gedeelde albums** staat voor elk account waarmee u albums als
  webpagina deelt. Ze toont vier van de foto’s en zegt hoeveel albums en
  foto’s er staan. Een klik erop toont de lijst.
- Een plaats die niets bevat, zegt dat. Een vraagteken betekent dat *rangée*
  de foto’s ervan niet kent, en de kaart zegt waarom.

Voor verzamelingen die niet verbonden zijn, gelden de cijfers van de laatste
keer dat ze dat waren. *rangée* bewaart ze op uw computer, en verwijdert ze
wanneer u de verzameling uit de lijst haalt.

## Kopieën van een verzameling

Een kopie is een tweede verzameling, of een map op een NAS, die dezelfde albums
bevat als een van uw verzamelingen, haar origineel: dezelfde mappen, leesbaar
zonder *rangée* zoals de eerste. Niets gaat vanzelf van de ene naar de andere:
u vraagt om elke synchronisatie.

- **Gesynchroniseerde kopie maken…**, op de startpagina, vraagt om een lege
  map. Zijn er meer verzamelingen open, dan is de eerste vraag welke u wilt
  kopiëren: een kopie is die van één verzameling. **Alles kopiëren** kopieert
  meteen alle albums, en bij elke synchronisatie de albums die u later maakt.
  **De albums kiezen** kopieert nog niets: u zegt eerst welke.
- Op de kaart van een kopie staat **Gesynchroniseerde kopie**. Ze zegt wat een
  synchronisatie zou doen: bestanden over te brengen, bestanden naar de
  prullenbak te verplaatsen, dingen over foto’s gezegd om over te nemen; of
  dat ze gelijk is aan haar origineel.
- **Synchronisatie**, op die kaart, start een synchronisatie. Ze loopt als een
  taak, toont haar voortgang en kan worden gestopt; de rest gebeurt de volgende
  keer. **Nu alles back-uppen**, onder **Meer** op de kaart van de eerste
  verzameling, synchroniseert een voor een alle kopieën die verbonden zijn, en
  verstuurt daarna de online back-ups.
- **Controleren**, onder **Meer** op die kaart, leest elke foto van de kopie
  opnieuw en vergelijkt haar met haar controlesom. Beschadigde en
  ontbrekende bestanden staan in het Logboek. Dat kan uren duren en kan
  worden gestopt; de volgende controle begint dan weer van voren af aan.
- Zet de schakelaar op de kaart van een kopie aan om haar te openen in plaats
  van haar origineel, of kies **Deze kopie openen** onder **Meer**. Zijn de
  twee gelijk, dan gebeurt het meteen. Anders vraagt *rangée* het u en zegt het
  wat elk mist: **Synchroniseren, dan wisselen**, **Nu wisselen** of
  **Annuleren**. Een synchronisatie die gestopt wordt of mislukt, laat de open
  verzameling zoals ze is.
- Is de verzameling die u verlaat er niet, dan kunnen de twee niet worden
  vergeleken: de wissel gebeurt, en de kaart zegt het. De kaart van een kopie
  zegt wanneer ze voor het laatst is gesynchroniseerd.
- Een kopie die maar enkele albums bevat, kan ook worden geopend: haar kaart
  zegt hoeveel ze er bevat. Wat u daar importeert, gaat bij de volgende
  synchronisatie naar een verzameling die alle albums bewaart.

Wat een synchronisatie doet:

- Ze brengt naar elke kopie de bestanden die de andere meer heeft. Elk
  bestand wordt teruggelezen en met zijn controlesom vergeleken.
- Een foto die op de ene kopie is weggegooid, gaat naar de prullenbak van
  de andere, waar ze kan worden teruggehaald.
- Wat over een foto is gezegd gaat naar de andere kopie: sterren, label,
  teksten en trefwoorden; haar markering; haar positie; de namen van
  gezichten. Als beide kopieën hetzelfde soort ding hebben gewijzigd, blijft
  het latere; twee verschillende soorten blijven allebei.
- Wat is berekend (kwaliteit, gezichten, bijschriften) en waar foto’s zijn
  gedeeld, wordt ook overgenomen.
- Een kopie die is gemarkeerd als in gebruik door een andere computer wordt
  niet gesynchroniseerd.

### De albums van een kopie kiezen

Een kopie kan ook maar enkele albums bevatten, voor een kleinere schijf of
een NAS. **Een album wordt helemaal of helemaal niet gekopieerd**, nooit
slechts enkele van zijn foto’s.

Geen enkele verzameling staat boven de andere: elke verzameling bevat alle
albums, of maar enkele. In de instellingen, onder Algemeen, heeft **Elke
synchronisatie brengt de ontbrekende albums ook naar** een schakelaar voor elke
open verzameling. Zet hem aan voor de verzameling die alles moet bevatten, zoals
die op uw grote schijf: elke synchronisatie kopieert de albums erin die alleen
in haar kopieën staan. In het begin staat hij aan. Zet u hem uit, dan houdt de
verzameling de albums die erin staan, en krijgt ze alleen de albums die u kiest.

Elk album heeft een status voor elke kopie, net als voor elke online
back-up:

- **Standaard**: het doet wat de kopie zegt. **Standaard alle albums
  kopiëren**, in de instellingen van de kopie, is ja of nee, en geldt ook
  voor de albums die u later maakt.
- **Kopiëren**: het gaat erheen, wat de standaard ook is.
- **Niet kopiëren**: het wordt daar niet bewaard, wat de standaard ook is.

De status kiest u op dezelfde plaatsen als die van de online back-up: op de
pagina van de albums; in het menu van het album, onder **Lokale kopieën**; in
het rechterpaneel, als het album open is en er geen foto is geselecteerd; en op
de pagina Importeren, voor een nieuw album. Dat kan vanuit elk van uw
verzamelingen. Vóór de volgende synchronisatie wordt er niets gekopieerd of
verwijderd.

**“Niet kopiëren” verwijdert het album van de kopie.** De online back-up is
anders: daar blijft een album waarvan u geen back-up meer maakt online
staan.

- U krijgt eerst een vraag. Bij de volgende synchronisatie wordt het album
  gesynchroniseerd, daarna wordt elke foto in de originele verzameling opnieuw
  gelezen en vergeleken. Een foto die daar ontbreekt of beschadigd is, blijft
  op de kopie, en *rangée* zegt u welke.
- Een album blijft heel op de kopie, en *rangée* zegt u waarom, als de
  prullenbak ervan daar nog foto’s bevat, of als het bestanden bevat die de
  originele verzameling niet heeft, zoals die van darktable.
- Zet u **Standaard alle albums kopiëren** uit, dan vraagt *rangée* of de
  albums die al op de kopie staan, worden behouden of verwijderd.
- Een album dat op de kopie is gemaakt, gaat naar de originele verzameling als
  die alle albums bewaart, en blijft op de kopie.
- Een album dat uit beide verzamelingen weg moet, blijft in een ervan.

**Instellingen**, onder **Meer** op de kaart van een kopie, opent een venster
met haar map, haar ruimte, wat de volgende synchronisatie doet, en of alle
albums er standaard heen gaan. Een synchronisatie begint niet als er te
weinig ruimte is. **Uit deze lijst verwijderen**, ook onder **Meer**, haalt
een kopie van de startpagina, en wat ze bevat blijft op haar schijf. Is een
kopie niet verbonden, dan tonen de albums wat er het laatst op is gezien, met
de datum, en kan er niets voor worden gekozen.

Nog niet overgenomen: de inhoud van de prullenbak, de bestanden die andere
software naast de foto’s schrijft, en bewerkte kopieën.

## De foto’s van een reis naar huis brengen

Op reis kunt u in een verzameling op de laptop werken en de foto’s daarna naar
de verzameling brengen die u thuis gebruikt. De twee staan los van elkaar en
zijn geen kopieën van elkaar.

1. Verbind de verzameling thuis. Is ze niet de importverzameling, druk dan op
   **Hierheen importeren** op haar kaart.
2. Open op de kaart van de verzameling van de laptop **Meer** en daarna **De
   foto’s ervan naar de importverzameling brengen…**.
3. Vink de albums aan die u wilt overbrengen. Elk album zegt hoeveel van
   zijn foto’s nieuw zijn.
4. Volg het in **Taken**. Het kan worden gestopt; doe hetzelfde opnieuw om de
   rest over te brengen.
5. Kies aan het einde of de foto’s op de laptop blijven of naar de
   prullenbak daar gaan.

Wat wordt overgebracht, en hoe:

- Een foto wordt herkend aan haar inhoud. Een foto die de verzameling thuis al
  heeft, ook in een ander album of onder een andere naam, wordt niet opnieuw
  gekopieerd. Een foto in de prullenbak daarvan wordt overgeslagen.
- Elk bestand wordt teruggelezen en vergeleken. Een bestand dat op de laptop
  beschadigd is, wordt niet gekopieerd, en het **Logboek** noemt het.
- Hebben beide verzamelingen een album met dezelfde naam en andere foto’s, dan
  vraagt een venster: dat van de laptop **Hernoemen**, of de twee
  **Samenvoegen**. Samenvoegen kopieert de foto’s van de laptop naar het album
  thuis. Daarna kiest u wat er op de laptop gebeurt: niets wijzigen, de foto’s
  naar de prullenbak daarvan verplaatsen, of de ontbrekende ernaartoe kopiëren.
- Een andere foto met dezelfde naam krijgt een nummer, samen met haar
  raw-bestand.
- Wat over een foto is gezegd en wat is berekend, komt mee. Zeggen beide
  verzamelingen hetzelfde soort ding, dan blijft het latere.
- De bewerkingen van darktable en de geëxporteerde kopieën komen mee.
  Verschillen ze, dan blijven die van de verzameling thuis zoals ze zijn.
- Op de laptop verandert niets tijdens het kopiëren. Alleen foto’s die met
  alles wat erbij hoort in de verzameling thuis staan, kunnen naar de
  prullenbak van de laptop, waaruit ze kunnen worden teruggezet.

### De laptop leegmaken voor de volgende reis

Staan de foto’s in de verzameling thuis en in de prullenbak van de laptop, dan
kan de laptop in één keer worden leeggemaakt. De verzameling thuis moet
verbonden zijn en de importverzameling zijn: daar worden de foto’s eerst
gecontroleerd.

- Open op de kaart van de verzameling van de laptop **Meer** en daarna **Deze
  verzameling leegmaken voor de volgende reis…**. Een venster zegt hoeveel
  foto’s weg zouden gaan en hoeveel ruimte dat vrijmaakt, en vraagt het eerst.
- Alleen foto’s in de prullenbak worden verwijderd, en pas nadat elk bestand
  van hun kopie in de verzameling thuis is gelezen en gelijk is bevonden. Een
  foto waarvan de kopie ontbreekt of beschadigd is, blijft, net als een foto
  die daarna op de laptop is gewijzigd. Het **Logboek** noemt ze.
- Foto’s die u op reis hebt weggegooid, zijn nooit naar de verzameling thuis
  gegaan. Een vakje, eerst niet aangevinkt, verwijdert ze ook.
- Een album zonder foto’s gaat naar de prullenbak van de verzameling.
- De laptop onthoudt de foto’s die zo zijn verwijderd. Staan ze bij de
  volgende reis nog op de kaart, dan toont de pagina Importeren ze als al
  geïmporteerd.

De kaart van de verzameling van de laptop zegt hoeveel van haar foto’s niet in
de importverzameling staan.

## Accounts

Een account is een plaats online die *rangée* kan bereiken. U voegt uw
accounts toe in de instellingen, onder **Accounts**. De lijst is eerst leeg:
*rangée* heeft er geen nodig om uw foto’s te importeren, te sorteren en te
beschrijven.

Van welke albums een back-up wordt gemaakt, kiest u bij elk album. Wat er met
de foto’s meegaat die u deelt, stelt u in onder **Delen**.

- **Uw S3**: uw eigen opslag, die u huurt bij OVH of elders, of zelf beheert.
  Voor de back-up, en voor albums die u als webpagina deelt.
- **SFTP**: bestanden op een server, onderweg versleuteld, via SSH. Ook voor
  allebei.
- **FTPS**: bestanden op een server, via FTP met versleuteling. Ook voor
  allebei.
- **FTP**: bestanden op een server, zonder versleuteling. Ook voor allebei.
- **Immich**: uw eigen fotoserver. Om te delen.
- **Pixelfed**: een sociaal netwerk voor foto’s. Om te delen.
- **Wikimedia Commons**: vrije foto’s, voor Wikipedia. Om te delen, nog niet
  af.
- **OVH API**: de sleutel die leest wat uw opslag bij OVH echt kost. Niet
  voor de back-up en niet om te delen. Zie [Wat het echt
  kost](#wat-het-echt-kost).

U kunt van elk soort meerdere accounts hebben, en één account kan zowel voor
de back-up als voor de gedeelde albums dienen.

### Een account toevoegen

Druk op **Account toevoegen**, kies het soort en vul in wat het nodig heeft.
*rangée* probeert het account voordat het wordt toegevoegd, en zegt waarom als
het niet werkt. U kunt verbeteren wat u typte, of op **Toch bewaren**
drukken om het later te verbeteren. Elk soort account kunt u zelf een naam
geven.
**Testen** probeert het account op elk moment, zoals het getypt is, en slaat
niets op. Bij een server met een webadres verstuurt het ook een heel kleine
pagina, bekijkt die zoals iedereen dat zou doen, en haalt ze weer weg.

- **Uw S3**: het endpoint, dat is het adres dat het bedrijf voor de opslag
  geeft; de naam van de container, die anderen een bucket noemen; en de twee
  sleutels. Voor OVH zegt het venster stap voor stap wat u daar moet doen.
- **SFTP**: de server, de gebruiker, en een wachtwoord of een SSH-sleutel.
  Kies voor een sleutel het bestand van de privésleutel, waarvan de naam
  niet op `.pub` eindigt. *rangée* onthoudt waar het bestand staat en kopieert
  het nooit. De server toont eerst zijn eigen sleutel, en er wordt geen
  wachtwoord verstuurd voordat u die aanvaardt.
- **FTPS** en **FTP**: de server, de gebruiker en het wachtwoord. Het
  bedrijf dat uw website host, geeft u deze drie gegevens, vaak onder
  “FTP-toegang”. **Met FTP kunnen anderen onderweg uw wachtwoord en uw
  bestanden lezen.** Kies liever SFTP of FTPS als de server een van beide
  aanbiedt.
- **De poort**, voor SFTP, FTPS en FTP: laat leeg voor de gebruikelijke, 22
  voor SFTP, 21 voor FTPS en FTP. Typ een andere als het bedrijf die geeft.
  Een server die FTPS alleen op poort 990 aanneemt, werkt niet met *rangée*.
- **Het webadres en de twee mappen**, voor SFTP, FTPS en FTP: een server
  heeft vaak één adres om bestanden te sturen en een ander om ze in een
  browser te zien. Typ ze allebei, elk met zijn map. De twee mappen zijn
  dezelfde plek: vaak is de map `www/photos` van `ftp.example.org` te zien op
  `https://www.example.org/photos`. Alleen albums die als webpagina worden
  gedeeld hebben ze nodig: een back-up kan zonder.
- **Immich**: zie [Instellen](#instellen).
- **Pixelfed**: zie [Uw account verbinden](#uw-account-verbinden).

Wachtwoorden en sleutels staan in de sleutelbos van de computer, nooit in de
verzameling.

### Een account wijzigen of verwijderen

De lijst zegt van elk account wat het gebruikt, met een link erheen.
**Bewerken** wijzigt het adres, de sleutels of het wachtwoord.
**Verwijderen** zegt u eerst waarvoor het account wordt gebruikt, en vraagt
het dan. Wat er online staat, blijft daar.

### Uw accounts meenemen naar een andere computer

Ze met de hand toevoegen op een nieuwe laptop duurt lang. In **Instellingen**,
**Accounts**:

- **De accounts exporteren…** maakt één bestand met alle accounts: de sleutels,
  de wachtwoorden, en uw back-ups met hun wachtwoordzinnen. U kiest een
  hoofdwachtwoord, dat het bestand versleutelt.
- **Accounts importeren…** vraagt op de andere computer om dat bestand en het
  wachtwoord ervan. De accounts die daar nog niet zijn, worden toegevoegd.
- **Is een account er aan beide kanten, maar verschillend**, dan zegt *rangée*
  wat er verschilt en vraagt welk u houdt: dat op uw computer of dat in het
  bestand.

Vergeet u het hoofdwachtwoord, dan kan niemand het bestand openen. Wie beide
heeft, kan uw accounts gebruiken: bewaar ze apart, en verwijder het bestand
zodra het is geïmporteerd. De bestanden van uw SSH-sleutels zitten er niet in:
kopieer ze zelf. Wikimedia Commons kan u vragen opnieuw te verbinden.

## Online een back-up maken

*rangée* kan een kopie van de albums die u kiest, en van wat u over de foto’s
ervan zegt, naar uw eigen S3-opslag sturen, of naar uw server via SFTP, FTPS of
FTP. Alles wordt op uw computer versleuteld voordat het vertrekt. Het bedrijf
dat het bewaart, ziet uw foto’s niet en hun namen ook niet; het ziet hoeveel
bestanden er zijn, hoe groot ze zijn en wanneer ze aankomen.

Back-uppen en terugzetten zijn allebei bij OVH geprobeerd, op de S3-opslag van
de auteur, met één album van 20 foto’s, maar nog niet met een grote verzameling.
De back-up via SFTP, FTPS en FTP is nog niet met een echt hostingbedrijf
geprobeerd. Reken er tot dan niet op als uw enige kopie.

### De back-up instellen

[Voeg het account toe](#een-account-toevoegen) in de instellingen, onder
Accounts, als het er nog niet staat. Druk er daarna naast op **Bewerken**, en
op **Back-uppen naar dit account…**. Een venster vraagt:

1. Voor een server, de map waarin de back-up komt. Het best is dat een map
   die geen website toont. *rangée* maakt hem als hij er niet is.
2. De wachtwoordzin, van 12 tekens of meer, twee keer getypt. Of druk op
   **Genereren**: *rangée* trekt willekeurig zes Engelse woorden en toont ze.
   Staat er in het account al een back-up van deze foto’s, typ dan de
   wachtwoordzin daarvan.

Druk op **Deze back-up toevoegen**. Het venster van het account gaat weer
open, met de back-up: kies van daaruit [welke albums](#de-albums-kiezen)
erheen gaan. Er wordt nog geen foto verstuurd: druk daarvoor op **Nu een
back-up maken**.

Eén container, of één map van een server, bevat de back-up van al uw
verzamelingen, met één wachtwoordzin. Wat twee verzamelingen allebei bevatten,
wordt maar één keer verstuurd.

Schrijf de wachtwoordzin op papier en bewaar hem niet bij de computer.
Niemand kan de back-up zonder die zin openen, ook u niet, en niets kan hem
vervangen.

**Kopiëren** en **Opslaan als tekst…** brengen de wachtwoordzin ergens anders
heen: naar een wachtwoordbeheerder, naar de printer, naar een USB-stick. Ze
staan erbij in dit venster en in dat van het account, zolang de sleutelbos
hem bewaart. Iedereen kan het tekstbestand lezen: laat het niet op de
computer staan.

De wachtwoordzin staat in de sleutelbos van de computer, nooit in de
verzameling. **Vergeten** haalt hem eruit. De back-up blijft online, maar
*rangée* kan hem pas weer gebruiken als u de wachtwoordzin opnieuw typt.

Een server controleert niet wat hij ontvangt. Daarom leest *rangée* elk bestand
terug nadat het via SFTP, FTPS of FTP is verstuurd: dat is trager dan uw
S3-opslag.

### Meerdere back-ups

Elke online back-up heeft een kaart op de startpagina, naast die van uw
kopieën: ze zegt wat voor opslag het is, hoeveel albums erin staan en hoe het
ermee staat.

**Nu alles back-uppen**, onder **Meer** op de kaart van de eerste verzameling,
start ze allemaal: eerst de kopieën die verbonden zijn, dan de online back-ups,
de ene na de andere. Een goedkope opslag kan alles bevatten, en een snellere
maar enkele albums: elke opslag heeft een eigen wachtwoordzin en eigen albums.

**Instellingen**, onder **Meer** op de kaart, opent het venster van het account,
waar u alles kunt wijzigen: de wachtwoordzin, of alle albums er standaard heen
gaan en, bij uw S3, het soort opslag en de prijs ervan. **Verwijderen**,
onderaan dat venster, stopt deze back-up en vergeet de wachtwoordzin. Wat erin
staat, blijft online, en het account blijft onder Accounts staan. In de
3-2-1-regel tellen de foto’s mee die naar elke online back-up zijn verstuurd.

### De albums kiezen

**Van een album wordt een volledige back-up gemaakt of geen.** Alle foto’s
en video’s gaan mee, met wat u erover zegt. Een back-up van maar een deel
van de foto’s van een album is niet mogelijk: verplaats foto’s die u
erbuiten wilt laten naar een ander album.

Elk album heeft een status voor elke opslag. Een opslag die door een andere
container wordt gevuld, wordt niet bij de albums getoond: er staat in wat de
andere erheen stuurt.

- **Standaard**: het doet wat de opslag zegt. **Standaard van alle albums een
  back-up maken**, in het venster van het account, is ja of nee, en geldt ook
  voor de albums die u later maakt. In het begin is het nee.
- **Wel back-uppen**: het gaat daarheen, wat de standaard ook is.
- **Niet back-uppen**: het gaat daar niet heen, wat de standaard ook is.

De status stelt u op drie plaatsen in: op de pagina van de albums, die een
klik op **Albums** in het linkerpaneel opent en die van elk album zegt hoe
het met de back-up staat; in het menu van het album, onder **Online
back-up**; en in het rechterpaneel, wanneer het album open is en er geen
foto is geselecteerd.

Worden foto’s in een nieuw album geïmporteerd, dan vraagt de pagina
Importeren hetzelfde onder de naam van het album, voor elke kopie en elke
opslag.

**Nu een back-up van dit album maken**, in hetzelfde menu, verstuurt dit
album zonder de andere. Hoorde het daar niet in de back-up, dan wordt de
status **Wel back-uppen**.

Een album dat niet meer in de back-up hoort, wordt niet meer verstuurd. Wat
ervan is verstuurd, blijft online en wordt met de rest teruggezet. Stopt een
back-up midden in een album, dan verstuurt de volgende wat er nog van
ontbreekt.

### Het soort opslag

De pagina van een back-up op uw S3 biedt er drie aan, voor de foto’s die vanaf
dan worden verstuurd. **Standard** heeft geen voorwaarden. **Infrequent Access**
en **Active Archive** zijn bedoeld voor wat zelden wordt gelezen: OVH rekent
kosten voor het terughalen van foto’s, en minstens 30 of 90 dagen. Niet elke
regio heeft ze. Vergelijk eerst de prijzen. Het traagste soort, Cold Archive,
wordt niet aangeboden: die foto’s moet u opvragen, en er dan op wachten.

### De foto’s versturen

Druk op **Nu een back-up maken**, op de startpagina of in de instellingen.
Alleen wat de back-up nog niet bevat, wordt verstuurd. De Taken tonen
hoeveel bestanden en hoeveel gegevens zijn verstuurd, en de resterende tijd.
U kunt altijd stoppen: de volgende back-up gaat daar verder. Een bestand dat
niet kon worden verstuurd, staat in het Logboek en wordt de volgende keer
verstuurd.

De startpagina heeft voor elke opslag een kaart **Online back-up**. Die
vertelt hoeveel foto’s nog te versturen zijn, wanneer de laatste back-up is
gemaakt en wat de opslag per maand kost. *rangée* maakt nooit vanzelf een
back-up: druk op de knop na elke import. De kaart toont vier van de foto’s
die de opslag bevat, uit de kleine afbeeldingen die op uw computer worden
bewaard.

Een back-up verstuurt de albums van alle open verzamelingen, de ene verzameling
na de andere. Een verzameling die niet verbonden is, wordt aan het eind
genoemd: haar albums blijven online zoals ze het laatst zijn verstuurd. Zijn er
meer verzamelingen open, dan is de datum op de kaart die van de verzameling
waarvan de back-up het oudst is.

Hebt u een album op een kopie van een verzameling gewijzigd en er van daaruit
een back-up van gemaakt, dan vraagt *rangée* u de twee eerst te synchroniseren.
Anders zouden de oudere titels en hartjes van deze verzameling online de
nieuwere vervangen.

Een pictogram toont hoe elke back-up ervoor staat: back-up gemaakt, wacht op
de volgende back-up, wordt verzonden, onderbroken, mislukt, geen back-up, of
geen back-up meer maar nog wel online. De aanwijzer erop zegt welke.

### Door de back-up bladeren

Om een foto terug te vinden hoeft u geen album terug te zetten. Druk in het
menu **Meer** van de kaart van de back-up op **Bladeren…**. Een venster toont
de albums die online staan, met hun kleine afbeeldingen en hun teksten.

- **Welke back-up** gaat terug naar een eerdere dag, om een foto of een album
  te vinden dat sindsdien is verwijderd.
- Een dubbelklik opent een foto op volledige grootte. Links en Rechts gaan
  naar de vorige en de volgende, Escape gaat terug naar de lijst.
- Vink foto’s aan en druk op **Terughalen** om ze terug te krijgen. Ze worden
  naar hun album gekopieerd, in de verzameling waar ze vandaan komen als die
  open is, en anders in de importverzameling. Hun raw-bestanden, uw teksten en
  uw hartjes komen mee, en elk bestand wordt gecontroleerd. Een verdwenen album
  wordt opnieuw gemaakt.

Een foto die nog in de verzameling staat, wordt niet twee keer gekopieerd, en
een foto in de prullenbak van haar album komt daaruit terug. Heeft een andere
foto van het album dezelfde naam, dan wordt er niets vervangen, en het
**Logboek** zegt dat. Een bestand dat in de verzameling staat maar beschadigd
is, wordt niet hersteld: zet daarvoor het album terug in een lege map.

De kleine afbeeldingen en de teksten blijven op uw computer, zodat een album
de volgende keer meteen opent, ook zonder netwerk. **Kleine afbeeldingen
verwijderen** wist ze. Foto’s die u op volledige grootte bekeek, worden
verwijderd als het venster sluit. De back-up zelf verandert nooit.

Bij OVH kost het met **Infrequent Access** en **Active Archive** geld om een
foto te openen of terug te halen. De albums en de kleine afbeeldingen
bekijken kost niets. Dit venster is alleen met een testopslag geprobeerd, nog
niet bij OVH.

### De foto’s terugzetten

Druk op **Terugzetten…** op de kaart van de back-up, op de startpagina. Een
venster vraagt:

- **Welke verzameling**, als de opslag de back-up van meer verzamelingen bevat:
  terugzetten brengt de albums van één ervan terug. Voor een andere zet u
  opnieuw terug, in een andere map.
- **Welke back-up**: de laatste, of een eerdere op datum.
- **Welke albums**: allemaal, of de albums die u aanvinkt. Bij elk staan het
  aantal foto’s en de grootte.
- **Waarheen**: naar een lege map, of een lege schijf.

Het venster vertelt hoeveel er terug te zetten is en hoeveel ruimte er vrij is.
Er begint niets als het niet past. De foto’s worden één voor één gedownload,
ontsleuteld en met hun controlesom vergeleken. Er verandert niets in uw
verzamelingen of online.

De Taken tonen de voortgang, en u kunt stoppen. Zet dezelfde albums opnieuw
terug naar dezelfde map om verder te gaan: wat er al staat, wordt niet twee
keer gedownload. Aan het eind vertelt *rangée* hoeveel foto’s terug zijn, en
noemt het elk bestand dat niet terugkwam, met de reden.

De map is dan een verzameling van *rangée* zoals elke andere: druk op **Deze
verzameling openen** om haar albums te zien. Hebt u maar enkele albums
teruggezet, dan is het een kopie die alleen die bevat. Die kan net als elke
andere worden gesynchroniseerd, en er kan een online back-up van worden
gemaakt.

Het bedrijf kan geld vragen voor het terughalen van foto’s, vooral uit de
soorten opslag voor wat zelden wordt gelezen.

### Hoe uw S3-opslag werkt, en wat er wordt gefactureerd

![Hoe uw S3-opslag werkt, en wat er wordt gefactureerd](s3.svg)

S3 is een manier om bestanden op de computers van een bedrijf te bewaren en te
betalen voor wat u gebruikt. Amazon was de eerste; veel andere bedrijven
bieden nu opslag aan die op dezelfde manier werkt, waaronder OVH. Uw bestanden
staan in een **container**, ook wel “bucket” genoemd. U hoeft geen grootte te
kiezen: hij groeit mee met wat u erin zet. Twee sleutels openen hem, en zijn
endpoint zegt waar hij staat.

Er is niet één prijs. De factuur telt verschillende dingen op, en elk bedrijf
heeft zijn eigen prijzen:

- **Opslag**: wat u bewaart, zolang u het bewaart. De prijs is die van 1 GB
  voor een maand: 100 GB een halve maand bewaren kost evenveel als 50 GB een
  hele maand. Staat **Versioning** aan, dan tellen ook de oude versies mee die
  een container bewaart.
- **Uploaden**, ook “ingress” of inkomend verkeer genoemd: wat u verstuurt. De
  meeste bedrijven rekenen er niets voor.
- **Downloaden**, ook “egress” of uitgaand verkeer genoemd: alles wat de
  container verlaat naar het internet. Dat is wat u leest wanneer u door een
  back-up bladert of hem terugzet, en ook elke foto die iemand bekijkt in een
  album dat u als webpagina deelt. Sommige bedrijven rekenen per GB, en dat
  kan meer kosten dan die GB een maand bewaren. Het is de gebruikelijke
  verrassing op een factuur.
- **Verzoeken**: elk bestand dat wordt verstuurd, gelezen of opgesomd is een
  verzoek. Sommige bedrijven rekenen ervoor, per duizend.
- **Koude opslag**: de soorten die bedoeld zijn voor wat zelden wordt gelezen,
  kosten minder om te bewaren. Maar elke GB die u terugleest heeft een prijs,
  boven op het downloaden, en een bestand dat vroeg wordt verwijderd wordt
  berekend alsof het een aantal dagen was gebleven.

Bij OVH betaalt u met de soort **Standard** alleen de opslag: uploaden,
downloaden en verzoeken zijn gratis. **Infrequent Access** en **Active
Archive** voegen de prijs van het teruglezen toe, en minstens 30 of 90 dagen.
Dat stond in december 2026 op [de pagina van
OVH](https://www.ovhcloud.com/en-ie/public-cloud/object-storage/classes/).
Amazon bijvoorbeeld rekent ook voor [downloaden en
verzoeken](https://aws.amazon.com/s3/pricing/). Bekijk de prijzen van uw
bedrijf voordat u kiest.

Een voorbeeld, met verzonnen prijzen: bij € 0,01 voor 1 GB per maand kost een
back-up van 500 GB elke maand € 5. Kost downloaden € 0,05 voor 1 GB, dan kost
het € 25 om alles terug te zetten, één keer. Waar downloaden gratis is, kost
het niets extra.

### Wat het kost

*rangée* schat wat elke opslag per maand kost: voor elk album op de pagina van
de albums en in het rechterpaneel, en voor elke opslag op de startpagina. Van
een album dat niet naar een opslag gaat, zegt de pagina wat het daar zou
kosten.

De schatting telt alles wat er moet staan als de back-up volledig is. Voor
OVH gebruikt *rangée* de openbare prijzen van december 2026, zonder belasting.
Typ voor een ander bedrijf de prijs van 1 GiB per maand in het venster van
het account; wat u daar typt, vervangt ook de prijs van OVH. Voor een server
via SFTP, FTPS of FTP wordt niets geschat.

Foto’s terughalen, de oudere versies die een container bewaart en de dagen
die OVH minstens rekent, zijn niet meegeteld. De rekening van het bedrijf is
de juiste.

### Wat het echt kost

De schatting is maar een berekening. Staat uw opslag bij OVH, dan kan *rangée*
ook lezen wat OVH er echt voor telt. Een ander bedrijf kent het nog niet.

De sleutels van een opslag kunnen niet lezen wat die kost: OVH vraagt een andere
sleutel. Voegt u uw S3-opslag bij OVH toe, dan stelt *rangée* voor om ook die
sleutel toe te voegen. Het kan ook later:

1. Druk in **Instellingen**, **Accounts** op **Account toevoegen** en kies
   **OVH API**.
2. Druk op **De pagina van OVH openen** en meld u daar aan met het account
   waar uw containers in staan.
3. Geef de sleutel een naam en kies hoelang hij geldig is. Laat de twee
   regels die met GET beginnen zoals ze zijn: daarmee kan de sleutel alleen
   uw projecten en het gebruik ervan lezen. Hij kan niets bestellen,
   wijzigen of verwijderen.
4. Verandert het internetadres van uw huis nooit, dan kunt u alleen dat
   adres toestaan. De sleutel is dan elders voor niemand bruikbaar, maar ook
   *rangée* kan de kosten op reis niet lezen.
5. Druk bij OVH op **Create keys** en kopieer de drie codes naar
   *rangée*. OVH toont ze maar één keer. Ze worden bewaard in de sleutelbos
   van uw computer.

Een tegel op de startpagina toont daarna het totaal van deze maand tot nu
toe en dat van de maand ervoor. Druk erop om elke container te zien, maand
na maand. Alleen de containers die *rangée* gebruikt, tellen mee, niet de
andere die u daar misschien hebt.

*rangée* vraagt het OVH één keer per dag. **De kosten lezen**, in dat venster,
vraagt het meteen opnieuw.

De bedragen zijn die OVH telt. Ze kunnen afwijken van uw factuur,
bijvoorbeeld door de belasting.

### Een container die OVH naar een andere regio kopieert

OVH kan een container vanzelf naar een andere regio kopiëren, wat daar
replicatie heet. U zet dat aan bij OVH. Druk in het venster van het account
op **Dupliceren**, en typ het endpoint en de naam van de andere container.
Die wordt een extra account. Al het andere wordt overgenomen; de sleutels
moeten de andere container kunnen lezen.

Het duplicaat is een opslag als de andere, maar **OVH vult hem vanuit een
andere container** staat aan: *rangée* stuurt er niets heen. Na elke back-up
kijkt *rangée* welke foto’s daar zijn aangekomen, en kijkt een uur lang elke
vijf minuten opnieuw tot ze er allemaal zijn. **Controleren** kijkt meteen.
Een foto telt daar, als extra kopie in de 3-2-1-regel, zodra al haar
bestanden zijn aangekomen. Beide containers hangen nog steeds af van uw ene
account bij OVH.

Gaat de eerste container verloren, open dan het venster van het account van
het duplicaat en zet **OVH vult hem vanuit een andere container** uit: de
back-ups gaan daar verder. De eerste is daar niet voor nodig.

OVH kopieert niet vanzelf wat is verstuurd voordat replicatie aanstond: laat
OVH daar de bestaande objecten repliceren. Wijzigt u de wachtwoordzin van de
eerste container, typ de nieuwe dan ook in het duplicaat.

### De wachtwoordzin wijzigen

Typ of genereer een andere wachtwoordzin en druk op **Wachtwoordzin
wijzigen**. De foto’s worden niet opnieuw verstuurd. Een container die
versies bewaart, heeft nog zijn vorige sleutel, die met de vorige
wachtwoordzin opengaat: als iemand die zin heeft gezien, begin dan opnieuw
in een nieuwe container.

## Importeren

### Van een kaart of een map

Een bron is een volume met een map `DCIM`, of een map die u kiest, met de
submappen erbij. Elk bestand wordt gekopieerd, opnieuw uit de verzameling
gelezen en met een SHA-256-controlesom vergeleken voordat het als geïmporteerd
telt. Een import stopt zodra de schijf een bestand weigert, of wanneer drie
kopieën op een rij anders terugkomen dan hun bron.

![Wat een import met één bestand doet](import.svg)

### Van een telefoon of een camera via USB

Het apparaat verschijnt op de startpagina en bij de bronnen van de pagina
Importeren. Een telefoon moet ontgrendeld zijn, met "Foto’s overzetten" (PTP)
gekozen als USB-gebruik. De afbeeldingsmappen worden getoond, elk met een
vakje: de cameramap van een telefoon is bij het begin aangevinkt. Wat van een
apparaat is gehaald, wordt in de importverzameling onthouden, zodat de volgende
keer alleen wordt getoond wat nieuw is. Bestanden worden gekopieerd,
geverifieerd en verwijderd volgens de regels van een geheugenkaart.

Nog niet: films van een apparaat tonen geen voorbeeld voordat ze zijn
geïmporteerd, en een gestopte import van een apparaat begint niet vanzelf
opnieuw.

### Kiezen wat u importeert

- De bron wordt getoond als **één regel per gebeurtenis**, met een paar
  van de foto’s. Een gebeurtenis is wat op één plaats is gemaakt zonder een
  pauze van meer dan een dag: een avond die tot na middernacht duurt, blijft
  op één regel. Foto’s die niet zeggen waar ze zijn gemaakt, worden gesplitst
  na zes uur zonder foto. De lijst kan worden geordend op datum en dan plaats, of op
  plaats en dan datum.
- De vakjes **JPEG/HEIF**, **Raw** en **Video’s** bepalen welke bestanden
  worden geïmporteerd; *rangée* onthoudt ze. Een foto die alleen een JPEG
  heeft, wordt overgeslagen als JPEG/HEIF niet is aangevinkt, en de pagina
  vertelt hoeveel dat er zijn. Wat wordt overgeslagen, blijft op de kaart en
  wordt nooit verwijderd. U kunt het later importeren: een raw-bestand komt
  dan bij zijn foto.
- Vink de regels aan die u wilt importeren door erop te klikken of eroverheen
  te slepen.
- Typ een **albumnaam** en klik dan op de regels die erin horen. Regels met
  dezelfde naam delen het album; regels zonder album worden per dag
  opgeborgen.
- Onder de albumnaam staan drie optionele velden voor een **titel, een
  bijschrift en trefwoorden**. Ze worden op elke foto geschreven die in dat
  album wordt geïmporteerd. Foto’s die al in de verzameling staan blijven zoals
  ze zijn.
- Regels die **al geïmporteerd** zijn, melden dat, en wanneer. Een bestand
  waarvan de inhoud al in de verzameling staat, wordt niet opnieuw gekopieerd;
  dezelfde kaart twee keer importeren kan dus geen kwaad. Een foto in de
  prullenbak van een album telt als geïmporteerd totdat die prullenbak wordt
  geleegd.
- Staan de foto’s in een andere verzameling van u, dan zegt de regel dat en is
  ze in het begin niet aangevinkt, ook als die verzameling niet verbonden is.
  Vink haar aan om ze ook in deze verzameling te hebben.

### Na de import

Vier vakjes bovenaan de pagina Importeren bepalen wat er uit de foto’s wordt
berekend zodra ze zijn geïmporteerd: **Kwaliteit en gelijkende foto’s**,
**Foto’s beschrijven**, **Personen zoeken**, **Tekst lezen**. Beschrijven
heeft het eerste nodig. Hun beginstand wordt in de instellingen bepaald. Er
wordt niets berekend tenzij een vakje is aangevinkt; oudere albums worden
via hun menu verwerkt. Zie [Wat *rangée* uit foto’s
berekent](#wat-rangée-uit-fotos-berekent).

### Kopiëren of verplaatsen

Kies boven aan de pagina Importeren **Kopiëren** of **Verplaatsen**:

- **Kopiëren**: de foto’s blijven ook staan waar ze zijn. Dit is de keuze aan
  het begin; voor een kaart, een telefoon of een camera wijzigt u die in de
  instellingen.
- **Verplaatsen** vanaf dezelfde harde schijf: de foto’s gaan naar een andere
  map en er wordt niets opnieuw geschreven. Dat gaat sneller en kost geen extra
  ruimte. Elk bestand wordt één keer gelezen, voor de controlesom.
- **Verplaatsen** van elders: elke foto wordt gekopieerd. Zodra alles
  gekopieerd en geverifieerd is, worden ze verwijderd van waar ze stonden. Na
  een gestopte of geannuleerde import wordt niets verwijderd, net zomin als een
  bestand dat sindsdien is gewijzigd, of een dat een andere naam kreeg omdat de
  zijne bezet was.

**Verplaatsen** wordt niet aangeboden bij een bron die tegen schrijven is
beveiligd. Mappen die leeg raken, blijven staan. Valt de stroom uit tijdens het
verplaatsen, dan vindt *rangée* de foto’s terug zodra de verzameling weer wordt
geopend, en zet het de foto’s terug die nog niet in een album staan.

XMP-bestanden, zoals die van darktable, gaan met hun foto mee. Staat de foto al
in de verzameling, dan blijft het XMP-bestand waar het was.

### Foto’s die u al in mappen hebt

*rangée* werkt niet in een map waar al foto’s in staan: een nieuwe verzameling
begint leeg. Zo brengt u oude mappen op orde:

1. Druk op **Een nieuwe verzameling beginnen…** en kies een lege map,
   desgewenst op dezelfde harde schijf.
2. Druk op de pagina Importeren op **Map kiezen…** en kies de oude map.
3. Kies **Verplaatsen** en geef de albums een naam zoals bij elke import.

## Taken, en afsluiten terwijl ze lopen

Het paneel Taken, onderaan het venster, toont elke taak met de voortgang, de
verstreken tijd, de resterende tijd en wanneer ze klaar zou moeten zijn. Een
taak kan worden gestopt; wat al is gedaan blijft gedaan. Het Logboek ernaast
vermeldt bestand voor bestand wat er is gebeurd. Terwijl een taak loopt,
toont een cirkel om het pictogram van de knop **Taken** hoe ver ze is.

Albums die op verwerking wachten, vormen in hetzelfde paneel een wachtrij, één
regel per album. Met pijlen zet u een album eerder of later, een knop pauzeert
het, en een andere stopt wat er voor dat album nog te doen is. De wachtrij
wordt in de verzameling bewaard.

![De wachtrij van te verwerken albums](queue.svg)

Als u afsluit terwijl een taak loopt, vraagt *rangée* eerst:

- **Niet afsluiten.**
- **Afsluiten en de taken stoppen**: de volgende keer gaat er niets verder,
  en de wachtrij van albums wordt geleegd.
- **Afsluiten en bij de volgende start hervatten**: een import, een verificatie
  en de albums die wachten gaan verder waar ze waren gestopt, de volgende keer
  dat hun verzameling wordt geopend.

## Berichten

De bel, rechtsboven in het venster net links van het menu, bewaart wat u
moet weten. Een stip erop zegt dat er een ongelezen bericht is. Een klik
erop, of Ctrl+M, opent de lijst, gegroepeerd naar soort:

- **Problemen**: een taak is mislukt, of er zijn bestanden om te bekijken.
  Dat wordt ook bij een korte taak gemeld.
- **Van *rangée***: een nieuwe versie of een belangrijk bericht, geschreven op
  de website van *rangée*. Ze worden één keer per dag gelezen. Er wordt niets
  verzonden over u of uw foto’s; de website ziet uw internetadres, zoals bij
  elke pagina. Een schakelaar in **Instellingen**, **Algemeen**, zet dit
  uit.
- **Late kopieën en back-ups**: foto’s wachten al meer dan een maand om naar
  een van uw kopieën of een van uw online back-ups te gaan.
- **Bijna volle schijven**: er is minder dan 5 % vrij op de schijf van de
  importverzameling of op een verbonden kopie.
- **Nog gedeelde albums**: een album is meer dan 6 maanden geleden als
  webpagina gedeeld of voor het laatst bijgewerkt, en wie de link heeft, ziet het
  nog. Een klik opent de lijst waar u het delen kunt stoppen.
- **Voltooide taken**: foto’s die u deelt zijn aangekomen, of een andere taak
  die u hebt gestart duurde langer dan een minuut, en is klaar.
- **Foto-uitdaging**: de thema’s die Wikimedia Commons, de fotoverzameling
  van Wikipedia, elke maand voorstelt. Iedereen kan meedoen, met foto’s die
  er nog niet staan. Eén bericht per maand; een klik opent de pagina van de
  uitdaging in uw browser. Een schakelaar in **Instellingen**, **Algemeen**,
  zet dit uit.
- **Terugblikken**: uw terugblikken van vandaag. Eén bericht per dag, dat
  dat van de vorige dag vervangt.

Een klik op een probleem opent het Logboek; een klik op een ander bericht opent
de pagina waar het over gaat. Een bericht geldt als nieuw tot u het opent of
als gelezen markeert; daarna staat het in het grijs, en de eerste knop ernaast
markeert het weer als ongelezen. De twee knoppen naast een bericht markeren het
als gelezen en verwijderen het; **Alles als gelezen markeren** en **Alles
verwijderen** doen dat voor de hele lijst. Een melding op het bureaublad heeft
dezelfde twee knoppen. Berichten blijven tot u ze verwijdert, ook als *rangée*
intussen gesloten was. Ze worden op uw computer bewaard, niet in uw
verzamelingen. Een taak die u zelf stopt, geeft geen bericht.

### Herinneringen

De maand begint bij de laatste back-up of synchronisatie, of op de laatste
dag dat er niets wachtte: een foto die vandaag is geïmporteerd, is vandaag
nooit te laat. Ook aan een kopie die niet is aangesloten wordt u herinnerd.
Een opslagplaats die door een andere container wordt gevuld, geeft geen
herinnering: daar hoeft u niets te doen.

Een herinnering verdwijnt vanzelf zodra de back-up of de synchronisatie is
gedaan, of zodra de schijf weer ruimte heeft. Verwijdert u ze eerder, dan
komt ze na een maand terug. De herinnering aan een album dat als webpagina is
gedeeld, verdwijnt zodra u het album bijwerkt of niet meer deelt. Eerder
verwijderd, komt ze na 6 maanden terug.

### Op het bureaublad

Terwijl u een ander programma gebruikt, verschijnen problemen en voltooide
taken ook als melding van het bureaublad. Een klik erop haalt *rangée* terug
en opent waar het over gaat. *rangée* moet open zijn: eenmaal gesloten meldt
het niets.

In de instellingen, onder **Algemeen**, kiest u welke berichten u wilt, of
het bureaublad ze ook toont, en wanneer een kopie of een back-up te laat is:
na 1, 3 of 6 maanden.

## Terugblikken

Elke dag haalt *rangée* enkele van uw oude foto’s terug, tot vier
terugblikken. Het zijn kaarten op de startpagina, en regels onder
**Terugblikken** in het linkerpaneel. Een klik speelt de foto’s van een
terugblik, hoogstens vijftien, af als een schuivend mozaïek (zie
[Diavoorstelling](#diavoorstelling)). Escape toont daarna de pagina ervan,
zoals elke andere: u kunt de foto’s waarderen, delen of op volledig scherm
bekijken. In de instellingen, onder **Terugblikken**, kiest u een andere
diavoorstelling, of alleen de pagina.

Geen AI kiest ze. *rangée* gaat af op wat het al weet: datums, plaatsen,
personen, albums, uw hartjes, en dan zijn eigen waardering. Met een beetje
toeval is elke dag anders, maar de keuze blijft de hele dag dezelfde.

Alleen de beste foto’s komen terug: die met vier of vijf hartjes, of die
waaraan *rangée* vier of vijf fonkelingen gaf als u geen hartje gaf. Met drie
hartjes heeft een foto ook vier fonkelingen nodig, als hij is geanalyseerd.
Is een album niet geanalyseerd, dan kent *rangée* de beste foto’s ervan niet
en kiest het willekeurig: analyseer het voor betere terugblikken.

### Wat terugkomt

- **Op deze dag**: foto’s van rond dezelfde datum, een jaar geleden of
  langer. Drie foto’s zijn genoeg; voor alle andere terugblikken is een
  album, een plaats of een periode met acht foto’s nodig.
- **Personen door de jaren heen**: iemand die u een naam gaf, in
  minstens twee verschillende jaren.
- **Personen die vaak samen zijn**: twee of meer personen die u een naam
  gaf, op dezelfde foto’s op minstens drie verschillende dagen. Wie het
  langst samen is, komt eerst.
- **Reizen en albums**: een album, of enkele dagen in één stad, minstens zes
  maanden oud.
- **Jaren en seizoenen**: een jaar of een seizoen dat voorbij is. Het jaar
  dat eindigt telt mee vanaf 26 december.

Een terugblik die getoond is, rust drie maanden, zolang er andere zijn. Is
er niets te tonen, dan is er geen kaart. Video’s, foto’s die niet zeggen
wanneer ze zijn gemaakt en foto’s die voor de prullenbak zijn gemarkeerd,
komen nooit terug. Een terugblik bevat nooit twee foto’s die bijna hetzelfde
tonen, en nooit twee die binnen een minuut zijn gemaakt: liever is hij kort.
Blijven er minder dan drie foto’s over, dan is er geen terugblik.

### Een terugblik of een persoon verbergen

Sommige foto’s kunt u beter laten rusten. De knop met drie puntjes op een
kaart biedt **Deze terugblik niet meer tonen** aan, en bij iemand ook om die
persoon niet meer te tonen. Foto’s van een verborgen persoon komen in geen
enkele terugblik terug, maar blijven in hun albums. De instellingen tonen
onder **Terugblikken** wat u hebt verborgen; **Weer tonen** haalt het terug.
Daar kiest u ook welke soorten u wilt, of zet u alle terugblikken uit.

Wat getoond is en wat u hebt verborgen, wordt op uw computer bewaard, niet in
uw verzamelingen.

### De kleine regel onder de titel

Die noemt de datums of het aantal foto’s. Als u wilt, kan een model hem
schrijven, om te vertellen wat de foto’s laten zien: zet **De kleine regel
door de LLM laten schrijven** aan in de instellingen, onder
**Terugblikken**. Het staat eerst uit, en Ollama is ervoor nodig. Het model
voor berichten schrijft de regel op basis van de bijschriften, nooit op
basis van de foto’s. Een terugblik met minder dan drie verschillende
bijschriften houdt zijn gewone regel. Wijs een kaart aan om te zien welk
model de regel schreef. Zoals alles wat een model schrijft, kan hij fout
zijn.

## Bladeren

### Het linkerpaneel

Het toont de verzameling per album, datum, terugblik, plaats, persoon,
trefwoord en camera. Een klik op **Albums** opent de pagina van de albums, een
op **Datums** de Tijdlijn, een op **Terugblikken** de kaarten van vandaag, een
op **Plaatsen** de landkaart, en een op **Trefwoorden** de trefwoordenwolk.

**Albums** toont de albums per jaar, het nieuwste eerst. Dat staat eerst
open, de andere zijn ingeklapt: de pijl opent ze. Een klik op een jaar toont
al zijn foto’s. Een album over meerdere jaren staat boven de jaren. Foto’s
zonder album staan aan het einde van hun jaar, per dag. Een album met
meerdere mappen is een boom: het album, dan de jaren, maanden en dagen
ervan.

De kleine knop rechts van **Albums** sorteert ze: op datum, op naam, op
aantal foto’s of op het gemiddelde van de hartjes die u hebt gegeven,
oplopend of aflopend. Bij elke andere volgorde dan de datum verdwijnen de
jaren: de albums vormen één lijst, en de foto’s zonder album staan samen aan
het einde, onder **Geen album**. Hoofdletters en accenten in een naam tellen
niet mee. Een album waarin geen enkele foto hartjes heeft, komt als laatste;
laat de aanwijzer op een album staan om het gemiddelde te lezen. De
automatische waardering wordt niet aangeboden: die vergelijkt de foto’s van
één album met elkaar, zodat elk album ongeveer hetzelfde gemiddelde heeft.

**Datums** toont de jaren, hun maanden, dan de dagen van elke maand. De knop
rechts ervan zet de oudste of de nieuwste eerst.

### Het locatieveld

Bovenaan het venster. Typ een deel van een albumnaam, een datum zoals
`2026-08`, een zoekopdracht, of een opdracht zoals `import`, en druk op
Enter. Terug en vooruit werken zoals in een webbrowser, en voor elke pagina
kan een bladwijzer worden gemaakt. **Start** en **Geschiedenis** staan links
ervan, na Terug en Vooruit. Rechts ervan staan **Bladwijzers**,
**Importeren**, **Instellingen**, de bel en het menu. Wat gepland is en nog
niet gebouwd, staat in grijs op zijn toekomstige plaats.

**Documentatie**, in het menu en op de startpagina, opent deze tekst in een
eigen venster, dat boven dat van *rangée* blijft. De inhoudsopgave staat
links. De lijst bovenaan wijzigt de taal: **Automatisch** is die van *rangée*.

Het veld linksboven, of Ctrl+F, doorzoekt de tekst. Het vindt de teksten die
alle getypte woorden bevatten; het begin van een woord is genoeg, en
accenten en hoofdletters maken niet uit. Enter gaat naar de volgende,
Shift+Enter naar de vorige. De inhoudsopgave houdt alleen de delen waarin
iets is gevonden.

### De Tijdlijn

Alle foto’s van de verzameling op één pagina, de oudste eerst, of de nieuwste:
de knop rechts van **Datums** kiest dat. De eerste foto van elke dag draagt de
datum. Miniaturen worden gelezen naarmate de pagina ze bereikt, zodat een
verzameling met tienduizenden foto’s even snel opent als een kleine.

### De liniaal

Op de Tijdlijn, en op de pagina van een jaar, een maand of een dag, toont
een liniaal tussen de foto’s en de schuifbalk de tijd van de eerste foto van
de pagina tot de laatste.

- De datum en de tijd van de eerste foto en van de laatste staan altijd aan
  de twee uiteinden. De oudste staat bovenaan als de oudste foto’s eerst
  komen.
- Een teken geeft de datum van de foto’s die u bekijkt, en schuift mee als u
  bladert. Eromheen is de tijd uitgerekt, zodat u de dagen en de uren kunt
  lezen. Overal elders is ze gelijkmatig: het ene jaar neemt evenveel ruimte
  in als het andere, met of zonder foto’s.
- De grijze balken zeggen wanneer u foto’s hebt gemaakt: één balk per dag,
  langer als er meer foto’s zijn. Geen balk: geen foto op die dag. Op een
  pagina van enkele dagen is er een balk per uur.
- Klik op een datum, of sleep langs de liniaal, om erheen te gaan.

### De pagina van de albums

Een tabel van alle albums: hun datums, hun foto’s, hun grootte, hoeveel
foto’s zijn geanalyseerd en hoeveel er zijn gemarkeerd voor de prullenbak.
Voor elke kopie vertelt een kolom of het album daar staat; voor elke opslag
vertelt een kolom hoe de back-up ervoor staat en wat die kost. Beide laten u
kiezen of het album daarheen gaat. Een klik op een album opent het; een klik
op de titel van een van de eerste kolommen sorteert de tabel. De kolom
**3-2-1-regel** vertelt of elk album die volgt.

### De lijst met foto’s

- Foto’s worden getoond als een raster van afbeeldingen; een schuifregelaar
  rechtsonder bepaalt hun grootte. Helemaal rechts staat op elke rij één
  foto.
- Links en Rechts maken de foto’s kleiner of groter. Omhoog en Omlaag gaan
  een rij omhoog of omlaag. Page Up en Page Down gaan naar de vorige of
  volgende foto, één voor één.
- Erboven verandert de eerste regel wat u ziet: foto’s, video’s of beide,
  gelijkende foto’s samen of apart, met of zonder de kwaliteit. Elke keuze
  is een vakje om aan te vinken; foto’s en video’s kunnen niet allebei
  worden verborgen. De tweede werkt op de geselecteerde foto’s: waardering,
  label, **Vergelijken**, **Analyseren**, **Delen**, **Kopiëren**,
  **Verplaatsen**, **Openen met** en de prullenbak. Een rechtsklik op een
  foto biedt hetzelfde.
- Als u een foto aanwijst, ziet u de grootte, de datum, het album en
  wanneer de foto voor het laatst is geverifieerd.
- Het vinkje rechtsonder op een foto selecteert die naast de al
  geselecteerde. Zodra er meerdere zijn geselecteerd, voegt een klik op een
  andere foto die toe en haalt een klik op een geselecteerde foto die weg.
  Shift en een klik selecteren alle foto’s van de laatst geselecteerde tot
  en met deze. Esc deselecteert ze allemaal.
- Een dubbelklik opent de foto: in *rangée*, of in het programma dat in de
  instellingen is gekozen.

### Een pagina filteren

**Filteren**, op de eerste regel boven de foto’s, toont alleen bepaalde
foto’s van de pagina: op uw waardering (zoveel harten of meer, of geen), op
de automatische waardering (zoveel fonkelingen), op kleurlabel, camera,
objectief, trefwoord en persoon. Aangeboden wordt wat de foto’s van de
pagina hebben.

- Een foto moet aan elk gevraagd soort ding voldoen. Van meerdere labels,
  camera’s, objectieven, trefwoorden of personen is één genoeg.
- De trefwoorden vormen een boom, zoals in het linkerpaneel. Een pijl opent
  een tak of een groep; het vakje vinkt alle trefwoorden eronder aan, en
  toont een streepje als er maar enkele zijn aangevinkt.
- Zijn het er meer dan tien, dan staan de personen in groepen van hoogstens
  tien, op alfabet. Een groep draagt de eerste letters van haar eerste
  persoon en van haar laatste, zoals **BEN…CHL**. Ze gaat open en wordt
  aangevinkt zoals een groep trefwoorden.
- De titel zegt hoeveel foto’s worden getoond, zoals ‘12 van 340 foto’s’.
  **Filter wissen** toont ze allemaal weer; naar een andere pagina gaan ook.
- Een foto die u waardeert of labelt terwijl het filter aan staat, blijft
  staan totdat u het filter of de pagina wijzigt.
- Wat op de hele pagina werkt, zoals **Analyseren** zonder selectie of de
  prullenbak, werkt alleen op de getoonde foto’s.

### Eén foto

De weergave toont de foto zo groot als het venster. De pijlen gaan naar de
vorige en de volgende foto; Ctrl en het muiswiel, of twee vingers op een
touchpad, vergroten de foto. Een video opent op dezelfde manier, met een
afspeelknop en een tijdbalk: Spatie speelt af of pauzeert.

De schermknop, of F11, toont alleen de foto op het hele scherm; vanuit de
lijst opent F11 zo de geselecteerde foto, net als het schermpictogram
rechtsboven op de foto onder de aanwijzer. De pijlen en de sterrentoetsen
werken daar; zodra u op een sterrentoets drukt, blijven de harten en de
fonkelingen zichtbaar tot u het volledige scherm verlaat. F11 of Escape gaat
terug naar het venster.

### Diavoorstelling

**Diavoorstelling**, in de onderste balk naast de schuif voor de grootte van
de afbeeldingen, speelt de foto’s van de pagina af op het hele scherm. Zijn
er meerdere geselecteerd, dan alleen die; is er één geselecteerd, dan begint
ze daarmee. Video’s worden overgeslagen. Na de laatste foto begint ze
opnieuw, en het scherm gaat niet uit.

De kleine pijl naast de knop biedt drie manieren; *rangée* onthoudt de laatst
gebruikte:

- **Foto’s**: elke foto wordt in haar geheel getoond en beweegt niet.
- **Bewegende foto’s**: elke foto vult het scherm en komt dichterbij, gaat
  verder weg of schuift, naar de gezichten toe als *rangée* er heeft gevonden.
  De randen kunnen buiten het scherm vallen.
- **Schuivend mozaïek**: foto’s van verschillende grootte vullen een raster
  van drie bij drie vakken. Andere schuiven op hun plaats, meestal één voor
  één, nu eens hier, dan weer daar. Bij minder dan tien foto’s is het raster
  kleiner, zodat geen enkele twee keer te zien is. De randen van een foto
  kunnen afgesneden zijn; gezichten blijven in beeld als *rangée* ze heeft
  gevonden.

De titel van de pagina of van de terugblik staat over de eerste foto, op
alle drie de manieren. Daaronder staat wanneer de foto’s zijn gemaakt, of
hoeveel het er zijn als de titel een datum is.

De naam van de plaats waar een foto is gemaakt, staat rechtsonder als de foto
haar positie bevat. Het mozaïek toont hem niet: dat heeft meerdere foto’s
tegelijk.

Spatie pauzeert. De pijlen links en rechts gaan naar de vorige en volgende
foto, of laten een foto van het mozaïek komen of gaan. 1, 2 en 3 kiezen een
andere manier, en Escape keert terug naar de pagina. Als u de muis beweegt,
verschijnt een balk met dezelfde keuzes.

Hoelang elke foto blijft, van 1 tot 12 seconden, kiest u in de instellingen,
onder **Algemeen**. In het begin is dat 3 seconden. Het mozaïek verandert
daarmee sneller of langzamer.

#### Muziek

Diavoorstellingen spelen muziek, in willekeurige volgorde, zodra u die hebt
gedownload: onder **Algemeen** in de instellingen toont **Muziek downloaden**
de stukken, elk met de maker en de licentie, en wacht tot u die aanvaardt. Voorlopig
zijn er twee pianostukken uit het publieke domein: meer muziek komt later.

Van wie een stuk is, staat er even bij als het begint. Het staat er weer als u
de muis beweegt. Klik op de titel, de maker of de licentie om de pagina ervan te
openen: de diavoorstelling pauzeert dan. De luidspreker in de balk, of M, zet de
muziek uit en aan; pauzeert u de diavoorstelling, dan pauzeert de muziek ook. De
volledige lijst, met de links, staat in **Over rangée**, onder **Juridisch**.
Voor weer stille diavoorstellingen drukt u op **De muziek verwijderen** in het
venster waar u de muziek hebt gedownload.

### Mozaïek

**Mozaïek**, naast **Diavoorstelling**, brengt verschillende foto’s samen in
één afbeelding, om af te drukken, te versturen of te bewaren. Zijn er twee of
meer foto’s geselecteerd, dan neemt het die; anders de 30 beste van de
pagina, volgens uw hartjes, daarna volgens de automatische waardering, en
maar één van de foto’s die op elkaar lijken. U kunt er minder vragen, of
meer, tot 200; zijn er meer geselecteerd, dan neemt het de 200 beste
daarvan. Het werkt ook voor een terugblik. Video’s en foto’s die voor de
prullenbak zijn gemarkeerd, worden overgeslagen.

Alle vakken van het raster zijn even groot. Een foto neemt er één in, of
twee naast of boven elkaar. Ze wordt bijgesneden om ze te vullen, maar nooit
door de ogen of de mond van iemand: een foto die niet zo ver kan worden
bijgesneden, houdt aan twee kanten een lege balk. Met **Alle AI
uitschakelen** weet *rangée* niet waar de gezichten zijn, en wordt elke foto
in haar geheel getoond.

De titel staat in een balk onder de foto’s, in een vak ertussen, of nergens.
U kunt hem wijzigen, net als het bijschrift eronder. Dat noemt de datums;
met **LLM voor alles inschakelen** stelt een model een ander voor als
genoeg foto’s een eigen bijschrift hebben. Het ziet geen enkele foto, en wat
u typt, blijft staan.

**Achtergrond** is zwart of wit, tussen de foto’s en eromheen. Wit past bij
een afbeelding om af te drukken, en kost minder inkt.

**Andere indeling** plaatst dezelfde foto’s anders. Daarna:

- **Opslaan in een album…**: het mozaïek wordt een foto van het album dat u
  kiest; het wordt dus samen daarmee getoond, gedeeld, gekopieerd en
  geback-upt. Het krijgt de datum van zijn nieuwste foto. *rangée* zet nooit
  een van zijn mozaïeken in een ander, en ook niet in een terugblik.
- **Kopiëren**: om het in een bericht of document te plakken.
- **Exporteren…**: een JPEG-bestand in de map van uw keuze.

Uw foto’s worden niet gewijzigd.

### Het rechterpaneel

Ctrl+I toont wat bekend is over de geselecteerde foto’s: naam, formaten,
grootte, datums, album, positie met een kleine kaart en de naam van de
plaats, wat de camera heeft geschreven (camera, objectief, belichting), wat
*rangée* heeft berekend, en de velden die u kunt invullen.

Als er geen foto is geselecteerd, vertelt het paneel over de hele pagina:
hoeveel foto’s, wanneer ze zijn gemaakt, hun grootte, hoeveel u en *rangée* er
hebben gewaardeerd, hun albums, hun camera’s en de personen die erop zijn
benoemd. Met een filter gaat het over de getoonde foto’s. Een kaart toont
waar ze zijn gemaakt. Aan het eind tonen heel kleine afbeeldingen de beste
foto’s eerst: op uw waardering, dan op die van *rangée*. Foto’s die op een
betere lijken, komen als laatste. Een klik op een ervan gaat naar die foto.

Van een album vertelt het paneel ook voor elke kopie of het album daar staat,
en voor elke opslag hoe de back-up ervoor staat en wat die kost. In beide
gevallen kunt u kiezen of het album daarheen gaat.

Het paneel heeft negen secties: Aantekeningen, Kwaliteit, Personen, Tekst in
de foto, Gedeeld en beschreven, Bestand, Camera, Andere EXIF-velden en
Plaats. Een klik op een titel vouwt die sectie dicht of open, en elke sectie
blijft zoals u ze hebt achtergelaten. Een sectie die niets te melden heeft,
wordt niet getoond. Zonder geselecteerde foto zijn de secties Details,
Plaatsen, Delen, Kopieën en back-ups, Wikimedia Commons en Beste foto’s.

### Anamorfe objectieven

Zo’n objectief drukt het beeld in de lengte samen. Onder **Analyse** hebben
de instellingen een tabel van deze objectieven met hun verhouding; *rangée*
toont de foto’s dan zoals ze horen te zijn, ook de kleine afbeeldingen. Met
1,6 wordt 7728×5152 7728×3220. **Objectief toevoegen…** biedt de andere
objectieven van de geïmporteerde foto’s aan, en de prullenbak haalt een
objectief uit de tabel. Een objectief waarvan de naam “anamorphic” en een
getal bevat, wordt vanzelf toegevoegd.

De bestanden worden nooit gewijzigd. De verhoudingen worden in de verzameling
bewaard, in `.rangee/LENSES`. Immich krijgt een gecorrigeerde kopie, een JPEG
die de datum, de camera en de positie behoudt; raw-bestanden worden ongewijzigd
verstuurd. Andere programma’s tonen het beeld nog steeds samengedrukt. Een
beeld dat al meer dan twee keer zo lang als breed is, geldt als elders
gecorrigeerd.

### Foto’s die het verkeerde objectief noemen

Een objectief zonder contacten vertelt de camera niets: die schrijft het
objectief dat het laatst in het menu is gekozen, en dat hoeft niet het
gebruikte te zijn. *rangée* bekijkt de foto’s die geen diafragma vermelden, en
alleen die. Als hun gezichten worden geanalyseerd, beoordeelt het ze samen
met de foto’s die tegelijk zijn gemaakt:

- wel of niet samengedrukte gezichten onderscheiden een anamorf objectief
  van de andere;
- een gezicht dat het beeld vult, komt zelden van een extreme groothoek;
- foto’s die een paar seconden na elkaar zijn gemaakt, hebben hetzelfde
  objectief.

De foto zelf vraagt dan **Verkeerd objectief?**, met het objectief dat ze
noemt. Daaronder behoudt **Negeren** dat objectief en neemt de twijfel weg,
de volgende knop aanvaardt het waarschijnlijke. **Overig** toont uw andere
objectieven zonder contacten, dan **Geen objectief**, voor een foto die er
geen moet noemen, en **Een nieuw toevoegen…**. Een toegevoegd objectief kan
meteen voor de andere foto’s worden gekozen. Een antwoord kan ook de foto’s
oplossen die tegelijk zijn gemaakt.

Het rechterpaneel zegt ook **Waarschijnlijk verkeerd objectief** en waarom,
en biedt dezelfde keuzes, voor één foto of alle geselecteerde. Bij een foto
zonder twijfel biedt **Objectief kiezen** ze allemaal aan, ook het objectief
dat de camera schreef. Het filter toont met **Waarschijnlijk verkeerd
objectief** alleen de twijfelachtige foto’s.

De fotobestanden worden niet gewijzigd. Het gekozen objectief wordt in het
XMP-bestand geschreven (`exifEX:LensModel` en `exif:FocalLength`) en overal
gebruikt: lijsten, zoeken, filter en verhouding van een anamorf objectief.
Over foto’s zonder gezicht of buurfoto om ze mee te beoordelen wordt niets
gezegd, en *rangée* kan zich vergissen: er verandert niets tot u aanvaardt.

### Een foto kopiëren

**Kopiëren**, boven de foto’s of in het menu van een foto, biedt twee
kopieën:

- **Afbeelding naar het klembord** maakt een JPEG van de foto, welk formaat die
  ook heeft, om in een bericht of een document te plakken. Onder **Algemeen**
  zeggen de instellingen hoe: de maximale grootte (in het begin 2048 pixels; de
  keuzes zijn die van de gedeelde foto’s), de kwaliteit (85 %) en welke
  metadata meegaan: alle, alle behalve de locatie, of geen, wat de
  gebruikelijke keuze is. Ze zeggen ook hoe groot zo’n afbeelding is, op basis
  van enkele foto’s van de verzameling.
- **Bestanden naar het klembord** kopieert de originele bestanden van de
  geselecteerde foto’s ongewijzigd, om in een bestandsbeheerder te plakken.

## Foto’s sorteren

### Sterren en kleurlabels

Klik op een van de vijf harten op een foto om die zoveel sterren te geven,
zonder de foto eerst te selecteren; een klik op hetzelfde haalt ze weg. De
regel boven de foto’s en het rechterpaneel doen dit, ook met de labels, voor
alle geselecteerde foto’s. De toetsen 0 tot en met 5 geven de geselecteerde
foto’s dat aantal sterren. F1 tot en met F5 geven een kleurlabel (rood,
geel, groen, blauw, paars); dezelfde toets haalt het weer weg. Beide werken
in de lijst, in de weergave en bij het vergelijken.

### Titel, bijschrift en trefwoorden

Het rechterpaneel heeft voor elk een veld, dat wordt bewaard wanneer u op
Enter drukt of het veld verlaat, voor één foto of voor meerdere tegelijk.
Trefwoorden typt u met komma’s ertussen. Het linkerpaneel toont elk
trefwoord dat in gebruik is. *rangée* kent ongeveer 11.000 gangbare woorden:
het toont ze in uw taal en schrijft ze in het Engels in de bestanden, zodat
één ding één woord heeft, wie het ook schreef. ‘riem’ wordt geschreven als
‘belt’. Een woord dat het niet kent, zoals een naam, wordt geschreven zoals
u het hebt getypt.

### Trefwoorden in een boom

Trefwoorden worden ingedeeld in tien takken: Personen, Activiteit en
evenement, Plaats en omgeving, Natuur, Voorwerp, Gebouw en kunst, Merk en
tekst, Uiterlijk, Sfeer en Niet ingedeeld. Alle behalve de laatste hebben
groepen; een trefwoord staat dus op het derde niveau: Voorwerp, dan
Meubilair, dan `stoel`. Een klik op een tak of een groep toont de foto’s
ervan; het pijltje opent die.

Een klik op **Trefwoorden**, in het linkerpaneel, toont ze allemaal in één
wolk, op alfabet. Hoe meer foto’s een trefwoord heeft, hoe groter het is, en
de kleur is die van zijn tak. Ook de takken en de groepen staan erin: takken
in zeer vette letters, groepen in vette, trefwoorden in dunne. Een klik op
een woord toont de foto’s ervan, en het linkerpaneel opent op de plaats van
dat woord in de boom.

- *rangée* kent de plaats van de 11.000 woorden die het kan geven en deelt ze
  vanzelf in, zonder model. De andere trefwoorden, zoals namen die u typt,
  worden ingedeeld door het model dat teksten schrijft, alleen op basis van
  de woorden; zonder model blijven ze in Niet ingedeeld.
- Om een trefwoord te verplaatsen, sleept u het naar een tak of een groep,
  of klikt u er met rechts op en kiest u **Verplaatsen naar…**, waar u ook
  een groep kunt maken. Het model verplaatst het nooit meer.
- De boom wordt één keer in de verzameling bewaard, in `.rangee/KEYWORDS`. De
  XMP-bestanden bevatten de gewone trefwoorden zoals voorheen, en daarnaast de
  ingedeelde met hun takken (`Object|Furniture|chair`), voor programma’s die
  een boom tonen. De namen van de takken staan daar altijd in het Engels.

### Naast elkaar vergelijken

Als er 2 tot 16 foto’s zijn geselecteerd, toont de toets C of de knop
Vergelijken ze samen.

- Het muiswiel, de toetsen `+` en `-`, of de knoppen erboven vergroten en
  verkleinen; `*` toont weer hele foto’s. Slepen verplaatst.
- Als **Samen vergroten en verplaatsen** aan staat, volgen alle foto’s de
  foto die u bedient. Zet het uit om er één apart te bedienen.
- Een klik kiest een foto, wat aan het kader te zien is: sterren, labels
  en Delete werken op die foto.
- De schermknop rechtsboven op de foto onder de aanwijzer toont die foto
  alleen op het hele scherm. De pijlen gaan daar langs de vergeleken foto’s;
  F11 of Esc gaat terug naar de vergelijking.
- Esc gaat terug naar de lijst.

### Weggooien, in twee stappen

**Waarom eerst markeren?** Om een grote fotosessie snel te sorteren. Bij
honderden foto’s markeert u de foto’s die u niet wilt, zonder bij elke stil
te staan om zeker te zijn. Daarna denkt u er nog eens over na: de
gemarkeerde foto’s staan er nog, naast de andere, en één toets haalt de
markering weg. U verplaatst ze allemaal tegelijk naar de prullenbak, als u
het zeker weet.

1. Delete of Backspace **markeert** de geselecteerde foto’s: een rood
   streepjeskader en een prullenbakpictogram. Dezelfde toets heft de
   markering op. De knop **Markeren voor de prullenbak** doet dit ook, en
   heet **Markering weghalen** bij foto’s die al gemarkeerd zijn. Ze blijven
   op hun plaats, vervaagd.
2. **Naar prullenbak verplaatsen** verplaatst alle gemarkeerde foto’s, elk
   met al haar bestanden, naar de prullenbak van hun album. **Alle
   markeringen opheffen** haalt juist elke markering weg.

**Prullenbak van dit album…**, boven de foto’s van een album, toont wat de
prullenbak bevat, zet foto’s terug zoals ze waren, en leegt de prullenbak. De
prullenbak legen is de enige manier waarop *rangée* een foto uit de verzameling
verwijdert.

De drie knoppen hebben drie pictogrammen: een gesloten prullenbak markeert,
een pijl in een prullenbak verplaatst, en een pijl uit een prullenbak opent
de prullenbak.

### Albums

Met een rechterklik in de albumlijst maakt u een nieuw album, hernoemt u er
een, of verwijdert u er een nadat *rangée* het heeft gevraagd. Verderop staat
wat kopiëren en verwijderen doen. Foto’s die uit de lijst naar een album
worden gesleept, gaan daarheen met al hun bestanden; afbeeldingsbestanden
die van elders naar een album worden gesleept, worden erin geïmporteerd.

**Verplaatsen**, boven de foto’s of in hun menu, vraagt naar welk album de
geselecteerde foto’s gaan: typ een deel van de naam, of de naam van een
nieuw album. **Geen album** zet ze terug in de mappen per dag. Een foto zit
in maar één album en verlaat dus het vorige. Wat u en *rangée* erover weten,
gaat mee. Een foto blijft waar ze is als het album er al een met die naam
bevat.

**Ongedaan maken**, onder in het venster, zet de foto’s terug, ook versleepte.
De knop blijft staan totdat *rangée* iets anders te melden heeft. Een album dat
ervoor is gemaakt en nu leeg is, gaat naar de prullenbak van de verzameling.

### Albums en de andere verzamelingen

*rangée* onthoudt de albums van elke verzameling die het heeft geopend, met van
elk vier kleine afbeeldingen. Albums die in geen enkele open verzameling staan,
zijn grijs, in het linkerpaneel en op de pagina van de albums. Het oog naast
**Albums** toont of verbergt ze.

Een klik op een grijs album opent een pagina erover: de afbeeldingen, de
verzamelingen en de online back-ups waarin het staat, en of het de 3-2-1-regel
volgt. Is een van die verzamelingen verbonden, dan toont **Deze verzameling en
het album openen** het; uw nieuwe foto’s blijven naar de importverzameling
gaan. Het rechterpaneel vertelt voor de albums van de open verzamelingen hoe
het met de 3-2-1-regel staat.

In het menu van een album, met een rechterklik:

- **Naar een andere verzameling kopiëren** kopieert het naar een verbonden
  kopie van de verzameling. Bij een grijs album haalt **Naar deze verzameling
  kopiëren** het hierheen.
- **Dit album verwijderen…** vraagt waaruit. **Alleen uit deze verzameling
  verwijderen** leest elke foto opnieuw in een andere verbonden verzameling die
  het album bevat, en verwijdert die dan hier definitief. Een foto die daar
  ontbreekt of beschadigd is, blijft hier. **Overal verwijderen** verplaatst
  het album naar de prullenbak van deze verzameling en van de verbonden
  kopieën. Het kan dan alleen nog met de hand worden teruggehaald.
  Niet-verbonden kopieën volgen bij hun volgende synchronisatie, en online
  back-ups bewaren het.
- **Niet-verbonden verzamelingen met dit album vergeten…** laat *rangée* die
  kopieën niet meer meetellen. Bij een grijs album haalt **Dit album
  vergeten…** het uit de lijst. Er wordt geen foto verwijderd, en wat is
  vergeten komt terug als de verzameling weer wordt verbonden.

Een album kopiëren, of het alleen uit deze verzameling verwijderen,
synchroniseert de twee verzamelingen helemaal, niet alleen dat album. **Alleen
uit deze verzameling verwijderen** is grijs in een verzameling die alle albums
bewaart, en als er geen andere verzameling met dit album is verbonden.

## Wat *rangée* uit foto’s berekent

Op een album kunnen vier taken lopen. Elke taak wordt gevraagd op de pagina
Importeren, of later via het menu van een album.

### Kwaliteit en gelijkende foto’s

Dit helpt bij het sorteren als er veel foto’s zijn. Na een serieopname, of een
dag met honderden foto’s, kunnen tien beelden er hetzelfde uitzien, en om de
scherpe te vinden waarop niemand knippert, moet u ze een voor een openen.
*rangée* bekijkt ze eerst allemaal: het groepeert de foto’s die op elkaar
lijken, zet de beste vooraan en toont welke onscherp of te donker zijn of
gesloten ogen tonen. Het is maar een hulp. Het gooit niets weg: u kiest, en
een onscherpe foto is misschien juist die waar u van houdt.

Elke foto wordt gemeten op een verkleinde afbeelding: hoe scherp ze is,
hoeveel ervan te licht of te donker is, en, als er een gezicht wordt
gevonden, hoe scherp de ogen zijn en hoe breed de glimlach. De foto’s van
een album worden daarna met elkaar vergeleken en krijgen 1 tot 5 sterren,
de beste altijd 5.

- Deze sterren worden getekend als een rij van vijf fonkelingen, eerst
  gevuld en dan hol. De sterren die u geeft zijn een rij van vijf harten
  erboven. Ze zijn hol als u er geen hebt gegeven.
- Foto’s van één album die binnen een minuut na elkaar zijn genomen en
  waarvan de afbeeldingen op een kleine verschuiving na overeenkomen, vormen
  een groep **gelijkende foto’s**, en elke foto toont met hoeveel ze zijn
  (`≈ 7`).
- **Groep**, boven de foto’s, zet de foto’s van een groep naast elkaar, elk
  in een kader van dezelfde kleur. De eerste zegt met hoeveel ze zijn. De
  beste komt eerst. Er staat geen andere foto op hun regel. Er wordt niets
  verborgen: u ziet ze allemaal en kiest zelf. Een klik op het label
  selecteert de hele groep, en C vergelijkt die dan. Zonder vinkje blijft
  elke foto op zijn eigen tijd.
- De instellingen hebben een schuifregelaar voor hoe sterk foto’s op elkaar
  moeten lijken.

Wat is gemeten, is op twee plaatsen te zien:

- De sectie **Kwaliteit** van het rechterpaneel heeft een spinnenwebdiagram
  en elf balken, en daarna een histogram van de kleuren. Drie van de balken
  gaan over het gezicht, als er een is: hoe scherp de ogen zijn, hoe open ze
  zijn, en de glimlach. In een groep tellen de meest gesloten ogen: één
  persoon die naar beneden kijkt is genoeg.
- **Kwaliteit**, boven de foto’s, legt hetzelfde over elke foto van de
  lijst, met de kleuren eronder. Elke klik, of Q, gaat van niets naar het
  web, dan naar de balken en dan weer naar niets; het vakje toont welke. Bij
  een foto die alleen is geopend, ook op het volledige scherm, staat het
  linksonder.

Elke balk vergelijkt de foto alleen met het eigen album. De slechtste van
het album heeft een heel klein rood balkje, de beste een volle groene balk.
Daartussen wordt de balk langer en gaat hij van rood naar geel en dan naar
groen. Een balk is geen cijfer: in een album met scherpe foto’s heeft de
minst scherpe toch een rode balk.

Met het web of de balken tonen kleine vierkantjes op de foto wat is gemeten:
één rond elk oog, en één rond de mond van het belangrijkste gezicht. Hun
kleur is die van de balk: rood voor de meest gesloten ogen of de kleinste
glimlach van het album, dan geel, en groen voor de beste. Op een groepsfoto
hebben de ogen van elk gezicht dat duidelijk genoeg is hun vierkantjes. Kies
voor foto’s die zijn geanalyseerd voordat *rangée* vierkantjes tekende, één
keer **Analyseren** en dan **Wat ontbreekt**.

Nog twee balken komen van de foto op ware grootte en van de camera. **Weinig
korrel** kijkt naar de gladde delen van de afbeelding. Hij zegt niets als de
camera korrel moest toevoegen, zoals op film. **Recht** zegt hoeveel graden
de camera scheef hing. Alleen sommige camera’s schrijven dat, zoals de
Fujifilm X-T6. Het wordt alleen getoond en telt nooit mee in de sterren.

Het percentage op de foto, ook in het rechterpaneel, is de **gemiddelde
score**: alle metingen samen, waarbij de scherpte van het onderwerp en de
ogen het meest tellen. De fonkelingen komen daaruit.

Een foto met gelijkende foto’s toont ook de plaats daartussen: `#2/5 · 73 %`
is de op een na beste van vijf. Het percentage zegt hoe goed de foto is
naast alleen die vijf, alle metingen samen.

### Personen zoeken

In elke foto worden gezichten gezocht, en bewaard om ze per persoon te
groeperen. Zie [Personen](#personen).

### Tekst lezen

*rangée* leest wat er op uw foto’s geschreven staat: borden, menukaarten,
affiches, kaartjes. Daarna vindt u een foto terug met een woord dat u erop
zag. Zie [Zoeken](#zoeken).

- Het rechterpaneel toont wat er is gelezen, onder **Tekst in de foto**, met
  een knop om het te kopiëren.
- Deze tekst wordt apart bewaard. Hij komt nooit in uw titels, bijschriften
  of trefwoorden, en ook niet in de XMP-bestanden.
- *rangée* leest talen in Latijnse letters, Chinees en Japans. Andere
  schriften, zoals Koreaans, Arabisch of Russisch, leest het niet.
- Het maakt fouten: een verkeerde letter, een woord in tweeën, kleine of
  onscherpe tekst die wordt gemist. Het zoeken staat enkele verkeerde
  letters toe.
- Het duurt ongeveer 2 seconden per foto. Daarom is het vakje op de pagina
  Importeren in het begin niet aangevinkt. Video’s worden niet gelezen.
- Ook wat er op de foto van een paspoort of een brief staat, wordt vindbaar.
  Het blijft in uw verzamelingen en in uw kopieën.
- Het lezen gebeurt door een klein model in *rangée*, PP-OCRv5, niet door een
  LLM. In onze tests schreven de LLM’s soms woorden die niet op de foto
  stonden.

### Foto’s beschrijven

Een model dat afbeeldingen kan zien, schrijft voor elke foto een titel (enkele
woorden), een bijschrift (één feitelijke zin) en hooguit twaalf trefwoorden.
*rangée* heeft zelf niet zo’n model: het vraagt het aan
[Ollama](https://ollama.com), een apart programma dat modellen op uw computer
uitvoert. De instellingen tonen de modellen van Ollama die een afbeelding
kunnen bekijken. [Zo installeert u het](ai.md#ollama-installeren).

- Alleen een lege titel, een leeg bijschrift en lege trefwoorden worden
  ingevuld: wat u hebt getypt wordt nooit vervangen. Foto’s die zijn
  beschreven voordat *rangée* titels schreef, krijgen er een als u
  **Analyseren › Wat ontbreekt** kiest.
- Foto’s die bijna dezelfde afbeelding tonen, krijgen één beschrijving,
  geschreven voor de scherpste. Dat is strenger dan bij gelijkende foto’s.
- Het model mag alleen woorden van de lijst van Open Images gebruiken:
  ‘belts’ wordt ‘belt’, en een woord dat niet in de lijst staat, vervalt.
  Een woord zonder vertaling wordt in het Engels getoond.
- Het rechterpaneel noemt het model dat een tekst heeft geschreven. Een
  tekst die u hebt gewijzigd, is vanaf dan van u.

### Kiezen wat AI doet

AI doet vier dingen in *rangée*. U kiest welke.

- **Gezichten herkennen**: ze vindt de gezichten in uw foto’s, groepeert de
  foto’s van dezelfde persoon, en ziet een glimlach en open ogen. Dit hoort
  bij *rangée*: er is niets te installeren.
- **Lezen**: ze leest wat er op uw foto’s geschreven staat, zoals een bord
  of een menukaart, zodat u ze daarmee terugvindt. Ook dit hoort bij *rangée*.
- **Begrijpen**: ze bekijkt een foto en vindt de trefwoorden, sorteert de
  trefwoorden die u hebt getypt, begrijpt de zinnen die u in de adresbalk
  typt, helpt u scripts te schrijven, en beantwoordt de vragen van uw
  scripts.
- **Teksten schrijven**: ze schrijft bijschriften, titels en de tekst van uw
  berichten, vertaalt ze, en kan een regel over uw terugblikken schrijven.
  Een AI die begrijpt en schrijft heet een LLM. Ze draait in Ollama, een
  apart programma dat u installeert.

De instellingen bieden onder AI vier keuzes:

- **Alle AI uitschakelen**: AI herkent geen gezichten, leest geen tekst op
  foto’s en schrijft niets. U schrijft bijschriften, trefwoorden en
  berichten zelf.
- **LLM uitschakelen**: AI herkent gezichten en leest de tekst op foto’s,
  maar schrijft niets. U schrijft bijschriften, trefwoorden en berichten
  zelf. Ollama wordt niet gebruikt.
- **LLM inschakelen, maar niet om teksten te schrijven**: AI herkent
  gezichten en leest de tekst op foto’s. Het LLM vindt en sorteert
  trefwoorden, begrijpt wat u in de adresbalk typt, en helpt met scripts. U
  schrijft bijschriften, titels en berichten zelf. Ollama moet geïnstalleerd
  zijn.
- **LLM voor alles inschakelen**: Hetzelfde, en het LLM schrijft ook
  teksten: bijschriften, titels, berichten en de regels van de terugblikken.
  Ollama moet geïnstalleerd zijn.

![Wat AI in rangée doet, volgens uw keuze](ai.svg)

Scherpte, licht, de automatische waardering en gelijkende foto’s werken in
alle vier de gevallen: ze worden berekend, zonder AI. AI uitschakelen wist
niets: namen, bijschriften en trefwoorden blijven.

Wat de uitgeschakelde AI nodig heeft, gaat ook uit. Een kleine tekst eronder
zegt waarom, met een link naar deze keuze. Schakelt u de AI weer in, dan is
alles weer zoals u het had ingesteld, en gaan de wachtende albums verder.

In alle vier de gevallen draait de AI alleen op uw computer. Geen foto en
geen tekst wordt naar een AI op internet gestuurd. Alleen u kunt dat
veranderen, door onder Ollama het adres van een andere computer te typen. De
enige andere uitzondering is [een eigen
AI-assistent](#een-ai-assistent-binnenlaten), als u die naar uw foto’s laat
kijken.

[AI-hulpmiddelen voor *rangée*](ai.md) vertelt hoe u Ollama installeert, uit
welke modellen u kunt kiezen, welke talen ze schrijven en wat de temperatuur
is.

### Vragen, opnieuw doen, wissen

- **Analyseren**, dan **Wat ontbreekt**, boven de foto’s, of de toets A,
  start de vier taken voor de geselecteerde foto’s, of voor alle getoonde
  als er geen is geselecteerd. Alleen wat ontbreekt wordt berekend.
- Een nog niet geanalyseerde foto toont vijf grijze fonkelingen: een klik
  erop analyseert die foto. Zodra de kwaliteit bekend is, krijgen ze de
  accentkleur en zijn er één tot vijf gevuld.
- Een heel album wacht in de wachtrij van het paneel Taken; enkele foto’s
  worden meteen verwerkt.
- **Analyseren** staat ook in het menu van een album en van een foto.
  **Alles opnieuw** en **Resultaten wissen** vragen om welke van de vier
  taken het gaat. **Alles opnieuw** neemt alle getoonde foto’s als er geen
  is geselecteerd; **Resultaten wissen** werkt alleen op geselecteerde
  foto’s.
- **Alle vier**, onder **Alles opnieuw**, doet de vier taken in één keer
  opnieuw. Taken die een uitgeschakelde AI nodig hebben, worden overgeslagen.
- **Resultaten wissen** haalt weg wat *rangée* heeft berekend en bewaart wat
  u hebt gezegd: uw sterren, de teksten die u hebt getypt, de gezichten die
  u een naam hebt gegeven.
- Het rechterpaneel heeft een regel voor elke taak: het resultaat, "Niet
  geanalyseerd", "Wacht op analyse", "Gepauzeerd", of "Wordt geanalyseerd"
  met het tijdstip waarop het klaar zou moeten zijn. Een rechterklik op een
  wachtende regel biedt **Dit album eerst analyseren** aan.

## Personen

Het linkerpaneel heeft een sectie Personen: de personen die u een naam hebt
gegeven, dan de groepen gezichten die op één persoon lijken en die nog
niemand een naam heeft gegeven, dan de gezichten zonder gelijke, dan de
gezichten die u terzijde hebt gelegd.

Een regel opent een pagina met de gezichten:

- **Naam opslaan** geeft de getypte naam aan de geselecteerde gezichten, of
  aan alle gezichten op de pagina als er geen is geselecteerd. Door de naam
  van iemand anders te geven worden de twee één persoon.
- Gezichten die lijken op iemand die u een naam hebt gegeven, worden op de
  pagina van die persoon getoond met een "?". Niets krijgt een naam zonder
  u: **Ja, dat klopt** geeft ze de naam, **Nee, dat klopt niet** stuurt ze
  voorgoed terug.
- **Terzijde leggen** is voor wat geen gezicht is, of voor personen die u
  geen naam wilt geven; **Terugnemen** maakt dat ongedaan.
- **Foto’s** toont de foto’s van de persoon.
- Een rechterklik op een gezicht biedt hetzelfde aan, plus **De foto tonen**
  en **De foto markeren voor de prullenbak**.
- Een rechterklik op een regel van de sectie Personen biedt **Hernoemen…**,
  **Samenvoegen met…** en de rest aan voor alle gezichten ervan.

Het deel Personen van het rechterpaneel doet het ook, voor de geselecteerde
foto: typ naast elk gevonden gezicht de naam en druk op Enter. Namen die u
al gebruikt worden tijdens het typen aangeboden; een lege naam haalt hem
weg. Als *rangée* het gezicht denkt te kennen, vraagt het dat.

Wat u zegt wordt meteen gebruikt:

- Elk gezicht dat u een naam geeft of bevestigt, helpt *rangée* die persoon te
  kennen. Vanaf vijf gezichten moet een ander gezicht er evenveel op lijken
  als die gezichten op elkaar lijken.
- Een geweigerd gezicht houdt ook de gezichten weg die er meer op lijken dan
  op die persoon.

Beperkingen: twee personen die op elkaar lijken kunnen in één groep
terechtkomen; een gezicht dat ver weg is, verborgen is of van achteren is
gezien, wordt niet gevonden; een foto die naar een ander album is
verplaatst, wordt daar opnieuw bekeken, en de namen van de gezichten erop
gaan verloren.

## Plaatsen en de landkaart

- Als een foto vermeldt waar ze is gemaakt, bergt *rangée* haar op onder haar
  land en haar plaats. Het vindt die zelf, tussen de 160.000 plaatsen die worden
  meegeleverd: er wordt niets verstuurd en er is geen verbinding nodig.
- Ook een eenvoudige kaart wordt met *rangée* meegeleverd: landen, grotere
  steden, grote wegen en rivieren, in uw taal. Niemand komt te weten welke
  plaatsen u bekijkt.
- Wilt u meer plaatsen en wegen zien, druk dan op **De gedetailleerde kaart
  downloaden**, onder **Plaatsen** in de instellingen. Ze is ongeveer 65 MB
  groot en werkt daarna ook zonder internet. Veel camera’s schrijven niet op
  waar een foto is gemaakt: geldt dat voor de uwe, dan hebt u de kaart niet
  nodig. **De gedetailleerde kaart verwijderen** brengt u terug naar de
  eenvoudige.
- Om de straten te zien en de wijk of het dorp te noemen, zet u **De online
  kaart en plaatsnamen gebruiken** aan in de instellingen. De landkaart komt dan
  van OpenStreetMap, en een plaatsnamendienst geeft de namen. Plaatsen die al
  een naam hebben, houden die.
- De **Landkaart** toont de foto’s waar ze zijn gemaakt. Foto’s die dicht
  bij elkaar liggen delen een cirkel die zegt met hoeveel ze zijn; een klik
  opent de plaats.
- Een foto **zonder positie** krijgt bij het importeren de positie van de
  foto die er in tijd het dichtst bij ligt (standaard hooguit een uur), en
  wordt gemarkeerd als foto met een geleende positie.
  Waarom: veel camera’s krijgen hun positie van uw telefoon, via Bluetooth.
  Die verbinding valt soms een tijdje weg: enkele foto’s hebben dan geen
  positie, terwijl de foto’s vlak ervoor en vlak erna de juiste hebben.
  Lenen vult die gaten.
- Foto’s die al in de verzameling staan en er een zouden kunnen lenen, staan
  onder **Kunnen lenen**: accepteer voor alle of één voor één, weiger, of stel
  de positie in door coördinaten of een plaatsnaam te typen.
- Posities worden in de eigen bestanden van *rangée* geschreven, nooit in de
  foto’s.

## Camera’s

Bij het importeren bewaart *rangée* wat elke foto vermeldt over de camera, het
objectief, de brandpuntsafstand, het diafragma, de belichtingstijd, de ISO en
de flits. Het linkerpaneel heeft een sectie Camera’s: elke camera met haar
foto’s; zo worden foto’s van een telefoon onderscheiden van die van een camera.
Onder elke camera staan haar objectieven. Albums die zijn geïmporteerd voordat
dit werd bewaard, worden één keer gelezen, wanneer hun verzameling wordt
geopend.

## Zoeken

Typ in het locatieveld. Meerdere termen beperken het resultaat: een foto
moet aan alle termen voldoen.

- `stars:4` (precies 4), `stars:4+` (4 of meer), `stars:0` (geen).
- `label:red`, of `yellow`, `green`, `blue`, `purple`, `none`.
- `person:Lou`, of `person:"Sarah B."`.
- `camera:x-t4`, `camera:none`, `lens:23mm`, `lens:none`.
- `iso:400`, `iso:3200+`, `iso:100-400`.
- `focal:23-35`, `aperture:2.8`, `exposure:1/250`, `flash:yes`.
- `date:2024`, `date:2024-07`, `date:2024-07-14`, of van de ene tot de
  andere: `date:2023-2024`, `date:2024-06..2024-08`.
- `place:Paris`: het land, de stad of de wijk, of een deel van de naam.
- `text:miyako`: alleen wat op de foto zelf geschreven staat. Hoofdletters
  en accenten tellen niet. In een woord van 6 letters of meer mag één letter
  verkeerd gelezen zijn, vanaf 9 letters twee. Aanhalingstekens houden
  meerdere woorden bij elkaar: `text:"mon cher Watson"`.
- `kind:video` voor alleen video’s, `kind:photo` voor al het andere.
- Gewone woorden vinden de foto’s die het woord als trefwoord hebben, of in
  hun titel, hun bijschrift, de naam van iemand die erop staat of de tekst
  op de foto. Aanhalingstekens houden meerdere woorden bij elkaar. Een
  trefwoord wordt gevonden in uw taal en in het Engels.

Hoofdletters en accenten tellen niet: `heloise` vindt de foto’s van Héloïse,
en `cafe` die van een café. Zijn zowel een Zoe als een Zoé benoemd, dan
houdt `person:` ze uit elkaar.

Een zoekopdracht is een pagina als elke andere: er kan een bladwijzer voor
worden gemaakt.

### Een zin typen

Met het LLM ingeschakeld leest de adresbalk ook zinnen: vier woorden of
meer, of een vraag die eindigt met een vraagteken. **Vraag het de AI** staat
dan bovenaan de lijst, en Enter kiest het. Een schakelaar in de
instellingen, onder AI, zet dit uit.

“foto’s van Amélie in Parijs in 2024” wordt de zoekopdracht `person:Amélie
date:2024 place:Parijs`. De adresbalk toont die: u ziet wat er is begrepen
en kunt het verbeteren. Woorden die geen enkele foto heeft, worden
weggelaten, en de onderste balk noemt ze.

“hoe maak ik een back-up?” krijgt een kort antwoord, geschreven op basis van
deze documentatie, met een knop die de juiste pagina van *rangée* opent en een
andere die de documentatie daar opent. Het model maakt fouten: lees bij
twijfel de documentatie.

Het model voor berichten leest de zin. Het draait op uw computer, net als
alle AI van *rangée*.

## Andere software

### Een foto elders openen

In de instellingen kiest u wat een dubbelklik doet, en welk geïnstalleerd
programma een raw-bestand ontwikkelt, een foto bewerkt of een foto toont.

### XMP-bestanden

Wat u over een foto zegt (sterren, kleurlabel, titel, bijschrift,
trefwoorden, namen van personen) wordt bewaard in een standaard XMP-bestand
ernaast, dat andere software kan lezen. Als een ander programma zijn eigen
XMP-bestand voor een foto bijhoudt, toont het rechterpaneel wat daarin
staat, en een instelling bepaalt wat *rangée* ermee doet: aanvullen wat de
foto niet heeft, het nieuwste bestand laten winnen, of alleen tonen. *rangée*
schrijft nooit in het bestand van het andere programma.

### Bewerkte kopieën

Een kopie die door een ander programma is geëxporteerd, wordt bij haar foto
gegroepeerd als ze in `exported/` of `darktable_exported/` binnen de map
van de foto staat en de naam van de foto heeft. De weergave toont eerst de
bewerkte kopie; de toets E gaat naar de volgende versie, met de foto van de
camera als laatste.

### Renderen met darktable

Als darktable bewerkingen voor een foto bijhoudt en er geen kopie is
geëxporteerd, heeft de weergave een knop die darktable om een JPEG op
volledige grootte met die bewerkingen vraagt. Uw darktable, de instellingen
en de bestanden ervan blijven onaangeroerd.

## Scripts

Een script is een klein programma dat u schrijft, in de taal Lua, om met
veel foto’s hetzelfde te doen. Het kan hun hartjes, label, titel,
bijschrift, trefwoorden en album wijzigen, en ze markeren voor de
prullenbak. Het verwijdert nooit een foto en wijzigt nooit het bestand van
een foto.

![Wat een script in rangée kan, en hoe](scripts.svg)

### Een script gebruiken

**Instellingen**, **Scripts** toont uw scripts. Er staan drie voorbeelden om
mee te beginnen. **Nieuw script** maakt er een, en **Bewerken** opent het:
zie [De scripteditor](#de-scripteditor).

- Zet een script aan, selecteer foto’s, klik met de rechtermuisknop en kies
  het onder **Scripts**.
- **Toets** geeft het een toets: F7, F9 of F12, alleen of met Shift of Ctrl.
- **Na elke import** start het op de foto’s die net zijn geïmporteerd.

*rangée* toont u eerst de lijst van wat er zou veranderen. Er wordt niets
geschreven totdat u **Foto’s wijzigen** kiest. Met **ongedaan maken**, in de
onderste balk, wordt alles weer zoals het was, totdat u iets anders wijzigt.

Een script dat te lang duurt, kan in het paneel Taken worden gestopt. De
fouten ervan komen in het Logboek en bij de bel.

### Een script schrijven

Een script wordt één keer uitgevoerd voor elke foto, die `image` heet:

```lua
if image.rating == 5 then
    image.green = true
    image:attach_tag("best")
end
```

De namen zijn die van darktable, overal waar darktable hetzelfde heeft. Een
script voor darktable werkt hier niet zonder aanpassing.

De [Lua-naslag](lua-reference.md) legt elk woord uit dat een script kan
gebruiken, met een voorbeeld. In de toepassing staat hij naast deze
handleiding, boven in het venster.

- Om te lezen en te schrijven: `image.rating`, `image.title`,
  `image.description` (het bijschrift), en de labels `image.red`,
  `image.yellow`, `image.green`, `image.blue`, `image.purple`.
- Alleen om te lezen: `image.filename`, `image.album`, `image.people`,
  `image.country`, `image.city`, `image.latitude`, `image.longitude`,
  `image.exif_datetime_taken`, `image.exif_model`, `image.exif_lens`,
  `image.marked`.
- Trefwoorden: `image:attach_tag("…")`, `image:detach_tag("…")`,
  `image:has_tag("…")`, `image:get_tags()`.
- Album en prullenbak: `image:move_to("…")`, `image:mark()`,
  `image:unmark()`.
- Een vraag aan het LLM: `image:ask("…", {"…", "…"})`.
- `print("…")` schrijft een regel in het Logboek.

### De scripteditor

**Nieuw script** en **Bewerken** openen het script in een eigen venster.

- Aan één kant staat alles wat een script kan gebruiken, als een boom: de
  foto, haar trefwoorden, haar album, en de taal Lua. Een klik op een woord
  legt het uit, met een voorbeeld. Een dubbelklik schrijft het in het
  script.
- **Proberen** toont wat het script zou veranderen aan de foto’s die in
  *rangée* zijn geselecteerd. Er wordt niets geschreven en geen ander
  programma gestart. Een fout wordt met haar regel getoond.
- **Opslaan** bewaart het script. Er verandert geen foto.
- **Ongedaan maken**, **Opnieuw** en een zoekveld zijn er ook. **In een
  andere editor openen** opent het script in de teksteditor van uw computer.

Een LLM kan helpen, als u het [hebt ingeschakeld](#kiezen-wat-ai-doet):

- **Vragen**: zeg in uw eigen woorden wat het script moet doen, of wat eraan
  moet veranderen.
- **Verbeteren**: het verbetert de fout van de laatste poging.
- **Uitleggen**: het zegt in eenvoudige woorden wat het script doet.

U ziet wat het in het script zou veranderen, en drukt dan op **Accepteren**
of **Weigeren**. Het start nooit een script en slaat er nooit een op, en het
ziet uw foto’s nooit. Het maakt fouten: probeer het script zodra u het hebt
geaccepteerd. Een groter model schrijft vaak betere scripts: kies het onder
**Instellingen**, **AI**, **Model voor scripts**.

### Het LLM iets vragen over een foto

Een script kan een vraag over een foto stellen, en het antwoord gebruiken:

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
image.description = image:ask("Describe this photo in one sentence.") or image.description
```

- **Met een lijst van antwoorden** is het antwoord er altijd een uit de
  lijst. Geef antwoorden waarvan er maar één waar kan zijn: voor een huis in
  een veld zijn “gebouw” en “landschap” allebei waar.
- **Zonder lijst** is het antwoord een tekst, in de taal van de vraag.
- **Voor een video** is het antwoord `nil`, dat wil zeggen niets: er is geen
  beeld om te tonen. In het voorbeeld houdt `or image.description` het
  bijschrift dan zoals het is.

Het LLM moet [ingeschakeld](#kiezen-wat-ai-doet) zijn. Met **LLM
inschakelen, maar niet om teksten te schrijven** worden alleen de vragen met
een lijst beantwoord.

Het model dat naar foto’s kijkt, antwoordt. Het krijgt een kleine kopie van
de foto. Elke vraag duurt enkele seconden: voor 1.000 foto’s een half uur of
langer. U kunt het script op elk moment stoppen in het paneel Taken. Als
Ollama niet meer antwoordt, stopt het script, en er wordt niets geschreven.

Een LLM maakt fouten: lees de lijst met wijzigingen voordat u akkoord gaat.

### Andere programma’s starten

Een script kan vragen een ander programma te starten, zodra u voor dat
script **Andere programma’s laten starten** hebt aangezet:

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

Het programma krijgt een kopie van de foto, nooit de foto zelf, en de kopie
wordt daarna verwijderd. *rangée* kan niet voorkomen en niet ongedaan maken
wat een programma elders op de computer doet: sta het alleen toe aan een
script dat u vertrouwt. In de Flatpak vindt een script alleen de programma’s
die erin zitten.

### Vanuit een terminal

Een script kan ook zonder het venster worden gestart:

```
rangee --run green-label --on "date:2026 stars:5"
```

Een script wordt aangeduid met zijn bestand of zijn naam. Na `--on` komt een
zoekopdracht, zoals bij [Zoeken](#zoeken). `--library FOLDER` neemt een andere
verzameling dan de importverzameling. De wijzigingen worden getoond, en er
wordt een vraag gesteld voordat er iets gebeurt. *rangée* moet gesloten zijn,
en deze wijzigingen kunnen in *rangée* niet ongedaan worden gemaakt.

## Een AI-assistent binnenlaten

Een AI-assistent is een eigen programma waarmee u praat. Hij kan in *rangée*
kijken om u te antwoorden: “toon me mijn beste foto’s van afgelopen zomer”.
Hij moet MCP kennen, de gemeenschappelijke taal tussen assistenten en andere
programma’s.

**MCP staat standaard uit.** U moet het eerst aanzetten, in
**Instellingen**, **AI**: tot dan ziet geen enkele assistent iets.

[AI-hulpmiddelen voor *rangée*](ai.md#mcp-instellen) vertelt hoe u MCP aanzet,
wat de assistent mag zien en wijzigen, wat u hem kunt vragen, en hoe u er een
gebruikt die op uw computer blijft.

## Delen op Immich

*rangée* kan foto’s naar een [Immich](https://immich.app/)-server van u
sturen. Er wordt niets verzonden tenzij u op Delen drukt en bevestigt.

Delen staat los van bewaren. Een plaats waar foto’s worden gedeeld, bevat
kopieën om te tonen: het is geen verzameling van u en geen back-up, en *rangée*
haalt uw foto’s er nooit van terug.

### Instellen

Druk in de instellingen, onder Accounts, op **Account toevoegen** en kies
Immich. Geef het adres van de server op en een sleutel die in Immich is
gemaakt, in de instellingen van uw account. Geef de sleutel deze rechten en
geen andere:

- `asset.upload`: vraagt de server welke bestanden die al heeft, en
  verzendt de andere.
- `album.read`: zoekt het album dat u hebt genoemd.
- `album.create`: maakt dat album aan als er geen met die naam is.
- `albumAsset.create`: zet de verzonden foto’s in het album.
- `stack.create`: stapelt het raw-bestand onder zijn afbeelding.
- `asset.read`, `asset.view`, `asset.statistics`: optioneel, zodat de
  startpagina de nieuwste foto’s van de server kan tonen en tellen.

*rangée* vraagt de server of die de sleutel aanneemt, en zet de sleutel dan in
de sleutelbos van de computer, nooit in de verzameling met de foto’s.

U kunt meerdere accounts toevoegen, op verschillende servers of op dezelfde.
Twee accounts op dezelfde server hebben verschillende namen nodig, en *rangée*
kan niet zien welk van de twee een foto heeft ontvangen. De startpagina heeft
een kaart voor elk account. Wat bij het delen wordt voorgesteld, stelt u in
onder Delen, bij **Immich**.

### Foto’s delen

Selecteer foto’s, druk op **Delen** en kies het account onder Immich. Of doe
hetzelfde via **Delen** in het menu van een album. Zonder geselecteerde foto
neemt delen op Immich alle getoonde foto’s. Het venster toont de albums van
Immich, het laatst gemaakte eerst: kies er een, typ de naam van een nieuw
album, of "Geen album" voor alleen de tijdlijn. Het vraagt ook of de
raw-bestanden moeten worden verzonden: de instellingen zeggen onder Delen of
dat vakje bij het begin is aangevinkt. Met elk bestand gaat mee wat u over de
foto hebt gezegd: het bijschrift, de sterren, de trefwoorden en de namen van
de personen.

Foto’s die voor de prullenbak zijn gemarkeerd, of erin liggen, worden nooit
gedeeld.

Een bestand dat de server al heeft, wordt niet opnieuw verzonden. Met een
watermerk stuurt elke keer delen nieuwe kopieën. Hebt u een foto na het delen
bewerkt, dan wordt de nieuwe versie op de oude gestapeld, en op de server wordt
niets verwijderd. Een gedeelde foto draagt een "↑", en het rechterpaneel heeft
een link naar de foto op de server. Elke link blijft bewaard. Een foto die op
meerdere plaatsen is gedeeld, of meerdere keren op dezelfde, toont ze allemaal
in het rechterpaneel, de nieuwste eerst.

Beperkingen: video’s worden niet verzonden; het bijschrift, de sterren, de
trefwoorden en de namen die u wijzigt nadat een foto is verzonden, worden
niet opnieuw verzonden; een foto die aan de ene kant is verwijderd, wordt
aan de andere kant niet verwijderd.

## Delen op Pixelfed

*rangée* kan enkele foto’s delen in een bericht op
[Pixelfed](https://pixelfed.org/), waar mensen elkaars foto’s volgen. Er
wordt geen foto en geen tekst verstuurd zolang u niet op Delen drukt en
bevestigt. Alleen de naam van de plaats gaat weg als het venster opent, om
die op uw server te zoeken.

### Uw account verbinden

Druk in de instellingen, onder Accounts, op **Account toevoegen** en kies
Pixelfed. Typ het adres van uw Pixelfed-server, zoals
`https://pixelfed.social`, en druk op **Verbinden**. Uw browser opent die
server. Geef daar toestemming: *rangée* verbindt dan vanzelf. *rangée* ziet uw
wachtwoord nooit. De sleutel die de server geeft, blijft in de sleutelbos
van de computer. **Verwijderen**, onder Accounts, haalt hem eruit.

U kunt meerdere accounts toevoegen. Meld u voor een tweede op dezelfde
server eerst in uw browser af bij het eerste: anders geeft de server opnieuw
hetzelfde account, en dat zegt *rangée* dan.

### Foto’s delen in een bericht

Selecteer foto’s, druk dan op **Delen** en kies het account onder Pixelfed.
Een venster vraagt:

- De tekst. Een model schrijft een korte uit de bijschriften van de foto’s
  en de naam van hun album. Zonder model zijn het hun titels en
  bijschriften. Uw trefwoorden volgen als hashtags: haal het vinkje weg bij
  die u niet wilt.
- Een beschrijving van elke foto, voor blinde mensen. Die begint met het
  bijschrift. De pijlen veranderen de volgorde van de foto’s.
- Waarmee elke foto is gemaakt: camera, lens, brandpunt, diafragma, tijd,
  ISO, belichting, flits en de software van de bewerking. Het wordt uit het
  bestand ingevuld. Verander of leeg wat u wilt, of haal het vinkje weg bij
  **De camera en de instellingen vermelden**.
- De plaats. Als de foto’s zeggen waar ze zijn gemaakt, en *rangée* de naam
  van de plaats kent, wordt die op uw server gezocht en ingevuld. Kies
  **Geen plaats** om niets te zeggen.
- Wie het bericht kan zien: iedereen, iedereen met de link, of alleen uw
  volgers. Een bericht voor iedereen met de link is niet privé: het is
  zonder account te zien.
- Of het bericht alleen op uw server blijft, de taal, wie het kan citeren,
  of het gevoelig is, en of reacties zijn toegestaan of beschermd.
  Beschermde reacties worden pas getoond als u ze toelaat.

Het model schrijft de tekst als het venster opent. De **pijl met de klok
mee** laat het een andere schrijven, zo vaak u wilt. De **pijl tegen de klok
in** gaat naar de vorige tekst, zonder grens. Daarna gaat de pijl met de
klok mee eerst door de al geschreven teksten, en vraagt pas na de laatste om
een nieuwe. Het **vierkant** beëindigt het wachten en laat de teksten zoals
ze zijn. Lees en verbeter wat een model schreef voordat u deelt.

De instellingen hebben onder Delen een **Taal van uw berichten**. Is het
niet die van uw bijschriften, dan vertaalt het model ook de beschrijvingen.
Kies in het venster een andere taal en de teksten worden daarin opnieuw
geschreven. Antwoordt het model niet, dan blijven de teksten zoals ze zijn
en zegt het venster waarom. Uw foto’s houden hun bijschriften.

De server krijgt een JPEG-kopie van elke foto, verkleind als ze te zwaar
voor hem is. De kopie zelf zegt niet waar, wanneer, wie of welke camera:
alleen wat u in het venster ziet wordt verstuurd, en uw naam als u daarom
vraagt. Een oudere server mist sommige van deze keuzes: ze zijn grijs. Uw
bestanden veranderen niet.

Elke server zegt hoeveel foto’s en tekens hij per bericht aanneemt: het
venster zegt het u voordat er iets wordt verstuurd. Een bericht wordt met al
zijn foto’s gemaakt of helemaal niet.

Een gedeelde foto draagt een “↑”, en het rechterpaneel leidt naar het
bericht. Elke link blijft bewaard. Een foto die op meerdere plaatsen is
gedeeld, of meerdere keren op dezelfde, toont ze allemaal in het
rechterpaneel, de nieuwste eerst.

Grenzen: video’s worden niet verstuurd; *rangée* verandert of verwijdert geen
bericht. Dit is tot nu toe op één echte Pixelfed-server geprobeerd.

## Een album delen als webpagina

*rangée* kan van een album, of van foto’s die u kiest, een webpagina maken en
u een link geven om te versturen. Wie de link opent, ziet de foto’s in een
browser, zonder account en zonder app.

- **Wie de link heeft, ziet de foto’s.** Er is geen wachtwoord. De link is
  niet te raden, behalve als u de willekeurige letters weglaat. Maar wie hem
  heeft, kan hem doorgeven en de foto’s bewaren.
- **Deze foto’s zijn niet versleuteld**, anders dan de back-up: het bedrijf
  dat ze bewaart, zou ze kunnen bekijken.
- **De link werkt tot u het delen stopt.** Dan worden de kopieën verwijderd
  die *rangée* online heeft gezet, niet die welke anderen hebben bewaard.

### Kiezen waar gedeelde albums heen gaan

Vooraf hoeft u niets te kiezen. **Delen** toont alle plaatsen waar u kunt delen,
onder Webpagina, Immich, Pixelfed en Wikimedia Commons: u kiest er elke keer
een. Elk van uw accounts, S3, SFTP, FTPS of FTP, kan gedeelde albums bevatten,
ook dat van uw back-up. U voegt ze toe onder Accounts.

- **Uw S3**: de links beginnen met het adres dat het bedrijf geeft. Het best is
  een container alleen voor gedeelde albums, met Versioning uit: wat u niet meer
  deelt, wordt dan echt verwijderd. Een back-up heeft Versioning juist nodig: in
  dezelfde container is wat u niet meer deelt niet meer te zien, maar het wordt
  bewaard en u blijft ervoor betalen. Laat bij OVH de gebruiker van uw sleutels
  de container beheren: anders kan niemand de foto’s openen. De naam van de
  container staat in de links: kies er een die niets persoonlijks zegt.
- **SFTP, FTPS en FTP**: de links beginnen met het webadres van het account.
  Bewerk het account om het te wijzigen.

Om een account op een server te testen, bewerkt u het en drukt u op
**Testen**: *rangée* verstuurt een heel kleine pagina, bekijkt die zoals
iedereen dat zou doen, en haalt ze weer weg. Een server zegt niet wat uw
abonnement toestaat: typ het onder **Ruimte die uw abonnement toestaat**,
bijvoorbeeld 100 MB. *rangée* trekt af wat het er zelf heeft gezet, zegt wat er
vrij is, en waarschuwt voor een back-up of een gedeeld album dat niet zou
passen. De andere bestanden van uw website telt het niet mee.

### Een album of enkele foto’s delen

Open in het menu van een album **Delen** en kies het account onder Webpagina.
Of selecteer foto’s en doe hetzelfde met de knop **Delen**: is er geen foto
geselecteerd, dan worden alle getoonde foto’s genomen. Een venster vraagt:

- De titel van de pagina, en een regel tekst als u wilt.
- Het adres van de pagina: de woorden waaruit de link bestaat.
  **Willekeurige letters toevoegen** zet er tien letters achter, en is in
  het begin aangevinkt. Zonder die letters kan iedereen de link raden en de
  foto’s zien.
- Wat de pagina toont: de datums, de titels en bijschriften, en de plaatsen.
  In het begin is alles aangevinkt. Plaatsen kunnen tonen waar u woont: haal
  het vinkje weg als u dat liever hebt.
- **Een kaart toevoegen**, zodat men in één oogopslag ziet waar u was. Ze komt na
  de foto’s, met een speld voor elke plaats, en de namen van de plaatsen eronder.
  Dit is in het begin niet aangevinkt. Is het vakje grijs, dan zegt geen foto
  waar ze is gemaakt, of is er geen plaats in de buurt. Het venster toont de
  kaart voordat u haar deelt.
- Of de pagina knoppen heeft om een foto te downloaden, of allemaal in een
  ZIP-bestand. Dat bestand maakt de browser van de bezoeker: het neemt geen
  ruimte in op de website. Dit is in het begin niet aangevinkt.
- De licentie, de tekst, het watermerk, de maximale grootte en de
  JPEG-kwaliteit: zie [Licentie, tekst en watermerk op gedeelde
  foto’s](#licentie-tekst-en-watermerk-op-gedeelde-fotos). De licentie staat
  ook onderaan de pagina.

Het venster zegt hoe groot de kopieën zijn, en hoeveel ruimte er vrij is als
u hebt getypt wat uw abonnement toestaat, voordat u op **Delen** drukt.
Daarna verstuurt *rangée* ze en toont het de link, met een knop om hem te
kopiëren en een om hem te openen. Alleen JPEG-kopieën worden verstuurd. De
bestanden zeggen niet waar of wanneer ze zijn gemaakt, en ook niet met welke
camera: alleen de pagina zegt het, als u dat vraagt.

Op de pagina kan men een foto groot openen en een diavoorstelling afspelen.
De titel, het bijschrift, de datum en de plaats van een foto zijn eerst
verborgen: de knop **i**, op de grote foto, toont ze, bij aanwijzen of met
een klik. De pagina is in de taal van wie ze bekijkt als dat een van de zes
van *rangée* is, anders in het Engels. Ze laadt niets van andere websites en
telt haar bezoeken niet. Ze vraagt zoekmachines om haar niet op te nemen.
Onderaan leidt een link naar de website van *rangée*.

De pagina zegt nooit de exacte plek van een foto: alleen de naam van de plaats,
of van het land als er geen plaats in de buurt is. De spelden van de kaart staan
in het midden van de plaatsen. *rangée* tekent de kaart zelf, als een afbeelding
die naast de foto’s staat: er komt niets van een andere website. Een klik op de
kaart, of op de naam van een plaats, opent OpenStreetMap. In de instellingen,
onder **Plaatsen**, kunt u een gedetailleerde kaart downloaden: de afbeelding
toont dan meer wegen en plaatsen.

Grenzen: video’s en raw-bestanden worden niet verstuurd. Foto’s die voor de
prullenbak zijn gemarkeerd, of erin zitten, worden nooit gedeeld.

### Een album bijwerken, en het delen stoppen

U vindt uw gedeelde albums op drie plaatsen:

- Op de startpagina heeft elk account met gedeelde albums een kaart, met vier
  van de foto’s. Een klik erop toont alle albums die daar zijn gedeeld, welke
  verzameling hun foto’s ook bevat.
- Het rechterpaneel van een album zegt waar het is gedeeld, ook als de
  verzameling niet verbonden is.
- De instellingen, onder Delen, bij **Webpagina**, tonen de albums die vanuit
  de open verzamelingen zijn gedeeld.

Een andere computer kent deze albums zodra die een verzameling heeft gelezen
waarin ze staan genoteerd. Er zijn drie knoppen:

- **Bewerken…** wijzigt de titel, de tekst, het adres en wat de pagina toont,
  of haalt foto’s weg. De verzameling van de foto’s is niet nodig. Na een
  wijziging van het adres toont de oude link niets meer, behalve als u **De
  oude link naar de nieuwe laten leiden** aanvinkt.
- **Bijwerken…** verstuurt wat sindsdien is veranderd, zoals nieuwe foto’s, en
  laat u de licentie, de tekst, het watermerk en de grootte wijzigen. De
  verzameling van de foto’s is nodig. De link blijft dezelfde. Niets wordt
  vanzelf bijgewerkt.
- **Niet meer delen…** verwijdert de pagina en de kopieën online. De link
  toont dan niets meer.

Voor alle drie moet *rangée* het account kunnen bereiken waar het album staat.
Bent u uw sleutels of uw wachtwoord kwijt, verwijder de foto’s daar dan
zelf, op de website van het bedrijf.

## Licentie, tekst en watermerk op gedeelde foto’s

De foto’s die u op Immich, op Pixelfed of als webpagina deelt, kunnen zeggen
wie ze heeft gemaakt, wat anderen ermee mogen doen en waar elke kopie is
gedeeld. De instellingen, onder Delen, hebben deze keuzes voor elke plaats. In
het begin staan de licentie, de tekst en het watermerk uit. Foto’s houden hun
volle grootte, behalve in albums die als webpagina worden gedeeld: 2048 pixels.
Het venster om te delen begint ermee, laat u ze voor die keer veranderen en
toont de foto zoals ze gedeeld wordt. De foto’s van uw verzameling worden nooit
gemerkt.

- **Licentie**: alle rechten voorbehouden, CC0 of een van de zes licenties
  van Creative Commons, met de naam van de maker. Ze staat in de
  JPEG-bestanden die verstuurd worden en, op Pixelfed, ook aan het einde van
  de tekst. Websites halen vaak weg wat in bestanden staat. Voor kopieën die
  al gedeeld zijn, kunt u een licentie niet intrekken.
- **Tekst op de foto**: wat u typt, zoals “Voor Anna”, “Concept” of uw naam.
  Laat leeg om niets te schrijven. Alle foto’s die samen worden gedeeld,
  krijgen dezelfde tekst.
- **Positie, lettertype, grootte, kleur en dekking** van de tekst. Er zijn zes
  posities, boven of onder. Het lettertype is er een van uw computer. De
  grootte is de breedte van de tekst, in procent van de breedte van de foto. De
  kleur is in het begin automatisch: licht op een donkere foto, donker op een
  lichte. De foto in het deelvenster toont elke wijziging.
- **Onzichtbaar watermerk**: niemand ziet het, en het vertelt waar een kopie is
  gedeeld. Het zit nog in de meeste kopieën die verkleind of bijgesneden zijn
  of een schermafbeelding zijn. Elke foto krijgt een nieuw, elke keer dat ze
  gedeeld wordt.
- **Maximale grootte**: het grootste aantal pixels van de langste zijde.
  Kies uit de lijst, of **Overig** om uw eigen aantal te typen. Een kleinere
  foto wordt nooit vergroot.
- **JPEG-kwaliteit**, in procent: een lagere weegt minder en toont meer
  fouten. In het begin is ze 95 op Immich, 90 op Pixelfed en 88 voor een
  webpagina. Op Immich telt ze alleen als er kopieën worden verstuurd in
  plaats van uw bestanden. Na een wijziging verstuurt de volgende bijwerking
  van een gedeeld album al zijn foto’s opnieuw.

De naam die bij de licentie hoort, is die welke uw camera of een ander
programma in elke foto heeft geschreven. Een foto zonder naam krijgt de naam
uit de instellingen, of uit het deelvenster. Hebben samen gedeelde foto’s
meerdere makers, dan noemt de webpagina of de tekst van het bericht ze
allemaal. Op Wikimedia Commons typt u de maker zelf.

Met een tekst, een watermerk of een kleinere grootte krijgt Immich JPEG-kopieën
in plaats van uw bestanden, zonder de raw-bestanden. Met een watermerk wordt
een foto die u opnieuw deelt opnieuw verstuurd, als nieuwe kopie. In een album
dat als webpagina is gedeeld, houdt elke foto haar watermerk.

### Een watermerk controleren

U vindt een van uw foto’s op een website en vraagt u af waar die vandaan is
gehaald. Klik op **Delen** en dan op **Watermerk controleren…**.

Geef de afbeelding aan *rangée*, of een schermafbeelding ervan:

- sleep die naar het venster;
- of kopieer die ergens anders en klik op **Plakken**;
- of sla die op en klik op **Afbeelding kiezen…**.

*rangée* toont welke foto het is, waar u die kopie hebt gedeeld en wanneer.
Alles gebeurt op uw computer.

Grenzen: er wordt alleen gezocht tussen de foto’s die vanuit de open
verzamelingen zijn gedeeld. Een kopie zonder watermerk wordt ook herkend, maar
dan kan *rangée* alleen alle plaatsen noemen waar u de foto hebt gedeeld. Een
heel klein stuk van een foto, of een sterk veranderde kopie, wordt misschien
niet herkend.

## Verifiëren, en de gezondheid van schijven

### Verifiëren

**De verzamelingen verifiëren**, op de startpagina, leest elk bestand opnieuw
en vergelijkt het met de controlesom die bij het importeren is vastgelegd. Kies
alle open verzamelingen, een ervan of één album. Beschadigde, ontbrekende en
onbekende bestanden worden in het Logboek vermeld. Een hele verzameling duurt
uren; een controle kan worden gestopt en hervat.

### Gezondheid van uw schijf

Wanneer een verzameling wordt geopend, en daarna elk uur, leest *rangée* wat
haar schijf over zichzelf meldt en toont het dat op de kaart van de
verzameling. Het waarschuwt wanneer de schijf een naderend defect meldt,
wanneer ze meer beschadigde gebieden heeft dan voorheen, of wanneer de laatste
zelftest een fout vond, en opnieuw vóór een import naar die verzameling.

### Gezondheidsrapporten

**Gezondheidsrapporten…**, onder **Meer** op de kaart van een verzameling,
opent de rapporten ervan en maakt een nieuw rapport. Voor een verzameling is
dat het volledige rapport van de schijf (het systeem vraagt om het
beheerderswachtwoord). Een geheugenkaart geeft geen gezondheidsgegevens en
wordt daarom gelezen: alle bestanden erop, of de hele kaart. Het rapport meldt
wat niet kon worden gelezen en de leessnelheid. Er wordt niets op de kaart
geschreven.

### Snelheidstest

**Snelheidstest**, onder **Meer** op de kaart van een verzameling of een
geheugenkaart, meet hoe snel die is. Elk resultaat wordt bij de
gezondheidsrapporten bewaard en zegt hoe lang 64 GB aan foto’s zou duren. Is de
snelheid sinds de eerste test gehalveerd, dan zegt het rapport dat: de schijf
of de kaart is misschien aan het slijten.

- **Een verzameling**: *rangée* schrijft een tijdelijk bestand van hoogstens
  1 GB, leest het terug en verwijdert het, in hoogstens 30 seconden. Uw foto’s
  worden niet aangeraakt. Er is 5 GB vrije ruimte nodig. Bij een NAS telt ook
  het netwerk mee.
- **Een geheugenkaart**: *rangée* leest alleen foto’s, hoogstens 15 seconden
  lang. Ook de kaartlezer telt mee: vergelijk tests die met dezelfde zijn
  gedaan.
- **Op een geheugenkaart schrijven**: **Ook schrijven testen…**, in de
  gezondheidsrapporten van de kaart, vraagt het eerst, schrijft dan een
  tijdelijk bestand en verwijdert het. Doe het niet als u per ongeluk foto’s
  hebt verwijderd en ze nog hoopt terug te halen. De knop is grijs als de
  kaart vergrendeld of te vol is.

Sommige kaarten hebben geen nummer waaraan ze te herkennen zijn. Hun
rapporten staan samen met die van andere zulke kaarten van dezelfde grootte.

## Hoe foto’s in de verzameling worden opgeborgen

![Hoe een verzameling is ingedeeld](drive.svg)

Foto’s worden opgeborgen op de datum waarop ze zijn gemaakt:

- Geen album: `2026/2026-06/2026-06-22/`
- Album dat op één dag is gemaakt: `2026/2026-06 Concert Paris/`
- Album over meerdere dagen van één maand:
  `2026/2026-06 Concert Paris/2026-06-22/`
- Album over meerdere maanden van één jaar:
  `2026/Concert Paris/2026-06/2026-06-22/`
- Album over meerdere jaren: `Concert Paris/2026/2026-06/2026-06-22/`

Eén naam is één album in al uw verzamelingen. Een album dat er een dag, een
maand of een jaar bij krijgt, verandert vanzelf van map. De bestandsnamen van
de camera blijven behouden.

In elke map gaan raw-bestanden naar een submap `raw/`, zodat de map zelf de
JPEG’s toont wanneer u er zonder *rangée* in bladert:

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    DSCF1234.xmp
    raw/
        DSCF1234.RAF
    .rangee/
        SHA256SUMS
```

### Zonder *rangée*

Elke fotomap bevat een verborgen map `.rangee` met een eigen database en
een bestand `SHA256SUMS`. Een map kan zonder enig ander hulpmiddel worden
gecontroleerd:

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

Elke map is te lezen met gangbare hulpmiddelen. Alle opdrachten hieronder
worden vanuit de fotomap uitgevoerd; geen ervan schrijft iets.

De bestanden tonen met hun grootte, hun controlesom en wanneer ze zijn
geïmporteerd. De database is een SQLite-bestand:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, size, sha256, imported_at FROM files ORDER BY name"
```

De foto’s tonen op het moment van opname, met de plaats:

```
sqlite3 -readonly .rangee/folder.db "SELECT stem, taken_at, latitude, longitude FROM photos ORDER BY taken_at"
```

Sterren, kleurlabel, titel en bijschrift van de foto’s met vier sterren of
meer, daarna de trefwoorden van elke foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, a.stars, a.label, a.title, a.caption FROM annotations a JOIN photos p ON p.id = a.photo_id WHERE a.stars >= 4"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, group_concat(k.word, ', ') FROM keywords k JOIN photos p ON p.id = k.photo_id GROUP BY p.stem"
```

Camera, objectief en instellingen van elke foto:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, h.camera, h.lens, h.focal_length, h.aperture, h.exposure_time, h.iso FROM how_taken h JOIN photos p ON p.id = h.photo_id"
```

Wie er op elke foto staat, en wat een model erover schreef:

```
sqlite3 -readonly .rangee/folder.db "SELECT DISTINCT p.stem, f.person FROM faces f JOIN photos p ON p.id = f.photo_id WHERE f.person <> ''"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, d.title, d.caption, d.keywords FROM described d JOIN photos p ON p.id = d.photo_id"
```

Scherpte en uitgebeten of dichtgelopen delen, de minst scherpe eerst:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, m.sharpness, m.blown, m.crushed FROM measures m JOIN photos p ON p.id = m.photo_id ORDER BY m.sharpness"
```

Waar elke foto is gedeeld:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, s.service, s.at, s.link FROM published s JOIN photos p ON p.id = s.photo_id"
```

Wat er in de prullenbak van de map zit, en sinds wanneer. De bestanden
zelf staan in `.rangee/trash/`:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, trashed_at FROM trashed ORDER BY name"
ls .rangee/trash
```

Het voorbeeld van elke foto als JPEG-bestanden in `/tmp/small` schrijven:

```
mkdir -p /tmp/small
sqlite3 -readonly .rangee/thumbs.db "SELECT writefile('/tmp/small/' || stem || '.jpg', jpeg) FROM thumbs"
```

Wat over een foto is gezegd staat ook in haar XMP-bestand, dat elk
programma dat XMP leest toont. Met ExifTool:

```
exiftool -Rating -Label -Title -Description -Subject -PersonInImage *.xmp
```

Wat de foto’s zelf zeggen, voor een hele map:

```
exiftool -T -FileName -Model -LensModel -DateTimeOriginal .
```

Wijzig `folder.db` niet met de hand terwijl *rangée* draait. *rangée* houdt
daar bij wat het weet; de foto’s en de XMP-bestanden hangen er nooit van af.

De map `.rangee` in de hoofdmap van de verzameling bevat een index van alle
mappen. Het is slechts een kopie: *rangée* bouwt die opnieuw op uit de mappen
wanneer ze afwijken.

## Privacy en het netwerk

*rangée* werkt zonder netwerk, met deze uitzonderingen:

- **De online kaart en plaatsnamen**, alleen als u ze aanzet. De posities van
  foto’s, afgerond op ongeveer een kilometer, worden dan naar een
  plaatsnamendienst gestuurd (standaard OpenStreetMap Nominatim), die antwoordt
  met de naam van elke plaats. Elke plaats wordt één keer opgevraagd. De
  afbeeldingen van de landkaart worden gedownload van de tegelserver van
  OpenStreetMap, die zo te weten komt welke gebieden worden bekeken.
- **Wat u zelf downloadt**, als u op de knop ervan drukt: de gedetailleerde
  kaart en de muziek, van de website van *rangée*; Ollama en de modellen, van
  Ollama. Beide zien uw internetadres. Over uw foto’s wordt niets verstuurd.
- **De berichten van *rangée*.** Eén keer per dag wordt een bestand gelezen op
  de website van *rangée*, die uw internetadres ziet. Er wordt niets
  verzonden. Een schakelaar in de instellingen zet dit uit.
- **De foto-uitdaging.** Eén keer per dag wordt een pagina gelezen op
  Wikimedia Commons, dat uw internetadres ziet. Er wordt niets verzonden.
  Een schakelaar in de instellingen zet dit uit.
- **Delen**, wanneer u erom vraagt.
- **De back-up**, wanneer u erom vraagt: alles wordt versleuteld voordat het
  wordt verstuurd.
- **De kosten bij OVH**, alleen als u daar een account voor hebt toegevoegd:
  één keer per dag vraagt *rangée* aan OVH wat uw opslag kost. Over uw foto’s
  wordt niets verstuurd.
- **Beschrijven**, alleen als u het adres van Ollama op een andere computer
  instelt: de foto’s worden dan verkleind daarheen gestuurd.
- **Een AI-assistent**, alleen als u er een binnenlaat: wat hij ziet, gaat
  naar waar hij draait, vaak de computers van een bedrijf. Zie [Een
  AI-assistent binnenlaten](#een-ai-assistent-binnenlaten).

Gezichten worden gevonden, en tekst wordt gelezen, door modellen die in
*rangée* zijn ingebouwd: er wordt niets verstuurd en niets gedownload. Er
wordt nooit een foto verstuurd om een plaats te benoemen of een kaart te
tekenen.

## Instellingen

- **Algemeen**: licht of donker thema; de accentkleur, die van het systeem of
  een van negen; of knoppen een pictogram, tekst of beide tonen (die van de
  bovenste balk zijn altijd pictogrammen, die van de onderste en de links van de
  startpagina tonen altijd beide); de taal (Engels, Frans, Duits, Spaans,
  Italiaans, Nederlands), toegepast bij de volgende start; wat er gebeurt met
  wat andere software heeft geschreven; wat een dubbelklik doet en welke
  programma’s foto’s openen; hoe een gekopieerde afbeelding wordt gemaakt;
  hoelang elke foto van een diavoorstelling blijft, en de muziek om te
  downloaden; welke open verzamelingen alle albums bewaren; welke berichten de
  bel geeft, ook die van de website van *rangée* en de foto-uitdaging, en of het
  bureaublad ze ook toont; en een knop die de index van de open verzamelingen
  opnieuw opbouwt.
- **Importeren**: of een import begint met het bewaren of het verwijderen
  van de bestanden van de bron; geluiden wanneer een import klaar is of een
  taak op een probleem stuit.
- **Accounts**: de plaatsen online die *rangée* kan bereiken: uw S3, SFTP, FTPS,
  FTP, Immich, Pixelfed en Wikimedia Commons, met hun adressen, sleutels en
  wachtwoorden, waarvoor elk account wordt gebruikt en, voor de back-up, de
  wachtwoordzin, of alle albums er standaard heen gaan en, bij uw S3, het soort
  opslag en de prijs ervan; en één bestand om ze allemaal mee te nemen naar een
  andere computer.
- **Delen**: eerst uw naam; daarna, op dezelfde pagina, alles wat wordt
  ingesteld voor **Webpagina**, **Immich**, **Pixelfed** en **Wikimedia
  Commons**: de licentie, de tekst, het watermerk, de maximale grootte en de
  JPEG-kwaliteit van de gedeelde foto’s. Webpagina heeft ook de lijst van de
  gedeelde albums.
- **Plaatsen**: de gedetailleerde kaart om te downloaden; of de landkaart en de
  plaatsnamen van het internet komen, in het begin uit; daarna de
  plaatsnamendienst, met een knop die de gebruikelijke terugzet; of foto’s
  zonder positie er een lenen, en binnen hoeveel minuten.
- **Analyse**: welke vakjes bij het begin zijn aangevinkt op de pagina
  Importeren; hoe sterk foto’s op elkaar moeten lijken om bij elkaar te
  horen; de tabel met anamorfe objectieven.
- **Terugblikken**: of oude foto’s terugkomen, welke soorten, hoe een
  terugblik opent, en of de bel ze meldt; of een model de kleine regel
  schrijft; wat u hebt verborgen.
- **Scripts**: uw scripts, en hun editor; voor elk of het na elke import
  wordt gestart, zijn toets, en of het andere programma’s mag starten.
- **AI**: wat AI mag doen; het adres van Ollama, de drie modellen, de taal
  van de bijschriften, de temperatuur, en wat een AI-assistent mag zien en
  voorstellen.

### Helemaal opnieuw beginnen

**De instellingen terugzetten…**, onderaan bij **Algemeen**, **wist nooit uw
foto’s**. Uw verzamelingen, met hun albums, hartjes, trefwoorden en namen,
worden niet aangeraakt, en uw online back-up en wat u hebt gedeeld evenmin.

Gewist wordt wat *rangée* op uw computer bewaart: uw instellingen, uw berichten,
de lijst van uw verzamelingen, uw back-ups met hun wachtwoordzinnen, en uw
accounts met hun sleutels en wachtwoorden.

**Exporteer eerst uw accounts**, met **De accounts exporteren…**: het venster
dat de vraag stelt, heeft er een knop voor. Het bestand bevat uw accounts en de
wachtwoordzinnen van uw back-ups, en u kunt het daarna importeren. Zonder de
bijbehorende wachtwoordzin kan niemand uw online back-up nog openen.

*rangée* vraagt het twee keer, en de tweede keer typt u `RESET`. Daarna sluit
het, en opent het weer zoals op de eerste dag.

## Toetsenbord

- Ctrl+L: locatieveld.
- Alt+Links, Alt+Rechts: terug en vooruit.
- Ctrl+I: het rechterpaneel.
- Ctrl+M: de berichten.
- F11: de foto op het hele scherm, en terug.
- Shift+F11: de foto’s van de pagina afspelen. Daarna Spatie: pauze, of
  doorgaan. Links, Rechts: vorige, volgende foto. 1, 2, 3: foto’s, bewegende
  foto’s, mozaïek. M: de muziek, uit of aan. Escape: terug naar de pagina.
- Ctrl+Shift+M: de foto’s van de pagina samenbrengen in een mozaïek.
- 0 tot en met 5: sterren. F1 tot en met F5: kleurlabel.
- Delete of Backspace: markeren voor de prullenbak, of de markering
  opheffen.
- P: foto’s of niet. V: video’s of niet. G: gelijkende foto’s samen of
  apart. Q: kwaliteit als web, als balken of niet. F: het filter. Shift+F:
  het wissen.
- C: vergelijken. A: analyseren. E: volgende versie van een bewerkte foto.
- Ctrl+D: het raw-bestand van de geselecteerde foto ontwikkelen.
- F7, F9, F12: de scripts waaraan u deze toetsen hebt gegeven.
- Tussen de foto’s: Links, Rechts: kleiner, groter. Omhoog, Omlaag: een rij
  omhoog, omlaag. Page Up, Page Down: vorige, volgende foto.
- Eén foto open: Links, Rechts: vorige en volgende foto.
- Esc: terug naar de lijst, of deselecteren.
- Bij het vergelijken: `+`, `-` en `*`.

## Wat waar werkt

*rangée* draait op dit moment alleen op Linux. Wat het kan, hangt af van hoe
het is geïnstalleerd.

- **Gebouwd uit de broncode of geïnstalleerd uit het `.deb`-pakket**: alles
  wat hier is beschreven, mits het systeem heeft waarop elke functie
  steunt: libgphoto2 voor telefoons en camera’s, een sleutelbosdienst voor
  het delen, `smartmontools` en `pkexec` voor volledige
  gezondheidsrapporten, darktable voor het renderen, GStreamer-plug-ins
  voor video’s.
- **Flatpak**: het start en opent een verzameling. Het kan niet importeren van
  een telefoon of een camera, geen volledige gezondheidsrapporten maken, geen
  hele geheugenkaart lezen, de programma’s van de computer niet tonen, en niet
  renderen met darktable. De rest is op die manier nog niet geprobeerd.
- **macOS en Windows**: nog geen versie. Een overzetting is gepland.

## Nog niet aanwezig

![Uw verzamelingen, hun kopieën en waar foto’s worden gedeeld](copies.svg)

Dit is gepland en nog niet gebouwd:

- Delen op Wikimedia Commons.

## Uw mening

Uw mening telt: open source draait om wat de gebruikers zeggen. Maar dit
project wordt gratis gemaakt en niemand financiert het. Houd daar rekening
mee als u schrijft.

[Schrijf uw bericht op GitHub](https://github.com/benjaminbellamy/rangee/issues/new)

- Alle ideeën zijn welkom: geen enkel idee is slecht.
- U mag gerust een pull request schrijven.
- Agressieve berichten worden zonder enige waarschuwing verwijderd.
- Door AI gemaakte berichten over een beveiligingsprobleem worden genegeerd,
  tenzij er een volledige oplossing bij zit die door een mens is
  gecontroleerd.

## Namen en merken

*rangée* is een onafhankelijk project. Het heeft geen enkele band met de
bedrijven, projecten en merken die in zijn documentatie worden genoemd. Geen
van hen heeft het gemaakt, betaalt het, keurt het goed of staat ervoor in. Hun
namen en merken zijn van hun eigenaars, en worden alleen genoemd om te zeggen
waarmee *rangée* werkt, wat het gebruikt of waarop het is geprobeerd:

- **Onlinediensten**: [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org), [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [Protomaps](https://protomaps.com),
  [GeoNames](https://www.geonames.org), [Unicode](https://home.unicode.org),
  [GitHub](https://github.com), [Creative Commons](https://creativecommons.org).
- **AI**: [Ollama](https://ollama.com), [OpenCode](https://opencode.ai),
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
- **Software**: [darktable](https://www.darktable.org),
  [GIMP](https://www.gimp.org), [ExifTool](https://exiftool.org),
  [Lua](https://www.lua.org), [SQLite](https://www.sqlite.org),
  [GNOME](https://www.gnome.org), [GTK](https://www.gtk.org),
  [GStreamer](https://gstreamer.freedesktop.org),
  [Flatpak](https://flatpak.org), [Flathub](https://flathub.org).
- **Computers en camera’s**: [Linux](https://www.kernel.org),
  [Ubuntu](https://ubuntu.com), [Debian](https://www.debian.org),
  [Windows](https://www.microsoft.com/windows),
  [macOS](https://www.apple.com/macos), [NVIDIA](https://www.nvidia.com),
  [AMD](https://www.amd.com), [Fujifilm](https://www.fujifilm.com),
  [Bluetooth](https://www.bluetooth.com).

*rangée* gebruikt ook bronnen die anderen hebben gemaakt. Dank aan de makers:

- **Lettertype**: [Montserrat](https://github.com/JulietaUla/Montserrat), voor
  de titels van de diavoorstellingen, de mozaïeken en de trefwoordenwolk ([SIL
  Open Font License 1.1](https://openfontlicense.org)).
- **Trefwoorden**: de woorden van [Open
  Images](https://storage.googleapis.com/openimages/web/index.html) van Google
  (Apache 2.0 en [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) en
  hun vertalingen uit [Wikidata](https://www.wikidata.org)
  ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Modellen die gezichten vinden**:
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker)
  van Google en SFace van [OpenCV](https://opencv.org) (Apache 2.0).
- **Modellen die tekst lezen**: PP-OCRv5 van
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache 2.0).
- **Kaarten en plaatsnamen**: © de bijdragers van
  [OpenStreetMap](https://www.openstreetmap.org/copyright)
  ([ODbL](https://opendatacommons.org/licenses/odbl/)), als tegels van
  [Protomaps](https://protomaps.com). De lijst van plaatsen is die van
  [GeoNames](https://www.geonames.org) ([CC BY
  4.0](https://creativecommons.org/licenses/by/4.0/)), en enkele namen van
  landen zijn die van de [Unicode CLDR](https://cldr.unicode.org).
- **Woorden van de wachtwoordzinnen**: de Engelse lijst van [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
