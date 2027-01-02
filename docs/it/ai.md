# Strumenti di IA per *rangée*

*rangée* può lavorare con programmi di IA fatti da altri. Questo documento
spiega come installarli e configurarli. Che cosa ne fa *rangée* è spiegato nel
[manuale](rangee.md#scegliere-che-cosa-fa-lia).

![La mascotte di rangée](../../bowerbird.svg)

## Indice

- [Che cosa serve](#che-cosa-serve)
- [Installare Ollama](#installare-ollama)
- [Scegliere un modello](#scegliere-un-modello)
- [Configurare MCP](#configurare-mcp)
- [OpenCode con Ollama](#opencode-con-ollama)

## Che cosa serve

- **Per riconoscere i volti e leggere il testo sulle foto**: nulla. Fa parte di
  *rangée*.
- **Per le parole chiave, le didascalie, i post, le frasi nella barra
  dell'indirizzo e l'aiuto con gli script**: [Ollama](#installare-ollama) e [un
  modello](#scegliere-un-modello).
- **Per parlare delle proprie foto con un assistente IA**: un assistente che
  conosce [MCP](#configurare-mcp). Può essere [OpenCode con
  Ollama](#opencode-con-ollama): così tutto resta sul proprio computer.

Nulla di tutto questo è necessario per importare, ordinare, condividere e
salvare le foto. I comandi qui sotto sono per Linux. Vanno scritti in un
terminale. Vengono dalla documentazione di
[Ollama](https://docs.ollama.com/linux) e di
[OpenCode](https://opencode.ai/docs/), al 1° gennaio 2027: se uno non funziona
più, guardare lì.

## Installare Ollama

[Ollama](https://ollama.com) esegue modelli sul proprio computer. È gratuito e
non richiede un account.

Il modo più semplice è **Primi passi** in *rangée*, dal menu in alto a destra:
il pulsante scarica il programma di installazione ufficiale e lo avvia, e il
sistema chiede la password. Se il computer ha una scheda grafica NVIDIA senza
driver, viene installato anche il driver.

La versione Flatpak, e *rangée* su un Mac, non possono installarlo. In quei
casi, o se si preferisce un terminale, seguire quanto scritto qui sotto.

Questa riga scarica il suo programma di installazione e lo avvia:

```
curl -fsSL https://ollama.com/install.sh | sh
```

Poi controllare che ci sia. Questo deve mostrare la sua versione:

```
ollama -v
```

Se dice che non riesce a connettersi a Ollama, avviarlo:

```
sudo systemctl start ollama
```

- **Per aggiornarlo**, scrivere di nuovo la prima riga.
- **Per rimuoverlo**, seguire [la sua
  documentazione](https://docs.ollama.com/linux#uninstall).

## Scegliere un modello

Si possono scegliere tre modelli di Ollama: uno guarda le foto, uno scrive i
testi e uno serve per gli script. All'inizio i primi due sono
[`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B), e gli script usano
quello che scrive i testi finché non se ne sceglie un altro. Quando uno non è
installato, le impostazioni mostrano il comando da scrivere.

**Primi passi** mostra otto modelli che abbiamo misurato, ciascuno con un
pulsante per scaricarlo. Premere “Usa questo modello” perché uno faccia tutti e
tre i lavori. Nelle impostazioni, sotto IA, se ne possono scegliere altri.

Che cosa ogni lavoro chiede a un modello, e i modelli tra cui scegliere:

![Quale modello di Ollama per quale lavoro](models.svg)

Il modello che ha fatto meno errori viene per primo. Più o meno a parità, viene
prima il più veloce.

Le capacità sono quelle mostrate dalla pagina di un modello su
[Ollama](https://ollama.com/search): «vision», «tools». Per guardare le foto,
le impostazioni propongono solo modelli che hanno la visione.

- **Un solo modello per tutto:** `qwen3.5:4b`. Ha fatto più o meno bene quanto
  [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B), che è più grande, ma
  più in fretta e con meno memoria.
- **La memoria:** per essere veloce, un modello deve stare sulla scheda grafica.
  La prima tabella qui sotto dice quanta ne serve a ognuno, dalle foto a un
  assistente.

### Otto modelli provati

Il 1º gennaio 2027 otto modelli hanno fatto tutto il lavoro che *rangée* può
chiedere loro, su un portatile. **Non è un confronto completo:** serve solo a
dare un'idea. Escono nuovi modelli molto spesso, quindi è probabilmente già
superato.

![Che cosa sanno fare i modelli: autore, dimensione, memoria, capacità, lingue e licenza](abilities.svg)

![I risultati dei modelli: velocità, energia, errori e memoria, il migliore di ogni riga in verde](results.svg)

- **Meno errori con le foto:** `qwen3.5:9b`,
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) e
  `qwen3.5:4b`. Il secondo trova più cose, ma spesso risponde in modo diverso se
  glielo si chiede di nuovo.
- **Il più veloce:** [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B),
  solo per l'inglese. Scrive male le altre lingue, e fallisce con la barra degli
  indirizzi e gli script.
- **Le traduzioni migliori:**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  poi
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Entrambi fanno più errori con le foto.
- **Molto compresso:**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf) ha
  bisogno di poca memoria e riesce bene con gli script, ma non con le
  traduzioni.
- **L'assistente:**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  ha dato più risposte giuste, ma è il più lento.
- **Il computer:** un portatile con un processore AMD Ryzen AI 7 350, 32 GB di
  memoria e una scheda grafica piccola, una NVIDIA GeForce RTX 5050 da 8 GB.
  L'energia è solo quella della scheda grafica. I modelli troppo grandi per una
  scheda così non sono stati provati.
- **La modalità energetica:** era «bilanciata». In modalità «prestazioni» le
  stesse risposte arrivano circa due volte più in fretta, con il 6-22 % di
  energia in più.
- **La memoria del computer:** oltre alla scheda grafica, Ollama ne ha occupati
  fino a 10 GB dopo molte domande.

[Tutti i risultati, gli errori e come è stato misurato, in
inglese](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md)

### Installare un modello

Questo scarica `qwen3.5:4b`, proposto finché non se ne sceglie un altro:

```
ollama pull qwen3.5:4b
```

Poi, in **Impostazioni**, **IA**, premere il pulsante accanto all'indirizzo di
Ollama: l'elenco dei modelli viene riletto. Scegliere lì il proprio.

Queste due mostrano i modelli presenti, e ne rimuovono uno:

```
ollama ls
ollama rm qwen3.5:4b
```

**È lento?** Scrivere questo mentre il modello lavora:

```
ollama ps
```

«100% GPU» significa che il modello è tutto sulla scheda grafica: non può
andare più veloce. Altrimenti è troppo grande per lei: sceglierne uno più
piccolo.

### Le lingue che scrive

Le didascalie possono essere in 15 lingue: inglese, francese, tedesco,
spagnolo, italiano, olandese, catalano, cinese, indonesiano, giapponese,
portoghese, russo, svedese, thailandese e vietnamita. Due modelli sono stati
provati in 36 lingue, e queste sono quelle che scrivono abbastanza bene.
Fanno comunque errori: rileggere ciò che scrivono. I post possono essere
nelle stesse lingue. Gli hashtag sono tradotti solo nelle prime sei, e sono
in inglese nelle altre.

### La temperatura

La **temperatura** dice con quanta libertà il modello sceglie le parole
quando si chiede un altro testo. Più bassa: testi prudenti e semplici, che
si somigliano ogni volta; a 0, sempre lo stesso. Più alta: testi più vari e
sorprendenti, ma con più errori e più cose non vere. 1 è un buon inizio.

### Ollama su un altro computer

Se un altro dei propri computer è più veloce, installarvi Ollama e scriverne
l'indirizzo in **Impostazioni**, **IA**. Piccole copie delle foto vengono
allora inviate a quel computer. All'inizio Ollama risponde solo al computer su
cui funziona: [la sua documentazione](https://docs.ollama.com/faq) spiega come
aprirlo alla propria rete.

## Configurare MCP

Un assistente IA è un programma proprio, con cui si parla. Può guardare in
*rangée* per rispondere: «mostrami le mie foto migliori dell'estate scorsa».
Deve conoscere MCP, il linguaggio comune tra gli assistenti e gli altri
programmi.

**MCP è disattivato per impostazione predefinita.** Bisogna prima attivarlo,
in **Impostazioni**, **IA**: fino ad allora nessun assistente vede nulla.

![Come il proprio assistente IA lavora con rangée, tramite MCP](mcp.svg)

**Pensare a dove vanno le foto.** Molti assistenti funzionano sui computer
di un'azienda, non sul proprio. Ciò che *rangée* mostra loro viene allora
inviato lì. Per questo si sceglie che cosa vedono.

### Consentirgli di guardare

1. In **Impostazioni**, **IA**, attivare **Consenti a un assistente IA di
   guardare le tue foto (MCP)**.
2. Scegliere che cos'altro può vedere. Queste quattro cose sono disattivate
   all'inizio: chi c'è nelle foto, dove sono state scattate, il testo letto
   e le foto stesse, in piccole copie.
3. Premere **Copia** accanto alle righe mostrate lì e incollarle nelle
   impostazioni dell'assistente, dove elenca i suoi server MCP. La sua
   documentazione dice dove si trova.
4. Riavviare l'assistente.

Le righe sono come queste. Copiare quelle del proprio *rangée*: il percorso
del programma può essere diverso.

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

L'assistente deve essere un programma sul proprio computer, capace di
avviare server MCP. Una pagina web da sola non può raggiungere *rangée*.

L'assistente avvia poi *rangée* da solo, senza finestra. Nulla è in ascolto
sulla rete. Guarda la raccolta di importazione, che deve essere connessa.

Vede sempre album, date, cuori, etichette, titoli, didascalie, parole
chiave, fotocamere e obiettivi. Se in un titolo c'è un nome o un luogo, vede
anche quello.

### Consentirgli di proporre modifiche

Anche l'interruttore **Consentigli di proporre modifiche** è disattivato
all'inizio. L'assistente può allora proporre cuori, etichette, titoli,
didascalie, parole chiave, un altro album o un contrassegno per il cestino.

- *rangée* deve essere aperto. Mostra ogni volta l'elenco delle modifiche, da
  accettare o no. Prima non viene scritto nulla.
- **Annulla** le toglie, come per uno script.
- Non elimina mai una foto e non ne sposta mai una nel cestino: lo fa solo
  l'utente.

### Che cosa chiedergli

Si parla come al solito. Per esempio:

- «Quali album ho dell'anno scorso?»
- «Trova le mie foto con cinque cuori scattate a luglio».
- «Quali foto ho scattato con il mio obiettivo da 23 mm?»
- «Dove ho scattato foto in Italia?» Deve poter vedere i luoghi.
- «Dai un titolo a ogni foto di questo album». Deve poter proporre
  modifiche, e lo fa meglio se vede le foto stesse.

### Se non funziona

- **Non conosce *rangée*.** Controllare le righe e riavviare l'assistente.
- **Dice di non avere il permesso.** Attivare ciò che gli manca in
  **Impostazioni**, **IA**.
- **Dice che la raccolta non è connessa.** Collegare la raccolta di
  importazione.
- **Non può proporre modifiche.** Aprire *rangée*: è lì che si accetta.

**Disattiva tutta l'IA** chiude la porta anche all'assistente.

## OpenCode con Ollama

[OpenCode](https://opencode.ai) è un assistente gratuito che funziona in un
terminale e conosce MCP. Con un modello di [Ollama](https://ollama.com) sul
proprio computer, nulla che riguardi le foto ne esce. Ollama da solo non
basta: non conosce MCP.

### Installare OpenCode

Questa riga scarica il suo programma di installazione e lo avvia:

```
curl -fsSL https://opencode.ai/v2/install | bash
```

Aprire un nuovo terminale e controllare che ci sia. Questo deve mostrare la sua
versione:

```
opencode --version
```

L'esempio qui sotto è stato provato con la versione 1.14. La versione 2, quella
che si installa ora, legge gli stessi file secondo la sua documentazione. Qui
non è stata provata.

- **Per rimuoverlo**, scrivere `opencode uninstall`.

### Configurare OpenCode

Prima [installare Ollama](#installare-ollama) e [attivare
MCP](#configurare-mcp) in *rangée*. Poi creare una cartella vuota, per esempio
**photo-chat**, con due file dentro.

Il primo file si chiama **Modelfile**. OpenCode ha bisogno di un modello che
ricordi molto in una volta, e Ollama spesso gli dà troppo poco spazio:

```
FROM qwen3.5:9b
PARAMETER num_ctx 32000
```

Il secondo file si chiama **opencode.json**. Sostituire il percorso di
*rangée* con quello che mostra in **Impostazioni**, **IA**. La riga che inizia
con "permission" impedisce a OpenCode di avviare programmi e di modificare
file:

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

La riga con "reasoningEffort" e quella che inizia con "agent" evitano che il
modello pensi per minuti prima di rispondere.

Aprire un terminale in quella cartella e scrivere questo una sola volta.
Scarica il modello, diversi gigabyte, e crea il proprio, chiamato photos:

```
ollama pull qwen3.5:9b
ollama create photos -f Modelfile
```

Poi, ogni volta, con la raccolta di importazione connessa:

```
opencode mcp list
opencode
```

La prima riga deve dire che rangee è connesso («connected»). La seconda apre
OpenCode: fare lì la domanda. *rangée* stesso deve essere aperto solo per le
modifiche che si lasciano proporre all'assistente.

- **È molto lento.** Forse il modello è troppo grande per la scheda grafica.
  Nel primo file, scrivere qwen3.5:4b al posto di qwen3.5:9b, poi scrivere
  di nuovo la riga con "create". Questo modello più piccolo è più veloce, ma
  sbaglia di più: controllare le sue risposte.
- **Risponde senza guardare le foto.** Nominare *rangée* nella domanda: «Con
  *rangée*, quali album ho dell'anno scorso?»
