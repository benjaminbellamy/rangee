# *rangée*

Ihre eigene Fotosoftware zum Importieren, Sortieren, Teilen und Sichern. Sie läuft nur auf Ihrem Rechner.

![Das Maskottchen von rangée](../../bowerbird.svg)

## Inhalt

- [Wofür *rangée* da ist](#wofür-rangée-da-ist)
- [Hier verwendete Begriffe](#hier-verwendete-begriffe)
- [Erste Schritte](#erste-schritte)
- [Ein typischer Arbeitsablauf](#ein-typischer-arbeitsablauf)
- [Ihre Sammlungen](#ihre-sammlungen)
- [Kopien einer Sammlung](#kopien-einer-sammlung)
- [Die Fotos einer Reise nach Hause holen](#die-fotos-einer-reise-nach-hause-holen)
- [Konten](#konten)
- [Online sichern](#online-sichern)
- [Importieren](#importieren)
- [Aufgaben, und Beenden, während sie laufen](#aufgaben-und-beenden-während-sie-laufen)
- [Mitteilungen](#mitteilungen)
- [Rückblicke](#rückblicke)
- [Fotos durchsehen](#fotos-durchsehen)
- [Fotos sortieren](#fotos-sortieren)
- [Was *rangée* aus Fotos berechnet](#was-rangée-aus-fotos-berechnet)
- [Personen](#personen)
- [Orte und die Karte](#orte-und-die-karte)
- [Kameras](#kameras)
- [Suchen](#suchen)
- [Andere Software](#andere-software)
- [Skripte](#skripte)
- [Einen KI-Assistenten hereinlassen](#einen-ki-assistenten-hereinlassen)
- [Auf Immich teilen](#auf-immich-teilen)
- [Auf Pixelfed teilen](#auf-pixelfed-teilen)
- [Ein Album als Webseite teilen](#ein-album-als-webseite-teilen)
- [Lizenz, Text und Wasserzeichen auf geteilten Fotos](#lizenz-text-und-wasserzeichen-auf-geteilten-fotos)
- [Überprüfen, und der Zustand der Festplatten](#überprüfen-und-der-zustand-der-festplatten)
- [Wie Fotos in der Sammlung abgelegt werden](#wie-fotos-in-der-sammlung-abgelegt-werden)
- [Privatsphäre und das Netzwerk](#privatsphäre-und-das-netzwerk)
- [Einstellungen](#einstellungen)
- [Tastatur](#tastatur)
- [Was wo funktioniert](#was-wo-funktioniert)
- [Noch nicht vorhanden](#noch-nicht-vorhanden)
- [Namen und Marken](#namen-und-marken)

## Wofür *rangée* da ist

![rangée: woher die Fotos kommen, wo sie liegen und womit es arbeitet](overview.svg)

*rangée* soll Online-Fotodienste durch etwas ersetzen, das Ihnen gehört: ein
einziges Programm, das importiert, sortiert, teilt und sichert und auf Ihrem
eigenen Rechner läuft, ohne Konto und ohne Abonnement.

![Eine Wolke der Funktionen von rangée](features.svg)

*rangée* ist kein Onlinedienst (SaaS), und es ist kein Server zu installieren,
überhaupt keiner. Installieren Sie es auf Ihrem Rechner: Das ist alles. Nur wenn
Sie eine Online-Sicherung möchten oder ein Album als Webseite teilen wollen,
geben Sie ihm die Schlüssel **Ihres** S3-Buckets oder die Zugangsdaten **Ihres**
FTP-Servers. Sie mieten sie bei der Firma Ihrer Wahl oder betreiben sie selbst.
Kein Server von *rangée* enthält Ihre Fotos.

Die verschlüsselte Sicherung geht an Ihren eigenen S3-kompatiblen Speicher, den
Sie mieten oder selbst betreiben, oder über SFTP, FTPS oder FTP an Ihren Server,
etwa den Ihrer Website. Ein Album lässt sich über dieselben Orte als Webseite
teilen. Mit Ihrer Fotosammlung, einer synchronisierten Kopie auf einer zweiten
Festplatte oder einem NAS und dieser Sicherung anderswo folgen Ihre Fotos der
[3-2-1-Regel](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule): drei
Kopien, auf zwei Arten von Speicher, eine davon außer Haus.

*rangée* holt die Fotos von einer Speicherkarte, einem Telefon oder einer
Kamera, legt sie in einer Ihrer Fotosammlungen ab, weist nach, dass jede Kopie
ihrem Original gleicht, und hilft Ihnen dann, sie zu finden, zu sortieren und
zu teilen. Ein Telefon oder eine Kamera, die als gewöhnliche Festplatte
erscheinen, werden wie eine Speicherkarte gelesen, alle anderen über
[PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).

Es beruht auf einigen Grundsätzen:

- **Ihre Fotos bleiben Ihre Fotos, und sie bleiben lesbar.** Es sind
  gewöhnliche Dateien in gewöhnlichen Ordnern, benannt nach Datum und
  Album. Nichts davon braucht *rangée*, um geöffnet, verschoben oder geprüft
  zu werden.
- **Eine Kopie zählt erst, wenn sie nachgewiesen ist.** Jede Datei wird aus der
  Sammlung zurückgelesen und mit ihrem Original verglichen, bevor *rangée* sie
  als importiert meldet und bevor irgendetwas von der Karte gelöscht wird.
- **Die Sammlung ist für sich allein vollständig.** Alles, was *rangée* über
  Ihre Fotos weiß, liegt in der Sammlung, neben den Fotos. Der Rechner behält
  nur die Einstellungen und, für die Startseite, einige kleine Bilder und die
  Zahlen Ihrer Sammlungen. Schließen Sie ihre Festplatte an einen anderen
  Rechner an, und alles ist da.
- **Originale werden nie verändert.** Was Sie über ein Foto sagen, kommt in
  eine kleine Standarddatei daneben.
- **Es arbeitet ohne Internet.** Im Zug, im Flugzeug oder mitten im Nirgendwo:
  *rangée* importiert, prüft, durchsucht, sortiert, findet Gesichter, schreibt
  Bildunterschriften und kopiert auf eine andere Festplatte, ganz ohne
  Verbindung. Nur die Online-Sicherung und das Teilen im Internet brauchen
  natürlich eine. Selbst die Weltkarte und die Ortsnamen werden mit *rangée*
  geliefert. Ein LLM wird einmal heruntergeladen und arbeitet dann offline.
- **Nichts verlässt den Rechner, wenn Sie es nicht verlangen.** Gesichter,
  Qualität und Beschreibungen werden auf Ihrem Rechner berechnet. Die
  Ausnahmen stehen unter [Privatsphäre und das
  Netzwerk](#privatsphäre-und-das-netzwerk).
- **Nichts wird hinter Ihrem Rücken gelöscht.** Fotos kommen in einen
  Papierkorb, aus dem Sie sie zurückholen können; ihn zu leeren ist der
  einzige Weg, auf dem *rangée* ein Foto löscht.

*rangée* steht noch am Anfang: Version 0.1.0, unter Linux entwickelt und
getestet.

### Warum es wichtig ist, dass alles lokal bleibt

- **Ihre Daten gehören Ihnen, und nur Ihnen.** Ihre Fotos, die Gesichter Ihrer
  Familie und Ihrer Freunde und die Orte, die Sie besuchen, liegen auf Ihren
  eigenen Festplatten. Keine Firma liest sie, verkauft sie oder trainiert eine
  KI damit.
- **Kein Datenleck bei *rangée*.** *rangée* hat kein Konto und keinen Server,
  der Ihre Fotos aufbewahrt: Dort gibt es nichts zu stehlen. Das Wenige, das
  über das Netzwerk geht, steht unter [Privatsphäre und das
  Netzwerk](#privatsphäre-und-das-netzwerk).
- **Sie haben trotzdem Sicherungen.** Lokal heißt nicht eine einzige Kopie:
  Mit der 3-2-1-Regel ist eine Kopie außer Haus. Die Online-Sicherung wird
  verschlüsselt, bevor sie den Rechner verlässt, und wer sie speichert, kann
  sie nicht lesen.
- **Kleine KI-Modelle, keine riesigen.** Die Modelle, die Gesichter finden
  und Text lesen, sind zusammen etwa 70 MB groß. Ein LLM, wenn Sie eines
  möchten, ist einige Gigabyte groß. Sie laufen auf Ihrem Rechner, nicht in
  einem Rechenzentrum, arbeiten ohne Netzwerk, und nichts wird pro Foto
  bezahlt.
- **Wenig Strom.** Auf dem Laptop, den wir gemessen haben, brauchen alle
  Analysen von 1.000 Fotos etwa 80 Wh: 6 für Qualität, ähnliche Fotos und
  Gesichter, 15 für das Lesen von Text und etwa 61 für das LLM, das sie
  beschreibt. Das ist eine 10-W-Lampe, die 8 Stunden brennt. [Wie gemessen
  wurde, auf
  Englisch](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md#all-the-analyses-of-1000-photos)

### Ihre Freiheit

*rangée* ist freie Software unter der GNU GPL, Version 3 oder später. Sie
haben das Recht:

- **es zu nutzen**, kostenlos, so viel Sie möchten und für jeden Zweck;
- **es zu untersuchen**: Der gesamte Quellcode ist öffentlich;
- **es zu verändern**, wie Sie möchten;
- **es weiterzugeben**, auch Ihre veränderten Versionen, solange Sie den
  Quellcode mitgeben und die GPL einhalten. Wer es erhält, hat dann
  dieselben Rechte wie Sie.

## Hier verwendete Begriffe

- **Fotosammlung**, kurz „Sammlung“: der Ordner, der Ihre Fotos enthält. Er
  kann auf Ihrem Rechner, auf einer externen Festplatte oder im Netzwerk
  liegen.
- **Offene Sammlung**: eine Sammlung, deren Alben Sie sehen und ändern. Mehrere
  können gleichzeitig offen sein.
- **Import-Sammlung**: die offene Sammlung, in die Ihre neuen Fotos kommen. Es
  gibt nur eine.
- **Synchronisierte Kopie**: eine Sammlung, die die Alben einer anderen
  enthält. **Synchronisierung** bringt sie auf den neuesten Stand.
- **Quelle**: woher die Fotos kommen: eine Speicherkarte, ein per USB
  angeschlossenes Telefon oder eine Kamera, oder ein beliebiger Ordner.
- **Album**: eine benannte Gruppe von Fotos, die ein Ordner in der Sammlung
  ist. Fotos ohne Album werden nach Tag abgelegt.
- **Foto**: ein Bild mit allen seinen Dateien. Eine Rohdatei und das JPEG
  gleichen Namens sind ein Foto.
- **Prüfsumme**: ein Fingerabdruck des Inhalts einer Datei. Zwei Dateien
  mit derselben Prüfsumme sind gleich.
- **Papierkorb**: ein versteckter Ordner, in dem entfernte Fotos warten,
  bis Sie ihn leeren.
- **Aufgaben**: der Bereich unten im Fenster, der zeigt, was *rangée* gerade
  tut, getan hat und noch vorhat.

### Kopien und Sicherungen nehmen Alben, das Teilen nimmt Fotos

![Wo Ihre Alben sind: Sammlungen, Kopien, Sicherungen und geteilte Fotos](places.svg)

- **Eine Kopie in einer anderen Sammlung nimmt Alben.** Alle Fotos eines Albums
  kommen dorthin oder keines.
- **Eine Online-Sicherung nimmt Alben.** Alle Fotos eines Albums kommen dorthin
  oder keines.
- **Das Teilen nimmt beliebige Fotos.** Ein Foto, mehrere oder ein ganzes
  Album.

Sie wählen Album für Album. Es gibt keine Gruppe von Alben, die als Ganzes
kopiert oder gesichert wird: Jedes Album hat seine eigene Wahl, für jede Kopie
und jede Sicherung. Um ein Foto aus einer Kopie oder einer Sicherung
herauszuhalten, verschieben Sie es in ein anderes Album.

Ein Name steht für ein einziges Album in allen Ihren Sammlungen. *rangée* legt
kein Album mit dem Namen eines anderen an, auch wenn dessen Sammlung nicht
verbunden ist: Es sagt, welche Sammlung es hat. Haben zwei Sammlungen, die sich
nie begegnet sind, je ein Album dieses Namens mit anderen Fotos, bittet eine
Nachricht Sie, eines umzubenennen.

## Erste Schritte

Beim ersten Öffnen zeigt *rangée* **Erste Schritte**: neun Schritte, die Ihnen
den Anfang erleichtern. Sie können jeden überspringen, jederzeit gehen und sie
über das Menü oben rechts oder die Startseite wieder öffnen.

Die Schritte der Reihe nach:

1. **Willkommen**: was *rangée* macht.
2. **Ollama**: Es wird nur gebraucht, damit Titel, Bildunterschriften,
   Stichwörter, Beiträge und Skripte für Sie geschrieben werden. Der Schritt
   sagt, ob es da ist, und kann es installieren. Siehe [Ollama
   installieren](ai.md#ollama-installieren).
3. **Ein Modell**: acht zur Auswahl, mit ihrer Größe und dem, was jedes gut
   kann. Eines genügt.
4. **Die detaillierte Karte**: Eine einfache Karte ist schon da. Die
   detaillierte nützt nur, wenn Ihre Fotos ihre Position enthalten. Siehe [Orte
   und die Karte](#orte-und-die-karte).
5. **Musik** für die Diaschauen.
6. **Ihre Sammlung**: Beginnen Sie eine und importieren Sie dann Ihre ersten
   Fotos.
7. **Was *rangée* danach von selbst macht**: Qualität, ähnliche Fotos,
   Gesichter.
8. **Kopien und Sicherung**, damit nie ein Foto verloren geht.
9. **Teilen**, wenn Sie möchten.

Nichts wird heruntergeladen, bevor Sie auf eine Schaltfläche klicken. Ein
Download läuft weiter, während Sie die nächsten Schritte lesen: Er steht im
Bereich Aufgaben, wo Sie ihn anhalten können. Nur die Installation von Ollama
lässt sich nicht anhalten.

## Ein typischer Arbeitsablauf

![Ein typischer Arbeitsablauf](workflow.svg)

1. Schließen Sie die Speicherkarte und die Festplatte der Import-Sammlung an.
2. Haken Sie auf der Seite Importieren die Tage an, die importiert werden
   sollen, und geben Sie denen, die zusammengehören, ein Album.
3. Klicken Sie auf Importieren. Jede Datei wird kopiert und überprüft;
   danach wird, wenn Sie es verlangt haben, von der Karte gelöscht, was
   überprüft wurde.
4. *rangée* berechnet die Qualität der Fotos, gruppiert die, die sich
   ähneln, findet Gesichter und kann Bildunterschriften schreiben, je
   nachdem, was auf der Seite Importieren angehakt ist.
5. Öffnen Sie das Album. Ähnliche Fotos stehen zusammen in einem Rahmen:
   Klicken Sie auf sein Schild, um sie auszuwählen, vergleichen Sie sie
   nebeneinander und markieren Sie die schlechten für den Papierkorb.
6. Vergeben Sie Sterne, Farbmarkierungen, einen Titel, eine
   Bildunterschrift und Stichwörter. Benennen Sie die Personen.
7. Entwickeln Sie die Rohdateien in darktable oder einem anderen Programm;
   *rangée* zeigt die bearbeitete Kopie.
8. Teilen Sie die gewählten Fotos auf Ihrem Immich-Server, auf Pixelfed oder
   als Webseite.
9. Überprüfen Sie die Sammlungen von Zeit zu Zeit: Jede Datei wird erneut
   gelesen und mit ihrer Prüfsumme verglichen.

## Ihre Sammlungen

Die Startseite führt die Sammlungen auf, die *rangée* kennt, die
angeschlossenen Quellen und den Ort zum Teilen, sobald einer eingerichtet ist.

- **Eine Sammlung öffnen…** fragt nach einem Ordner. Ist er eine Sammlung von
  *rangée*, wird sie geöffnet. Sonst fragt *rangée*, ob Ihre neuen Fotos
  dorthin sollen: Es legt dann darin einen versteckten Ordner `.rangee` an,
  ändert sonst nichts, was bereits dort ist, und diese Sammlung wird die
  Import-Sammlung.
- Die Karte einer Sammlung sagt zuerst, was sie ist: **Dieser Computer**,
  **Externe Festplatte** oder **NAS**; dann ihren Zustand: Import-Sammlung,
  offene Sammlung, synchronisierte Kopie, verbunden, aber nicht offen, nicht
  angeschlossen, nicht verbunden; und ob sie gesperrt ist. Das sagt sie auch,
  wenn die Sammlung fehlt, und was zu tun ist, um ihre Fotos zu sehen.
  **Verbunden, keine Fotos von *rangée*** heißt: Die Festplatte ist da, enthält
  aber keine Sammlung.
- Der Schalter auf der Karte einer Sammlung öffnet sie neben denen, die schon
  offen sind: Sie sehen dann die Alben, Tage, Orte und Personen von allen
  zusammen. Ihn auszuschalten schließt die Sammlung. Das ändert nichts darin
  und wirft ihre Festplatte nicht aus.
- **Hierher importieren** auf der Karte einer offenen Sammlung schickt Ihre
  neuen Fotos von da an dorthin. Schließen Sie die Import-Sammlung oder ziehen
  Sie ihre Festplatte ab, tritt keine andere an ihre Stelle: *rangée* wählt nie
  für Sie.
- Die Karte einer Sammlung zeigt die Größe und den freien Platz ihrer
  Festplatte, ihre neuesten Fotos und ihren Zustand. Unten stehen für das
  Übliche **Öffnen**, **Importieren** oder **Hierher importieren**. **Mehr**
  enthält den Rest: ihre Zustandsberichte, **Diese Sammlung schließen** oder
  das Entfernen aus der Liste (in der Sammlung wird nichts gelöscht). Die Fotos
  bleiben auf der Karte, in Grau, solange die Sammlung nicht verbunden ist.
- Ein Netzwerkordner muss zuerst in der Dateiverwaltung verbunden werden;
  *rangée* kann ihn danach mit einem Klick wieder verbinden. Er ist
  langsamer, und seine Datenbanken können beschädigt werden, wenn die
  Verbindung abbricht, während *rangée* schreibt.
- Solange *rangée* in einer Sammlung arbeitet, hinterlässt es dort einen
  Vermerk, der den Rechner nennt. Eine Sammlung mit dem Vermerk eines anderen
  Rechners wird nicht von selbst geöffnet: *rangée* sagt, welcher Rechner es
  ist und seit wann, und fragt, bevor es die Sammlung trotzdem verwendet. So
  arbeiten nie zwei Rechner gleichzeitig im selben Netzwerkordner.

### Was jede Sammlung kann

- **Import-Sammlung**: Sie sehen, ändern, teilen und sichern ihre Alben, und
  Ihre neuen Fotos kommen dorthin.
- **Offene Sammlung**: dasselbe, ohne die neuen Fotos.
- **Synchronisierte Kopie**: **Synchronisierung** füllt sie. Sie können sie
  anstelle ihres Originals öffnen.
- **Eine nicht verbundene Sammlung**: Deren Alben bleiben in der Liste, in
  Grau. Eine Suche sagt, welche Sammlung sie hat.
- **Eine von Ihnen gesperrte Sammlung**: Sie sehen, teilen und sichern ihre
  Alben, aber nichts darin ändert sich. Siehe [Eine Sammlung
  sperren](#eine-sammlung-sperren).

Eine Online-Sicherung ist keine Sammlung: Sie wird nie geöffnet, nur
[durchgesehen](#die-sicherung-durchsehen) und
[wiederhergestellt](#die-fotos-wiederherstellen), ganz oder zum Teil.

Die Erinnerungen und Ihr KI-Assistent schauen nur in die Import-Sammlung.

Jede Sammlung trägt auch die Liste der Alben Ihrer anderen Sammlungen, mit je
vier kleinen Bildern, aber nie Ihre Schlüssel oder Passwörter. Öffnen Sie auf
einem neuen Rechner die zuletzt benutzte Sammlung: *rangée* kennt dann alle.

### Eine neue Sammlung beginnen

Ist Ihre Festplatte fast voll, drücken Sie auf der Startseite **Neue Sammlung
beginnen…** und wählen Sie einen leeren Ordner auf der neuen. Ihre neuen Fotos
kommen von da an dorthin. Die alte Sammlung bleibt offen, und nichts wird
kopiert: Deren Alben bleiben, wo sie sind.

Der Ordner muss leer sein. Es kann eine ganze Festplatte sein: Was das System
von sich aus dort ablegt, etwa seinen Papierkorb oder `lost+found`, zählt nicht.

Ein Album liegt in einer einzigen Sammlung. Um ein altes fortzuführen, geben
Sie dem neuen einen anderen Namen, etwa „Familie 2027“ nach „Familie 2026“.

### Fotos in eine andere Sammlung verschieben

Sind beide Sammlungen offen, wählen Sie die Fotos aus, drücken Sie
**Verschieben** und wählen Sie ein Album der anderen Sammlung. Die Fotos werden
dorthin kopiert und geprüft. Die ersten kommen danach in den Papierkorb des
Albums, das sie verlassen.

### Eine Sammlung sperren

Sie können eine Sammlung sperren, um sie zu schützen: Dann wird sie nur
angesehen, und kein Versehen kann sie ändern. *rangée* sperrt nie von selbst
eine Sammlung. Sperren Sie eine alte Sammlung, die voll ist, oder eine, die Sie
verleihen: Setzen Sie im Menü **Mehr** ihrer Karte auf der Startseite das
Häkchen bei **Diese Sammlung sperren**; entfernen Sie es, um sie zu entsperren.
Solange steht auf der Karte **Von Ihnen gesperrt**.

- Nichts kann hinzugefügt, verschoben, umbenannt, markiert, in den Papierkorb
  gelegt oder gelöscht werden. Herzen, Bildunterschriften, Stichwörter,
  Personen und Orte bleiben, wie sie sind. *rangée* sagt beim Versuch, dass die
  Sammlung gesperrt ist.
- Sie können weiterhin Fotos ansehen, suchen, die Dateien prüfen, sichern und
  teilen. Von einem geteilten Foto wird nur sein Link in die Sammlung
  geschrieben.
- Die Synchronisierung wird abgelehnt, wenn eine der beiden Sammlungen gesperrt
  ist.
- Fotos, die auf die Analyse warten, warten, bis die Sammlung entsperrt ist.
- Die Sperre liegt in der Sammlung: Sie gilt auf jedem Rechner. Andere
  Programme und die Dateiverwaltung hält sie nicht auf.

### Die Zahlen der Startseite

Die Kacheln oben auf der Startseite sagen, wie es um Ihre Fotos steht.
Drücken Sie auf eine, um mehr zu erfahren.

- **3 Kopien, 2 Arten von Festplatten, 1 an einem anderen Ort** sind die drei
  Teile der 3-2-1-Regel. Grün: Alle Ihre Fotos folgen ihr. Rot: Keines folgt
  ihr. Gelb: Einige folgen ihr, und *rangée* sagt, wie viele Alben ihr ganz
  folgen, etwa **1 von 3 Alben**; oder wie viele Fotos ihr nicht folgen, wenn
  sie in keinem Album oder nicht in den offenen Sammlungen sind. Zwei Ordner
  derselben Festplatte zählen als eine Kopie, und ein Ort zum Teilen ist keine.
- Die verschlüsselte Online-Sicherung zählt als Kopie an einem anderen Ort, auf
  einer eigenen Art von Festplatte. Noch nicht gesendete Fotos machen die Regel
  gelb.
- *rangée* kann nicht wissen, wo eine Festplatte aufbewahrt wird. Um es
  anzugeben, setzen Sie im Menü **Mehr** ihrer Karte das Häkchen bei **An einem
  anderen Ort**.
- **Fotos** zählt die Fotos der offenen Sammlungen; dann die, die jetzt
  erreichbar sind, in allen verbundenen Sammlungen; dann alle, die *rangée*
  kennt, auch in den Sammlungen, die gerade nicht da sind. Jedes Foto zählt nur
  einmal, wie viele Kopien es auch hat.
- **Frei** ist der Platz, der auf allen Ihren Festplatten bleibt, mit dem, was
  Ihre Fotos und was andere Dateien belegen.
- **Online-Speicher** ist, was Ihre Speicher bei OVH wirklich kosten, in
  diesem Monat bis jetzt und im Vormonat. Die Kachel ist erst da, wenn
  *rangée* es lesen konnte: siehe [Was es wirklich
  kostet](#was-es-wirklich-kostet).
- Alben, Kameras, Objektive, Länder, Gesichter und Stichwörter sind die der
  offenen Sammlungen.
- Ein Druck auf die 3-2-1-Kachel sagt, wie vielen Fotos eine Kopie fehlt,
  einer auf **Frei** zeigt den Platz im Einzelnen. **Fotos** öffnet die
  Zeitleiste, Gesichter öffnen die Seite der Personen, und die anderen
  zeigen ihren Abschnitt der linken Seitenleiste.
- Eine Karte **Papierkorb** neben der ersten Sammlung zeigt vier der Fotos der
  offenen Sammlungen, die für den Papierkorb markiert sind oder im Papierkorb
  ihres Albums liegen. Sie sagt, wie viele es sind, wie viele Alben Fotos im
  Papierkorb haben und wie viel Platz sie belegen, oder dass der Papierkorb
  leer ist. Ihre Schaltfläche ist der nächste Schritt: **Alle in den
  Papierkorb**, dann **Papierkorb leeren…**, das zuerst nachfragt. **Alle
  Markierungen aufheben** und **Alle wiederherstellen** stehen unter **Mehr**.
  Ein Klick auf die Karte zeigt alle Fotos im Papierkorb.
- Ein Klick auf eine offene Sammlung öffnet das Album, das Sie dort zuletzt
  angesehen haben.
- Eine Karte **Geteilte Alben** steht für jedes Konto, von dem Sie Alben
  als Webseite teilen. Sie zeigt vier ihrer Fotos und sagt, wie viele
  Alben und Fotos dort sind. Ein Klick darauf listet sie auf.
- Ein Ort, der nichts enthält, sagt es. Ein Fragezeichen bedeutet, dass
  *rangée* seine Fotos nicht kennt, und die Karte sagt, warum.

Für Sammlungen, die nicht verbunden sind, gelten die Zahlen vom letzten Mal,
als sie es waren. *rangée* bewahrt sie auf Ihrem Rechner auf und löscht sie,
wenn Sie die Sammlung aus der Liste entfernen.

## Kopien einer Sammlung

Eine Kopie ist eine zweite Sammlung oder ein Ordner auf einem NAS, der
dieselben Alben enthält wie eine Ihrer Sammlungen, ihr Original: dieselben
Ordner, ohne *rangée* lesbar wie die ersten. Nichts wandert von selbst zwischen
beiden: Sie stoßen jede Synchronisierung an.

- **Synchronisierte Kopie anlegen…** auf der Startseite fragt nach einem leeren
  Ordner. Sind mehrere Sammlungen offen, wird zuerst gefragt, welche kopiert
  werden soll: Eine Kopie ist die einer einzigen Sammlung. **Alles kopieren**
  kopiert sofort alle Alben und bei jeder Synchronisierung die, die Sie später
  anlegen. **Alben auswählen** kopiert noch nichts: Sie sagen zuerst, welche.
- Auf der Karte einer Kopie steht **Synchronisierte Kopie**. Sie sagt, was
  eine Synchronisierung täte: Dateien zu übertragen, Dateien in den Papierkorb
  zu verschieben, Angaben zu Fotos zu übernehmen; oder dass sie ihrem Original
  gleicht.
- **Synchronisierung** auf dieser Karte startet eine Synchronisierung. Sie
  läuft als Aufgabe, zeigt ihren Fortschritt und lässt sich anhalten; der Rest
  folgt beim nächsten Mal. **Jetzt alles sichern** unter **Mehr** auf der Karte
  der ersten Sammlung synchronisiert nacheinander alle Kopien, die verbunden
  sind, und sendet dann die Online-Sicherungen.
- **Prüfen**, unter **Mehr** auf dieser Karte, liest jedes Foto der Kopie
  erneut und vergleicht es mit seiner Prüfsumme. Beschädigte und fehlende
  Dateien stehen im Protokoll. Das kann Stunden dauern und lässt sich
  anhalten; die nächste Prüfung beginnt dann von vorn.
- Um eine Kopie anstelle ihres Originals zu öffnen, schalten Sie den Schalter
  ihrer Karte ein oder wählen Sie **Diese Kopie öffnen** unter **Mehr**. Sind
  beide gleich, geschieht es sofort. Sonst werden Sie gefragt und erfahren, was
  jeder fehlt: **Synchronisieren, dann wechseln**, **Jetzt wechseln** oder
  **Abbrechen**. Eine Synchronisierung, die angehalten wird oder fehlschlägt,
  lässt die offene Sammlung, wie sie ist.
- Ist die Sammlung, die Sie verlassen, nicht da, können die beiden nicht
  verglichen werden: Der Wechsel geschieht, und die Karte sagt es. Die Karte
  einer Kopie sagt, wann sie zuletzt synchronisiert wurde.
- Eine Kopie, die nur einige Alben enthält, kann auch geöffnet werden: Ihre
  Karte sagt, wie viele sie enthält. Was Sie dort importieren, kommt bei der
  nächsten Synchronisierung in eine Sammlung, die alle Alben behält.

Was eine Synchronisierung tut:

- Sie bringt jeder Kopie die Dateien, die die andere mehr hat. Jede Datei
  wird zurückgelesen und mit ihrer Prüfsumme verglichen.
- Ein Foto, das auf einer Kopie weggeworfen wurde, kommt in den Papierkorb
  der anderen, aus dem es zurückgeholt werden kann.
- Was über ein Foto gesagt wird, geht zur anderen Kopie: Sterne,
  Markierung, Texte und Stichwörter; sein Merkzeichen; seine Position; die
  Namen der Gesichter. Haben beide Kopien dieselbe Art von Angabe geändert,
  bleibt die spätere; zwei verschiedene Arten bleiben beide erhalten.
- Was berechnet wurde (Qualität, Gesichter, Bildtexte) und wo Fotos
  geteilt wurden, wird ebenfalls übernommen.
- Eine Kopie, die als von einem anderen Rechner in Gebrauch markiert ist,
  wird nicht synchronisiert.

### Die Alben einer Kopie auswählen

Eine Kopie kann auch nur einige Alben enthalten, für eine kleinere Sammlung
oder ein NAS. **Ein Album wird ganz oder gar nicht kopiert**, nie nur einige
seiner Fotos.

Keine Sammlung steht über den anderen: Jede enthält alle Alben oder nur einige.
In den Einstellungen unter Allgemein hat **Jede Synchronisierung bringt fehlende
Alben auch in** einen Schalter für jede offene Sammlung. Schalten Sie ihn für
die Sammlung ein, die alles enthalten soll, etwa die auf Ihrer großen
Festplatte: Jede Synchronisierung kopiert die Alben in sie, die nur ihre Kopien
enthalten. Am Anfang ist er eingeschaltet. Ausgeschaltet behält die Sammlung die
Alben, die sie enthält, und bekommt nur die, die Sie auswählen.

Jedes Album hat für jede Kopie einen Status, wie für jede Online-Sicherung:

- **Standard**: Es richtet sich nach der Kopie. **Standardmäßig alle Alben
  kopieren**, in den Einstellungen der Kopie, ist ja oder nein und gilt auch
  für Alben, die Sie später anlegen.
- **Kopieren**: Es kommt dorthin, was auch immer der Standard ist.
- **Nicht kopieren**: Es bleibt nicht dort, was auch immer der Standard ist.

Der Status wird an denselben Stellen gewählt wie der der Online-Sicherung: auf
der Seite der Alben; im Menü des Albums unter **Lokale Kopien**; in der rechten
Seitenleiste, wenn das Album offen und kein Foto ausgewählt ist; und auf der
Import-Seite für ein neues Album. Er lässt sich von jeder Ihrer Sammlungen aus
wählen. Vor der nächsten Synchronisierung wird nichts kopiert oder gelöscht.

**„Nicht kopieren“ löscht das Album von der Kopie.** Die Online-Sicherung
ist anders: Dort bleibt ein Album online, das Sie nicht mehr sichern.

- Sie werden zuerst gefragt. Bei der nächsten Synchronisierung wird das Album
  synchronisiert, dann wird jedes Foto in der Originalsammlung erneut gelesen
  und verglichen. Ein Foto, das dort fehlt oder beschädigt ist, bleibt auf der
  Kopie, und *rangée* nennt es Ihnen.
- Ein Album bleibt ganz auf der Kopie, und *rangée* sagt Ihnen warum, wenn sein
  Papierkorb dort noch Fotos enthält oder wenn es Dateien enthält, die der
  Originalsammlung fehlen, etwa die von darktable.
- Schalten Sie **Standardmäßig alle Alben kopieren** aus, fragt *rangée*, ob
  die Alben, die schon auf der Kopie sind, behalten oder gelöscht werden.
- Ein auf der Kopie angelegtes Album kommt in die Originalsammlung, wenn diese
  alle Alben behält, und bleibt auf der Kopie.
- Ein Album, das beide Sammlungen verlassen soll, bleibt in einer von ihnen.

**Einstellungen**, unter **Mehr** auf der Karte einer Kopie, öffnet ein Fenster
mit ihrem Ordner, ihrem Platz, dem, was die nächste Synchronisierung tut, und
ob standardmäßig alle Alben dorthin gehen. Eine Synchronisierung beginnt nicht,
wenn der Platz nicht reicht. **Aus dieser Liste entfernen**, ebenfalls unter
**Mehr**, nimmt eine Kopie von der Startseite, und was sie enthält, bleibt auf
ihrer Festplatte. Ist eine Kopie nicht verbunden, zeigen die Alben, was zuletzt
auf ihr gesehen wurde, mit dem Datum, und für sie lässt sich nichts auswählen.

Noch nicht übernommen: der Inhalt des Papierkorbs, die Dateien, die andere
Software neben die Fotos schreibt, und bearbeitete Kopien.

## Die Fotos einer Reise nach Hause holen

Auf Reisen können Sie in einer Sammlung des Laptops arbeiten und deren Fotos
danach in die Sammlung holen, die Sie zu Hause benutzen. Die beiden sind
getrennt, keine Kopien voneinander.

1. Verbinden Sie die Sammlung zu Hause. Ist sie nicht die Import-Sammlung,
   drücken Sie auf ihrer Karte **Hierher importieren**.
2. Öffnen Sie auf der Karte der Laptop-Sammlung **Mehr**, dann **Fotos dieser
   Sammlung in die Import-Sammlung holen…**.
3. Kreuzen Sie die Alben an, die geholt werden sollen. Jedes sagt, wie viele
   seiner Fotos neu sind.
4. Verfolgen Sie den Fortschritt unter **Aufgaben**. Es lässt sich anhalten;
   wiederholen Sie dasselbe, um den Rest zu holen.
5. Am Ende wählen Sie, ob die Fotos auf dem Laptop bleiben oder in seinen
   Papierkorb kommen.

Was geholt wird, und wie:

- Ein Foto wird an seinem Inhalt erkannt. Eines, das die Sammlung zu Hause
  schon hat, auch in einem anderen Album oder unter anderem Namen, wird nicht
  noch einmal kopiert. Eines in ihrem Papierkorb wird ausgelassen.
- Jede Datei wird zurückgelesen und verglichen. Eine auf dem Laptop
  beschädigte Datei wird nicht kopiert, und das **Protokoll** nennt sie.
- Haben beide Sammlungen ein Album gleichen Namens mit anderen Fotos, fragt ein
  Fenster: das des Laptops **Umbenennen** oder beide **Zusammenführen**. Das
  Zusammenführen kopiert die Fotos des Laptops in das Album zu Hause. Danach
  wählen Sie, was auf dem Laptop geschieht: nichts ändern, seine Fotos in
  seinen Papierkorb verschieben oder die fehlenden Fotos dorthin kopieren.
- Ein anderes Foto mit gleichem Namen bekommt eine Nummer, samt seiner
  Raw-Datei.
- Was über ein Foto gesagt wird und was berechnet wurde, kommt mit. Sagen beide
  Sammlungen dieselbe Art von Angabe, bleibt die spätere.
- Die Bearbeitungen von darktable und die exportierten Kopien kommen mit.
  Unterscheiden sie sich, bleiben die der Sammlung zu Hause, wie sie sind.
- Auf dem Laptop ändert sich während des Kopierens nichts. Nur Fotos, die mit
  allem, was dazugehört, in der Sammlung zu Hause sind, können in den
  Papierkorb des Laptops kommen, aus dem sie zurückgeholt werden können.

### Den Laptop für die nächste Reise leeren

Sind die Fotos in der Sammlung zu Hause und im Papierkorb des Laptops, lässt
sich der Laptop in einem Zug leeren. Die Sammlung zu Hause muss verbunden und
die Import-Sammlung sein: Dort werden die Fotos zuerst geprüft.

- Öffnen Sie auf der Karte der Laptop-Sammlung **Mehr**, dann **Diese Sammlung
  für die nächste Reise leeren…**. Ein Fenster sagt, wie viele Fotos gelöscht
  würden und wie viel Platz das schafft, und fragt zuerst.
- Gelöscht werden nur Fotos im Papierkorb, und erst nachdem jede Datei ihrer
  Kopie in der Sammlung zu Hause gelesen und als gleich befunden wurde. Ein
  Foto, dessen Kopie fehlt oder beschädigt ist, bleibt, ebenso eines, das
  seitdem auf dem Laptop geändert wurde. Das **Protokoll** nennt sie.
- Fotos, die Sie auf der Reise weggeworfen haben, kamen nie in die Sammlung zu
  Hause. Ein Kästchen, zunächst nicht angekreuzt, löscht auch sie.
- Ein Album ohne Fotos kommt in den Papierkorb der Sammlung.
- Der Laptop merkt sich die so gelöschten Fotos. Sind sie bei der nächsten
  Reise noch auf der Karte, zeigt die Importseite sie als schon importiert.

Die Karte der Laptop-Sammlung sagt, wie viele ihrer Fotos nicht in der
Import-Sammlung sind.

## Konten

Ein Konto ist ein Ort online, den *rangée* erreichen kann. Sie fügen Ihre
Konten in den Einstellungen unter **Konten** hinzu. Am Anfang ist die Liste
leer: Um Ihre Fotos zu importieren, zu sortieren und zu beschreiben, braucht
*rangée* keines.

Welche Alben gesichert werden, wählen Sie bei jedem Album. Was die Fotos
begleitet, die Sie teilen, stellen Sie unter **Teilen** ein.

- **Ihr S3**: Ihr eigener Speicher, den Sie bei OVH oder anderswo mieten oder
  selbst betreiben. Für die Sicherung und für Alben, die als Webseite geteilt
  werden.
- **SFTP**: Dateien auf einem Server, unterwegs verschlüsselt, über SSH.
  Ebenfalls für beides.
- **FTPS**: Dateien auf einem Server, über FTP mit Verschlüsselung.
  Ebenfalls für beides.
- **FTP**: Dateien auf einem Server, ohne Verschlüsselung. Ebenfalls für
  beides.
- **Immich**: Ihr eigener Fotoserver. Zum Teilen.
- **Pixelfed**: ein soziales Netzwerk für Fotos. Zum Teilen.
- **Wikimedia Commons**: freie Fotos, für Wikipedia. Zum Teilen, noch nicht
  fertig.
- **OVH API**: der Schlüssel, der liest, was Ihre Speicher bei OVH wirklich
  kosten. Weder für die Sicherung noch zum Teilen. Siehe [Was es wirklich
  kostet](#was-es-wirklich-kostet).

Sie können von jeder Art mehrere Konten haben, und ein Konto kann sowohl für
die Sicherung als auch für die geteilten Alben dienen.

### Ein Konto hinzufügen

Drücken Sie **Konto hinzufügen**, wählen Sie die Art, und füllen Sie dann
aus, was sie braucht. *rangée* probiert das Konto aus, bevor es hinzugefügt
wird, und sagt, warum, wenn es nicht funktioniert. Sie können Ihre Eingaben
korrigieren oder **Trotzdem behalten** drücken, um sie später zu
korrigieren. Jeder Art können Sie einen Namen Ihrer Wahl geben.
**Testen** probiert das Konto jederzeit so aus, wie es eingegeben ist, und
speichert nichts. Bei einem Server mit Webadresse sendet es auch eine winzige
Seite, sieht sie an wie jeder andere und nimmt sie wieder weg.

- **Ihr S3**: der Endpoint, also die Adresse, die das Unternehmen für den
  Speicher angibt; der Name des Containers, den andere Bucket nennen; und die
  beiden Schlüssel. Für OVH sagt das Fenster Schritt für Schritt, was dort zu
  tun ist.
- **SFTP**: der Server, der Benutzer und ein Passwort oder ein
  SSH-Schlüssel. Wählen Sie für einen Schlüssel die Datei des privaten,
  deren Name nicht auf `.pub` endet. *rangée* merkt sich, wo die Datei liegt,
  und kopiert sie nie. Der Server zeigt zuerst seinen eigenen Schlüssel, und
  kein Passwort wird gesendet, bevor Sie ihn akzeptieren.
- **FTPS** und **FTP**: der Server, der Benutzer und das Passwort. Der
  Anbieter, bei dem Ihre Website liegt, gibt Ihnen diese drei, oft unter
  „FTP-Zugang“. **Bei FTP können andere unterwegs Ihr Passwort und Ihre
  Dateien lesen.** Nehmen Sie lieber SFTP oder FTPS, wenn der Server eines
  davon anbietet.
- **Der Port**, für SFTP, FTPS und FTP: Lassen Sie ihn leer für den üblichen,
  22 für SFTP, 21 für FTPS und FTP. Geben Sie einen anderen ein, wenn der
  Anbieter ihn nennt. Ein Server, der FTPS nur auf Port 990 annimmt,
  funktioniert nicht mit *rangée*.
- **Die Webadresse und die beiden Ordner**, für SFTP, FTPS und FTP: Ein
  Server hat oft eine Adresse, um Dateien zu senden, und eine andere, um sie
  im Browser zu sehen. Geben Sie beide ein, jede mit ihrem Ordner. Die beiden
  Ordner sind derselbe Ort: Oft sieht man den Ordner `www/photos` von
  `ftp.example.org` unter `https://www.example.org/photos`. Nur als
  Webseite geteilte Alben brauchen sie: Eine Sicherung kommt ohne sie aus.
- **Immich**: siehe [Einrichten](#einrichten).
- **Pixelfed**: siehe [Ihr Konto verbinden](#ihr-konto-verbinden).

Passwörter und Schlüssel liegen im Schlüsselbund des Rechners, nie in der
Sammlung.

### Ein Konto ändern oder entfernen

Die Liste sagt zu jedem Konto, wofür es verwendet wird, mit einem Link
dorthin. **Bearbeiten** ändert seine Adresse, seine Schlüssel oder sein
Passwort. **Entfernen** sagt Ihnen zuerst, wofür das Konto verwendet wird,
und fragt nach. Was es online enthält, bleibt dort.

### Ihre Konten auf einen anderen Rechner mitnehmen

Sie auf einem neuen Laptop von Hand hinzuzufügen dauert lange. Unter
**Einstellungen**, **Konten**:

- **Konten exportieren…** macht eine Datei mit allen: ihren Schlüsseln, ihren
  Passwörtern und Ihren Sicherungen mit deren Passphrasen. Sie wählen ein
  Master-Passwort, das die Datei verschlüsselt.
- **Konten importieren…** fragt auf dem anderen Rechner nach dieser Datei und
  ihrem Passwort. Die Konten, die dort noch fehlen, werden hinzugefügt.
- **Wenn ein Konto auf beiden Seiten ist, aber anders**, sagt *rangée*, was
  anders ist, und fragt, welches bleiben soll: das auf Ihrem Rechner oder das
  in der Datei.

Wenn Sie das Master-Passwort vergessen, kann niemand die Datei öffnen. Wer
beides hat, kann Ihre Konten benutzen: Bewahren Sie sie getrennt auf und
löschen Sie die Datei nach dem Import. Die Dateien Ihrer SSH-Schlüssel sind
nicht darin: Kopieren Sie sie selbst. Wikimedia Commons verlangt vielleicht,
dass Sie sich neu verbinden.

## Online sichern

*rangée* kann eine Kopie der Alben, die Sie wählen, und dessen, was Sie über
ihre Fotos sagen, an Ihren eigenen S3-Speicher senden, oder über SFTP, FTPS oder
FTP an Ihren Server. Alles wird auf Ihrem Rechner verschlüsselt, bevor es ihn
verlässt. Die Firma, die es aufbewahrt, sieht weder Ihre Fotos noch deren Namen;
sie sieht, wie viele Dateien es sind, wie groß sie sind und wann sie ankommen.

Sichern und Wiederherstellen wurden beide bei OVH erprobt, auf dem S3-Speicher
des Autors, mit einem einzigen Album von 20 Fotos, aber noch nicht mit einer
großen Sammlung. Die Sicherung über SFTP, FTPS und FTP wurde noch nicht mit
einem echten Hosting-Anbieter erprobt. Verlassen Sie sich bis dahin nicht auf
sie als einzige Kopie.

### Die Sicherung einrichten

[Fügen Sie das Konto](#ein-konto-hinzufügen) in den Einstellungen unter
Konten hinzu, wenn es dort fehlt. Drücken Sie dann daneben auf **Bearbeiten**
und auf **Auf diesem Konto sichern…**. Ein Fenster fragt:

1. Bei einem Server: in welchen Ordner die Sicherung kommt. Am besten in
   einen, den keine Website zeigt. *rangée* legt ihn an, wenn es ihn nicht
   gibt.
2. Die Passphrase mit 12 Zeichen oder mehr, zweimal eingegeben. Oder drücken
   Sie **Erzeugen**: *rangée* zieht sechs englische Wörter zufällig und zeigt
   sie. Enthält das Konto schon eine Sicherung dieser Fotos, geben Sie deren
   Passphrase ein.

Drücken Sie **Diese Sicherung hinzufügen**. Das Fenster des Kontos öffnet
sich wieder, mit seiner Sicherung: Wählen Sie von dort aus, [welche
Alben](#die-alben-auswählen) dorthin gehen. Noch wird kein Foto gesendet:
Drücken Sie dafür **Jetzt sichern**.

Ein Container oder ein Ordner eines Servers enthält die Sicherung aller Ihrer
Sammlungen, mit einer einzigen Passphrase. Was zwei Sammlungen beide enthalten,
wird nur einmal gesendet.

Schreiben Sie die Passphrase auf Papier und bewahren Sie sie getrennt vom
Rechner auf. Niemand kann die Sicherung ohne sie öffnen, auch Sie nicht, und
nichts kann sie ersetzen.

**Kopieren** und **Als Text speichern…** bringen die Passphrase anderswohin:
in einen Passwortmanager, zum Drucker, auf einen USB-Stick. Sie stehen bei
ihr in diesem Fenster und in dem des Kontos, solange der Schlüsselbund sie
aufbewahrt. Jeder kann die Textdatei lesen: Lassen Sie sie nicht auf dem
Rechner.

Die Passphrase liegt im Schlüsselbund des Rechners, nie in der Sammlung.
**Vergessen** nimmt sie heraus. Die Sicherung bleibt online, aber *rangée* kann
sie erst wieder nutzen, wenn Sie die Passphrase neu eingeben.

Ein Server prüft nicht, was er empfängt. Deshalb liest *rangée* jede Datei
zurück, nachdem es sie über SFTP, FTPS oder FTP gesendet hat: Das dauert länger
als bei Ihrem S3-Speicher.

### Mehrere Sicherungen

Jede Online-Sicherung hat ihre Karte auf der Startseite, neben denen Ihrer
Kopien: Sie nennt die Art des Speichers, wie viele Alben sie enthält und wie
es um sie steht.

**Jetzt alles sichern**, unter **Mehr** auf der Karte der ersten Sammlung,
führt alle aus: zuerst die Kopien, die verbunden sind, dann die
Online-Sicherungen, eine nach der anderen. Ein günstiger Speicher kann alles
enthalten und ein schnellerer nur einige Alben: Jeder hat eine eigene
Passphrase und eigene Alben.

**Einstellungen**, unter **Mehr** auf der Karte, öffnet das Fenster des Kontos,
in dem sich alles ändern lässt: die Passphrase, ob standardmäßig alle Alben
dorthin gehen und, bei Ihrem S3, die Art des Speichers und sein Preis.
**Entfernen** am Ende dieses Fensters beendet diese Sicherung und vergisst ihre
Passphrase. Was sie enthält, bleibt online, und ihr Konto bleibt unter Konten.
In der 3-2-1-Regel zählen die Fotos, die an jede Online-Sicherung gesendet
wurden.

### Die Alben auswählen

**Ein Album wird ganz oder gar nicht gesichert.** Alle seine Fotos und
Videos gehen mit, samt dem, was Sie dazu sagen. Nur einen Teil der Fotos
eines Albums zu sichern ist nicht möglich: Um einige auszunehmen,
verschieben Sie sie in ein anderes Album.

Jedes Album hat für jeden Speicher einen Status. Einer, den ein anderer
Container füllt, wird bei den Alben nicht gezeigt: Er enthält, was der andere
ihm schickt.

- **Standard**: Es richtet sich nach dem Speicher. **Standardmäßig alle Alben
  sichern**, im Fenster ihres Kontos, ist ja oder nein und gilt auch für die
  Alben, die Sie später anlegen. Am Anfang ist es nein.
- **Sichern**: Es geht dorthin, was auch immer der Standard ist.
- **Nicht sichern**: Es geht nicht dorthin, was auch immer der Standard ist.

Der Status wird an drei Stellen gesetzt: auf der Seite der Alben, die ein
Klick auf **Alben** in der linken Leiste öffnet und die zu jedem Album sagt,
wie es um seine Sicherung steht; im Menü des Albums, unter
**Online-Sicherung**; und in der rechten Leiste, wenn das Album offen und
kein Foto ausgewählt ist.

Werden Fotos in ein neues Album importiert, fragt die Import-Seite dasselbe
unter dem Namen des Albums, für jede Kopie und jeden Speicher.

**Dieses Album jetzt sichern**, im selben Menü, sendet dieses Album ohne die
anderen. Sollte es dort nicht gesichert werden, wird sein Status
**Sichern**.

Ein Album, das Sie nicht mehr sichern, wird nicht mehr gesendet. Was davon
gesendet wurde, bleibt online und wird mit dem Rest wiederhergestellt. Wird
eine Sicherung mitten in einem Album angehalten, sendet die nächste, was
davon fehlt.

### Die Speicherart

Die Seite einer Sicherung auf Ihrem S3 bietet drei an, für die ab dann
gesendeten Fotos. **Standard** hat keine Bedingungen. **Infrequent Access** und
**Active Archive** sind für das gedacht, was selten gelesen wird: OVH berechnet
das Zurückholen der Fotos und mindestens 30 oder 90 Tage. Nicht jede Region hat
sie. Vergleichen Sie zuerst die Preise. Die langsamste Art, Cold Archive, wird
nicht angeboten: Ihre Fotos muss man anfordern und dann abwarten.

### Die Fotos senden

Drücken Sie **Jetzt sichern**, auf der Startseite oder in den Einstellungen.
Gesendet wird nur, was die Sicherung noch nicht enthält. Die Aufgaben
zeigen, wie viele Dateien und welche Menge gesendet sind, und die
verbleibende Zeit. Sie können jederzeit anhalten: Die nächste Sicherung
macht dort weiter. Eine Datei, die nicht gesendet werden konnte, steht im
Protokoll und wird beim nächsten Mal gesendet.

Die Startseite hat für jeden Speicher eine Karte **Online-Sicherung**. Sie
sagt, wie viele Fotos noch zu senden sind, wann zuletzt gesichert wurde und
was der Speicher im Monat kostet. *rangée* sichert nie von selbst: Drücken Sie
die Schaltfläche nach jedem Import. Die Karte zeigt vier der Fotos, die der
Speicher enthält, aus den kleinen Bildern, die auf Ihrem Rechner aufbewahrt
werden.

Eine Sicherung sendet die Alben aller offenen Sammlungen, eine Sammlung nach
der anderen. Eine Sammlung, die nicht verbunden ist, wird am Ende genannt:
Deren Alben bleiben online, wie sie zuletzt gesendet wurden. Sind mehrere
Sammlungen offen, ist das Datum auf der Karte das der Sammlung, deren Sicherung
am längsten her ist.

Haben Sie ein Album auf einer Kopie einer Sammlung geändert und von dort aus
gesichert, bittet *rangée* Sie, die beiden zuerst zu synchronisieren. Sonst
würden die älteren Titel und Herzen dieser Sammlung online die neueren
ersetzen.

Ein Symbol zeigt, wie es um jede Sicherung steht: gesichert, wartet auf die
nächste Sicherung, wird gesendet, unterbrochen, fehlgeschlagen, nicht
gesichert, oder nicht mehr gesichert, aber noch online. Der Mauszeiger
darüber sagt, was davon.

### Die Sicherung durchsehen

Um ein Foto wiederzufinden, müssen Sie kein Album wiederherstellen. Drücken
Sie im Menü **Mehr** der Karte der Sicherung auf **Durchsuchen…**. Ein
Fenster zeigt die Alben, die online sind, mit ihren kleinen Bildern und
Texten.

- **Welche Sicherung** geht zu einem früheren Tag zurück, um ein seitdem
  gelöschtes Foto oder Album zu finden.
- Ein Doppelklick öffnet ein Foto in voller Größe. Links und Rechts gehen zum
  vorigen und zum nächsten, Escape geht zurück zur Liste.
- Um Fotos zurückzubekommen, haken Sie sie an und drücken Sie **Zurückholen**.
  Sie werden in ihr Album kopiert, in die Sammlung, aus der sie kommen, wenn
  sie offen ist, sonst in die Import-Sammlung. Ihre Rohdateien, Ihre Texte und
  Ihre Herzen kommen mit, und jede Datei wird geprüft. Ein verschwundenes Album
  wird neu angelegt.

Ein Foto, das noch in der Sammlung ist, wird nicht zweimal kopiert, und eines
im Papierkorb seines Albums kommt von dort zurück. Hat ein anderes Foto des
Albums denselben Namen, wird nichts ersetzt, und das **Protokoll** sagt es.
Eine Datei, die in der Sammlung liegt, aber beschädigt ist, wird nicht
repariert: Stellen Sie dafür ihr Album in einem leeren Ordner wieder her.

Die kleinen Bilder und die Texte bleiben auf Ihrem Rechner, damit sich ein
Album beim nächsten Mal sofort öffnet, auch ohne Netz. **Kleine Bilder
löschen** entfernt sie. Fotos, die Sie in voller Größe angesehen haben,
werden beim Schließen des Fensters gelöscht. Die Sicherung selbst ändert sich
nie.

Bei OVH kostet es mit **Infrequent Access** und **Active Archive** etwas, ein
Foto zu öffnen oder zurückzuholen. Das Ansehen der Alben und der kleinen
Bilder kostet nichts. Dieses Fenster wurde nur mit einem Testspeicher
erprobt, noch nicht bei OVH.

### Die Fotos wiederherstellen

Drücken Sie **Wiederherstellen…** auf der Karte der Sicherung, auf der
Startseite. Ein Fenster fragt:

- **Welche Sammlung**, wenn der Speicher die Sicherung mehrerer enthält: Eine
  Wiederherstellung bringt die Alben von einer zurück. Für eine andere stellen
  Sie noch einmal wieder her, in einem anderen Ordner.
- **Welche Sicherung**: die letzte oder eine frühere, nach Datum.
- **Welche Alben**: alle oder die, die Sie ankreuzen. Bei jedem stehen die
  Anzahl der Fotos und die Größe.
- **Wohin**: in einen leeren Ordner oder auf eine leere Festplatte.

Das Fenster sagt, wie viel wiederherzustellen ist und wie viel Platz frei ist.
Reicht der Platz nicht, beginnt nichts. Die Fotos werden einzeln
heruntergeladen, entschlüsselt und mit ihrer Prüfsumme verglichen. In Ihren
Sammlungen und online ändert sich nichts.

Die Aufgaben zeigen den Fortschritt, und Sie können anhalten. Um
fortzufahren, stellen Sie dieselben Alben erneut in denselben Ordner wieder
her: Was schon da ist, wird nicht zweimal heruntergeladen. Am Ende sagt
*rangée*, wie viele Fotos zurück sind, und nennt jede Datei, die nicht
zurückkam, mit dem Grund.

Der Ordner ist dann eine Sammlung von *rangée* wie jede andere: Drücken Sie
**Diese Sammlung öffnen**, um ihre Alben zu sehen. Haben Sie nur einige Alben
wiederhergestellt, ist es eine Kopie, die nur diese enthält. Sie lässt sich wie
jede andere synchronisieren und online sichern.

Die Firma kann das Zurückholen der Fotos berechnen, vor allem bei den
Speicherarten für selten Gelesenes.

### Wie Ihr S3-Speicher funktioniert, und was berechnet wird

![Wie Ihr S3-Speicher funktioniert, und was berechnet wird](s3.svg)

S3 ist eine Art, Dateien auf den Rechnern einer Firma aufzubewahren und zu
bezahlen, was man nutzt. Amazon war damit zuerst da; viele andere Firmen
bieten heute Speicher an, der genauso funktioniert, darunter OVH. Ihre Dateien
liegen in einem **Container**, auch „Bucket“ genannt. Eine Größe ist nicht zu
wählen: Er wächst mit dem, was Sie hineinlegen. Zwei Schlüssel öffnen ihn, und
sein Endpoint sagt, wo er liegt.

Es gibt keinen einzelnen Preis. Die Rechnung zählt mehreres zusammen, und jede
Firma hat ihre eigenen Preise:

- **Speicher**: was Sie aufbewahren, so lange Sie es aufbewahren. Der Preis
  gilt für 1 GB im Monat: 100 GB für einen halben Monat kosten so viel wie 50
  GB für einen ganzen. Ist **Versioning** eingeschaltet, zählen auch die alten
  Versionen, die ein Container behält.
- **Hochladen**, auch „Ingress“ oder eingehender Datenverkehr: was Sie senden.
  Die meisten Firmen berechnen es nicht.
- **Herunterladen**, auch „Egress“ oder ausgehender Datenverkehr: alles, was
  den Container in Richtung Internet verlässt. Das ist, was Sie lesen, wenn
  Sie eine Sicherung durchsuchen oder wiederherstellen, und auch jedes Foto,
  das sich jemand in einem als Webseite geteilten Album ansieht. Manche Firmen
  berechnen jedes GB, und das kann mehr kosten, als dieses GB einen Monat lang
  aufzubewahren. Es ist die übliche Überraschung auf einer Rechnung.
- **Anfragen**: Jede Datei, die gesendet, gelesen oder aufgelistet wird, ist
  eine Anfrage. Manche Firmen berechnen sie, je tausend.
- **Kalter Speicher**: Die Arten für das, was selten gelesen wird, kosten beim
  Aufbewahren weniger. Aber jedes zurückgelesene GB hat einen Preis,
  zusätzlich zum Herunterladen, und eine früh gelöschte Datei wird berechnet,
  als wäre sie eine bestimmte Zahl von Tagen geblieben.

Bei OVH wird mit der Art **Standard** nur der Speicher bezahlt: Hochladen,
Herunterladen und Anfragen sind kostenlos. **Infrequent Access** und **Active
Archive** fügen den Preis für das Zurücklesen hinzu, und mindestens 30 oder 90
Tage. So stand es im Dezember 2026 auf [der Seite von
OVH](https://www.ovhcloud.com/en-ie/public-cloud/object-storage/classes/).
Amazon zum Beispiel berechnet auch [das Herunterladen und die
Anfragen](https://aws.amazon.com/s3/pricing/). Sehen Sie sich die Preise Ihrer
Firma an, bevor Sie wählen.

Ein Beispiel mit erfundenen Preisen: Bei 0,01 € für 1 GB im Monat kostet eine
Sicherung von 500 GB jeden Monat 5 €. Kostet das Herunterladen 0,05 € für 1
GB, so kostet es einmal 25 €, sie ganz wiederherzustellen. Wo das
Herunterladen kostenlos ist, kostet es nichts zusätzlich.

### Was es kostet

*rangée* schätzt, was jeder Speicher im Monat kostet: für jedes Album auf der
Seite der Alben und in der rechten Seitenleiste, und für jeden Speicher auf
der Startseite. Bei einem Album, das nicht zu einem Speicher geht, sagt die
Seite, was es dort kosten würde.

Die Schätzung zählt alles, was nach der vollständigen Sicherung dort sein
soll. Für OVH nimmt *rangée* dessen öffentliche Preise vom Dezember 2026, ohne
Steuern. Für ein anderes Unternehmen geben Sie im Fenster ihres Kontos den
Preis für 1 GiB im Monat ein; was Sie dort eingeben, ersetzt auch den Preis
von OVH. Für einen Server über SFTP, FTPS oder FTP wird nichts geschätzt.

Das Zurückholen von Fotos, die älteren Versionen, die ein Container behält,
und die Mindestdauer, die OVH berechnet, sind nicht mitgezählt. Es gilt die
Rechnung des Unternehmens.

### Was es wirklich kostet

Die Schätzung ist nur eine Berechnung. Liegen Ihre Speicher bei OVH, kann
*rangée* auch lesen, was OVH wirklich dafür berechnet. Ein anderes Unternehmen
kennt es noch nicht.

Die Schlüssel eines Speichers können nicht lesen, was er kostet: OVH verlangt
einen anderen Schlüssel. Wenn Sie Ihren S3-Speicher bei OVH hinzufügen, bietet
*rangée* an, auch diesen Schlüssel hinzuzufügen. Sie können es auch später tun:

1. Drücken Sie unter **Einstellungen**, **Konten** auf **Konto hinzufügen**
   und wählen Sie **OVH API**.
2. Drücken Sie auf **Seite von OVH öffnen** und melden Sie sich dort mit
   dem Konto an, das Ihre Container enthält.
3. Geben Sie dem Schlüssel einen Namen und wählen Sie, wie lange er gilt.
   Lassen Sie die zwei Zeilen, die mit GET beginnen, wie sie sind: Mit ihnen
   kann der Schlüssel nur Ihre Projekte und deren Nutzung lesen. Er kann
   nichts bestellen, ändern oder löschen.
4. Wenn sich die Internetadresse Ihres Zuhauses nie ändert, können Sie nur
   diese Adresse erlauben. Der Schlüssel nützt dann anderswo niemandem, aber
   auch *rangée* kann die Kosten auf einer Reise nicht lesen.
5. Drücken Sie bei OVH auf **Create keys** und kopieren Sie die drei
   Codes nach *rangée*. OVH zeigt sie nur einmal. Sie liegen im Schlüsselbund
   Ihres Rechners.

Eine Kachel der Startseite zeigt dann die Summe dieses Monats bis jetzt und
die des Vormonats. Drücken Sie darauf, um jeden Container Monat für Monat zu
sehen. Gezählt werden nur die Container, die *rangée* verwendet, nicht die
anderen, die Sie dort vielleicht haben.

*rangée* fragt OVH einmal am Tag. **Kosten lesen**, in diesem Fenster, fragt
sofort noch einmal.

Die Beträge sind die, die OVH zählt. Sie können von Ihrer Rechnung
abweichen, zum Beispiel durch die Steuer.

### Ein Container, den OVH in eine andere Region kopiert

OVH kann einen Container von selbst in eine andere Region kopieren, was dort
Replikation heißt. Sie schalten sie bei OVH ein. Drücken Sie im Fenster des
Kontos **Duplizieren**, und geben Sie Endpoint und Name des anderen
Containers ein. Er wird zu einem weiteren Konto. Alles andere wird
übernommen; die Schlüssel müssen den anderen Container lesen können.

Das Duplikat ist ein Speicher wie die anderen, aber **OVH füllt ihn aus einem
anderen Container** ist eingeschaltet: *rangée* sendet nichts dorthin. Nach
jeder Sicherung sieht *rangée* nach, welche Fotos dort angekommen sind, und
danach eine Stunde lang alle fünf Minuten, bis alle da sind. **Prüfen** sieht
sofort nach. Ein Foto zählt dort, als weitere Kopie in der 3-2-1-Regel,
sobald alle seine Dateien angekommen sind. Beide Container hängen weiterhin
an Ihrem einen Konto bei OVH.

Geht der erste Container verloren, öffnen Sie das Fenster des Kontos des
Duplikats und schalten Sie **OVH füllt ihn aus einem anderen Container** aus:
Die Sicherungen gehen dort weiter. Der erste wird dafür nicht gebraucht.

OVH kopiert nicht von selbst, was vor dem Einschalten der Replikation
gesendet wurde: Lassen Sie dort die vorhandenen Objekte replizieren. Wenn
Sie die Passphrase des ersten Containers ändern, geben Sie die neue auch im
Duplikat ein.

### Die Passphrase ändern

Geben Sie eine andere Passphrase ein oder erzeugen Sie eine, und drücken Sie
**Passphrase ändern**. Die Fotos werden nicht noch einmal gesendet. Ein
Container, der Versionen behält, hat noch seinen früheren Schlüssel, den die
frühere Passphrase öffnet: Hat jemand diese Passphrase gesehen, beginnen Sie
in einem neuen Container von vorn.

## Importieren

### Von einer Karte oder aus einem Ordner

Eine Quelle ist ein Datenträger mit einem Ordner `DCIM` oder ein beliebiger
Ordner, den Sie wählen, samt Unterordnern. Jede Datei wird kopiert, aus der
Sammlung zurückgelesen und anhand der SHA-256-Prüfsumme verglichen, bevor sie
als importiert zählt. Ein Import hält an, sobald die Festplatte eine Datei
ablehnt oder wenn drei Kopien in Folge von ihrer Quelle abweichen.

![Was ein Import mit einer Datei macht](import.svg)

### Von einem Telefon oder einer Kamera per USB

Das Gerät erscheint auf der Startseite und unter den Quellen der Seite
Importieren. Ein Telefon muss entsperrt sein, und als USB-Verwendung muss
„Bilder übertragen“ (PTP) gewählt sein. Seine Bildordner werden aufgeführt,
jeder mit einem Feld: Der Kameraordner eines Telefons ist von Anfang an
angehakt. Was von einem Gerät geholt wurde, wird in der Import-Sammlung
vermerkt, sodass beim nächsten Mal nur das Neue gezeigt wird. Dateien werden
nach den Regeln einer Speicherkarte kopiert, überprüft und gelöscht.

Noch nicht: Filme von einem Gerät zeigen vor dem Import keine Vorschau, und
ein angehaltener Import von einem Gerät beginnt nicht von selbst wieder.

### Wählen, was importiert wird

- Die Quelle wird mit **einer Zeile pro Ereignis** gezeigt, mit einigen
  ihrer Fotos. Ein Ereignis ist, was an einem Ort ohne eine Pause von mehr
  als einem Tag aufgenommen wurde: Eine Nacht, die über Mitternacht
  hinausgeht, bleibt auf einer Zeile. Fotos, die nicht sagen, wo sie
  aufgenommen wurden, werden nach sechs Stunden ohne Foto getrennt. Die Liste kann nach Datum, dann Ort, oder nach Ort, dann
  Datum geordnet werden.
- Die Kästchen **JPEG/HEIF**, **Raw** und **Videos** legen fest, welche
  Dateien importiert werden; *rangée* merkt sie sich. Ein Foto, das nur ein
  JPEG hat, wird ausgelassen, wenn JPEG/HEIF nicht angekreuzt ist, und die
  Seite sagt, wie viele es sind. Was ausgelassen wird, bleibt auf der Karte
  und wird nie gelöscht. Sie können es später importieren: Eine Raw-Datei
  kommt dann zu ihrem Foto.
- Haken Sie die Zeilen an, die importiert werden sollen, indem Sie darauf
  klicken oder darüber ziehen.
- Geben Sie einen **Albumnamen** ein und klicken Sie dann auf die Zeilen,
  die hineingehören. Zeilen mit demselben Namen teilen sich das Album;
  Zeilen ohne Album werden nach Tag abgelegt.
- Unter dem Albumnamen nehmen drei freiwillige Felder einen **Titel, eine
  Bildunterschrift und Stichwörter** auf. Sie werden auf jedes Foto
  geschrieben, das in dieses Album importiert wird. Fotos, die bereits in der
  Sammlung sind, bleiben, wie sie sind.
- **Bereits importierte** Zeilen sagen das, und auch wann. Eine Datei, deren
  Inhalt bereits in der Sammlung ist, wird nicht noch einmal kopiert; dieselbe
  Karte zweimal zu importieren schadet also nicht. Ein Foto im Papierkorb eines
  Albums zählt als importiert, bis dieser Papierkorb geleert wird.
- Hat eine andere Ihrer Sammlungen die Fotos, sagt die Zeile es und ist am
  Anfang nicht angehakt, auch wenn diese Sammlung nicht verbunden ist. Haken
  Sie sie an, um sie auch in dieser Sammlung zu haben.

### Nach dem Import

Vier Felder oben auf der Seite Importieren sagen, was aus den Fotos
berechnet wird, sobald sie importiert sind: **Qualität und ähnliche Fotos**,
**Fotos beschreiben**, **Personen finden**, **Text lesen**. Das Beschreiben
braucht das erste. Ihr Anfangszustand wird in den Einstellungen festgelegt.
Nichts wird berechnet, wenn kein Feld angehakt ist; ältere Alben werden über
ihr Menü verarbeitet. Siehe [Was *rangée* aus Fotos
berechnet](#was-rangée-aus-fotos-berechnet).

### Kopieren oder verschieben

Wählen Sie oben auf der Import-Seite **Kopieren** oder **Verschieben**:

- **Kopieren**: Die Fotos bleiben auch dort, wo sie sind. Das ist die Wahl zu
  Beginn; für eine Karte, ein Handy oder eine Kamera lässt sie sich in den
  Einstellungen ändern.
- **Verschieben** von derselben Festplatte: Die Fotos wechseln den Ordner, und
  nichts wird neu geschrieben. Das geht schneller und braucht keinen
  zusätzlichen Platz. Jede Datei wird einmal gelesen, für ihre Prüfsumme.
- **Verschieben** von anderswo: Jedes Foto wird kopiert. Sobald alle kopiert
  und überprüft sind, werden sie an ihrem alten Platz gelöscht. Nach einem
  angehaltenen oder abgebrochenen Import wird nichts gelöscht, ebenso keine
  Datei, die sich seitdem geändert hat, und keine, die einen anderen Namen
  bekam, weil ihrer vergeben war.

**Verschieben** wird bei einer schreibgeschützten Quelle nicht angeboten. Leer
gewordene Ordner bleiben, wo sie sind. Fällt beim Verschieben der Strom aus,
findet *rangée* die Fotos beim nächsten Öffnen der Sammlung wieder und legt die
zurück, die noch in keinem Album sind.

XMP-Dateien, etwa die von darktable, gehen mit ihrem Foto. Ist das Foto schon
in der Sammlung, bleibt seine XMP-Datei, wo sie war.

### Fotos, die Sie schon in Ordnern haben

*rangée* arbeitet nicht in einem Ordner, der schon Fotos enthält: Eine neue
Sammlung beginnt leer. So bringen Sie alte Ordner in Ordnung:

1. Drücken Sie **Neue Sammlung beginnen…** und wählen Sie einen leeren Ordner,
   wenn Sie möchten auf derselben Festplatte.
2. Drücken Sie auf der Import-Seite **Ordner wählen…** und wählen Sie den alten.
3. Wählen Sie **Verschieben** und benennen Sie die Alben wie bei jedem Import.

## Aufgaben, und Beenden, während sie laufen

Der Bereich Aufgaben unten im Fenster zeigt jeden Vorgang mit seinem
Fortschritt, der vergangenen Zeit, der verbleibenden Zeit und dem
voraussichtlichen Ende. Eine Aufgabe kann angehalten werden; was sie getan
hat, bleibt getan. Das Protokoll daneben führt Datei für Datei auf, was
geschehen ist. Während eine Aufgabe läuft, zeigt ein Kreis um das Symbol der
Schaltfläche **Aufgaben**, wie weit sie ist.

Alben, die auf Verarbeitung warten, bilden im selben Bereich eine
Warteschlange, eine Zeile pro Album. Pfeile rücken ein Album nach vorn oder
nach hinten, eine Schaltfläche pausiert es, und eine weitere hält an, was für
es noch zu tun bleibt. Die Warteschlange liegt in der Sammlung.

![Die Warteschlange der zu verarbeitenden Alben](queue.svg)

Wenn Sie beenden, während ein Vorgang läuft, fragt *rangée* zuerst:

- **Nicht beenden.**
- **Beenden und Aufgaben anhalten**: Beim nächsten Mal geht nichts weiter,
  und die Warteschlange der Alben wird geleert.
- **Beenden und beim nächsten Start fortsetzen**: Ein Import, eine Überprüfung
  und die wartenden Alben machen dort weiter, wo sie angehalten haben, sobald
  ihre Sammlung das nächste Mal geöffnet wird.

## Mitteilungen

Die Glocke, oben rechts im Fenster direkt links vom Menü, bewahrt auf, was
Sie wissen sollten. Ein Punkt an ihr sagt, dass es eine ungelesene
Mitteilung gibt. Ein Klick darauf, oder Strg+M, öffnet die Liste, nach Art
geordnet:

- **Probleme**: Eine Aufgabe ist gescheitert, oder Dateien sind anzusehen.
  Das wird auch bei einer kurzen Aufgabe mitgeteilt.
- **Von *rangée***: eine neue Version oder eine wichtige Mitteilung,
  geschrieben auf der Website von *rangée*. Sie werden einmal am Tag gelesen.
  Über Sie und Ihre Fotos wird nichts gesendet; die Website sieht Ihre
  Internetadresse, wie bei jeder Seite. Ein Schalter unter
  **Einstellungen**, **Allgemein**, stellt das ab.
- **Überfällige Kopien und Sicherungen**: Fotos warten seit mehr als einem
  Monat darauf, auf eine Ihrer Kopien oder in eine Ihrer Online-Sicherungen zu
  kommen.
- **Fast volle Festplatten**: Auf der Festplatte der Import-Sammlung oder auf
  einer angeschlossenen Kopie sind weniger als 5 % frei.
- **Noch geteilte Alben**: Ein Album wurde vor mehr als 6 Monaten als
  Webseite geteilt oder zuletzt aktualisiert, und wer den Link hat, sieht es
  noch. Ein Klick öffnet die Liste, in der Sie das Teilen beenden können.
- **Erledigte Aufgaben**: Fotos, die Sie teilen, sind angekommen, oder eine
  andere Aufgabe, die Sie gestartet haben, hat mehr als eine Minute gedauert
  und ist fertig.
- **Foto-Wettbewerb**: die Themen, die Wikimedia Commons, die Fotosammlung
  der Wikipedia, jeden Monat vorschlägt. Alle können mitmachen, mit Fotos,
  die dort noch nicht sind. Eine Mitteilung im Monat; ein Klick öffnet die
  Seite des Wettbewerbs in Ihrem Browser. Ein Schalter unter
  **Einstellungen**, **Allgemein**, stellt sie ab.
- **Rückblicke**: Ihre Rückblicke des Tages. Eine Mitteilung pro Tag, die
  die vom Vortag ersetzt.

Ein Klick auf ein Problem öffnet das Protokoll; ein Klick auf eine andere
Mitteilung öffnet die Seite, um die es geht. Eine Mitteilung gilt als neu, bis
Sie sie öffnen oder als gelesen markieren; dann erscheint sie in Grau, und ihr
erster Knopf markiert sie wieder als ungelesen. Die beiden Knöpfe neben einer
Mitteilung markieren sie als gelesen und löschen sie; **Alle als gelesen
markieren** und **Alle löschen** tun das für die ganze Liste. Eine
Benachrichtigung auf dem Desktop hat dieselben beiden Knöpfe. Mitteilungen
bleiben, bis Sie sie löschen, auch wenn *rangée* inzwischen geschlossen war.
Sie liegen auf Ihrem Rechner, nicht in Ihren Sammlungen. Eine Aufgabe, die Sie
selbst anhalten, ergibt keine Mitteilung.

### Erinnerungen

Der Monat beginnt mit der letzten Sicherung oder Synchronisierung, oder am
letzten Tag, an dem nichts wartete: Ein heute importiertes Foto ist heute
nie überfällig. Auch an eine Kopie, die nicht angeschlossen ist, wird
erinnert. Ein Speicher, den ein anderer Container füllt, ergibt keine
Erinnerung: Für Sie gibt es dort nichts zu tun.

Eine Erinnerung verschwindet von selbst, sobald die Sicherung oder die
Synchronisierung erledigt ist oder die Festplatte wieder Platz hat. Entfernen
Sie sie vorher, kommt sie nach einem Monat wieder. Die Erinnerung an ein als
Webseite geteiltes Album verschwindet, sobald Sie das Album aktualisieren oder
nicht mehr teilen. Vorher entfernt, kommt sie nach 6 Monaten wieder.

### Auf dem Desktop

Während Sie ein anderes Programm benutzen, erscheinen Probleme und erledigte
Aufgaben auch als Benachrichtigung des Desktops. Ein Klick darauf holt
*rangée* zurück und öffnet, worum es geht. *rangée* muss geöffnet sein:
Geschlossen teilt es nichts mit.

In den Einstellungen, unter **Allgemein**, wählen Sie, welche Mitteilungen
Sie wollen, ob der Desktop sie auch zeigt, und wann eine Kopie oder eine
Sicherung überfällig ist: nach 1, 3 oder 6 Monaten.

## Rückblicke

Jeden Tag holt *rangée* einige Ihrer alten Fotos zurück, bis zu vier
Rückblicke. Sie erscheinen als Karten auf der Startseite und als Zeilen
unter **Rückblicke** in der linken Seitenleiste. Ein Klick spielt die Fotos
eines Rückblicks, höchstens fünfzehn, als gleitendes Mosaik ab (siehe
[Diaschau](#diaschau)). Esc zeigt danach seine Seite, die wie jede andere
ist: Sie können die Fotos bewerten, teilen oder im Vollbild ansehen. In den
Einstellungen unter **Rückblicke** können Sie eine andere Diaschau wählen,
oder nur die Seite.

Keine KI wählt sie aus. *rangée* richtet sich nach dem, was es schon weiß:
Datum, Orte, Personen, Alben, Ihre Herzen, dann seine eigene Bewertung. Mit
etwas Zufall ist jeder Tag anders, aber die Auswahl bleibt den ganzen Tag
gleich.

Nur die besten Fotos kommen zurück: solche mit vier oder fünf Herzen, oder
solche, denen *rangée* vier oder fünf Funken gegeben hat, wenn Sie kein Herz
vergeben haben. Bei drei Herzen braucht ein Foto auch vier Funken, wenn es
analysiert wurde. Wurde ein Album nicht analysiert, kennt *rangée* seine
besten Fotos nicht und wählt zufällig: Analysieren Sie es für bessere
Rückblicke.

### Was zurückkommt

- **Am selben Tag**: Fotos, die um dasselbe Datum entstanden sind, vor einem
  Jahr oder früher. Drei Fotos genügen; alle anderen Rückblicke brauchen ein
  Album, einen Ort oder eine Zeit mit acht.
- **Personen im Lauf der Jahre**: jemand, den Sie benannt haben, in
  mindestens zwei verschiedenen Jahren.
- **Menschen, die oft zusammen sind**: mindestens zwei Personen, die Sie
  benannt haben, an mindestens drei verschiedenen Tagen auf denselben Fotos.
  Wer über die meisten Jahre zusammen ist, kommt zuerst.
- **Reisen und Alben**: ein Album oder einige Tage in einer Stadt,
  mindestens sechs Monate alt.
- **Jahre und Jahreszeiten**: ein Jahr oder eine Jahreszeit, die vorbei ist.
  Das endende Jahr zählt ab dem 26. Dezember.

Ein gezeigter Rückblick ruht drei Monate, solange es andere gibt. Gibt es
nichts zu zeigen, gibt es keine Karte. Videos, Fotos ohne Aufnahmedatum und
für den Papierkorb markierte Fotos kommen nie zurück. Ein Rückblick enthält
nie zwei Fotos, die fast dasselbe zeigen, und nie zwei, die innerhalb einer
Minute entstanden sind: Lieber ist er kurz. Bleiben weniger als drei Fotos,
gibt es keinen Rückblick.

### Einen Rückblick oder eine Person ausblenden

Manche Fotos lässt man besser ruhen. Die Schaltfläche mit den drei Punkten
auf einer Karte bietet **Diesen Rückblick nicht mehr zeigen** an, und bei
jemandem, diese Person nicht mehr zu zeigen. Die Fotos einer ausgeblendeten
Person kommen in keinem Rückblick zurück, bleiben aber in ihren Alben. Die
Einstellungen führen unter **Rückblicke** auf, was Sie ausgeblendet haben;
**Wieder zeigen** holt es zurück. Dort wählen Sie auch, welche Arten Sie
wollen, oder schalten alle Rückblicke aus.

Was gezeigt wurde und was Sie ausgeblendet haben, liegt auf Ihrem Rechner,
nicht in Ihren Sammlungen.

### Die kleine Zeile unter dem Titel

Sie nennt die Daten oder die Anzahl der Fotos. Wenn Sie möchten, kann ein
Modell sie schreiben und sagen, was die Fotos zeigen: Schalten Sie in den
Einstellungen unter **Rückblicke** **Die kleine Zeile vom LLM schreiben
lassen** ein. Das ist anfangs ausgeschaltet und braucht Ollama. Das Modell
für Beiträge schreibt die Zeile anhand der Bildunterschriften, nie anhand
der Fotos. Ein Rückblick mit weniger als drei verschiedenen
Bildunterschriften behält seine einfache Zeile. Zeigen Sie mit der Maus auf
eine Karte, um zu sehen, welches Modell die Zeile geschrieben hat. Wie
alles, was ein Modell schreibt, kann sie falsch sein.

## Fotos durchsehen

### Die linke Seitenleiste

Sie führt die Sammlung nach Alben, Datum, Rückblicken, Orten, Personen,
Stichwörtern und Kameras auf. Ein Klick auf **Alben** öffnet die Seite der
Alben, einer auf **Datum** die Zeitleiste, einer auf **Rückblicke** die Karten
des Tages, einer auf **Orte** die Karte und einer auf **Stichwörter** die
Stichwortwolke.

**Alben** zeigt die Alben nach Jahr, das neueste zuerst. Dieses ist anfangs
offen, die anderen sind zugeklappt: Der Pfeil öffnet sie. Ein Klick auf ein
Jahr zeigt alle seine Fotos. Ein Album über mehrere Jahre steht über den
Jahren. Fotos ohne Album stehen am Ende ihres Jahres, nach Tag. Ein Album
mit mehreren Ordnern ist ein Baum: das Album, dann seine Jahre, Monate und
Tage.

Der kleine Knopf rechts von **Alben** sortiert sie: nach Datum, nach Name,
nach Anzahl der Fotos oder nach dem Durchschnitt der Herzen, die Sie
vergeben haben, auf- oder absteigend. Außer beim Datum verschwinden die
Jahre: Die Alben bilden eine einzige Liste, und die Fotos ohne Album stehen
zusammen an ihrem Ende, unter **Kein Album**. Großbuchstaben und Akzente
zählen bei einem Namen nicht. Ein Album, in dem kein Foto Herzen hat, kommt
zuletzt; lassen Sie den Zeiger auf einem Album, um seinen Durchschnitt zu
lesen. Die automatische Bewertung wird nicht angeboten: Sie vergleicht die
Fotos eines Albums miteinander, sodass jedes Album etwa denselben
Durchschnitt hat.

**Datum** zeigt die Jahre, ihre Monate, dann die Tage jedes Monats. Der
Knopf rechts davon stellt die ältesten oder die neuesten an den Anfang.

### Das Adressfeld

Oben im Fenster. Geben Sie einen Teil eines Albumnamens, ein Datum wie
`2026-08`, eine Suche oder einen Befehl wie `import` ein und drücken Sie
dann die Eingabetaste. Zurück und Vor arbeiten wie in einem Webbrowser, und
für jede Seite lässt sich ein Lesezeichen setzen. **Startseite** und
**Verlauf** stehen links davon, nach Zurück und Vor. Rechts davon stehen
**Lesezeichen**, **Importieren**, **Einstellungen**, die Glocke und das
Menü. Was geplant und noch nicht gebaut ist, steht grau an seinem künftigen
Platz.

**Dokumentation**, im Menü und auf der Startseite, öffnet diesen Text in
einem eigenen Fenster, das über dem von *rangée* bleibt. Links steht das
Inhaltsverzeichnis. Die Liste oben ändert die Sprache: **Automatisch** ist
die von *rangée*.

Das Feld oben links, oder Strg+F, durchsucht den Text. Es findet die Texte,
die alle eingegebenen Wörter enthalten; der Anfang eines Wortes genügt,
Akzente und Großschreibung spielen keine Rolle. Eingabe geht zum nächsten,
Umschalt+Eingabe zum vorigen. Das Inhaltsverzeichnis behält nur die Teile,
in denen etwas gefunden wurde.

### Die Zeitleiste

Alle Fotos der Sammlung auf einer Seite, die ältesten zuerst oder die neuesten:
Der Knopf rechts von **Datum** wählt es. Das erste Foto jedes Tages trägt sein
Datum. Vorschaubilder werden erst gelesen, wenn die Seite bei ihnen ankommt;
eine Sammlung mit Zehntausenden von Fotos öffnet sich deshalb so schnell wie
eine kleine.

### Das Lineal

In der Zeitleiste und auf der Seite eines Jahres, eines Monats oder eines
Tages zeigt ein Lineal zwischen den Fotos und der Bildlaufleiste die Zeit
vom ersten Foto der Seite bis zum letzten.

- Datum und Uhrzeit des ersten und des letzten Fotos stehen immer an den
  beiden Enden. Das älteste ist oben, wenn die ältesten Fotos zuerst kommen.
- Eine Marke zeigt das Datum der Fotos, die Sie gerade ansehen, und wandert
  beim Blättern mit. Um sie herum ist die Zeit gedehnt, damit man Tage und
  Stunden lesen kann. Überall sonst ist sie gleichmäßig: Ein Jahr braucht so
  viel Platz wie ein anderes, mit Fotos oder ohne.
- Die grauen Balken sagen, wann Sie fotografiert haben: ein Balken pro Tag,
  länger bei mehr Fotos. Kein Balken: kein Foto an diesem Tag. Auf einer
  Seite mit wenigen Tagen gibt es einen Balken pro Stunde.
- Klicken Sie auf ein Datum oder ziehen Sie am Lineal entlang, um dorthin zu
  gelangen.

### Die Seite der Alben

Eine Tabelle aller Alben: ihr Datum, ihre Fotos, ihre Größe, wie viele Fotos
analysiert und wie viele für den Papierkorb markiert sind. Für jede Kopie
sagt eine Spalte, ob das Album dort ist; für jeden Speicher sagt eine Spalte,
wie es um seine Sicherung steht und was sie kostet. Beide lassen Sie wählen,
ob das Album dorthin geht. Ein Klick auf ein Album öffnet es; ein Klick auf
den Titel einer der ersten Spalten sortiert die Tabelle. Die Spalte
**3-2-1-Regel** sagt, ob jedes Album ihr folgt.

### Die Fotoliste

- Die Fotos werden als Raster von Bildern gezeigt; ein Schieberegler unten
  rechts legt ihre Größe fest. Ganz rechts steht in jeder Zeile ein einziges
  Foto.
- Links und Rechts machen die Fotos kleiner oder größer. Oben und Unten
  gehen eine Zeile hinauf oder hinunter. Bild auf und Bild ab gehen zum
  vorigen oder nächsten Foto, eines nach dem anderen.
- Darüber ändert die erste Zeile, was zu sehen ist: Fotos, Videos oder
  beides, ähnliche Fotos zusammen oder getrennt, mit oder ohne Qualität.
  Jede Wahl ist ein Kästchen zum Ankreuzen; Fotos und Videos lassen sich
  nicht beide ausblenden. Die zweite wirkt auf die ausgewählten Fotos:
  Bewertung, Farbmarkierung, **Vergleichen**, **Analysieren**, **Teilen**,
  **Kopieren**, **Verschieben**, **Öffnen mit** und der Papierkorb. Ein
  Rechtsklick auf ein Foto bietet dasselbe an.
- Zeigen Sie auf ein Foto, um seine Größe, sein Datum, sein Album und den
  Zeitpunkt der letzten Überprüfung zu erfahren.
- Der Haken unten rechts an einem Foto wählt es zusätzlich zu den bereits
  ausgewählten aus. Sind mehrere ausgewählt, fügt ein Klick auf ein weiteres
  es hinzu, und ein Klick auf ein ausgewähltes nimmt es heraus. Umschalt und
  ein Klick wählen alle Fotos vom zuletzt ausgewählten bis zu diesem aus.
  Esc hebt die ganze Auswahl auf.
- Ein Doppelklick öffnet das Foto: in *rangée* oder in dem Programm, das in
  den Einstellungen gewählt ist.

### Eine Seite filtern

**Filtern**, in der ersten Zeile über den Fotos, zeigt nur bestimmte Fotos
der Seite: nach Ihrer Bewertung (so viele Herzen oder mehr, oder keine),
nach der automatischen Bewertung (so viele Funken), nach Farbmarkierung,
Kamera, Objektiv, Stichwort und Person. Angeboten wird, was die Fotos der
Seite haben.

- Ein Foto muss jeder Art von Angabe entsprechen. Von mehreren Markierungen,
  Kameras, Objektiven, Stichwörtern oder Personen genügt eines.
- Die Stichwörter bilden einen Baum, wie in der linken Seitenleiste. Ein
  Pfeil öffnet einen Zweig oder eine Gruppe; das Kästchen wählt alle
  Stichwörter darunter und zeigt einen Strich, wenn nur einige gewählt sind.
- Sind es mehr als zehn, stehen die Personen in Gruppen von höchstens zehn,
  in alphabetischer Reihenfolge. Eine Gruppe trägt die ersten Buchstaben
  ihrer ersten und ihrer letzten Person, etwa **BEN…CHL**. Sie lässt sich
  öffnen und ankreuzen wie eine Gruppe von Stichwörtern.
- Der Titel sagt, wie viele Fotos gezeigt werden, etwa „12 von 340 Fotos“.
  **Filter aufheben** zeigt wieder alle; der Wechsel zu einer anderen Seite
  ebenso.
- Ein Foto, das Sie bei aktivem Filter bewerten oder markieren, bleibt da,
  bis Sie den Filter oder die Seite wechseln.
- Was auf die ganze Seite wirkt, wie **Analysieren** ohne Auswahl oder der
  Papierkorb, wirkt nur auf die gezeigten Fotos.

### Ein einzelnes Foto

Der Betrachter zeigt das Foto so groß wie das Fenster. Die Pfeile führen
zum vorherigen und zum nächsten Foto; Strg und das Mausrad, oder zwei
Finger auf einem Touchpad, vergrößern es. Ein Video öffnet sich genauso,
mit einer Wiedergabetaste und einer Zeitleiste: Die Leertaste startet oder
pausiert es.

Die Bildschirm-Schaltfläche oder F11 zeigt das Foto allein auf dem ganzen
Bildschirm; aus der Liste öffnet F11 so das ausgewählte Foto, ebenso das
Bildschirmsymbol oben rechts auf dem Foto unter dem Mauszeiger. Die Pfeile
und die Sternetasten funktionieren dort; sobald Sie eine Sternetaste
drücken, sind die Herzen und die Funken zu sehen, bis Sie das Vollbild
verlassen. F11 oder Escape führt zum Fenster zurück.

### Diaschau

**Diaschau**, in der unteren Leiste neben dem Regler für die Größe der
Bilder, spielt die Fotos der Seite auf dem ganzen Bildschirm ab. Sind
mehrere ausgewählt, werden nur diese gezeigt; ist eines ausgewählt, beginnt
sie damit. Videos werden ausgelassen. Nach dem letzten Foto beginnt sie von
vorn, und der Bildschirm schaltet sich nicht ab.

Der kleine Pfeil neben dem Knopf bietet drei Arten an; *rangée* merkt sich die
zuletzt benutzte:

- **Fotos**: Jedes Foto wird ganz gezeigt und bewegt sich nicht.
- **Bewegte Fotos**: Jedes Foto füllt den Bildschirm und kommt näher,
  entfernt sich oder gleitet, auf die Gesichter zu, wenn *rangée* welche
  gefunden hat. Seine Ränder können den Bildschirm verlassen.
- **Gleitendes Mosaik**: Verschieden große Fotos füllen ein Raster aus drei
  mal drei Feldern. Andere gleiten an ihren Platz, meist eines nach dem
  anderen, mal hier, mal dort. Bei weniger als zehn Fotos ist das Raster
  kleiner, damit keines zweimal zu sehen ist. Die Ränder eines Fotos können
  beschnitten sein; Gesichter bleiben sichtbar, wenn *rangée* sie gefunden
  hat.

Der Titel der Seite oder des Rückblicks steht über dem ersten Foto, bei
allen drei Arten. Darunter steht, wann die Fotos aufgenommen wurden, oder
wie viele es sind, wenn der Titel ein Datum ist.

Unten rechts steht der Name des Ortes, an dem ein Foto aufgenommen wurde, wenn
das Foto seine Position enthält. Das Mosaik zeigt ihn nicht: Es hat mehrere
Fotos zugleich.

Die Leertaste hält an. Die Pfeile links und rechts gehen zum vorigen und
nächsten Foto oder lassen ein Foto des Mosaiks kommen oder gehen. 1, 2 und 3
wechseln die Art, und Esc führt zurück zur Seite. Eine Bewegung der Maus
zeigt eine Leiste mit denselben Möglichkeiten.

Wie lange jedes Foto bleibt, von 1 bis 12 Sekunden, wird in den
Einstellungen unter **Allgemein** gewählt. Anfangs sind es 3 Sekunden. Das
Mosaik wechselt entsprechend schneller oder langsamer.

#### Musik

Diaschauen spielen Musik in zufälliger Reihenfolge, sobald Sie sie
heruntergeladen haben: Unter **Allgemein** in den Einstellungen zeigt **Musik
herunterladen** die Stücke, jedes mit Urheber und Lizenz, und wartet, bis Sie
diese annehmen. Im Moment gibt es zwei gemeinfreie
Klavierstücke: Weitere kommen später.

Von wem ein Stück ist, steht kurz da, wenn es beginnt. Es steht wieder da, wenn
Sie die Maus bewegen. Klicken Sie auf den Titel, den Urheber oder die Lizenz, um
die Seite dazu zu öffnen: Die Diaschau hält dann an. Der Lautsprecher in der
Leiste oder M schaltet die Musik aus und ein; hält die Diaschau an, hält auch
sie an. Die ganze Liste mit ihren Links steht in **Info zu rangée** unter
**Rechtshinweis**. Für wieder stumme Diaschauen drücken Sie **Musik löschen** in
dem Fenster, in dem Sie sie heruntergeladen haben.

### Mosaik

**Mosaik**, neben **Diaschau**, vereint mehrere Fotos in einem Bild, um es
zu drucken, zu verschicken oder zu behalten. Sind zwei oder mehr Fotos
ausgewählt, nimmt es diese; sonst die 30 besten der Seite, nach Ihren
Herzen, dann nach der automatischen Bewertung, und nur eines von denen, die
sich ähneln. Sie können weniger verlangen oder mehr, bis zu 200; sind mehr
ausgewählt, nimmt es die 200 besten davon. Es geht auch mit einem Rückblick. Videos und Fotos, die für den Papierkorb markiert sind, werden
ausgelassen.

Alle Felder des Rasters sind gleich groß. Ein Foto nimmt eines ein, oder
zwei neben- oder übereinander. Es wird beschnitten, um sie zu füllen, aber
nie durch die Augen oder den Mund einer Person: Ein Foto, das sich nicht so
weit beschneiden lässt, behält an zwei Seiten einen leeren Streifen. Mit
**Alle KI ausschalten** weiß *rangée* nicht, wo die Gesichter sind, und
zeigt jedes Foto ganz.

Der Titel steht in einer Leiste unter den Fotos, in einem Feld zwischen
ihnen oder nirgends. Sie können ihn ändern, ebenso die Bildunterschrift
darunter. Sie nennt die Daten; mit **LLM für alles einschalten**
schlägt ein Modell eine andere vor, wenn genug Fotos eine eigene
Bildunterschrift haben. Es sieht kein Foto, und was Sie schreiben, bleibt.

**Hintergrund** ist schwarz oder weiß, zwischen den Fotos und um sie herum.
Weiß passt zu einem Bild zum Drucken und braucht weniger Tinte.

**Andere Anordnung** verteilt dieselben Fotos anders. Danach:

- **In einem Album speichern…**: Das Mosaik wird ein Foto des Albums, das
  Sie wählen; es wird also mit ihm angezeigt, geteilt, kopiert und
  gesichert. Es bekommt das Datum seines neuesten Fotos. *rangée* setzt nie
  eines seiner Mosaike in ein anderes, auch nicht in einen Rückblick.
- **Kopieren**: um es in eine Nachricht oder ein Dokument einzufügen.
- **Exportieren…**: eine JPEG-Datei im Ordner Ihrer Wahl.

Ihre Fotos werden nicht verändert.

### Die rechte Seitenleiste

Strg+I zeigt, was über die ausgewählten Fotos bekannt ist: Name, Formate,
Größe, Datumsangaben, Album, Position mit einer kleinen Karte und dem Namen
des Ortes, was die Kamera geschrieben hat (Kamera, Objektiv, Belichtung),
was *rangée* berechnet hat, und die Felder, die Sie ausfüllen können.

Ist kein Foto ausgewählt, sagt die Seitenleiste etwas über die ganze Seite:
wie viele Fotos, wann sie aufgenommen wurden, ihre Größe, wie viele Sie und
*rangée* bewertet haben, ihre Alben, ihre Kameras und die darauf benannten
Personen. Mit einem Filter gilt das für die gezeigten Fotos. Eine Karte
zeigt, wo sie aufgenommen wurden. Am Ende zeigen sehr kleine Bilder die
besten Fotos zuerst: nach Ihrer Bewertung, dann nach der von *rangée*. Fotos,
die einem besseren ähneln, kommen zuletzt. Ein Klick auf eines führt zu
diesem Foto.

Bei einem Album sagt die Seitenleiste auch für jede Kopie, ob das Album dort
ist, und für jeden Speicher, wie es um seine Sicherung steht und was sie
kostet. Beide lassen Sie wählen, ob das Album dorthin geht.

Die Seitenleiste hat neun Abschnitte: Anmerkungen, Qualität, Personen, Text
im Foto, Geteilt und beschrieben, Datei, Kamera, Weitere EXIF-Felder und Ort.
Ein Klick auf einen Titel klappt seinen Abschnitt ein oder auf, und jeder
bleibt so, wie Sie ihn gelassen haben. Ein Abschnitt, der nichts zu sagen
hat, wird nicht angezeigt. Ohne ausgewähltes Foto sind die Abschnitte
Details, Orte, Teilen, Kopien und Sicherungen, Wikimedia Commons und Beste
Fotos.

### Anamorphotische Objektive

Ein solches Objektiv staucht das Bild in seiner Länge. Unter **Analyse**
haben die Einstellungen eine Tabelle dieser Objektive mit ihrem Verhältnis;
*rangée* zeigt ihre Fotos dann, wie sie sein sollen, auch die kleinen Bilder.
Mit 1,6 wird aus 7728×5152 7728×3220. **Objektiv hinzufügen…** bietet die
übrigen Objektive der importierten Fotos an, und der Papierkorb nimmt ein
Objektiv aus der Tabelle. Ein Objektiv, dessen Name „anamorphic“ und eine
Zahl nennt, wird von selbst hinzugefügt.

Die Dateien werden nie verändert. Die Verhältnisse werden in der Sammlung
aufbewahrt, in `.rangee/LENSES`. Immich erhält eine korrigierte Kopie, ein
JPEG, das Datum, Kamera und Position behält; Rohdateien werden unverändert
gesendet. Andere Programme zeigen das Bild weiterhin gestaucht. Ein Bild, das
schon mehr als doppelt so lang wie breit ist, gilt als anderswo korrigiert.

### Fotos mit falsch angegebenem Objektiv

Ein Objektiv ohne Kontakte sagt der Kamera nichts: Sie schreibt das zuletzt
in ihrem Menü gewählte Objektiv, das nicht das benutzte sein muss. *rangée*
betrachtet die Fotos ohne Blendenangabe, und nur diese. Wenn ihre Gesichter
analysiert werden, beurteilt es sie zusammen mit den Fotos, die zur gleichen
Zeit entstanden:

- gestauchte oder nicht gestauchte Gesichter unterscheiden ein
  anamorphotisches Objektiv von den anderen;
- ein Gesicht, das das Bild füllt, stammt kaum von einem starken Weitwinkel;
- Fotos im Abstand weniger Sekunden haben dasselbe Objektiv.

Das Foto selbst fragt dann **Falsches Objektiv?** und nennt das angegebene
Objektiv. Darunter behält **Ignorieren** dieses Objektiv und beendet den
Zweifel, die nächste Taste nimmt das wahrscheinliche an. **Anderes** listet
Ihre übrigen Objektive ohne Kontakte auf, dann **Kein Objektiv**, für ein
Foto, das keines nennen soll, und **Ein neues hinzufügen…**. Ein
hinzugefügtes Objektiv kann sofort für die anderen Fotos gewählt werden.
Eine Antwort kann auch die zur gleichen Zeit entstandenen Fotos klären.

Das rechte Feld sagt auch **Wahrscheinlich falsches Objektiv** und warum,
und bietet dieselbe Auswahl, für ein Foto oder alle ausgewählten. Bei einem
Foto ohne Zweifel bietet **Objektiv wählen** alle an, auch das von der
Kamera angegebene. Der Filter zeigt mit **Wahrscheinlich falsches Objektiv**
nur die zweifelhaften Fotos.

Die Fotodateien werden nicht verändert. Das gewählte Objektiv wird in die
XMP-Datei geschrieben (`exifEX:LensModel` und `exif:FocalLength`) und
überall verwendet: Listen, Suche, Filter und Verhältnis eines
anamorphotischen Objektivs. Über Fotos ohne Gesicht und ohne Nachbarn zum
Vergleich wird nichts gesagt, und *rangée* kann sich irren: Nichts ändert
sich, bevor Sie zustimmen.

### Ein Foto kopieren

**Kopieren**, über den Fotos oder im Menü eines Fotos, bietet zwei Kopien
an:

- **Bild in die Zwischenablage** macht aus dem Foto ein JPEG, welches Format es
  auch hat, zum Einfügen in eine Nachricht oder ein Dokument. Unter
  **Allgemein** sagen die Einstellungen, wie: seine maximale Größe (anfangs
  2048 Pixel; die Auswahl ist die der geteilten Fotos), seine Qualität (85 %)
  und welche Metadaten es mitnimmt: alle, alle außer dem Ort oder keine, was
  die übliche Wahl ist. Sie sagen auch, wie groß ein solches Bild wird, anhand
  einiger Fotos der Sammlung.
- **Dateien in die Zwischenablage** kopiert die Originaldateien der
  ausgewählten Fotos unverändert, zum Einfügen in eine Dateiverwaltung.

## Fotos sortieren

### Sterne und Farbmarkierungen

Klicken Sie auf eines der fünf Herzen eines Fotos, um ihm so viele Sterne zu
geben, ohne es vorher auszuwählen; ein Klick auf dasselbe nimmt die Sterne
weg. Die Zeile über den Fotos und die rechte Seitenleiste tun dies, auch mit
den Farbmarkierungen, für alle ausgewählten Fotos. Die Tasten 0 bis 5 geben
den ausgewählten Fotos so viele Sterne. F1 bis F5 geben eine Farbmarkierung
(Rot, Gelb, Grün, Blau, Violett); dieselbe Taste nimmt sie wieder weg.
Beides geht in der Liste, im Betrachter und beim Vergleichen.

### Titel, Bildunterschrift und Stichwörter

Die rechte Seitenleiste hat für jedes ein Feld. Es wird gespeichert, wenn
Sie die Eingabetaste drücken oder das Feld verlassen, für ein Foto oder für
mehrere zugleich. Stichwörter werden mit Kommas dazwischen eingegeben. Die
linke Seitenleiste führt jedes verwendete Stichwort auf. *rangée* kennt etwa
11.000 gängige Wörter: Es zeigt sie in Ihrer Sprache und schreibt sie in den
Dateien auf Englisch, damit eine Sache nur ein Wort hat, gleich wer es
geschrieben hat. „Gürtel“ wird als „belt“ geschrieben. Ein Wort, das es
nicht kennt, etwa ein Name, wird so geschrieben, wie Sie es eingegeben
haben.

### Stichwörter als Baum

Stichwörter werden in zehn Zweige einsortiert: Personen, Aktivität und
Ereignis, Ort und Umgebung, Natur, Gegenstand, Gebäude und Kunst, Marke und
Text, Aussehen, Stimmung und Nicht einsortiert. Alle außer dem letzten haben
Gruppen, ein Stichwort steht also auf der dritten Ebene: Gegenstand, dann
Möbel, dann `Stuhl`. Ein Klick auf einen Zweig oder eine Gruppe zeigt die
Fotos; der Pfeil klappt sie auf.

Ein Klick auf **Stichwörter** in der linken Seitenleiste zeigt sie alle in
einer Wolke, in alphabetischer Reihenfolge. Je mehr Fotos ein Stichwort hat,
desto größer ist es, und seine Farbe ist die seines Zweigs. Auch Zweige und
Gruppen stehen darin: Zweige in sehr fetter Schrift, Gruppen in fetter,
Stichwörter in dünner. Ein Klick auf ein Wort zeigt seine Fotos, und die
linke Seitenleiste öffnet sich an der Stelle dieses Worts im Baum.

- *rangée* kennt den Platz der 11.000 Wörter, die es vergeben kann, und
  sortiert sie von selbst ein, ohne Modell. Die anderen Stichwörter, etwa
  Namen, die Sie eingeben, sortiert das Modell ein, das Texte schreibt,
  allein anhand der Wörter; ohne Modell bleiben sie unter Nicht einsortiert.
- Um ein Stichwort zu verschieben, ziehen Sie es auf einen Zweig oder eine
  Gruppe, oder klicken Sie es rechts an und wählen Sie **Verschieben
  nach…**, wo Sie auch eine Gruppe anlegen können. Das Modell verschiebt es
  nie wieder.
- Der Baum wird einmal in der Sammlung aufbewahrt, in `.rangee/KEYWORDS`. Die
  XMP-Dateien enthalten wie bisher die einfachen Stichwörter und daneben die
  einsortierten mit ihren übergeordneten (`Object|Furniture|chair`), für
  Programme, die einen Baum zeigen. Die Namen der Zweige stehen dort immer auf
  Englisch.

### Nebeneinander vergleichen

Sind 2 bis 16 Fotos ausgewählt, zeigt die Taste C oder die Schaltfläche
Vergleichen sie zusammen.

- Das Mausrad, die Tasten `+` und `-` oder die Schaltflächen darüber
  vergrößern und verkleinern; `*` zeigt wieder ganze Fotos. Ziehen
  verschiebt.
- Ist **Gemeinsam vergrößern und verschieben** eingeschaltet, folgen alle
  Fotos dem, das Sie bearbeiten. Schalten Sie es aus, um eines allein zu
  bewegen.
- Ein Klick wählt ein Foto, erkennbar an seinem Rahmen: Sterne,
  Markierungen und Entf wirken auf dieses Foto.
- Die Bildschirm-Schaltfläche oben rechts auf dem Foto unter dem Mauszeiger
  zeigt dieses Foto allein auf dem ganzen Bildschirm. Die Pfeile gehen dort
  durch die verglichenen Fotos; F11 oder Esc führt zum Vergleich zurück.
- Esc führt zurück zur Liste.

### Wegwerfen, in zwei Schritten

**Warum erst markieren?** Um ein großes Shooting schnell zu sortieren. Bei
Hunderten von Fotos markieren Sie die, die Sie nicht wollen, ohne bei jedem
anzuhalten, um sicher zu sein. Dann überlegen Sie noch einmal: Die
markierten Fotos sind noch da, neben den anderen, und eine Taste nimmt die
Markierung zurück. Sie verschieben sie alle auf einmal in den Papierkorb,
wenn Sie sicher sind.

1. Entf oder die Rücktaste **markiert** die ausgewählten Fotos: ein
   gestrichelter roter Rahmen und ein Papierkorbsymbol. Dieselbe Taste nimmt
   die Markierung wieder weg. Die Schaltfläche **Für den Papierkorb
   markieren** tut dies auch und heißt bei schon markierten Fotos
   **Markierung aufheben**. Sie bleiben ausgegraut an ihrem Platz.
2. **In den Papierkorb verschieben** verschiebt alle markierten Fotos,
   jedes mit allen seinen Dateien, in den Papierkorb ihres Albums. **Alle
   Markierungen aufheben** nimmt stattdessen jede Markierung weg.

**Papierkorb dieses Albums…**, über den Fotos eines Albums, führt auf, was sein
Papierkorb enthält, stellt Fotos so wieder her, wie sie waren, und leert ihn.
Den Papierkorb zu leeren ist der einzige Weg, auf dem *rangée* ein Foto aus der
Sammlung löscht.

Die drei Schaltflächen haben drei Symbole: ein geschlossener Papierkorb
markiert, ein Pfeil in einen Papierkorb verschiebt, und ein Pfeil aus einem
Papierkorb öffnet den Papierkorb.

### Alben

Ein Rechtsklick in der Albumliste legt ein neues Album an, benennt eines um
oder löscht eines nach Rückfrage. Was Kopieren und Löschen tun, steht weiter
unten. Fotos, die aus der Liste auf ein Album gezogen werden, wandern mit
allen ihren Dateien dorthin; Bilddateien, die von anderswo auf ein Album
gezogen werden, werden in das Album importiert.

**Verschieben**, über den Fotos oder in ihrem Menü, fragt, in welches Album
die ausgewählten Fotos kommen: Tippen Sie einen Teil seines Namens oder den
Namen eines neuen Albums. **Kein Album** legt sie zurück in die Ordner nach
Tag. Ein Foto ist nur in einem Album, es verlässt also das bisherige. Was
Sie und *rangée* darüber wissen, geht mit. Ein Foto bleibt, wo es ist, wenn
das Album schon eines mit diesem Namen enthält.

**Rückgängig**, unten im Fenster, legt die Fotos zurück, auch gezogene. Es
bleibt da, bis *rangée* etwas anderes zu sagen hat. Ein für sie angelegtes, nun
leeres Album kommt in den Papierkorb der Sammlung.

### Alben und die anderen Sammlungen

*rangée* merkt sich die Alben jeder Sammlung, die es geöffnet hat, mit je vier
kleinen Bildern. Alben, die keine offene Sammlung enthält, sind grau, in der
linken Seitenleiste und auf der Seite der Alben. Das Auge neben **Alben** zeigt
oder verbirgt sie.

Ein Klick auf ein graues Album öffnet eine Seite darüber: seine Bilder, die
Sammlungen und die Online-Sicherungen, die es enthalten, und ob es der
3-2-1-Regel folgt. Ist eine dieser Sammlungen verbunden, zeigt **Diese Sammlung
und das Album öffnen** es an; Ihre neuen Fotos kommen weiter in die
Import-Sammlung. Die rechte Seitenleiste sagt für die Alben der offenen
Sammlungen, wie es um die 3-2-1-Regel steht.

Im Menü eines Albums, mit einem Rechtsklick:

- **In eine andere Sammlung kopieren** kopiert es auf eine verbundene Kopie der
  Sammlung. Bei einem grauen Album holt **In diese Sammlung kopieren** es
  hierher.
- **Dieses Album löschen…** fragt, wo. **Nur aus dieser Sammlung löschen**
  liest jedes Foto in einer anderen verbundenen Sammlung, die das Album
  enthält, noch einmal und löscht es dann hier endgültig. Ein Foto, das dort
  fehlt oder beschädigt ist, bleibt hier. **Überall löschen** legt das Album in
  den Papierkorb dieser Sammlung und der verbundenen Kopien. Es kann dann nur
  noch von Hand zurückgeholt werden. Nicht angeschlossene Kopien folgen bei
  ihrer nächsten Synchronisierung, und Online-Sicherungen behalten es.
- **Nicht verbundene Sammlungen mit diesem Album vergessen…** lässt *rangée*
  diese Kopien nicht mehr zählen. Bei einem grauen Album nimmt **Dieses Album
  vergessen…** es aus der Liste. Es wird kein Foto gelöscht, und das Vergessene
  kommt zurück, wenn die Sammlung wieder verbunden wird.

Ein Album kopieren oder nur aus dieser Sammlung löschen synchronisiert die
beiden Sammlungen ganz, nicht nur dieses Album. **Nur aus dieser Sammlung
löschen** ist grau in einer Sammlung, die alle Alben behält, und wenn keine
andere Sammlung mit diesem Album verbunden ist.

## Was *rangée* aus Fotos berechnet

Für ein Album können vier Vorgänge laufen. Jeder wird auf der Seite
Importieren verlangt oder später über das Menü eines Albums.

### Qualität und ähnliche Fotos

Das hilft beim Sortieren, wenn es viele Fotos sind. Nach einer Serienaufnahme
oder einem Tag mit Hunderten von Fotos sehen zehn Bilder oft gleich aus. Um
das scharfe zu finden, auf dem niemand blinzelt, müsste man sie einzeln
öffnen. *rangée* sieht sie sich vorher alle an: Es gruppiert die ähnlichen,
stellt das beste an den Anfang und zeigt, welche unscharf oder zu dunkel sind
oder geschlossene Augen zeigen. Es ist nur eine Hilfe. Es wirft nichts weg:
Sie wählen, und ein unscharfes Foto ist vielleicht gerade das, das Sie lieben.

Jedes Foto wird an einem verkleinerten Bild gemessen: wie scharf es ist,
wie viel davon zu hell oder zu dunkel ist und, wenn ein Gesicht gefunden
wird, wie scharf seine Augen sind und wie breit sein Lächeln ist. Die
Fotos eines Albums werden dann miteinander verglichen und erhalten 1 bis 5
Sterne, das beste immer 5.

- Diese Sterne werden als Reihe von fünf Funken gezeichnet, erst gefüllte,
  dann leere. Die Sterne, die Sie vergeben, sind eine Reihe von fünf Herzen
  darüber. Sie sind leer, wenn Sie keine vergeben haben.
- Fotos eines Albums, die höchstens eine Minute nacheinander entstanden sind
  und deren Bilder bis auf eine kleine Verschiebung übereinstimmen, bilden
  eine Gruppe **ähnlicher Fotos**, und jedes zeigt, wie viele es sind (`≈
  7`).
- **Gruppe**, über den Fotos, stellt die Fotos einer Gruppe nebeneinander,
  jedes in einem Rahmen derselben Farbe. Das erste sagt, wie viele es sind.
  Das beste kommt zuerst. Kein anderes Foto steht in ihrer Zeile. Nichts ist
  verborgen: Sie sehen alle und wählen selbst. Ein Klick auf das Schild
  wählt die ganze Gruppe aus, C vergleicht sie dann. Ohne Häkchen bleibt
  jedes Foto an seiner Zeit.
- Die Einstellungen haben einen Schieberegler dafür, wie ähnlich sich
  Fotos sein müssen.

Was gemessen wurde, ist an zwei Stellen zu sehen:

- Der Abschnitt **Qualität** der rechten Seitenleiste hat ein Netzdiagramm
  und elf Balken, dann ein Histogramm der Farben. Drei der Balken betreffen
  das Gesicht, wenn es eines gibt: wie scharf die Augen sind, wie offen sie
  sind, und das Lächeln. In einer Gruppe zählen die am weitesten
  geschlossenen Augen: Eine Person, die nach unten schaut, genügt.
- **Qualität**, über den Fotos, legt dasselbe über jedes Foto der Liste, mit
  seinen Farben darunter. Jeder Klick, oder Q, wechselt von nichts zum Netz,
  dann zu den Balken, dann wieder zu nichts; das Kästchen zeigt, was gilt.
  Bei einem einzeln geöffneten Foto, auch im Vollbild, steht es unten links.

Jeder Balken vergleicht das Foto nur mit seinem Album. Das schlechteste des
Albums hat einen winzigen roten Balken, das beste einen vollen grünen.
Dazwischen wird der Balken länger und geht von Rot über Gelb zu Grün. Ein
Balken ist keine Note: In einem Album voller scharfer Fotos hat das am
wenigsten scharfe trotzdem einen roten.

Mit dem Netz oder den Balken zeigen kleine Quadrate auf dem Foto, was
gemessen wurde: eines um jedes Auge und eines um den Mund des Hauptgesichts.
Ihre Farbe ist die des Balkens: Rot für die am weitesten geschlossenen Augen
oder das kleinste Lächeln des Albums, dann Gelb, und Grün für die besten.
Auf einem Gruppenfoto haben die Augen jedes Gesichts, das deutlich genug
ist, ihre Quadrate. Für Fotos, die analysiert wurden, bevor *rangée* Quadrate
zeichnete, wählen Sie einmal **Analysieren**, dann **Was fehlt**.

Zwei weitere Balken stammen vom Foto in voller Größe und von der Kamera.
**Wenig Korn** betrachtet die glatten Stellen des Bildes. Er sagt nichts,
wenn die Kamera Korn hinzufügen sollte, wie bei einem Film. **Gerade** sagt,
um wie viel Grad die Kamera geneigt war. Nur manche Kameras schreiben das,
etwa die Fujifilm X-T6. Es wird nur gezeigt und zählt nie für die Sterne.

Die Prozentzahl auf dem Foto, auch in der rechten Seitenleiste, ist seine
**durchschnittliche Bewertung**: alle Messungen zusammen, wobei die Schärfe
des Motivs und die Augen am meisten zählen. Die Funken werden daraus
vergeben.

Ein Foto mit ähnlichen Fotos zeigt auch seinen Rang unter ihnen: `#2/5 · 73 %` ist das zweitbeste von fünf. Der Prozentwert sagt, wie gut es nur neben
diesen fünf ist, alle Messungen zusammengenommen.

### Personen finden

In jedem Foto wird nach Gesichtern gesucht; sie werden aufbewahrt, um sie
nach Person zu gruppieren. Siehe [Personen](#personen).

### Text lesen

*rangée* liest, was auf Ihren Fotos geschrieben steht: Schilder, Speisekarten,
Plakate, Fahrkarten. Danach finden Sie ein Foto über ein Wort, das Sie
darauf gesehen haben. Siehe [Suchen](#suchen).

- Die rechte Seitenleiste zeigt unter **Text im Foto**, was gelesen wurde,
  mit einer Schaltfläche zum Kopieren.
- Dieser Text wird getrennt aufbewahrt. Er kommt nie in Ihre Titel,
  Bildunterschriften oder Stichwörter und auch nicht in die XMP-Dateien.
- *rangée* liest Sprachen in lateinischer Schrift, Chinesisch und Japanisch.
  Andere Schriften, etwa Koreanisch, Arabisch oder Russisch, liest es nicht.
- Es macht Fehler: ein falscher Buchstabe, ein zerteiltes Wort, übersehener
  kleiner oder unscharfer Text. Die Suche lässt einige falsche Buchstaben
  zu.
- Das dauert etwa 2 Sekunden pro Foto. Deshalb ist das Feld auf der Seite
  Importieren am Anfang nicht angehakt. Videos werden nicht gelesen.
- Auch was auf dem Foto eines Passes oder eines Briefs steht, wird auffindbar.
  Es bleibt in Ihren Sammlungen und in Ihren Kopien.
- Gelesen wird von einem kleinen Modell in *rangée*, PP-OCRv5, nicht von einem
  LLM. In unseren Tests schrieben die LLM manchmal Wörter, die nicht auf dem
  Foto standen.

### Fotos beschreiben

Ein Modell, das Bilder sieht, schreibt für jedes Foto einen Titel (wenige
Wörter), eine Bildunterschrift (einen sachlichen Satz) und bis zu zwölf
Stichwörter. *rangée* enthält kein solches Modell: Es fragt
[Ollama](https://ollama.com), ein eigenes Programm, das Modelle auf Ihrem
Rechner ausführt. Die Einstellungen führen die Modelle auf, die Ollama
bereithält und die ein Bild ansehen können. [So wird es
installiert](ai.md#ollama-installieren).

- Nur ein leerer Titel, eine leere Bildunterschrift und leere Stichwörter
  werden gefüllt: Was Sie eingegeben haben, wird nie ersetzt. Fotos, die
  beschrieben wurden, bevor *rangée* Titel schrieb, erhalten einen, wenn Sie
  **Analysieren › Was fehlt** wählen.
- Fotos, die fast dasselbe Bild zeigen, erhalten eine gemeinsame
  Beschreibung, die für das schärfste geschrieben wird. Das ist strenger als
  bei ähnlichen Fotos.
- Das Modell darf nur Wörter der Liste von Open Images verwenden: Aus
  „belts“ wird „belt“, und ein Wort, das nicht in der Liste steht, entfällt.
  Ein Wort ohne Übersetzung wird auf Englisch gezeigt.
- Die rechte Seitenleiste nennt das Modell, das einen Text geschrieben
  hat. Ein Text, den Sie geändert haben, ist von da an Ihrer.

### Wählen, was KI tut

KI tut in *rangée* vier Dinge. Sie wählen, welche sie tun darf.

- **Gesichter erkennen**: Sie findet die Gesichter in Ihren Fotos, fasst die
  Fotos derselben Person zusammen und erkennt Lächeln und offene Augen. Das
  ist Teil von *rangée*: Es ist nichts zu installieren.
- **Lesen**: Sie liest, was auf Ihren Fotos geschrieben steht, etwa auf
  einem Schild oder einer Speisekarte, damit Sie die Fotos darüber
  wiederfinden. Auch das ist Teil von *rangée*.
- **Verstehen**: Sie sieht ein Foto an und findet seine Stichwörter, ordnet
  die Stichwörter, die Sie eingegeben haben, versteht die Sätze, die Sie in
  die Adressleiste eingeben, hilft Ihnen, Skripte zu schreiben, und
  beantwortet die Fragen Ihrer Skripte.
- **Texte schreiben**: Sie schreibt Bildunterschriften, Titel und den Text
  Ihrer Beiträge, übersetzt sie, und kann eine Zeile zu Ihren Rückblicken
  schreiben. Eine KI, die versteht und schreibt, heißt LLM. Sie läuft in
  Ollama, einem eigenen Programm, das Sie installieren.

Die Einstellungen bieten unter KI vier Möglichkeiten:

- **Alle KI ausschalten**: KI erkennt keine Gesichter, liest keinen Text auf
  Fotos und schreibt nichts. Sie schreiben Bildunterschriften, Stichwörter
  und Beiträge selbst.
- **LLM ausschalten**: KI erkennt Gesichter und liest den Text auf Fotos,
  schreibt aber nichts. Sie schreiben Bildunterschriften, Stichwörter und
  Beiträge selbst. Ollama wird nicht verwendet.
- **LLM einschalten, aber nicht zum Schreiben von Texten**: KI erkennt
  Gesichter und liest den Text auf Fotos. Das LLM findet und ordnet
  Stichwörter, versteht, was Sie in die Adressleiste eingeben, und hilft bei
  Skripten. Sie schreiben Bildunterschriften, Titel und Beiträge selbst.
  Ollama muss installiert sein.
- **LLM für alles einschalten**: Dasselbe, und das LLM schreibt auch Texte:
  Bildunterschriften, Titel, Beiträge und die Zeilen der Rückblicke. Ollama
  muss installiert sein.

![Was KI in rangée tut, je nach Ihrer Wahl](ai.svg)

Schärfe, Licht, die automatische Bewertung und ähnliche Fotos funktionieren
in allen vier Fällen: Sie werden berechnet, ohne KI. KI auszuschalten löscht
nichts: Namen, Bildunterschriften und Stichwörter bleiben.

Was die ausgeschaltete KI braucht, wird ebenfalls ausgeschaltet. Ein kleiner
Text darunter sagt, warum, mit einem Link zu dieser Wahl. Schalten Sie die
KI wieder ein, ist alles wieder so, wie Sie es eingestellt hatten, und die
wartenden Alben gehen weiter.

In allen vier Fällen läuft die KI nur auf Ihrem Rechner. Kein Foto und kein
Text wird an eine KI im Internet gesendet. Nur Sie können das ändern, indem
Sie unter Ollama die Adresse eines anderen Rechners eingeben. Die einzige
andere Ausnahme ist [ein eigener
KI-Assistent](#einen-ki-assistenten-hereinlassen), wenn Sie ihn Ihre Fotos
ansehen lassen.

[KI-Werkzeuge für *rangée*](ai.md) erklärt, wie man Ollama installiert, welche
Modelle zur Wahl stehen, welche Sprachen sie schreiben und was die Temperatur
ist.

### Verlangen, wiederholen, entfernen

- **Analysieren**, dann **Was fehlt**, über den Fotos, oder die Taste A
  startet die vier Vorgänge für die ausgewählten Fotos, oder für alle
  angezeigten, wenn keines ausgewählt ist. Nur was fehlt, wird berechnet.
- Ein noch nicht analysiertes Foto zeigt fünf graue Funken: Ein Klick
  darauf analysiert dieses Foto. Sobald seine Qualität bekannt ist, nehmen
  sie die Akzentfarbe an, und einer bis fünf sind gefüllt.
- Ein ganzes Album wartet in der Warteschlange des Bereichs Aufgaben;
  einige wenige Fotos werden sofort verarbeitet.
- **Analysieren** steht auch im Menü eines Albums und eines Fotos. **Alles
  noch einmal** und **Ergebnisse löschen** fragen, welcher der vier Vorgänge
  gemeint ist. **Alles noch einmal** nimmt alle angezeigten Fotos, wenn
  keines ausgewählt ist; **Ergebnisse löschen** betrifft nur ausgewählte
  Fotos.
- **Alle vier**, unter **Alles noch einmal**, wiederholt die vier Vorgänge auf
  einmal. Die, die eine ausgeschaltete KI brauchen, werden ausgelassen.
- **Ergebnisse löschen** nimmt weg, was *rangée* berechnet hat, und behält,
  was Sie gesagt haben: Ihre Sterne, die Texte, die Sie eingegeben haben,
  die Gesichter, die Sie benannt haben.
- Die rechte Seitenleiste hat eine Zeile für jeden Vorgang: sein Ergebnis,
  „Nicht analysiert“, „Wartet auf Analyse“, „Pausiert“ oder „Wird
  analysiert“ mit dem voraussichtlichen Ende. Ein Rechtsklick auf eine
  wartende Zeile bietet **Dieses Album zuerst analysieren** an.

## Personen

Die linke Seitenleiste hat einen Abschnitt Personen: die Personen, die Sie
benannt haben, dann die Gruppen von Gesichtern, die nach einer einzigen
Person aussehen und die noch niemand benannt hat, dann die Gesichter, die
keinem anderen gleichen, dann die, die Sie beiseitegelegt haben.

Eine Zeile öffnet eine Seite mit den Gesichtern:

- **Namen speichern** gibt den eingegebenen Namen den ausgewählten
  Gesichtern, oder allen Gesichtern der Seite, wenn keines ausgewählt ist.
  Wenn Sie den Namen einer anderen Person eingeben, wird aus beiden eine.
- Gesichter, die jemandem ähneln, den Sie benannt haben, werden auf der
  Seite dieser Person mit einem „?“ gezeigt. Nichts wird ohne Sie benannt:
  **Ja, das ist sie** benennt sie, **Nein, das ist sie nicht** weist sie
  endgültig zurück.
- **Beiseitelegen** ist für das, was kein Gesicht ist, oder für Personen,
  die Sie nicht benennen möchten; **Zurückholen** macht es rückgängig.
- **Fotos** zeigt die Fotos der Person.
- Ein Rechtsklick auf ein Gesicht bietet dasselbe an, dazu **Foto
  anzeigen** und **Foto für den Papierkorb markieren**.
- Ein Rechtsklick auf eine Zeile des Abschnitts Personen bietet
  **Umbenennen…**, **Zusammenführen mit…** und das Übrige für alle ihre
  Gesichter an.

Der Abschnitt Personen der rechten Seitenleiste kann es auch, für das
ausgewählte Foto: Geben Sie neben jedem gefundenen Gesicht den Namen ein und
drücken Sie die Eingabetaste. Bereits verwendete Namen werden beim Tippen
angeboten; ein leerer Name nimmt ihn weg. Glaubt *rangée*, das Gesicht zu
kennen, fragt es nach.

Was Sie sagen, wird sofort verwendet:

- Jedes benannte oder bestätigte Gesicht hilft *rangée*, diese Person zu
  kennen. Ab fünf Gesichtern muss ein weiteres ihnen so ähnlich sein, wie
  sie es untereinander sind.
- Ein abgelehntes Gesicht hält auch die Gesichter fern, die ihm mehr ähneln
  als dieser Person.

Grenzen: Zwei Personen, die sich ähneln, können in einer Gruppe landen;
ein Gesicht, das weit entfernt, verdeckt oder von hinten zu sehen ist,
wird nicht gefunden; ein Foto, das in ein anderes Album verschoben wird,
wird dort neu durchgesehen, und die Namen seiner Gesichter gehen verloren.

## Orte und die Karte

- Wenn ein Foto angibt, wo es aufgenommen wurde, legt *rangée* es unter seinem
  Land und seiner Stadt ab. Es findet sie selbst unter den 160.000
  mitgelieferten Orten: Nichts wird gesendet, und keine Verbindung ist nötig.
- Auch eine einfache Karte wird mit *rangée* geliefert: Länder, größere Städte,
  große Straßen und Flüsse, in Ihrer Sprache. Niemand erfährt, welche Orte Sie
  ansehen.
- Für mehr Orte und Straßen drücken Sie in den Einstellungen unter **Orte** auf
  **Detaillierte Karte herunterladen**. Sie ist etwa 65 MB groß und funktioniert
  dann auch ohne Internet. Viele Kameras schreiben nicht auf, wo ein Foto
  aufgenommen wurde: Gilt das für Ihre, brauchen Sie die Karte nicht.
  **Detaillierte Karte löschen** bringt Sie zur einfachen zurück.
- Um die Straßen zu sehen und den Stadtteil oder das Dorf zu nennen, schalten
  Sie in den Einstellungen **Karte und Ortsnamen aus dem Internet verwenden**
  ein. Die Karte kommt dann von OpenStreetMap, und ein Ortsnamendienst nennt die
  Orte. Orte, die schon einen Namen haben, behalten ihn.
- Die **Karte** zeigt die Fotos dort, wo sie aufgenommen wurden. Fotos,
  die nah beieinanderliegen, teilen sich einen Kreis, der sagt, wie viele
  es sind; ein Klick öffnet den Ort.
- Ein Foto **ohne Position** übernimmt beim Import die Position des
  zeitlich nächsten Fotos (in der Voreinstellung höchstens eine Stunde
  entfernt) und wird als Foto mit übernommener Position gekennzeichnet.
  Warum: Viele Kameras bekommen ihre Position über Bluetooth von Ihrem
  Telefon. Diese Verbindung bricht manchmal eine Weile ab: Einige Fotos
  haben dann keine Position, obwohl die Fotos kurz davor und kurz danach die
  richtige haben. Die Übernahme schließt diese Lücken.
- Fotos, die bereits in der Sammlung sind und eine Position übernehmen könnten,
  stehen unter **Übernahme möglich**: Nehmen Sie für alle oder einzeln an,
  lehnen Sie ab, oder legen Sie die Position fest, indem Sie Koordinaten oder
  einen Ortsnamen eingeben.
- Positionen werden in rangées eigene Dateien geschrieben, nie in die
  Fotos.

## Kameras

Beim Import behält *rangée*, was jedes Foto über die Kamera, das Objektiv, die
Brennweite, die Blende, die Belichtungszeit, den ISO-Wert und den Blitz sagt.
Die linke Seitenleiste hat einen Abschnitt Kameras: jede Kamera mit ihren
Fotos; so lassen sich die Fotos eines Telefons von denen einer Kamera
unterscheiden. Unter jeder Kamera stehen ihre Objektive. Alben, die importiert
wurden, bevor das aufbewahrt wurde, werden einmal gelesen, wenn ihre Sammlung
geöffnet wird.

## Suchen

Tippen Sie in das Adressfeld. Mehrere Begriffe engen das Ergebnis ein: Ein
Foto muss auf alle passen.

- `stars:4` (genau 4), `stars:4+` (4 oder mehr), `stars:0` (keine).
- `label:red`, oder `yellow`, `green`, `blue`, `purple`, `none`.
- `person:Lou`, oder `person:"Sarah B."`.
- `camera:x-t4`, `camera:none`, `lens:23mm`, `lens:none`.
- `iso:400`, `iso:3200+`, `iso:100-400`.
- `focal:23-35`, `aperture:2.8`, `exposure:1/250`, `flash:yes`.
- `date:2024`, `date:2024-07`, `date:2024-07-14`, oder von einem zum
  anderen: `date:2023-2024`, `date:2024-06..2024-08`.
- `place:Paris`: das Land, die Stadt oder das Viertel, oder ein Teil des
  Namens.
- `text:miyako`: nur, was auf dem Foto selbst geschrieben steht.
  Großbuchstaben und Akzente zählen nicht. In einem Wort ab 6 Buchstaben
  darf ein Buchstabe falsch gelesen sein, ab 9 Buchstaben zwei.
  Anführungszeichen halten mehrere Wörter zusammen: `text:"mon cher
  Watson"`.
- `kind:video` nur für Videos, `kind:photo` für alles andere.
- Einfache Wörter finden die Fotos, die das Wort als Stichwort haben oder in
  ihrem Titel, ihrer Bildunterschrift, im Namen einer gezeigten Person oder
  im Text auf dem Foto enthalten. Anführungszeichen halten mehrere Wörter
  zusammen. Ein Stichwort wird in Ihrer Sprache und auf Englisch gefunden.

Großbuchstaben und Akzente zählen nicht: `heloise` findet die Fotos von
Héloïse und `muller` die von Müller. Sind eine Zoe und eine Zoé benannt,
unterscheidet `person:` die beiden.

Eine Suche ist eine Seite wie jede andere: Für sie lässt sich ein
Lesezeichen setzen.

### Einen Satz eingeben

Ist das LLM eingeschaltet, liest die Adressleiste auch Sätze: vier Wörter
oder mehr, oder eine Frage, die mit einem Fragezeichen endet. **Die KI
fragen** steht dann oben in der Liste, und die Eingabetaste wählt es. Ein
Schalter in den Einstellungen, unter KI, schaltet das aus.

„Fotos von Amélie in Paris im Jahr 2024“ wird zur Suche `person:Amélie
date:2024 place:Paris`. Die Adressleiste zeigt sie: Sie sehen, was
verstanden wurde, und können es korrigieren. Wörter, die kein Foto hat,
werden weggelassen, und die untere Leiste nennt sie.

„Wie erstelle ich eine Sicherung?“ bekommt eine kurze Antwort, nach dieser
Dokumentation geschrieben, mit einem Knopf, der die richtige Seite von
*rangée* öffnet, und einem zweiten, der die Dokumentation dort öffnet. Das
Modell macht Fehler: Lesen Sie im Zweifel die Dokumentation.

Den Satz liest das Modell für Beiträge. Es läuft auf Ihrem Rechner, wie alle
KI von *rangée*.

## Andere Software

### Ein Foto anderswo öffnen

In den Einstellungen wählen Sie, was ein Doppelklick tut und welches
installierte Programm eine Rohdatei entwickelt, ein Foto bearbeitet oder
es anzeigt.

### XMP-Dateien

Was Sie über ein Foto sagen (Sterne, Farbmarkierung, Titel,
Bildunterschrift, Stichwörter, Namen von Personen), liegt in einer
Standard-XMP-Datei daneben, die andere Software liest. Wenn ein anderes
Programm für ein Foto seine eigene XMP-Datei führt, zeigt die rechte
Seitenleiste, was darin steht, und eine Einstellung entscheidet, was
*rangée* damit tut: ergänzen, was dem Foto fehlt, die neueste Datei gewinnen
lassen oder nur anzeigen. *rangée* schreibt nie in die Datei des anderen
Programms.

### Bearbeitete Kopien

Eine Kopie, die ein anderes Programm exportiert hat, wird mit ihrem Foto
gruppiert, wenn sie in `exported/` oder `darktable_exported/` im Ordner
des Fotos liegt und den Namen des Fotos trägt. Der Betrachter zeigt zuerst
die bearbeitete Kopie; die Taste E führt zur nächsten Version, das Foto
der Kamera ist die letzte.

### Mit darktable rendern

Wenn darktable Bearbeitungen für ein Foto führt und keine Kopie exportiert
wurde, hat der Betrachter eine Schaltfläche, die darktable um ein JPEG in
voller Größe mit diesen Bearbeitungen bittet. Ihr darktable, seine
Einstellungen und seine Dateien bleiben unberührt.

## Skripte

Ein Skript ist ein kleines Programm, das Sie in der Sprache Lua schreiben,
um mit vielen Fotos dasselbe zu tun. Es kann ihre Herzen, ihre Markierung,
ihren Titel, ihre Bildunterschrift, ihre Stichwörter und ihr Album ändern
und sie für den Papierkorb markieren. Es löscht nie ein Foto und ändert nie
die Datei eines Fotos.

![Was ein Skript in rangée kann, und wie](scripts.svg)

### Ein Skript benutzen

**Einstellungen**, **Skripte** führt Ihre Skripte auf. Drei Beispiele sind
für den Anfang da. **Neues Skript** legt eines an, und **Bearbeiten** öffnet
es: siehe [Der Skripteditor](#der-skripteditor).

- Schalten Sie ein Skript ein, wählen Sie dann Fotos aus, klicken Sie mit
  der rechten Maustaste und wählen Sie es unter **Skripte**.
- **Taste** gibt ihm eine Taste: F7, F9 oder F12, allein oder mit Umschalt
  oder Strg.
- **Nach jedem Import** startet es für die Fotos, die gerade importiert
  wurden.

*rangée* zeigt Ihnen zuerst die Liste dessen, was sich ändern würde. Nichts
wird geschrieben, bevor Sie **Fotos ändern** wählen. Der Knopf **rückgängig
machen** in der unteren Leiste nimmt alles zurück, bis Sie etwas anderes
ändern.

Ein Skript, das zu lange dauert, kann unter Aufgaben angehalten werden.
Seine Fehler stehen im Protokoll und in der Glocke.

### Ein Skript schreiben

Ein Skript wird für jedes Foto einmal ausgeführt. Das Foto heißt `image`:

```lua
if image.rating == 5 then
    image.green = true
    image:attach_tag("best")
end
```

Die Namen sind die von darktable, überall wo darktable dasselbe hat. Ein für
darktable geschriebenes Skript läuft hier nicht unverändert.

Die [Lua-Referenz](lua-reference.md) erklärt jedes Wort, das ein Skript
verwenden kann, mit einem Beispiel. In der Anwendung steht sie neben diesem
Handbuch, oben im Fenster.

- Zum Lesen und Schreiben: `image.rating`, `image.title`,
  `image.description` (die Bildunterschrift) und die Markierungen
  `image.red`, `image.yellow`, `image.green`, `image.blue`, `image.purple`.
- Nur zum Lesen: `image.filename`, `image.album`, `image.people`,
  `image.country`, `image.city`, `image.latitude`, `image.longitude`,
  `image.exif_datetime_taken`, `image.exif_model`, `image.exif_lens`,
  `image.marked`.
- Stichwörter: `image:attach_tag("…")`, `image:detach_tag("…")`,
  `image:has_tag("…")`, `image:get_tags()`.
- Album und Papierkorb: `image:move_to("…")`, `image:mark()`,
  `image:unmark()`.
- Eine Frage an das LLM: `image:ask("…", {"…", "…"})`.
- `print("…")` schreibt eine Zeile ins Protokoll.

### Der Skripteditor

**Neues Skript** und **Bearbeiten** öffnen das Skript in einem eigenen
Fenster.

- Auf einer Seite steht als Baum alles, was ein Skript verwenden kann: das
  Foto, seine Stichwörter, sein Album und die Sprache Lua. Ein Klick auf ein
  Wort erklärt es, mit einem Beispiel. Ein Doppelklick schreibt es in das
  Skript.
- **Ausprobieren** listet auf, was das Skript an den in *rangée* ausgewählten
  Fotos ändern würde. Nichts wird geschrieben, und kein anderes Programm
  wird gestartet. Ein Fehler wird mit seiner Zeile gezeigt.
- **Speichern** bewahrt das Skript auf. Es ändert kein Foto.
- **Rückgängig**, **Wiederholen** und eine Suche gibt es auch. **In einem
  anderen Editor öffnen** öffnet das Skript im Texteditor Ihres Rechners.

Ein LLM kann helfen, wenn Sie [es eingeschaltet haben](#wählen-was-ki-tut):

- **Fragen**: Sagen Sie mit eigenen Worten, was das Skript tun soll oder was
  daran zu ändern ist.
- **Korrigieren**: Es behebt den Fehler des letzten Versuchs.
- **Erklären**: Es sagt in einfachen Worten, was das Skript tut.

Sie sehen, was es am Skript ändern würde, und drücken dann **Annehmen** oder
**Ablehnen**. Es startet und speichert nie ein Skript, und es sieht nie Ihre
Fotos. Es macht Fehler: Probieren Sie das Skript aus, nachdem Sie angenommen
haben. Ein größeres Modell schreibt oft bessere Skripte: Wählen Sie es unter
**Einstellungen**, **KI**, **Modell für Skripte**.

### Das LLM zu einem Foto befragen

Ein Skript kann eine Frage zu einem Foto stellen und die Antwort verwenden:

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
image.description = image:ask("Describe this photo in one sentence.") or image.description
```

- **Mit einer Liste von Antworten** ist die Antwort immer eine aus der
  Liste. Geben Sie Antworten vor, von denen nur eine wahr sein kann: Bei
  einem Haus auf einem Feld sind „Gebäude“ und „Landschaft“ beide wahr.
- **Ohne Liste** ist die Antwort ein Text, in der Sprache der Frage.
- **Bei einem Video** ist die Antwort `nil`, das heißt nichts: Es gibt kein
  Bild zu zeigen. Im Beispiel behält `or image.description` dann die
  Bildunterschrift, wie sie ist.

Das LLM muss [eingeschaltet](#wählen-was-ki-tut) sein. Mit **LLM
einschalten, aber nicht zum Schreiben von Texten** werden nur die Fragen mit
einer Liste beantwortet.

Es antwortet das Modell, das Fotos ansieht. Es erhält eine kleine Kopie des
Fotos. Jede Frage dauert einige Sekunden: bei 1.000 Fotos eine halbe Stunde
oder mehr. Sie können das Skript jederzeit im Bereich „Aufgaben“ anhalten.
Wenn Ollama nicht mehr antwortet, hält das Skript an, und nichts wird
geschrieben.

Ein LLM macht Fehler: Lesen Sie die Liste der Änderungen, bevor Sie
zustimmen.

### Andere Programme starten

Ein Skript kann darum bitten, ein anderes Programm zu starten, sobald Sie
für dieses Skript **Andere Programme starten lassen** eingeschaltet haben:

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

Das Programm bekommt eine Kopie des Fotos, nie das Foto selbst, und die
Kopie wird danach gelöscht. *rangée* kann weder verhindern noch rückgängig
machen, was ein Programm anderswo auf dem Rechner tut: Erlauben Sie es nur
einem Skript, dem Sie vertrauen. Im Flatpak findet ein Skript nur die
Programme, die darin enthalten sind.

### Von einem Terminal aus

Ein Skript kann auch ohne das Fenster gestartet werden:

```
rangee --run green-label --on "date:2026 stars:5"
```

Ein Skript wird mit seiner Datei oder mit seinem Namen angegeben. Nach `--on`
kommt eine Suche, wie unter [Suchen](#suchen). `--library FOLDER` nimmt eine
andere Sammlung als die Import-Sammlung. Die Änderungen werden aufgelistet, und
Sie werden gefragt, bevor etwas geschieht. *rangée* muss geschlossen sein, und
diese Änderungen lassen sich in *rangée* nicht rückgängig machen.

## Einen KI-Assistenten hereinlassen

Ein KI-Assistent ist ein eigenes Programm, mit dem Sie sprechen. Er kann in
*rangée* schauen, um Ihnen zu antworten: „Zeig mir meine besten Fotos vom
letzten Sommer“. Er muss MCP können, die gemeinsame Sprache zwischen
Assistenten und anderen Programmen.

**MCP ist standardmäßig ausgeschaltet.** Sie müssen es zuerst einschalten,
unter **Einstellungen**, **KI**: Bis dahin sieht kein Assistent etwas.

[KI-Werkzeuge für *rangée*](ai.md#mcp-einrichten) erklärt, wie Sie MCP
einschalten, was der Assistent sehen und ändern darf, was Sie ihn fragen können
und wie Sie einen verwenden, der auf Ihrem Rechner bleibt.

## Auf Immich teilen

*rangée* kann Fotos an einen eigenen
[Immich](https://immich.app/)-Server senden. Nichts wird gesendet, solange
Sie nicht auf Teilen klicken und bestätigen.

Teilen ist vom Speichern getrennt. Ein Ort, an dem Fotos geteilt werden, hält
Kopien zum Zeigen: Er ist weder eine Ihrer Sammlungen noch eine Sicherung, und
*rangée* holt Ihre Fotos nie von dort zurück.

### Einrichten

Drücken Sie in den Einstellungen unter Konten auf **Konto hinzufügen** und
wählen Sie Immich. Geben Sie die Adresse des Servers und einen Schlüssel an,
den Sie in Immich in Ihren Kontoeinstellungen erstellt haben. Geben Sie dem
Schlüssel diese Berechtigungen und keine anderen:

- `asset.upload`: fragt den Server, welche Dateien er bereits hat, und
  sendet die anderen.
- `album.read`: findet das Album, das Sie genannt haben.
- `album.create`: legt dieses Album an, wenn keines diesen Namen trägt.
- `albumAsset.create`: legt die gesendeten Fotos in das Album.
- `stack.create`: stapelt die Rohdatei unter ihrem Bild.
- `asset.read`, `asset.view`, `asset.statistics`: freiwillig, damit die
  Startseite die neuesten Fotos des Servers zeigen und sie zählen kann.

*rangée* fragt den Server, ob er den Schlüssel annimmt, und legt ihn dann im
Schlüsselbund des Rechners ab, nie in der Sammlung der Fotos.

Sie können mehrere Konten hinzufügen, auf mehreren Servern oder auf
demselben. Zwei Konten auf demselben Server brauchen verschiedene Namen, und
*rangée* kann nicht unterscheiden, welches von beiden ein Foto bekommen hat.
Die Startseite hat für jedes Konto eine Karte. Was beim Teilen vorgeschlagen
wird, stellen Sie unter Teilen ein, bei **Immich**.

### Fotos teilen

Wählen Sie Fotos aus, drücken Sie **Teilen** und wählen Sie das Konto unter
Immich. Oder tun Sie dasselbe über **Teilen** im Menü eines Albums. Ist kein
Foto ausgewählt, nimmt das Teilen auf Immich alle angezeigten Fotos. Das
Fenster listet die Alben von Immich auf, das zuletzt angelegte zuerst: Wählen
Sie eines, geben Sie den Namen eines neuen ein, oder „Kein Album“ nur für die
Zeitleiste. Es fragt auch, ob die Rohdateien mitgesendet werden sollen: Die
Einstellungen sagen unter Teilen, ob dieses Feld von Anfang an angehakt ist.
Mit jeder Datei geht mit, was Sie über das Foto gesagt haben: die
Bildunterschrift, die Sterne, die Stichwörter und die Namen der Personen.

Fotos, die für den Papierkorb markiert sind oder darin liegen, werden nie
geteilt.

Eine Datei, die der Server bereits hat, wird nicht erneut gesendet. Mit einem
Wasserzeichen sendet jedes Teilen neue Kopien. Haben Sie ein Foto seit dem
Teilen bearbeitet, wird die neue Fassung auf die alte gestapelt, und auf dem
Server wird nichts gelöscht. Ein geteiltes Foto trägt ein „↑“, und die rechte
Seitenleiste verweist auf das Foto auf dem Server. Jeder Link bleibt erhalten.
Ein Foto, das an mehreren Orten oder mehrmals am selben geteilt wurde, zeigt
sie alle in der rechten Seitenleiste, den neuesten zuerst.

Grenzen: Videos werden nicht gesendet; Bildunterschrift, Sterne, Stichwörter
und Namen, die Sie ändern, nachdem ein Foto gesendet wurde, werden nicht
erneut gesendet; ein Foto, das auf einer Seite entfernt wird, wird auf der
anderen nicht entfernt.

## Auf Pixelfed teilen

*rangée* kann einige Fotos in einem Beitrag auf
[Pixelfed](https://pixelfed.org/) teilen, wo man den Fotos anderer folgt.
Kein Foto und kein Text wird gesendet, solange Sie nicht auf Teilen drücken
und bestätigen. Nur der Name des Ortes geht hinaus, wenn das Fenster sich
öffnet, um ihn auf Ihrem Server zu suchen.

### Ihr Konto verbinden

Drücken Sie in den Einstellungen unter Konten auf **Konto hinzufügen** und
wählen Sie Pixelfed. Geben Sie die Adresse Ihres Pixelfed-Servers ein, zum
Beispiel `https://pixelfed.social`, und drücken Sie **Verbinden**. Ihr
Browser öffnet diesen Server. Stimmen Sie dort zu: *rangée* verbindet sich
dann von selbst. *rangée* sieht nie Ihr Passwort. Der Schlüssel, den der
Server gibt, bleibt im Schlüsselbund des Computers. **Entfernen**, unter
Konten, nimmt ihn heraus.

Sie können mehrere Konten hinzufügen. Melden Sie sich für ein zweites auf
demselben Server zuerst in Ihrem Browser vom ersten ab: Sonst gibt der
Server wieder dasselbe Konto, und *rangée* sagt es.

### Fotos in einem Beitrag teilen

Wählen Sie Fotos aus, drücken Sie dann **Teilen** und wählen Sie das Konto
unter Pixelfed. Ein Fenster fragt nach:

- Dem Text. Ein Modell schreibt einen kurzen aus den Beschreibungen der
  Fotos und dem Namen ihres Albums. Ohne Modell sind es ihre Titel und
  Beschreibungen. Ihre Schlagwörter folgen als Hashtags: Entfernen Sie das
  Häkchen bei denen, die Sie nicht möchten.
- Einer Beschreibung jedes Fotos für blinde Menschen. Sie beginnt mit der
  Bildbeschreibung. Die Pfeile ändern die Reihenfolge der Fotos.
- Womit jedes Foto aufgenommen wurde: Kamera, Objektiv, Brennweite, Blende,
  Zeit, ISO, Belichtung, Blitz und die Software der Bearbeitung. Es wird aus
  der Datei ausgefüllt. Ändern oder leeren Sie, was Sie wollen, oder
  entfernen Sie das Häkchen bei **Kamera und Einstellungen angeben**.
- Der Ort. Sagen die Fotos, wo sie aufgenommen wurden, und kennt *rangée* den
  Namen des Ortes, wird er auf Ihrem Server gesucht und ausgefüllt. Wählen
  Sie **Kein Ort**, um nichts zu sagen.
- Wer den Beitrag sehen kann: alle, alle mit dem Link, oder nur Ihre
  Follower. Ein Beitrag für alle mit dem Link ist nicht privat: Er ist ohne
  Konto zu sehen.
- Ob der Beitrag nur auf Ihrem Server bleibt, seine Sprache, wer ihn
  zitieren kann, ob er heikel ist, und ob Kommentare erlaubt oder geschützt
  sind. Geschützte Kommentare werden erst gezeigt, wenn Sie sie zulassen.

Das Modell schreibt den Text, wenn das Fenster sich öffnet. Der **Pfeil im
Uhrzeigersinn** lässt es einen anderen schreiben, so oft Sie wollen. Der
**Pfeil gegen den Uhrzeigersinn** kehrt zum vorigen Text zurück, ohne
Grenze. Danach geht der Pfeil im Uhrzeigersinn zuerst durch die schon
geschriebenen Texte und verlangt erst nach dem letzten einen neuen. Das
**Quadrat** beendet das Warten und lässt die Texte, wie sie sind. Lesen und
korrigieren Sie, was ein Modell geschrieben hat, bevor Sie teilen.

In den Einstellungen unter Teilen gibt es die **Sprache Ihrer Beiträge**.
Ist es nicht die Ihrer Beschreibungen, übersetzt das Modell auch die
Beschreibungen. Wählen Sie im Fenster eine andere Sprache, und die Texte
werden darin neu geschrieben. Antwortet das Modell nicht, bleiben die Texte,
wie sie sind, und das Fenster sagt, warum. Ihre Fotos behalten ihre
Beschreibungen.

Der Server erhält eine JPEG-Kopie jedes Fotos, verkleinert, wenn sie ihm zu
groß ist. Die Kopie selbst sagt weder wo, wann, wer noch welche Kamera: Nur
was Sie im Fenster sehen, wird gesendet, und Ihr Name, wenn Sie es
verlangen. Einem älteren Server fehlen einige dieser Möglichkeiten: Sie sind
grau. Ihre Dateien werden nicht geändert.

Jeder Server sagt, wie viele Fotos und Zeichen er pro Beitrag annimmt: Das
Fenster sagt es Ihnen, bevor etwas gesendet wird. Ein Beitrag entsteht mit
allen Fotos oder gar nicht.

Ein geteiltes Foto trägt ein „↑“, und das rechte Feld führt zum Beitrag.
Jeder Link bleibt erhalten. Ein Foto, das an mehreren Orten oder mehrmals am
selben geteilt wurde, zeigt sie alle in der rechten Seitenleiste, den
neuesten zuerst.

Grenzen: Videos werden nicht gesendet; *rangée* ändert oder löscht keinen
Beitrag. Dies wurde bisher auf einem einzigen echten Pixelfed-Server
ausprobiert.

## Ein Album als Webseite teilen

*rangée* kann aus einem Album, oder aus Fotos Ihrer Wahl, eine Webseite machen
und gibt Ihnen einen Link zum Verschicken. Wer ihn öffnet, sieht die Fotos
in einem Browser, ohne Konto und ohne App.

- **Wer den Link hat, sieht die Fotos.** Es gibt kein Passwort. Der Link
  lässt sich nicht erraten, außer wenn Sie seine zufälligen Buchstaben
  weglassen. Aber wer ihn hat, kann ihn weitergeben und die Fotos speichern.
- **Diese Fotos sind nicht verschlüsselt**, anders als die Sicherung: Die
  Firma, bei der sie liegen, könnte sie ansehen.
- **Der Link gilt, bis Sie das Teilen beenden.** Dann werden die Kopien
  gelöscht, die *rangée* online gestellt hat, nicht die, die andere
  gespeichert haben.

### Wählen, wohin geteilte Alben gehen

Im Voraus ist nichts zu wählen. **Teilen** listet alle Orte auf, an denen Sie
teilen können, unter Webseite, Immich, Pixelfed und Wikimedia Commons: Sie
wählen jedes Mal einen. Jedes Ihrer Konten, S3, SFTP, FTPS oder FTP, kann
geteilte Alben aufnehmen, auch das Ihrer Sicherung. Sie fügen sie unter Konten
hinzu.

- **Ihr S3**: Die Links beginnen mit der Adresse, die das Unternehmen gibt. Am
  besten ist ein Container nur für geteilte Alben, mit ausgeschaltetem
  Versioning: Was Sie nicht mehr teilen, wird dann wirklich gelöscht. Eine
  Sicherung braucht eingeschaltetes Versioning: Im selben Container ist nicht
  mehr zu sehen, was Sie nicht mehr teilen, aber es wird aufbewahrt, und Sie
  bezahlen weiter dafür. Lassen Sie bei OVH den Benutzer Ihrer Schlüssel den
  Container verwalten: Sonst kann niemand die Fotos öffnen. Der Name des
  Containers steht in den Links: Wählen Sie einen, der nichts Privates verrät.
- **SFTP, FTPS und FTP**: Die Links beginnen mit der Webadresse des Kontos.
  Um sie zu ändern, bearbeiten Sie das Konto.

Um ein Konto auf einem Server zu testen, bearbeiten Sie es und drücken Sie
**Testen**: *rangée* sendet eine winzige Seite, sieht sie an wie jeder andere
und nimmt sie wieder weg. Ein Server sagt nicht, was Ihr Vertrag erlaubt:
Geben Sie es unter **Platz, den Ihr Vertrag erlaubt** ein, zum Beispiel 100
MB. *rangée* zieht ab, was es selbst dorthin gelegt hat, sagt, was frei ist,
und warnt vor einer Sicherung oder einem geteilten Album, das nicht passen
würde. Die anderen Dateien Ihrer Website zählt es nicht.

### Ein Album oder einige Fotos teilen

Öffnen Sie im Menü eines Albums **Teilen** und wählen Sie das Konto unter
Webseite. Oder wählen Sie Fotos aus und tun Sie dasselbe mit der Schaltfläche
**Teilen**: Ist kein Foto ausgewählt, werden alle angezeigten Fotos genommen.
Ein Fenster fragt nach:

- Dem Titel der Seite und einer Zeile Text, wenn Sie möchten.
- Der Adresse der Seite: den Wörtern, aus denen der Link besteht.
  **Zufällige Buchstaben anhängen** setzt zehn Buchstaben dahinter und ist
  anfangs angekreuzt. Ohne diese Buchstaben kann jeder den Link erraten und
  die Fotos sehen.
- Dem, was die Seite zeigt: die Daten, die Titel und Bildunterschriften und
  die Orte. Alles ist anfangs angekreuzt. Orte können zeigen, wo Sie wohnen:
  Nehmen Sie das Häkchen weg, wenn Ihnen das lieber ist.
- **Eine Karte hinzufügen**: Besucher sehen auf einen Blick, wo Sie waren. Sie
  kommt nach den Fotos, mit einer Stecknadel für jeden Ort und den Namen der
  Orte darunter. Das ist anfangs nicht angekreuzt. Ist das Kästchen grau, sagt
  kein Foto, wo es aufgenommen wurde, oder kein Ort ist in der Nähe. Das Fenster
  zeigt die Karte, bevor Sie sie teilen.
- Schaltflächen zum Herunterladen eines Fotos, oder aller in einer ZIP-Datei.
  Diese Datei macht der Browser der Person: Sie braucht keinen Platz auf der
  Website. Das ist anfangs nicht angekreuzt.
- Der Lizenz, dem Text, dem Wasserzeichen, der maximalen Größe und der
  JPEG-Qualität: siehe [Lizenz, Text und Wasserzeichen auf geteilten
  Fotos](#lizenz-text-und-wasserzeichen-auf-geteilten-fotos). Die Lizenz steht
  auch unten auf der Seite.

Das Fenster sagt, wie groß die Kopien sind und, wenn Sie eingegeben haben,
was Ihr Vertrag erlaubt, wie viel Platz frei ist, bevor Sie **Teilen**
drücken. *rangée* sendet sie dann und zeigt den Link, mit einer Schaltfläche
zum Kopieren und einer zum Öffnen. Nur JPEG-Kopien werden gesendet. Die
Dateien sagen weder wo noch wann sie aufgenommen wurden, noch mit welcher
Kamera: Nur die Seite sagt es, wenn Sie es möchten.

Auf der Seite lässt sich ein Foto groß öffnen und eine Diaschau abspielen.
Titel, Bildunterschrift, Datum und Ort eines Fotos sind zuerst verborgen: Die
Schaltfläche **i** über dem großen Foto zeigt sie, beim Überfahren oder per
Klick. Die Seite erscheint in der Sprache der Person, die sie ansieht, wenn
es eine der sechs von *rangée* ist, sonst auf Englisch. Sie lädt nichts von
anderen Websites und zählt ihre Besuche nicht. Sie bittet Suchmaschinen, sie
nicht aufzuführen. Ganz unten führt ein Link zur Website von *rangée*.

Die Seite sagt nie die genaue Stelle eines Fotos: nur den Namen des Ortes, oder
des Landes, wenn kein Ort in der Nähe ist. Die Stecknadeln der Karte sitzen in
der Mitte der Orte. *rangée* zeichnet die Karte selbst, als Bild, das neben den
Fotos liegt: Nichts kommt von einer anderen Website. Ein Klick auf die Karte
oder auf den Namen eines Ortes öffnet OpenStreetMap. In den Einstellungen, unter
**Orte**, können Sie eine detaillierte Karte herunterladen: Das Bild zeigt dann
mehr Straßen und Orte.

Grenzen: Videos und Raw-Dateien werden nicht gesendet. Fotos, die für den
Papierkorb markiert oder darin sind, werden nie geteilt.

### Ein Album aktualisieren, und das Teilen beenden

Ihre geteilten Alben finden Sie an drei Stellen:

- Auf der Startseite hat jedes Konto, das geteilte Alben enthält, eine Karte
  mit vier seiner Fotos. Ein Klick darauf listet alle dort geteilten Alben auf,
  egal welche Sammlung ihre Fotos enthält.
- Die rechte Seitenleiste eines Albums sagt, wo es geteilt ist, auch wenn seine
  Sammlung nicht verbunden ist.
- Die Einstellungen führen unter Teilen, bei **Webseite**, die Alben auf, die
  aus den offenen Sammlungen geteilt sind.

Ein anderer Rechner kennt diese Alben, sobald er eine Sammlung gelesen hat, in
der sie vermerkt sind. Es gibt drei Schaltflächen:

- **Bearbeiten…** ändert den Titel, den Text, die Adresse und was die Seite
  zeigt, oder nimmt Fotos heraus. Die Sammlung der Fotos ist dafür nicht nötig.
  Nach einer Änderung der Adresse zeigt der alte Link nichts mehr, außer wenn
  Sie **Den alten Link zum neuen weiterleiten** ankreuzen.
- **Aktualisieren…** sendet, was sich seitdem geändert hat, etwa neue Fotos,
  und lässt Sie die Lizenz, den Text, das Wasserzeichen und die Größe ändern.
  Die Sammlung der Fotos ist dafür nötig. Der Link bleibt derselbe. Nichts wird
  von selbst aktualisiert.
- **Nicht mehr teilen…** löscht die Seite und die Kopien online. Der Link
  zeigt dann nichts mehr.

Für alle drei muss *rangée* das Konto erreichen, in dem das Album liegt. Haben
Sie Ihre Schlüssel oder Ihr Passwort verloren, löschen Sie die Fotos dort
selbst, auf der Website der Firma.

## Lizenz, Text und Wasserzeichen auf geteilten Fotos

Die Fotos, die Sie auf Immich, auf Pixelfed oder als Webseite teilen, können
sagen, wer sie aufgenommen hat, was andere damit tun dürfen und wo jede Kopie
geteilt wurde. In den Einstellungen, unter Teilen, gibt es diese Möglichkeiten
für jeden Ort. Die Lizenz, der Text und das Wasserzeichen sind anfangs
ausgeschaltet. Die Fotos behalten ihre volle Größe, außer in den als Webseite
geteilten Alben: 2048 Pixel. Das Fenster zum Teilen beginnt damit, lässt Sie
sie für dieses Mal ändern und zeigt das Foto, wie es geteilt wird. Die Fotos
Ihrer Sammlung werden nie gekennzeichnet.

- **Lizenz**: alle Rechte vorbehalten, CC0 oder eine der sechs Lizenzen von
  Creative Commons, mit dem Namen des Autors. Sie steht in den gesendeten
  JPEG-Dateien und auf Pixelfed auch am Ende des Textes. Websites entfernen
  oft, was in Dateien steht. Für schon geteilte Kopien können Sie eine Lizenz
  nicht zurücknehmen.
- **Text auf dem Foto**: was Sie eingeben, etwa „Für Anna“, „Entwurf“ oder Ihr
  Name. Lassen Sie das Feld leer, um nichts zu schreiben. Alle zusammen
  geteilten Fotos erhalten denselben Text.
- **Position, Schriftart, Größe, Farbe und Deckkraft** des Textes. Es gibt
  sechs Positionen, oben oder unten. Die Schriftart ist eine von Ihrem Rechner.
  Die Größe ist die Breite des Textes in Prozent der Breite des Fotos. Die
  Farbe ist anfangs automatisch: hell auf einem dunklen Foto, dunkel auf einem
  hellen. Das Foto im Fenster zum Teilen zeigt jede Änderung.
- **Unsichtbares Wasserzeichen**: Niemand sieht es, und es sagt, wo eine Kopie
  geteilt wurde. In den meisten Kopien ist es noch da, auch wenn sie
  verkleinert, beschnitten oder ein Bildschirmfoto sind. Jedes Foto erhält bei
  jedem Teilen ein neues.
- **Maximale Größe**: die Höchstzahl der Pixel an der längeren Seite. Wählen
  Sie aus der Liste oder **Anderes**, um Ihre Zahl einzugeben. Ein kleineres
  Foto wird nie vergrößert.
- **JPEG-Qualität**, in Prozent: Eine niedrigere braucht weniger Platz und
  zeigt mehr Fehler. Anfangs ist sie 95 auf Immich, 90 auf Pixelfed und 88
  für eine Webseite. Auf Immich zählt sie nur, wenn Kopien an Stelle Ihrer
  Dateien gesendet werden. Nach einer Änderung sendet die nächste
  Aktualisierung eines geteilten Albums alle seine Fotos noch einmal.

Der Name, der zur Lizenz gehört, ist der, den Ihre Kamera oder eine andere
Anwendung in jedes Foto geschrieben hat. Enthält ein Foto keinen, erhält es den
Namen aus den Einstellungen oder aus dem Fenster zum Teilen. Haben zusammen
geteilte Fotos mehrere Urheber, nennt die Webseite oder der Text des Beitrags
sie alle. Auf Wikimedia Commons geben Sie den Autor selbst ein.

Mit einem Text, einem Wasserzeichen oder einer kleineren Größe erhält Immich
JPEG-Kopien statt Ihrer Dateien, ohne die Raw-Dateien. Mit einem Wasserzeichen
wird ein erneut geteiltes Foto erneut gesendet, als neue Kopie. In einem als
Webseite geteilten Album behält jedes Foto sein Wasserzeichen.

### Wasserzeichen prüfen

Sie finden eines Ihrer Fotos auf einer Website und fragen sich, woher es
genommen wurde. Klicken Sie auf **Teilen**, dann auf **Wasserzeichen prüfen…**.

Geben Sie *rangée* das Bild oder ein Bildschirmfoto davon:

- Legen Sie es im Fenster ab;
- oder kopieren Sie es anderswo und klicken Sie auf **Einfügen**;
- oder speichern Sie es und klicken Sie auf **Bild wählen…**.

*rangée* zeigt, welches Foto es ist, wo Sie diese Kopie geteilt haben und wann.
Alles geschieht auf Ihrem Rechner.

Grenzen: Nur die Fotos, die aus den offenen Sammlungen geteilt wurden, werden
durchsucht. Auch eine Kopie ohne Wasserzeichen wird erkannt, aber *rangée* kann
dann nur alle Orte nennen, an denen Sie das Foto geteilt haben. Ein sehr
kleines Stück eines Fotos oder eine stark veränderte Kopie wird vielleicht
nicht erkannt.

## Überprüfen, und der Zustand der Festplatten

### Überprüfen

**Sammlungen überprüfen** auf der Startseite liest jede Datei erneut und
vergleicht sie mit der beim Import aufgezeichneten Prüfsumme. Wählen Sie alle
offenen Sammlungen, eine davon oder ein Album. Beschädigte, fehlende und
unbekannte Dateien werden im Protokoll aufgeführt. Eine ganze Sammlung dauert
Stunden; eine Prüfung kann angehalten und fortgesetzt werden.

### Zustand Ihrer Festplatte

Wenn eine Sammlung geöffnet wird und danach jede Stunde liest *rangée*, was
ihre Festplatte über sich selbst sagt, und zeigt es auf der Karte der Sammlung.
Es warnt, wenn die Festplatte einen drohenden Ausfall meldet, wenn sie mehr
beschädigte Bereiche hat als zuvor oder wenn ihr letzter Selbsttest einen
Fehler gefunden hat, und noch einmal vor einem Import in diese Sammlung.

### Zustandsberichte

**Zustandsberichte…**, unter **Mehr** auf der Karte einer Sammlung, öffnet ihre
Berichte und erstellt einen neuen. Bei einer Sammlung ist es der vollständige
Bericht der Festplatte (das System fragt nach dem Administratorpasswort). Eine
Speicherkarte liefert keine Zustandsdaten; sie wird deshalb gelesen: alle ihre
Dateien oder die ganze Karte. Der Bericht sagt, was nicht gelesen werden
konnte, und nennt die Lesegeschwindigkeit. Auf die Karte wird nichts
geschrieben.

### Geschwindigkeitstest

**Geschwindigkeitstest**, unter **Mehr** auf der Karte einer Sammlung oder
einer Speicherkarte, misst, wie schnell sie ist. Jedes Ergebnis bleibt bei den
Gesundheitsberichten und sagt, wie lange 64 GB Fotos dauern würden. Hat sich
die Geschwindigkeit seit dem ersten Test halbiert, sagt es der Bericht: Die
Festplatte oder die Karte ist vielleicht abgenutzt.

- **Eine Sammlung**: *rangée* schreibt eine temporäre Datei von höchstens 1 GB,
  liest sie zurück und löscht sie, in höchstens 30 Sekunden. Ihre Fotos werden
  nicht angerührt. Es braucht 5 GB freien Platz. Bei einem NAS zählt auch das
  Netzwerk.
- **Eine Speicherkarte**: *rangée* liest nur Fotos, höchstens 15 Sekunden
  lang. Auch das Lesegerät zählt: Vergleichen Sie Tests mit demselben.
- **Auf eine Speicherkarte schreiben**: **Auch Schreiben testen…**, in den
  Gesundheitsberichten der Karte, fragt zuerst, schreibt dann eine temporäre
  Datei und löscht sie. Tun Sie es nicht, wenn Sie Fotos versehentlich
  gelöscht haben und sie noch zu retten hoffen. Die Schaltfläche ist grau,
  wenn die Karte gesperrt oder zu voll ist.

Manche Karten haben keine Nummer, an der man sie erkennt. Ihre Berichte
liegen zusammen mit denen anderer solcher Karten gleicher Größe.

## Wie Fotos in der Sammlung abgelegt werden

![Wie eine Sammlung aufgebaut ist](drive.svg)

Fotos werden nach ihrem Aufnahmedatum abgelegt:

- Kein Album: `2026/2026-06/2026-06-22/`
- Album, an einem Tag aufgenommen: `2026/2026-06 Concert Paris/`
- Album über mehrere Tage eines Monats:
  `2026/2026-06 Concert Paris/2026-06-22/`
- Album über mehrere Monate eines Jahres:
  `2026/Concert Paris/2026-06/2026-06-22/`
- Album über mehrere Jahre: `Concert Paris/2026/2026-06/2026-06-22/`

Ein Name ist ein Album in allen Ihren Sammlungen. Ein Album, das einen Tag,
einen Monat oder ein Jahr hinzubekommt, wechselt von selbst den Ordner. Die
Dateinamen der Kamera bleiben erhalten.

In jedem Ordner kommen Rohdateien in einen Unterordner `raw/`, damit der
Ordner selbst die JPEGs zeigt, wenn man ihn ohne *rangée* durchsieht:

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    DSCF1234.xmp
    raw/
        DSCF1234.RAF
    .rangee/
        SHA256SUMS
```

### Ohne *rangée*

Jeder Fotoordner enthält einen versteckten Ordner `.rangee` mit seiner
eigenen Datenbank und einer Datei `SHA256SUMS`. Ein Ordner lässt sich ohne
weiteres Werkzeug prüfen:

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

Jeder Ordner lässt sich mit gängigen Werkzeugen lesen. Alle Befehle unten
werden im Fotoordner ausgeführt; keiner schreibt etwas.

Die Dateien mit Größe, Prüfsumme und Importzeitpunkt auflisten. Die
Datenbank ist eine SQLite-Datei:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, size, sha256, imported_at FROM files ORDER BY name"
```

Die Fotos nach Aufnahmezeit auflisten, mit dem Ort:

```
sqlite3 -readonly .rangee/folder.db "SELECT stem, taken_at, latitude, longitude FROM photos ORDER BY taken_at"
```

Sterne, Farbmarkierung, Titel und Bildunterschrift der Fotos mit vier oder
mehr Sternen, dann die Stichwörter jedes Fotos:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, a.stars, a.label, a.title, a.caption FROM annotations a JOIN photos p ON p.id = a.photo_id WHERE a.stars >= 4"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, group_concat(k.word, ', ') FROM keywords k JOIN photos p ON p.id = k.photo_id GROUP BY p.stem"
```

Kamera, Objektiv und Einstellungen jedes Fotos:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, h.camera, h.lens, h.focal_length, h.aperture, h.exposure_time, h.iso FROM how_taken h JOIN photos p ON p.id = h.photo_id"
```

Wer auf jedem Foto ist und was ein Modell darüber geschrieben hat:

```
sqlite3 -readonly .rangee/folder.db "SELECT DISTINCT p.stem, f.person FROM faces f JOIN photos p ON p.id = f.photo_id WHERE f.person <> ''"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, d.title, d.caption, d.keywords FROM described d JOIN photos p ON p.id = d.photo_id"
```

Schärfe und ausgebrannte oder zugelaufene Bereiche, das unschärfste zuerst:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, m.sharpness, m.blown, m.crushed FROM measures m JOIN photos p ON p.id = m.photo_id ORDER BY m.sharpness"
```

Wo jedes Foto geteilt wurde:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, s.service, s.at, s.link FROM published s JOIN photos p ON p.id = s.photo_id"
```

Was im Papierkorb des Ordners liegt und seit wann. Die Dateien selbst
liegen in `.rangee/trash/`:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, trashed_at FROM trashed ORDER BY name"
ls .rangee/trash
```

Die Vorschau jedes Fotos als JPEG-Dateien nach `/tmp/small` schreiben:

```
mkdir -p /tmp/small
sqlite3 -readonly .rangee/thumbs.db "SELECT writefile('/tmp/small/' || stem || '.jpg', jpeg) FROM thumbs"
```

Was über ein Foto gesagt wird, steht auch in seiner XMP-Datei, die jede
Software anzeigt, die XMP liest. Mit ExifTool:

```
exiftool -Rating -Label -Title -Description -Subject -PersonInImage *.xmp
```

Was die Fotos selbst sagen, für einen ganzen Ordner:

```
exiftool -T -FileName -Model -LensModel -DateTimeOriginal .
```

Ändern Sie `folder.db` nicht von Hand, während *rangée* läuft. *rangée* hält
dort fest, was es weiß; die Fotos und die XMP-Dateien hängen nie davon ab.

Der Ordner `.rangee` an der Wurzel der Sammlung enthält einen Index aller
Ordner. Er ist nur eine Kopie: *rangée* erstellt ihn aus den Ordnern neu, wenn
sie voneinander abweichen.

## Privatsphäre und das Netzwerk

*rangée* arbeitet ohne Netzwerk, mit diesen Ausnahmen:

- **Karte und Ortsnamen aus dem Internet**, nur wenn Sie sie einschalten. Die
  Positionen der Fotos werden dann, auf etwa einen Kilometer gerundet, an einen
  Ortsnamendienst gesendet (in der Voreinstellung OpenStreetMap Nominatim), der
  mit dem Namen jedes Ortes antwortet. Jeder Ort wird einmal abgefragt. Die
  Bilder der Karte werden vom Kachelserver von OpenStreetMap heruntergeladen,
  der so erfährt, welche Gebiete angesehen werden.
- **Was Sie selbst herunterladen**, wenn Sie auf die Schaltfläche klicken: die
  detaillierte Karte und die Musik von der Website von *rangée*; Ollama und
  seine Modelle von Ollama. Beide sehen Ihre Internetadresse. Über Ihre Fotos
  wird nichts gesendet.
- **Die Mitteilungen von *rangée*.** Einmal am Tag wird eine Datei auf der
  Website von *rangée* gelesen, die Ihre Internetadresse sieht. Es wird nichts
  gesendet. Ein Schalter in den Einstellungen stellt das ab.
- **Der Foto-Wettbewerb.** Einmal am Tag wird eine Seite auf Wikimedia
  Commons gelesen, das Ihre Internetadresse sieht. Es wird nichts gesendet.
  Ein Schalter in den Einstellungen stellt das ab.
- **Teilen**, wenn Sie es verlangen.
- **Die Sicherung**, wenn Sie sie verlangen: Alles wird vor dem Senden
  verschlüsselt.
- **Die Kosten bei OVH**, nur wenn Sie dafür ein Konto hinzugefügt haben:
  Einmal am Tag fragt *rangée* OVH, was Ihre Speicher kosten. Über Ihre Fotos
  wird nichts gesendet.
- **Beschreiben**, nur wenn Sie als Adresse von Ollama einen anderen
  Rechner eintragen: Die Fotos werden dann verkleinert dorthin gesendet.
- **Ein KI-Assistent**, nur wenn Sie einen hereinlassen: Was er sieht, geht
  dorthin, wo er läuft, oft auf die Rechner einer Firma. Siehe [Einen
  KI-Assistenten hereinlassen](#einen-ki-assistenten-hereinlassen).

Gesichter werden von Modellen gefunden und Text wird von Modellen gelesen,
die in *rangée* eingebaut sind: Nichts wird irgendwohin gesendet, und nichts
wird heruntergeladen. Kein Foto wird je gesendet, um einen Ort zu benennen
oder eine Karte zu zeichnen.

## Einstellungen

- **Allgemein**: heller oder dunkler Stil; die Akzentfarbe, die des Systems oder
  eine von neun; ob Schaltflächen ein Symbol, Text oder beides zeigen (die der
  oberen Leiste sind immer Symbole, die der unteren und die Links der Startseite
  zeigen immer beides); die Sprache (Englisch, Französisch, Deutsch, Spanisch,
  Italienisch, Niederländisch), die ab dem nächsten Start gilt; was mit dem
  geschieht, was andere Software geschrieben hat; was ein Doppelklick tut und
  welche Programme Fotos öffnen; wie lange jedes Foto einer Diaschau bleibt, und
  die Musik zum Herunterladen; wie ein kopiertes Bild gemacht wird; welche
  offenen Sammlungen alle Alben behalten; welche Mitteilungen die Glocke gibt,
  auch die der Website von *rangée* und den Foto-Wettbewerb, und ob der Desktop
  sie auch zeigt; und eine Schaltfläche, die den Index der offenen Sammlungen
  neu aufbaut.
- **Importieren**: ob ein Import damit beginnt, die Dateien der Quelle zu
  behalten oder zu löschen; Töne, wenn ein Import fertig ist oder eine
  Aufgabe auf ein Problem stößt.
- **Konten**: die Orte online, die *rangée* erreichen kann: Ihr S3, SFTP, FTPS,
  FTP, Immich, Pixelfed und Wikimedia Commons, mit ihren Adressen, Schlüsseln
  und Passwörtern, wofür jedes verwendet wird und, für die Sicherung, ihre
  Passphrase, ob standardmäßig alle Alben dorthin gehen und, bei Ihrem S3, die
  Art des Speichers und sein Preis; und eine Datei, um sie alle auf einen
  anderen Rechner mitzunehmen.
- **Teilen**: zuerst Ihr Name; dann auf derselben Seite alles, was für
  **Webseite**, **Immich**, **Pixelfed** und **Wikimedia Commons** eingestellt
  wird: die Lizenz, der Text, das Wasserzeichen, die maximale Größe und die
  JPEG-Qualität der geteilten Fotos. Webseite hat auch die Liste der geteilten
  Alben.
- **Orte**: die detaillierte Karte zum Herunterladen; ob die Karte und die
  Ortsnamen aus dem Internet kommen, anfangs ausgeschaltet; dann der
  Ortsnamendienst, mit einer Schaltfläche, die den üblichen wieder einträgt; ob
  Fotos ohne Position eine übernehmen, und innerhalb von wie vielen Minuten.
- **Analyse**: welche Felder auf der Seite Importieren von Anfang an
  angehakt sind; wie ähnlich sich Fotos sein müssen, um zusammenzugehören;
  die Tabelle der anamorphotischen Objektive.
- **Rückblicke**: ob alte Fotos zurückkommen, welche Arten, wie sich ein
  Rückblick öffnet, und ob die Glocke sie meldet; ob ein Modell ihre kleine
  Zeile schreibt; was Sie ausgeblendet haben.
- **Skripte**: Ihre Skripte und ihr Editor; für jedes, ob es nach jedem
  Import läuft, seine Taste und ob es andere Programme starten darf.
- **KI**: was KI darf; die Adresse von Ollama, seine drei Modelle, die
  Sprache der Bildunterschriften, die Temperatur, und was ein KI-Assistent
  sehen und vorschlagen darf.

### Ganz von vorn anfangen

**Einstellungen zurücksetzen…**, unten in **Allgemein**, **löscht niemals Ihre
Fotos**. Ihre Sammlungen mit ihren Alben, Herzen, Stichwörtern und Namen werden
nicht angerührt, ebenso wenig Ihre Online-Sicherung und was Sie geteilt haben.

Gelöscht wird, was *rangée* auf Ihrem Rechner aufbewahrt: Ihre Einstellungen,
Ihre Mitteilungen, die Liste Ihrer Sammlungen, Ihre Sicherungen mit ihren
Passphrasen und Ihre Konten mit ihren Schlüsseln und Passwörtern.

**Exportieren Sie zuerst Ihre Konten**, mit **Konten exportieren…**: Das
Fenster, das nachfragt, hat eine Schaltfläche dafür. Die Datei enthält Ihre
Konten und die Passphrasen Ihrer Sicherungen, und Sie können sie danach
importieren. Ohne ihre Passphrase kann niemand Ihre Online-Sicherung wieder
öffnen.

*rangée* fragt zweimal, und beim zweiten Mal tippen Sie `RESET`. Es schließt
sich danach und öffnet sich wieder wie am ersten Tag.

## Tastatur

- Strg+L: Adressfeld.
- Alt+Links, Alt+Rechts: zurück und vor.
- Strg+I: die rechte Seitenleiste.
- Strg+M: die Mitteilungen.
- F11: das Foto auf dem ganzen Bildschirm, und zurück.
- Umschalt+F11: die Fotos der Seite abspielen. Danach Leertaste: anhalten oder
  weiter. Links, Rechts: voriges, nächstes Foto. 1, 2, 3: Fotos, bewegte Fotos,
  Mosaik. M: die Musik, aus oder an. Esc: zurück zur Seite.
- Strg+Umschalt+M: die Fotos der Seite in einem Mosaik vereinen.
- 0 bis 5: Sterne. F1 bis F5: Farbmarkierung.
- Entf oder Rücktaste: für den Papierkorb markieren oder die Markierung
  aufheben.
- P: Fotos oder nicht. V: Videos oder nicht. G: ähnliche Fotos zusammen oder
  getrennt. Q: Qualität als Netz, als Balken oder nicht. F: der Filter.
  Umschalt+F: ihn löschen.
- C: vergleichen. A: analysieren. E: nächste Version eines bearbeiteten
  Fotos.
- Strg+D: die Rohdatei des ausgewählten Fotos entwickeln.
- F7, F9, F12: die Skripte, denen Sie diese Tasten gegeben haben.
- Zwischen den Fotos: Links, Rechts: kleiner, größer. Oben, Unten: eine
  Zeile hinauf, hinunter. Bild auf, Bild ab: voriges, nächstes Foto.
- Ein Foto geöffnet: Links, Rechts: vorheriges und nächstes Foto.
- Esc: zurück zur Liste oder Auswahl aufheben.
- Beim Vergleichen: `+`, `-` und `*`.

## Was wo funktioniert

*rangée* läuft heute nur unter Linux. Was es kann, hängt davon ab, wie es
installiert ist.

- **Aus dem Quellcode gebaut oder aus dem `.deb` installiert**: alles, was
  hier beschrieben ist, sofern das System hat, worauf sich jede Funktion
  stützt: libgphoto2 für Telefone und Kameras, einen Schlüsselbunddienst
  für das Teilen, `smartmontools` und `pkexec` für vollständige
  Zustandsberichte, darktable für das Rendern, GStreamer-Plugins für
  Videos.
- **Flatpak**: Es startet und öffnet eine Sammlung. Es kann nicht von einem
  Telefon oder einer Kamera importieren, keine vollständigen Zustandsberichte
  erstellen, keine ganze Speicherkarte lesen, die Programme des Rechners nicht
  auflisten und nicht mit darktable rendern. Der Rest wurde auf diesem Weg noch
  nicht ausprobiert.
- **macOS und Windows**: noch keine Version. Eine Portierung ist geplant.

## Noch nicht vorhanden

![Ihre Sammlungen, ihre Kopien und wo Fotos geteilt werden](copies.svg)

Das ist geplant und noch nicht gebaut:

- Teilen auf Wikimedia Commons.

## Ihre Rückmeldung

Ihre Rückmeldung zählt: Open Source lebt von dem, was die Menschen sagen,
die es nutzen. Dieses Projekt entsteht aber unentgeltlich, und niemand
finanziert es. Bitte denken Sie daran, wenn Sie schreiben.

[Ihre Nachricht auf GitHub schreiben](https://github.com/benjaminbellamy/rangee/issues/new)

- Alle Ideen sind willkommen: Keine ist schlecht.
- Schreiben Sie gern einen Pull Request.
- Aggressive Nachrichten werden ohne jede Warnung gelöscht.
- Von einer KI erzeugte Nachrichten über ein Sicherheitsproblem werden
  ignoriert, es sei denn, sie enthalten eine vollständige, von einem
  Menschen geprüfte Lösung.

## Namen und Marken

*rangée* ist ein unabhängiges Projekt. Es steht in keiner Verbindung mit den
Firmen, Projekten und Marken, die in seiner Dokumentation genannt werden.
Keine von ihnen hat es gemacht, bezahlt es, billigt es oder steht dafür ein.
Ihre Namen und Marken gehören ihren Inhabern und werden nur genannt, um zu
sagen, womit *rangée* zusammenarbeitet, was es verwendet oder worauf es
ausprobiert wurde:

- **Onlinedienste**: [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org), [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [Protomaps](https://protomaps.com),
  [GeoNames](https://www.geonames.org), [Unicode](https://home.unicode.org),
  [GitHub](https://github.com), [Creative Commons](https://creativecommons.org).
- **KI**: [Ollama](https://ollama.com), [OpenCode](https://opencode.ai),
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
- **Rechner und Kameras**: [Linux](https://www.kernel.org),
  [Ubuntu](https://ubuntu.com), [Debian](https://www.debian.org),
  [Windows](https://www.microsoft.com/windows),
  [macOS](https://www.apple.com/macos), [NVIDIA](https://www.nvidia.com),
  [AMD](https://www.amd.com), [Fujifilm](https://www.fujifilm.com),
  [Bluetooth](https://www.bluetooth.com).

*rangée* nutzt auch Ressourcen, die andere geschaffen haben. Danke an sie alle:

- **Schriftart**: [Montserrat](https://github.com/JulietaUla/Montserrat), für
  die Titel der Diaschauen, die Mosaike und die Stichwortwolke ([SIL Open Font
  License 1.1](https://openfontlicense.org)).
- **Stichwörter**: die Wörter von [Open
  Images](https://storage.googleapis.com/openimages/web/index.html) von Google
  (Apache 2.0 und [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/))
  und ihre Übersetzungen aus [Wikidata](https://www.wikidata.org)
  ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Modelle, die Gesichter finden**:
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker)
  von Google und SFace von [OpenCV](https://opencv.org) (Apache 2.0).
- **Modelle, die Text lesen**: PP-OCRv5 von
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache 2.0).
- **Karten und Ortsnamen**: © die Mitwirkenden von
  [OpenStreetMap](https://www.openstreetmap.org/copyright)
  ([ODbL](https://opendatacommons.org/licenses/odbl/)), als Kacheln von
  [Protomaps](https://protomaps.com). Die Liste der Orte stammt von
  [GeoNames](https://www.geonames.org) ([CC BY
  4.0](https://creativecommons.org/licenses/by/4.0/)), einige Ländernamen aus
  dem [Unicode CLDR](https://cldr.unicode.org).
- **Wörter der Passphrasen**: die englische Liste von [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
