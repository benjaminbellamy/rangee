# Outils d’IA pour *rangée*

*rangée* peut travailler avec des programmes d’IA faits par d’autres. Ce
document explique comment les installer et les régler. Ce que *rangée* en fait
est expliqué dans [le manuel](rangee.md#choisir-ce-que-fait-lia).

![La mascotte de rangée](../../bowerbird.svg)

## Sommaire

- [Ce qu’il vous faut](#ce-quil-vous-faut)
- [Installer Ollama](#installer-ollama)
- [Choisir un modèle](#choisir-un-modèle)
- [Mettre en place MCP](#mettre-en-place-mcp)
- [OpenCode avec Ollama](#opencode-avec-ollama)

## Ce qu’il vous faut

- **Pour reconnaître les visages et lire le texte sur les photos** : rien. Cela
  fait partie de *rangée*.
- **Pour les mots-clés, les légendes, les publications, les phrases dans la
  barre d’adresse et l’aide aux scripts** : [Ollama](#installer-ollama) et [un
  modèle](#choisir-un-modèle).
- **Pour parler de vos photos avec un assistant IA** : un assistant qui connaît
  [MCP](#mettre-en-place-mcp). Ce peut être [OpenCode avec
  Ollama](#opencode-avec-ollama) : tout reste alors sur votre ordinateur.

Rien de tout cela n’est nécessaire pour importer, trier, partager et
sauvegarder vos photos. Les commandes ci-dessous sont pour Linux. Tapez-les
dans un terminal. Elles viennent de la documentation
d’[Ollama](https://docs.ollama.com/linux) et
d’[OpenCode](https://opencode.ai/docs/), au 1er janvier 2027 : si l’une ne
marche plus, regardez là-bas.

## Installer Ollama

[Ollama](https://ollama.com) fait tourner des modèles sur votre ordinateur. Il
est gratuit et ne demande aucun compte.

Le plus simple est **Premiers pas** dans *rangée*, depuis le menu en haut à
droite : son bouton télécharge l’installateur officiel et le lance, et votre
système demande votre mot de passe. Si votre ordinateur a une carte graphique
NVIDIA sans son pilote, l’installateur ajoute aussi le pilote.

La version Flatpak, et *rangée* sur un Mac, ne peuvent pas l’installer pour
vous. Dans ce cas, ou si vous préférez un terminal, suivez ce qui est
ci-dessous.

Cette ligne télécharge son programme d’installation et le lance :

```
curl -fsSL https://ollama.com/install.sh | sh
```

Vérifiez ensuite qu’il est là. Ceci doit afficher sa version :

```
ollama -v
```

S’il dit qu’il ne peut pas se connecter à Ollama, démarrez-le :

```
sudo systemctl start ollama
```

- **Pour le mettre à jour**, tapez de nouveau la première ligne.
- **Pour l’enlever**, suivez [sa
  documentation](https://docs.ollama.com/linux#uninstall).

## Choisir un modèle

Trois modèles d’Ollama peuvent être choisis : l’un regarde les photos, un autre
écrit les textes, et le dernier sert aux scripts. Au départ, c’est
[`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B) pour les deux premiers,
et les scripts utilisent celui qui écrit les textes tant que vous n’en
choisissez pas un autre. Quand l’un n’est pas installé, les paramètres montrent
la commande à taper.

**Premiers pas** montre huit modèles que nous avons mesurés, chacun avec un
bouton pour le télécharger. Appuyez sur « Utiliser ce modèle » pour que l’un
fasse les trois. Dans les paramètres, sous IA, vous pouvez en choisir d’autres.

Ce que chaque travail demande à un modèle, et les modèles parmi lesquels
choisir :

![Quel modèle d’Ollama pour quel travail](models.svg)

Le modèle qui a fait le moins d’erreurs vient en premier. À peu près à égalité,
c’est le plus rapide.

Les capacités sont celles que montre la page d’un modèle sur
[Ollama](https://ollama.com/search) : « vision », « tools ». Pour regarder les
photos, les paramètres ne proposent que des modèles qui ont la vision.

- **Un seul modèle pour tout :** `qwen3.5:4b`. Il a fait à peu près aussi bien
  que [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B), plus grand, mais
  plus vite et avec moins de mémoire.
- **La mémoire :** pour être rapide, un modèle doit tenir sur la carte
  graphique. Le premier tableau ci-dessous dit combien il en faut à chacun, des
  photos à un assistant.

### Huit modèles essayés

Le 1er janvier 2027, huit modèles ont fait tout le travail que *rangée* peut
leur demander, sur un ordinateur portable. **Ce n’est pas un comparatif
complet :** il ne sert qu’à donner une idée. De nouveaux modèles sortent très
souvent, il est donc sans doute déjà dépassé.

![Ce que les modèles savent faire : auteur, taille, mémoire, capacités, langues et licence](abilities.svg)

![Les résultats des modèles : vitesse, énergie, erreurs et mémoire, le meilleur de chaque ligne en vert](results.svg)

- **Le moins d’erreurs sur les photos :** `qwen3.5:9b`,
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) et
  `qwen3.5:4b`. Le deuxième trouve le plus de choses, mais répond souvent
  autrement quand on lui redemande.
- **Le plus rapide :**
  [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B), pour l’anglais
  seulement. Il écrit mal les autres langues, et échoue avec la barre d’adresse
  et les scripts.
- **Les meilleures traductions :**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  puis
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Les deux font plus d’erreurs sur les photos.
- **Très compressé :**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf)
  demande peu de mémoire et réussit bien les scripts, mais pas les traductions.
- **L’assistant :**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  a donné le plus de réponses justes, mais c’est le plus lent.
- **L’ordinateur :** un portable avec un processeur AMD Ryzen AI 7 350, 32 Go de
  mémoire et une petite carte graphique, une NVIDIA GeForce RTX 5050 de 8 Go.
  L’énergie est celle de la carte graphique seule. Les modèles trop gros pour une
  telle carte n’ont pas été essayés.
- **Le mode d’énergie :** il était « équilibré ». En mode « performance », les
  mêmes réponses viennent environ deux fois plus vite, pour 6 à 22 % d’énergie
  en plus.
- **La mémoire de l’ordinateur :** en plus de la carte graphique, Ollama en a
  pris jusqu’à 10 Go après beaucoup de questions.

[Tous les résultats, les erreurs et comment cela a été mesuré, en
anglais](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md)

### Installer un modèle

Ceci télécharge `qwen3.5:4b`, proposé tant que vous n’en choisissez pas un
autre :

```
ollama pull qwen3.5:4b
```

Puis, dans **Paramètres**, **IA**, appuyez sur le bouton à côté de l’adresse
d’Ollama : la liste des modèles est relue. Choisissez-y le vôtre.

Ces deux lignes montrent les modèles que vous avez, et en enlèvent un :

```
ollama ls
ollama rm qwen3.5:4b
```

**C’est lent ?** Tapez ceci pendant que le modèle travaille :

```
ollama ps
```

« 100% GPU » veut dire que le modèle est tout entier sur la carte graphique :
il ne peut pas aller plus vite. Sinon, il est trop grand pour elle :
choisissez-en un plus petit.

### Les langues qu’il écrit

Les légendes peuvent être en 15 langues : anglais, français, allemand,
espagnol, italien, néerlandais, catalan, chinois, indonésien, japonais,
portugais, russe, suédois, thaï et vietnamien. Deux modèles ont été essayés
dans 36 langues, et voici celles qu’ils écrivent assez bien. Ils font encore
des fautes : relisez ce qu’ils écrivent. Les publications peuvent être dans
les mêmes langues. Les hashtags ne sont traduits que dans les six premières,
et sont en anglais dans les autres.

### La température

La **température** dit avec quelle liberté le modèle choisit ses mots quand
vous demandez un autre texte. Plus basse : des textes sages et simples, qui
se ressemblent à chaque fois ; à 0, toujours le même. Plus haute : des
textes plus variés et plus surprenants, mais avec plus de fautes et plus de
choses fausses. 1 est un bon début.

### Ollama sur un autre ordinateur

Si un autre de vos ordinateurs est plus rapide, installez-y Ollama, et tapez
son adresse dans **Paramètres**, **IA**. De petites copies de vos photos sont
alors envoyées à cet ordinateur. Au départ, Ollama ne répond qu’à l’ordinateur
où il tourne : [sa documentation](https://docs.ollama.com/faq) explique comment
l’ouvrir à votre réseau.

## Mettre en place MCP

Un assistant IA est un programme à vous, avec lequel vous discutez. Il peut
regarder dans *rangée* pour vous répondre : « montre-moi mes meilleures photos
de l’été dernier ». Il doit connaître MCP, le langage commun entre les
assistants et les autres programmes.

**MCP est désactivé par défaut.** Vous devez d’abord l’activer, dans
**Paramètres**, **IA** : d’ici là, aucun assistant ne voit rien.

![Comment votre assistant IA travaille avec rangée, par MCP](mcp.svg)

**Pensez à l’endroit où vont vos photos.** Beaucoup d’assistants tournent
sur les ordinateurs d’une entreprise, pas sur le vôtre. Ce que *rangée* montre
au vôtre y est alors envoyé. C’est pourquoi vous choisissez ce qu’il voit.

### Le laisser regarder

1. Dans **Paramètres**, **IA**, activez **Laisser un assistant IA regarder
   vos photos (MCP)**.
2. Choisissez ce qu’il peut voir de plus. Ces quatre choses sont désactivées
   au départ : qui est sur les photos, où elles ont été prises, le texte lu
   dessus, et les photos elles-mêmes, en petites copies.
3. Appuyez sur **Copier** à côté des lignes affichées là, et collez-les dans
   les réglages de votre assistant, là où il liste ses serveurs MCP. Sa
   propre documentation dit où c’est.
4. Redémarrez votre assistant.

Les lignes ressemblent à ceci. Copiez celles de votre *rangée* : le chemin du
programme peut être différent.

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

Votre assistant doit être un programme sur votre ordinateur, capable de
lancer des serveurs MCP. Une page web seule ne peut pas atteindre *rangée*.

L’assistant lance ensuite *rangée* tout seul, sans fenêtre. Rien n’écoute sur
le réseau. Il regarde votre photothèque d’importation, qui doit être connectée.

Il voit toujours vos albums, dates, cœurs, étiquettes, titres, légendes,
mots-clés, appareils et objectifs. Si vous avez écrit un nom ou un lieu dans
un titre, il le voit aussi.

### Le laisser proposer des changements

L’interrupteur **Le laisser proposer des changements** est lui aussi
désactivé au départ. L’assistant peut alors proposer des cœurs, des
étiquettes, des titres, des légendes, des mots-clés, un autre album, ou une
marque pour la corbeille.

- *rangée* doit être ouvert. Il vous montre la liste des changements à chaque
  fois, et vous acceptez ou non. Rien n’est écrit avant.
- **Annuler** les retire, comme pour un script.
- Il ne supprime jamais de photo, et n’en met jamais à la corbeille : vous
  seul le faites.

### Que lui demander

Parlez comme d’habitude. Par exemple :

- « Quels albums ai-je de l’année dernière ? »
- « Trouve mes photos à cinq cœurs prises en juillet. »
- « Quelles photos ai-je prises avec mon objectif 23 mm ? »
- « Où ai-je pris des photos en Italie ? » Il doit pouvoir voir les lieux.
- « Donne un titre à chaque photo de cet album. » Il doit pouvoir proposer
  des changements, et le fait mieux s’il voit les photos elles-mêmes.

### Si cela ne marche pas

- **Il ne connaît pas *rangée*.** Vérifiez les lignes, et redémarrez
  l’assistant.
- **Il dit qu’il n’a pas le droit.** Activez ce qui lui manque dans
  **Paramètres**, **IA**.
- **Il dit que la photothèque n’est pas connectée.** Connectez votre
  photothèque d’importation.
- **Il ne peut pas proposer de changements.** Ouvrez *rangée* : c’est là que
  vous acceptez.

**Désactiver toute IA** ferme aussi la porte à l’assistant.

## OpenCode avec Ollama

[OpenCode](https://opencode.ai) est un assistant gratuit qui tourne dans un
terminal et connaît MCP. Avec un modèle d’[Ollama](https://ollama.com) sur
votre ordinateur, rien de ce qui concerne vos photos n’en sort. Ollama seul
ne suffit pas : il ne connaît pas MCP.

### Installer OpenCode

Cette ligne télécharge son programme d’installation et le lance :

```
curl -fsSL https://opencode.ai/v2/install | bash
```

Ouvrez un nouveau terminal, et vérifiez qu’il est là. Ceci doit afficher sa
version :

```
opencode --version
```

L’exemple ci-dessous a été essayé avec la version 1.14. La version 2, qui
s’installe maintenant, lit les mêmes fichiers d’après sa documentation. Elle
n’a pas été essayée ici.

- **Pour l’enlever**, tapez `opencode uninstall`.

### Mettre en place OpenCode

[Installez d’abord Ollama](#installer-ollama) et [activez
MCP](#mettre-en-place-mcp) dans *rangée*. Créez ensuite un dossier vide, par
exemple **photo-chat**, avec deux fichiers dedans.

Le premier fichier s’appelle **Modelfile**. OpenCode a besoin d’un modèle
qui retient beaucoup à la fois, et Ollama lui donne souvent trop peu de
place :

```
FROM qwen3.5:9b
PARAMETER num_ctx 32000
```

Le second fichier s’appelle **opencode.json**. Remplacez le chemin de *rangée*
par celui qu’il montre dans **Paramètres**, **IA**. La ligne qui commence
par "permission" empêche OpenCode de lancer des programmes et de modifier
des fichiers :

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

La ligne avec "reasoningEffort" et celle qui commence par "agent" évitent
que le modèle réfléchisse plusieurs minutes avant de répondre.

Ouvrez un terminal dans ce dossier, et tapez ceci une seule fois. Cela
télécharge le modèle, plusieurs gigaoctets, et crée le vôtre, nommé photos :

```
ollama pull qwen3.5:9b
ollama create photos -f Modelfile
```

Puis, à chaque fois, avec votre photothèque d’importation connectée :

```
opencode mcp list
opencode
```

La première ligne doit dire que rangee est connecté (« connected »). La
seconde ouvre OpenCode : posez-y votre question. *rangée* lui-même n’a besoin
d’être ouvert que pour les changements que vous laissez l’assistant
proposer.

- **C’est très lent.** Le modèle est peut-être trop gros pour votre carte
  graphique. Dans le premier fichier, écrivez qwen3.5:4b au lieu de
  qwen3.5:9b, puis tapez à nouveau la ligne avec "create". Ce modèle plus
  petit est plus rapide, mais il se trompe plus souvent : vérifiez ses
  réponses.
- **Il répond sans regarder vos photos.** Nommez *rangée* dans votre question
  : « Avec *rangée*, quels albums ai-je de l’année dernière ? »
