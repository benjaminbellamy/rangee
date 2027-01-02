# KI-Werkzeuge für *rangée*

*rangée* kann mit KI-Programmen anderer zusammenarbeiten. Dieses Dokument
erklärt, wie man sie installiert und einrichtet. Was *rangée* damit tut, steht
im [Handbuch](rangee.md#wählen-was-ki-tut).

![Das Maskottchen von rangée](../../bowerbird.svg)

## Inhalt

- [Was Sie brauchen](#was-sie-brauchen)
- [Ollama installieren](#ollama-installieren)
- [Ein Modell wählen](#ein-modell-wählen)
- [MCP einrichten](#mcp-einrichten)
- [OpenCode mit Ollama](#opencode-mit-ollama)

## Was Sie brauchen

- **Um Gesichter zu erkennen und Text auf Fotos zu lesen**: nichts. Das ist
  Teil von *rangée*.
- **Für Stichwörter, Bildunterschriften, Beiträge, Sätze in der Adressleiste
  und Hilfe bei Skripten**: [Ollama](#ollama-installieren) und [ein
  Modell](#ein-modell-wählen).
- **Um mit einem KI-Assistenten über Ihre Fotos zu sprechen**: ein Assistent,
  der [MCP](#mcp-einrichten) kann. Das kann [OpenCode mit
  Ollama](#opencode-mit-ollama) sein: Dann bleibt alles auf Ihrem Rechner.

Nichts davon ist nötig, um Ihre Fotos zu importieren, zu sortieren, zu teilen
und zu sichern. Die Befehle unten sind für Linux. Geben Sie sie in einem
Terminal ein. Sie stammen aus der Dokumentation von
[Ollama](https://docs.ollama.com/linux) und von
[OpenCode](https://opencode.ai/docs/), Stand 1. Januar 2027: Geht einer nicht
mehr, sehen Sie dort nach.

## Ollama installieren

[Ollama](https://ollama.com) führt Modelle auf Ihrem Rechner aus. Es ist
kostenlos und braucht kein Konto.

Am einfachsten geht es mit **Erste Schritte** in *rangée*, im Menü oben rechts:
Die Schaltfläche lädt das offizielle Installationsprogramm herunter und startet
es, und Ihr System fragt nach Ihrem Passwort. Hat Ihr Rechner eine
NVIDIA-Grafikkarte ohne Treiber, wird auch der Treiber installiert.

Die Flatpak-Version und *rangée* auf einem Mac können es nicht für Sie
installieren. Dort, oder wenn Sie ein Terminal vorziehen, folgen Sie dem, was
hier steht.

Diese Zeile lädt sein Installationsprogramm herunter und startet es:

```
curl -fsSL https://ollama.com/install.sh | sh
```

Prüfen Sie dann, ob es da ist. Dies muss seine Version zeigen:

```
ollama -v
```

Sagt es, dass es sich nicht mit Ollama verbinden kann, starten Sie es:

```
sudo systemctl start ollama
```

- **Um es zu aktualisieren**, geben Sie die erste Zeile noch einmal ein.
- **Um es zu entfernen**, folgen Sie [seiner
  Dokumentation](https://docs.ollama.com/linux#uninstall).

## Ein Modell wählen

Drei Modelle von Ollama lassen sich wählen: eines sieht die Fotos an, eines
schreibt die Texte, und eines ist für Skripte da. Für die ersten beiden ist es
anfangs [`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B), und Skripte
verwenden das, das die Texte schreibt, bis Sie ein anderes wählen. Ist eines
nicht installiert, zeigen die Einstellungen den Befehl dafür.

**Erste Schritte** zeigt acht Modelle, die wir gemessen haben, jedes mit einer
Schaltfläche zum Herunterladen. Klicken Sie auf „Dieses Modell verwenden“, damit
eines alle drei Aufgaben übernimmt. In den Einstellungen unter KI können Sie
andere wählen.

Was jede Arbeit von einem Modell verlangt, und welche Modelle zur Wahl stehen:

![Welches Ollama-Modell für welche Arbeit](models.svg)

Das Modell mit den wenigsten Fehlern steht an erster Stelle. Bei ungefährem
Gleichstand ist es das schnellere.

Die Fähigkeiten sind die, die die Seite eines Modells bei
[Ollama](https://ollama.com/search) zeigt: „vision“, „tools“. Zum Ansehen der
Fotos bieten die Einstellungen nur Modelle an, die sehen können.

- **Ein Modell für alles:** `qwen3.5:4b`. Es war ungefähr so gut wie das größere
  [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B), aber schneller und mit
  weniger Speicher.
- **Der Speicher:** Um schnell zu sein, muss ein Modell auf die Grafikkarte
  passen. Die erste Tabelle unten zeigt, wie viel jedes braucht, von Fotos bis
  zu einem Assistenten.

### Acht Modelle ausprobiert

Am 1. Januar 2027 haben acht Modelle alle Arbeiten erledigt, die *rangée* von
ihnen verlangen kann, auf einem Laptop. **Dies ist kein umfassender
Vergleich:** Er soll nur eine Vorstellung geben. Neue Modelle erscheinen sehr
oft, er ist also wahrscheinlich schon überholt.

![Was die Modelle können: Hersteller, Größe, Speicher, Fähigkeiten, Sprachen und Lizenz](abilities.svg)

![Die Ergebnisse der Modelle: Geschwindigkeit, Energie, Fehler und Speicher, das beste jeder Zeile in Grün](results.svg)

- **Die wenigsten Fehler bei Fotos:** `qwen3.5:9b`,
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) und
  `qwen3.5:4b`. Das zweite findet die meisten Dinge, sagt aber oft etwas
  anderes, wenn man noch einmal fragt.
- **Das schnellste:**
  [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B), nur für Englisch.
  Es schreibt die anderen Sprachen schlecht und scheitert an der Adressleiste
  und an Skripten.
- **Die besten Übersetzungen:**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  dann
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Beide machen mehr Fehler bei Fotos.
- **Stark komprimiert:**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf)
  braucht wenig Speicher und ist gut bei Skripten, aber nicht bei Übersetzungen.
- **Der Assistent:**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  gab die meisten richtigen Antworten, ist aber das langsamste.
- **Der Rechner:** ein Laptop mit einem Prozessor AMD Ryzen AI 7 350, 32 GB
  Speicher und einer kleinen Grafikkarte, einer NVIDIA GeForce RTX 5050 mit
  8 GB. Die Energie ist nur die der Grafikkarte. Modelle, die für eine solche
  Karte zu groß sind, wurden nicht ausprobiert.
- **Der Energiemodus:** Er war „ausgeglichen“. Im Modus „Leistung“ kommen
  dieselben Antworten etwa doppelt so schnell, für 6 bis 22 % mehr Energie.
- **Der Speicher des Rechners:** Neben der Grafikkarte belegte Ollama davon bis
  zu 10 GB nach vielen Fragen.

[Alle Ergebnisse, die Fehler und wie gemessen wurde, auf
Englisch](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md)

### Ein Modell installieren

Dies lädt `qwen3.5:4b` herunter, das vorgeschlagen wird, bis Sie ein anderes
wählen:

```
ollama pull qwen3.5:4b
```

Drücken Sie dann unter **Einstellungen**, **KI** den Knopf neben der Adresse
von Ollama: Die Liste der Modelle wird neu gelesen. Wählen Sie dort Ihres.

Diese beiden zeigen die Modelle, die Sie haben, und entfernen eines:

```
ollama ls
ollama rm qwen3.5:4b
```

**Ist es langsam?** Geben Sie dies ein, während das Modell arbeitet:

```
ollama ps
```

„100% GPU“ heißt, dass das Modell ganz auf der Grafikkarte liegt: Schneller
geht es nicht. Sonst ist es zu groß für sie: Wählen Sie ein kleineres.

### Die Sprachen, die es schreibt

Bildunterschriften gibt es in 15 Sprachen: Englisch, Französisch, Deutsch,
Spanisch, Italienisch, Niederländisch, Katalanisch, Chinesisch, Indonesisch,
Japanisch, Portugiesisch, Russisch, Schwedisch, Thailändisch und
Vietnamesisch. Zwei Modelle wurden in 36 Sprachen ausprobiert, und
diese schreiben sie gut genug. Sie machen trotzdem Fehler: Lesen Sie, was
sie schreiben. Beiträge können in denselben Sprachen sein. Hashtags werden
nur in die ersten sechs übersetzt und sind in den anderen auf Englisch.

### Die Temperatur

Die **Temperatur** sagt, wie frei das Modell seine Wörter wählt, wenn Sie
einen anderen Text verlangen. Niedriger: sichere, schlichte Texte, die sich
jedes Mal ähneln; bei 0 immer derselbe. Höher: abwechslungsreichere und
überraschendere Texte, aber mit mehr Fehlern und mehr Dingen, die nicht
stimmen. 1 ist ein guter Anfang.

### Ollama auf einem anderen Rechner

Ist ein anderer Ihrer Rechner schneller, installieren Sie Ollama dort und geben
Sie seine Adresse unter **Einstellungen**, **KI** ein. Kleine Kopien Ihrer
Fotos werden dann an diesen Rechner gesendet. Anfangs antwortet Ollama nur dem
Rechner, auf dem es läuft: [Seine Dokumentation](https://docs.ollama.com/faq)
erklärt, wie man es für das eigene Netz öffnet.

## MCP einrichten

Ein KI-Assistent ist ein eigenes Programm, mit dem Sie sprechen. Er kann in
*rangée* schauen, um Ihnen zu antworten: „Zeig mir meine besten Fotos vom
letzten Sommer“. Er muss MCP können, die gemeinsame Sprache zwischen
Assistenten und anderen Programmen.

**MCP ist standardmäßig ausgeschaltet.** Sie müssen es zuerst einschalten,
unter **Einstellungen**, **KI**: Bis dahin sieht kein Assistent etwas.

![Wie Ihr KI-Assistent über MCP mit rangée arbeitet](mcp.svg)

**Denken Sie daran, wohin Ihre Fotos gehen.** Viele Assistenten laufen auf
den Rechnern einer Firma, nicht auf Ihrem. Was *rangée* Ihrem zeigt, wird dann
dorthin gesendet. Deshalb wählen Sie, was er sieht.

### Ihn schauen lassen

1. Schalten Sie unter **Einstellungen**, **KI** die Zeile **Einen
   KI-Assistenten Ihre Fotos ansehen lassen (MCP)** ein.
2. Wählen Sie, was er noch sehen darf. Diese vier sind anfangs
   ausgeschaltet: wer auf den Fotos ist, wo sie aufgenommen wurden, der
   darauf gelesene Text und die Fotos selbst, als kleine Kopien.
3. Drücken Sie neben den dort gezeigten Zeilen auf **Kopieren** und fügen
   Sie sie in die Einstellungen Ihres Assistenten ein, dort, wo er seine
   MCP-Server auflistet. Wo das ist, steht in seiner eigenen Dokumentation.
4. Starten Sie Ihren Assistenten neu.

Die Zeilen sehen so aus. Kopieren Sie die Ihres *rangée*: Der Pfad des
Programms kann anders sein.

```
{
  "mcpServers": {
    "rangee": {
      "command": "/usr/bin/rangee",
      "args": ["--mcp"]
    }
  }
}
```

Ihr Assistent muss ein Programm auf Ihrem Rechner sein, das MCP-Server
starten kann. Eine Webseite allein erreicht *rangée* nicht.

Der Assistent startet *rangée* dann von selbst, ohne Fenster. Nichts lauscht im
Netzwerk. Er schaut in Ihre Import-Sammlung, die verbunden sein muss.

Er sieht immer Ihre Alben, Daten, Herzen, Markierungen, Titel,
Bildunterschriften, Stichwörter, Kameras und Objektive. Haben Sie einen
Namen oder einen Ort in einen Titel geschrieben, sieht er auch das.

### Ihn Änderungen vorschlagen lassen

Auch der Schalter **Ihn Änderungen vorschlagen lassen** ist anfangs aus. Der
Assistent kann dann Herzen, Markierungen, Titel, Bildunterschriften,
Stichwörter, ein anderes Album oder eine Vormerkung für den Papierkorb
vorschlagen.

- *rangée* muss geöffnet sein. Es zeigt Ihnen jedes Mal die Liste der
  Änderungen, und Sie stimmen zu oder nicht. Vorher wird nichts geschrieben.
- Mit **rückgängig machen** nehmen Sie sie zurück, wie bei einem Skript.
- Er löscht nie ein Foto und legt nie eines in den Papierkorb: Das tun nur
  Sie.

### Was Sie fragen können

Sprechen Sie wie gewohnt. Zum Beispiel:

- „Welche Alben habe ich vom letzten Jahr?“
- „Finde meine Fotos mit fünf Herzen aus dem Juli.“
- „Welche Fotos habe ich mit meinem 23-mm-Objektiv gemacht?“
- „Wo habe ich in Italien fotografiert?“ Er muss die Orte sehen dürfen.
- „Gib jedem Foto dieses Albums einen Titel.“ Er muss Änderungen vorschlagen
  dürfen, und es gelingt ihm besser, wenn er die Fotos selbst sieht.

### Wenn es nicht geht

- **Er kennt *rangée* nicht.** Prüfen Sie die Zeilen und starten Sie den
  Assistenten neu.
- **Er sagt, dass er nicht darf.** Schalten Sie unter **Einstellungen**,
  **KI** ein, was ihm fehlt.
- **Er sagt, dass die Sammlung nicht verbunden ist.** Verbinden Sie Ihre
  Import-Sammlung.
- **Er kann keine Änderungen vorschlagen.** Öffnen Sie *rangée*: Dort stimmen
  Sie zu.

**Alle KI ausschalten** sperrt auch den Assistenten aus.

## OpenCode mit Ollama

[OpenCode](https://opencode.ai) ist ein kostenloser Assistent, der in einem
Terminal läuft und MCP kann. Mit einem Modell von
[Ollama](https://ollama.com) auf Ihrem Rechner verlässt ihn nichts über Ihre
Fotos. Ollama allein genügt nicht: Es kann kein MCP.

### OpenCode installieren

Diese Zeile lädt sein Installationsprogramm herunter und startet es:

```
curl -fsSL https://opencode.ai/v2/install | bash
```

Öffnen Sie ein neues Terminal und prüfen Sie, ob es da ist. Dies muss seine
Version zeigen:

```
opencode --version
```

Das Beispiel unten wurde mit Version 1.14 ausprobiert. Version 2, die jetzt
installiert wird, liest laut ihrer Dokumentation dieselben Dateien. Sie wurde
hier nicht ausprobiert.

- **Um es zu entfernen**, geben Sie `opencode uninstall` ein.

### OpenCode einrichten

[Installieren Sie zuerst Ollama](#ollama-installieren) und [schalten Sie
MCP](#mcp-einrichten) in *rangée* ein. Legen Sie dann einen leeren Ordner an,
zum Beispiel **photo-chat**, mit zwei Dateien darin.

Die erste Datei heißt **Modelfile**. OpenCode braucht ein Modell, das sich
viel auf einmal merkt, und Ollama gibt ihm oft zu wenig Platz:

```
FROM qwen3.5:9b
PARAMETER num_ctx 32000
```

Die zweite Datei heißt **opencode.json**. Ersetzen Sie den Pfad von *rangée*
durch den, den es unter **Einstellungen**, **KI** zeigt. Die Zeile, die mit
"permission" beginnt, hindert OpenCode daran, Programme zu starten und
Dateien zu ändern:

```
{
  "$schema": "https://opencode.ai/config.json",
  "model": "ollama/photos",
  "enabled_providers": ["ollama"],
  "provider": {
    "ollama": {
      "npm": "@ai-sdk/openai-compatible",
      "name": "Ollama",
      "options": { "baseURL": "http://localhost:11434/v1" },
      "models": {
        "photos": {
          "limit": { "context": 32000, "output": 8000 },
          "options": { "reasoningEffort": "none" }
        }
      }
    }
  },
  "agent": { "title": { "disable": true } },
  "permission": { "bash": "deny", "edit": "deny", "webfetch": "deny" },
  "mcp": {
    "rangee": {
      "type": "local",
      "command": ["/usr/bin/rangee", "--mcp"]
    }
  }
}
```

Die Zeile mit "reasoningEffort" und die, die mit "agent" beginnt,
verhindern, dass das Modell minutenlang nachdenkt, bevor es antwortet.

Öffnen Sie ein Terminal in diesem Ordner und geben Sie dies einmal ein. Es
lädt das Modell herunter, mehrere Gigabyte, und erstellt Ihres mit dem Namen
photos:

```
ollama pull qwen3.5:9b
ollama create photos -f Modelfile
```

Danach jedes Mal, mit verbundener Import-Sammlung:

```
opencode mcp list
opencode
```

Die erste Zeile muss sagen, dass rangee verbunden ist („connected“). Die
zweite öffnet OpenCode: Stellen Sie dort Ihre Frage. *rangée* selbst muss nur
für die Änderungen geöffnet sein, die Sie den Assistenten vorschlagen
lassen.

- **Es ist sehr langsam.** Das Modell ist vielleicht zu groß für Ihre
  Grafikkarte. Schreiben Sie in der ersten Datei qwen3.5:4b statt
  qwen3.5:9b, und geben Sie die Zeile mit "create" noch einmal ein. Dieses
  kleinere Modell ist schneller, macht aber mehr Fehler: Prüfen Sie seine
  Antworten.
- **Er antwortet, ohne Ihre Fotos anzusehen.** Nennen Sie *rangée* in Ihrer
  Frage: „Welche Alben habe ich in *rangée* vom letzten Jahr?“
