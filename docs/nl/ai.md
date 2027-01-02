# AI-hulpmiddelen voor *rangée*

*rangée* kan samenwerken met AI-programma’s van anderen. Dit document vertelt
hoe u ze installeert en instelt. Wat *rangée* ermee doet, staat in [de
handleiding](rangee.md#kiezen-wat-ai-doet).

![De mascotte van rangée](../../bowerbird.svg)

## Inhoud

- [Wat u nodig hebt](#wat-u-nodig-hebt)
- [Ollama installeren](#ollama-installeren)
- [Een model kiezen](#een-model-kiezen)
- [MCP instellen](#mcp-instellen)
- [OpenCode met Ollama](#opencode-met-ollama)

## Wat u nodig hebt

- **Om gezichten te herkennen en de tekst op foto’s te lezen**: niets. Dat zit
  in *rangée*.
- **Voor trefwoorden, bijschriften, berichten, zinnen in de adresbalk en hulp
  bij scripts**: [Ollama](#ollama-installeren) en [een
  model](#een-model-kiezen).
- **Om met een AI-assistent over uw foto’s te praten**: een assistent die
  [MCP](#mcp-instellen) kent. Dat kan [OpenCode met
  Ollama](#opencode-met-ollama) zijn: dan blijft alles op uw computer.

Niets hiervan is nodig om uw foto’s te importeren, te ordenen, te delen en er
een back-up van te maken. De opdrachten hieronder zijn voor Linux. Typ ze in
een terminal. Ze komen uit de documentatie van
[Ollama](https://docs.ollama.com/linux) en van
[OpenCode](https://opencode.ai/docs/), op 1 januari 2027: werkt er een niet
meer, kijk dan daar.

## Ollama installeren

[Ollama](https://ollama.com) voert modellen uit op uw computer. Het is gratis en
vraagt geen account.

Het makkelijkst gaat het met **Eerste stappen** in *rangée*, in het menu
rechtsboven: de knop downloadt het officiële installatieprogramma en start het,
en uw systeem vraagt om uw wachtwoord. Heeft uw computer een grafische kaart van
NVIDIA zonder stuurprogramma, dan wordt dat ook geïnstalleerd.

De Flatpak-versie, en *rangée* op een Mac, kunnen het niet voor u installeren.
Volg daar, of als u liever een terminal gebruikt, wat hieronder staat.

Deze regel downloadt het installatieprogramma en start het:

```
curl -fsSL https://ollama.com/install.sh | sh
```

Controleer dan of het er is. Dit moet de versie tonen:

```
ollama -v
```

Zegt het dat het geen verbinding met Ollama kan maken, start het dan:

```
sudo systemctl start ollama
```

- **Om het bij te werken**, typt u de eerste regel opnieuw.
- **Om het te verwijderen**, volgt u [de documentatie
  ervan](https://docs.ollama.com/linux#uninstall).

## Een model kiezen

Er kunnen drie modellen van Ollama worden gekozen: een dat foto’s bekijkt, een
dat teksten schrijft en een voor scripts. De eerste twee zijn in het begin
[`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B), en scripts gebruiken het
model dat teksten schrijft tot u een ander kiest. Is er een niet geïnstalleerd,
dan tonen de instellingen de opdracht daarvoor.

**Eerste stappen** toont acht modellen die wij hebben gemeten, elk met een knop
om het te downloaden. Druk op “Dit model gebruiken” om er één alle drie het werk
te laten doen. In de instellingen, onder AI, kunt u andere kiezen.

Wat elk werk van een model vraagt, en de modellen waaruit u kunt kiezen:

![Welk model van Ollama voor welk werk](models.svg)

Het model met de minste fouten staat bovenaan. Zijn er twee ongeveer gelijk, dan
is dat het snelste.

De vermogens zijn die welke de pagina van een model bij
[Ollama](https://ollama.com/search) toont: “vision”, “tools”. Voor het bekijken
van foto’s bieden de instellingen alleen modellen aan die kunnen zien.

- **Eén model voor alles:** `qwen3.5:4b`. Het deed het ongeveer even goed als
  het grotere [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B), maar
  sneller en met minder geheugen.
- **Het geheugen:** om snel te zijn moet een model op de grafische kaart passen.
  De eerste tabel hieronder zegt hoeveel elk nodig heeft, van foto’s tot een
  assistent.

### Acht modellen geprobeerd

Op 1 januari 2027 deden acht modellen al het werk dat *rangée* van ze kan vragen,
op een laptop. **Dit is geen volledige vergelijking:** ze geeft alleen een idee.
Er verschijnen heel vaak nieuwe modellen, dus ze is waarschijnlijk al
verouderd.

![Wat de modellen kunnen: maker, grootte, geheugen, vermogens, talen en licentie](abilities.svg)

![De resultaten van de modellen: snelheid, energie, fouten en geheugen, het beste van elke rij in groen](results.svg)

- **De minste fouten bij foto’s:** `qwen3.5:9b`,
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) en
  `qwen3.5:4b`. Het tweede vindt de meeste dingen, maar zegt vaak iets anders
  als u het opnieuw vraagt.
- **Het snelste:** [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B),
  alleen voor Engels. Het schrijft de andere talen slecht, en faalt bij de
  adresbalk en bij scripts.
- **De beste vertalingen:**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  dan
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Beide maken meer fouten bij foto’s.
- **Sterk gecomprimeerd:**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf)
  heeft weinig geheugen nodig en is goed in scripts, maar niet in vertalingen.
- **De assistent:**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  gaf de meeste goede antwoorden, maar is het langzaamste.
- **De computer:** een laptop met een processor AMD Ryzen AI 7 350, 32 GB geheugen
  en een kleine grafische kaart, een NVIDIA GeForce RTX 5050 met 8 GB. De
  energie is alleen die van de grafische kaart. Modellen die te groot zijn voor
  zo’n kaart zijn niet geprobeerd.
- **De energiestand:** die was “gebalanceerd”. In de stand “prestaties” komen
  dezelfde antwoorden ongeveer twee keer zo snel, voor 6 tot 22 % meer energie.
- **Het geheugen van de computer:** naast de grafische kaart nam Ollama er tot
  10 GB van in na veel vragen.

[Alle resultaten, de fouten en hoe dit is gemeten, in het
Engels](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md)

### Een model installeren

Dit downloadt `qwen3.5:4b`, dat wordt voorgesteld tot u een ander kiest:

```
ollama pull qwen3.5:4b
```

Druk daarna in **Instellingen**, **AI** op de knop naast het adres van Ollama:
de lijst met modellen wordt opnieuw gelezen. Kies daar het uwe.

Deze twee tonen de modellen die u hebt, en verwijderen er een:

```
ollama ls
ollama rm qwen3.5:4b
```

**Gaat het traag?** Typ dit terwijl het model werkt:

```
ollama ps
```

“100% GPU” betekent dat het model helemaal op de grafische kaart staat: sneller
kan het niet. Anders is het er te groot voor: kies een kleiner model.

### De talen die het schrijft

Bijschriften kunnen in 15 talen zijn: Engels, Frans, Duits, Spaans,
Italiaans, Nederlands, Catalaans, Chinees, Indonesisch, Japans, Portugees,
Russisch, Zweeds, Thais en Vietnamees. Er zijn twee modellen in 36 talen
geprobeerd, en deze schrijven ze goed genoeg. Ze maken nog steeds fouten:
lees wat ze schrijven. Berichten kunnen in dezelfde talen zijn. Hashtags
worden alleen in de eerste zes vertaald, en zijn in de andere in het Engels.

### De temperatuur

De **temperatuur** zegt hoe vrij het model zijn woorden kiest als u een
andere tekst vraagt. Lager: veilige, eenvoudige teksten, die telkens op
elkaar lijken; bij 0 altijd dezelfde. Hoger: meer gevarieerde en verrassende
teksten, maar met meer fouten en meer dingen die niet kloppen. 1 is een goed
begin.

### Ollama op een andere computer

Is een andere computer van u sneller, installeer Ollama dan daar en typ het
adres ervan in **Instellingen**, **AI**. Kleine kopieën van uw foto’s worden
dan naar die computer gestuurd. In het begin antwoordt Ollama alleen aan de
computer waarop het draait: [de documentatie
ervan](https://docs.ollama.com/faq) vertelt hoe u het voor uw netwerk openzet.

## MCP instellen

Een AI-assistent is een eigen programma waarmee u praat. Hij kan in *rangée*
kijken om u te antwoorden: “toon me mijn beste foto’s van afgelopen zomer”.
Hij moet MCP kennen, de gemeenschappelijke taal tussen assistenten en andere
programma’s.

**MCP staat standaard uit.** U moet het eerst aanzetten, in
**Instellingen**, **AI**: tot dan ziet geen enkele assistent iets.

![Hoe uw AI-assistent met rangée werkt, via MCP](mcp.svg)

**Bedenk waar uw foto’s heen gaan.** Veel assistenten draaien op de
computers van een bedrijf, niet op die van u. Wat *rangée* aan de uwe toont,
wordt dan daarheen gestuurd. Daarom kiest u wat hij ziet.

### Hem laten kijken

1. Zet in **Instellingen**, **AI** de regel **Een AI-assistent naar uw
   foto’s laten kijken (MCP)** aan.
2. Kies wat hij nog meer mag zien. Deze vier staan eerst uit: wie er op de
   foto’s staan, waar ze zijn gemaakt, de tekst die erop is gelezen, en de
   foto’s zelf, als kleine kopieën.
3. Druk op **Kopiëren** naast de regels die daar staan, en plak ze in de
   instellingen van uw assistent, waar hij zijn MCP-servers opsomt. Zijn
   eigen documentatie zegt waar dat is.
4. Start uw assistent opnieuw.

De regels zien er zo uit. Kopieer die van uw *rangée*: het pad van het
programma kan anders zijn.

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

Uw assistent moet een programma op uw computer zijn dat MCP-servers kan
starten. Een webpagina alleen kan *rangée* niet bereiken.

De assistent start *rangée* daarna vanzelf, zonder venster. Niets luistert op
het netwerk. Hij kijkt naar uw importverzameling, die verbonden moet zijn.

Hij ziet altijd uw albums, datums, hartjes, labels, titels, bijschriften,
trefwoorden, camera’s en lenzen. Hebt u een naam of een plaats in een titel
geschreven, dan ziet hij die ook.

### Hem wijzigingen laten voorstellen

Ook de schakelaar **Wijzigingen laten voorstellen** staat eerst uit. De
assistent kan dan hartjes, labels, titels, bijschriften, trefwoorden, een
ander album of een markering voor de prullenbak voorstellen.

- *rangée* moet open zijn. Het toont u telkens de lijst van de wijzigingen, en
  u gaat akkoord of niet. Daarvoor wordt er niets geschreven.
- Met **ongedaan maken** draait u ze terug, zoals bij een script.
- Hij verwijdert nooit een foto en verplaatst er nooit een naar de
  prullenbak: dat doet alleen u.

### Wat u kunt vragen

Praat zoals u gewend bent. Bijvoorbeeld:

- “Welke albums heb ik van vorig jaar?”
- “Zoek mijn foto’s met vijf hartjes uit juli.”
- “Welke foto’s heb ik met mijn lens van 23 mm gemaakt?”
- “Waar heb ik in Italië foto’s gemaakt?” Hij moet de plaatsen mogen zien.
- “Geef elke foto van dit album een titel.” Hij moet wijzigingen mogen
  voorstellen, en doet het beter als hij de foto’s zelf ziet.

### Als het niet werkt

- **Hij kent *rangée* niet.** Kijk de regels na en start de assistent opnieuw.
- **Hij zegt dat hij het niet mag.** Zet aan wat hij mist in
  **Instellingen**, **AI**.
- **Hij zegt dat de verzameling niet verbonden is.** Verbind uw
  importverzameling.
- **Hij kan geen wijzigingen voorstellen.** Open *rangée*: daar gaat u
  akkoord.

**Alle AI uitschakelen** sluit ook de assistent buiten.

## OpenCode met Ollama

[OpenCode](https://opencode.ai) is een gratis assistent die in een terminal
draait en MCP kent. Met een model van [Ollama](https://ollama.com) op uw
computer gaat er niets over uw foto’s naar buiten. Ollama alleen is niet
genoeg: het kent MCP niet.

### OpenCode installeren

Deze regel downloadt het installatieprogramma en start het:

```
curl -fsSL https://opencode.ai/v2/install | bash
```

Open een nieuwe terminal en controleer of het er is. Dit moet de versie tonen:

```
opencode --version
```

Het voorbeeld hieronder is geprobeerd met versie 1.14. Versie 2, die nu wordt
geïnstalleerd, leest volgens de documentatie dezelfde bestanden. Die is hier
niet geprobeerd.

- **Om het te verwijderen**, typt u `opencode uninstall`.

### OpenCode instellen

[Installeer eerst Ollama](#ollama-installeren) en [zet MCP aan](#mcp-instellen)
in *rangée*. Maak dan een lege map, bijvoorbeeld **photo-chat**, met twee
bestanden erin.

Het eerste bestand heet **Modelfile**. OpenCode heeft een model nodig dat
veel tegelijk onthoudt, en Ollama geeft het vaak te weinig ruimte:

```
FROM qwen3.5:9b
PARAMETER num_ctx 32000
```

Het tweede bestand heet **opencode.json**. Vervang het pad van *rangée* door
het pad dat het toont in **Instellingen**, **AI**. De regel die met
"permission" begint, belet OpenCode om programma’s te starten en bestanden
te wijzigen:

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

De regel met "reasoningEffort" en die met "agent" beletten dat het model
minutenlang nadenkt voordat het antwoordt.

Open een terminal in die map en typ dit één keer. Het downloadt het model,
enkele gigabytes, en maakt het uwe, met de naam photos:

```
ollama pull qwen3.5:9b
ollama create photos -f Modelfile
```

Daarna, elke keer, met uw importverzameling verbonden:

```
opencode mcp list
opencode
```

De eerste regel moet zeggen dat rangee verbonden is (“connected”). De tweede
opent OpenCode: stel daar uw vraag. *rangée* zelf hoeft alleen open te zijn
voor de wijzigingen die u de assistent laat voorstellen.

- **Het is erg traag.** Misschien is het model te groot voor uw grafische
  kaart. Schrijf in het eerste bestand qwen3.5:4b in plaats van qwen3.5:9b,
  en typ de regel met "create" opnieuw. Dit kleinere model is sneller, maar
  maakt meer fouten: controleer zijn antwoorden.
- **Hij antwoordt zonder naar uw foto’s te kijken.** Noem *rangée* in uw
  vraag: “Welke albums heb ik in *rangée* van vorig jaar?”
