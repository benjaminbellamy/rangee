# AI tools for *rangée*

*rangée* can work with AI programs made by others. This document tells how to
install them and set them up. What *rangée* does with them is told in [the
manual](rangee.md#choosing-what-ai-does).

![The mascot of rangée](../../bowerbird.svg)

## Contents

- [What you need](#what-you-need)
- [Installing Ollama](#installing-ollama)
- [Choosing a model](#choosing-a-model)
- [Setting up MCP](#setting-up-mcp)
- [OpenCode with Ollama](#opencode-with-ollama)

## What you need

- **To recognise faces and read the text on photos**: nothing. It is part of
  *rangée*.
- **For keywords, captions, posts, sentences in the address bar and help with
  scripts**: [Ollama](#installing-ollama) and [a model](#choosing-a-model).
- **To talk about your photos with an AI assistant**: an assistant that knows
  [MCP](#setting-up-mcp). It can be [OpenCode with
  Ollama](#opencode-with-ollama): then everything stays on your computer.

You need none of it to import, sort, share and back up your photos. The
commands below are for Linux. Type them in a terminal. They come from the
documentation of [Ollama](https://docs.ollama.com/linux) and of
[OpenCode](https://opencode.ai/docs/), on 1 January 2027: if one no longer
works, look there.

## Installing Ollama

[Ollama](https://ollama.com) runs models on your computer. It is free, and needs
no account.

The easy way is **Getting started** in *rangée*, from the menu at the top right:
its button downloads the official installer and runs it, and your system asks
for your password. If your computer has an NVIDIA graphics card without its
driver, the installer adds the driver too.

The Flatpak version, and *rangée* on a Mac, cannot install it for you. There, or
if you prefer a terminal, follow what is below.

This line downloads its installer and runs it:

```
curl -fsSL https://ollama.com/install.sh | sh
```

Then check that it is there. This must show its version:

```
ollama -v
```

If it says that it cannot connect to Ollama, start it:

```
sudo systemctl start ollama
```

- **To update it**, type the first line again.
- **To remove it**, follow [its
  documentation](https://docs.ollama.com/linux#uninstall).

## Choosing a model

Three models of Ollama can be chosen: one that looks at photos, one that writes
texts and one for scripts. The first two are
[`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B) at first, and scripts use
the one that writes texts until you choose another. When one is not installed,
the settings show the command to type.

**Getting started** lists eight models that we measured, each with a button to
download it. Press “Use this model” to have one do all three. In the settings,
under AI, you can choose others.

What each work asks of a model, and the models to choose from:

![Which model of Ollama for which work](models.svg)

The model that made the fewest mistakes comes first. When two are about equal,
the faster one does.

The abilities are those the page of a model on
[Ollama](https://ollama.com/search) shows: “vision”, “tools”. The settings only
offer, for looking at photos, models that have vision.

- **One model for everything:** `qwen3.5:4b`. It did about as well as the larger
  [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B), faster and with less
  memory.
- **The memory:** to be fast, a model must fit on the graphics card. The first
  table below tells how much each one needs, from photos to an assistant.

### Eight models tried

On 2027-01-01, eight models did all the work *rangée* can ask of them, on a
laptop. **This is not a comprehensive benchmark:** it is only there to give an
idea. New models are published very often, so it is probably already outdated.

![What the models can do: maker, size, memory, abilities, languages and licence](abilities.svg)

![How the models did: speed, energy, mistakes and memory, the best of each row in green](results.svg)

- **Fewest mistakes on photos:** `qwen3.5:9b`,
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) and
  `qwen3.5:4b`. The second one finds the most things, but often says something
  else when asked again.
- **The fastest:** [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B),
  for English only. It writes the other languages badly, and fails at the
  address bar and at scripts.
- **The best translations:**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  then
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Both make more mistakes on photos.
- **Strongly compressed:**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf)
  needs little memory and is good at scripts, but not at translations.
- **The assistant:**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  gave the most right answers, but it is the slowest.
- **The computer:** a laptop with an AMD Ryzen AI 7 350 processor, 32 GB of
  memory and a small graphics card, an NVIDIA GeForce RTX 5050 with 8 GB. The
  energy is that of the graphics card only. Models too large for such a card were
  not tried.
- **The power mode:** it was “balanced”. In “performance” mode, the same answers
  come about twice as fast, for 6 to 22 % more energy.
- **The memory of the computer:** besides the graphics card, Ollama took up to
  10 GB of it after many questions.

[All the results, the mistakes and how it was
measured](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md)

### Installing a model

This downloads `qwen3.5:4b`, which is proposed until you choose another:

```
ollama pull qwen3.5:4b
```

Then, in **Settings**, **AI**, press the button beside the address of Ollama:
the list of the models is read again. Choose yours there.

These two show the models you have, and remove one:

```
ollama ls
ollama rm qwen3.5:4b
```

**Is it slow?** Type this while the model works:

```
ollama ps
```

“100% GPU” means that the model is all on the graphics card: it cannot go
faster. Otherwise it is too big for it: choose a smaller one.

### The languages it writes

Captions can be in 15 languages: English, French, German, Spanish, Italian,
Dutch, Catalan, Chinese, Indonesian, Japanese, Portuguese, Russian, Swedish,
Thai and Vietnamese. Two models were tried in 36 languages, and these
are the ones they write well enough. They still make mistakes: read what
they write. Posts can be in the same languages. Hashtags are translated in
the first six only, and are in English in the others.

### The temperature

The **temperature** is how freely the model picks its words when you ask for
another text. Lower: safe and plain texts, that look alike each time; at 0,
always the same one. Higher: more varied and surprising texts, but with more
mistakes and more things that are not true. 1 is a good start.

### Ollama on another computer

If another computer of yours is faster, install Ollama there, and type its
address in **Settings**, **AI**. Small copies of your photos are then sent to
that computer. At first, Ollama only answers the computer it runs on: [its
documentation](https://docs.ollama.com/faq) tells how to open it to your
network.

## Setting up MCP

An AI assistant is a program of your own, that you talk to. It can look into
*rangée* to answer you: “show me my best photos of last summer”. It must know
MCP, the common language between assistants and other programs.

**MCP is disabled by default.** You must enable it first, in **Settings**,
**AI**: until then, no assistant sees anything.

![How your AI assistant works with rangée, over MCP](mcp.svg)

**Think of where your photos go.** Many assistants run on the computers of a
company, not on yours. What *rangée* shows to yours is then sent there. This
is why you choose what it sees.

### Letting it look

1. In **Settings**, **AI**, switch on **Let an AI assistant look at your
   photos (MCP)**.
2. Choose what else it may see. These four are off at first: who is on the
   photos, where they were taken, the text read on them, and the photos
   themselves, as small copies.
3. Press **Copy** next to the lines shown there, and paste them into the
   settings of your assistant, where it lists its MCP servers. Its own
   documentation says where that is.
4. Start your assistant again.

The lines look like this. Copy those of your *rangée*: the path of the program
may differ.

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

Your assistant must be a program on your computer that can start MCP
servers. A web page alone cannot reach *rangée*.

The assistant then starts *rangée* by itself, without a window. Nothing listens
on the network. It looks at your import library, which must be connected.

It always sees your albums, dates, hearts, labels, titles, captions,
keywords, cameras and lenses. If you wrote a name or a place in a title, it
sees that too.

### Letting it propose changes

The switch **Let it propose changes** is off at first as well. The assistant
can then propose hearts, labels, titles, captions, keywords, another album,
or a mark for the trash.

- *rangée* must be open. It shows you the list of the changes each time, and
  you agree or not. Nothing is written before.
- **Undo** takes them back, as for a script.
- It never deletes a photo, and never moves one to the trash: only you do.

### What to ask

Speak as you usually do. For example:

- “Which albums do I have from last year?”
- “Find my photos with five hearts taken in July.”
- “Which photos did I take with my 23 mm lens?”
- “Where did I take photos in Italy?” It must be allowed to see the places.
- “Give a title to each photo of this album.” It must be allowed to propose
  changes, and does it better if it sees the photos themselves.

### If it does not work

- **It does not know *rangée*.** Look at the lines again, and start the
  assistant again.
- **It says that it is not allowed.** Switch on what it lacks in
  **Settings**, **AI**.
- **It says that the library is not connected.** Connect your import library.
- **It cannot propose changes.** Open *rangée*: it is where you agree.

**Disable all AI** shuts the assistant out too.

## OpenCode with Ollama

[OpenCode](https://opencode.ai) is a free assistant that runs in a terminal
and knows MCP. With a model of [Ollama](https://ollama.com) on your
computer, nothing about your photos leaves it. Ollama alone is not enough:
it does not know MCP.

### Installing OpenCode

This line downloads its installer and runs it:

```
curl -fsSL https://opencode.ai/v2/install | bash
```

Open a new terminal, and check that it is there. This must show its version:

```
opencode --version
```

The example below was tried with version 1.14. Version 2, which is installed
now, reads the same files according to its documentation. It was not tried
here.

- **To remove it**, type `opencode uninstall`.

### Setting up OpenCode

First [install Ollama](#installing-ollama) and [enable MCP](#setting-up-mcp) in
*rangée*. Then make an empty folder, for example **photo-chat**, with two files
in it.

The first file is named **Modelfile**. OpenCode needs a model that remembers
much at once, and Ollama often gives it too little room:

```
FROM qwen3.5:9b
PARAMETER num_ctx 32000
```

The second file is named **opencode.json**. Replace the path of *rangée* with
the one it shows in **Settings**, **AI**. The line that begins with
"permission" keeps OpenCode from running programs and changing files:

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

The line with "reasoningEffort" and the one that begins with "agent" keep
the model from thinking for minutes before it answers.

Open a terminal in that folder, and type this once. It downloads the model,
several gigabytes, and makes yours, named photos:

```
ollama pull qwen3.5:9b
ollama create photos -f Modelfile
```

Then, each time, with your import library connected:

```
opencode mcp list
opencode
```

The first line must say that rangee is connected. The second opens OpenCode:
ask your question there. *rangée* itself needs to be open only for the changes
you let the assistant propose.

- **It is very slow.** The model may be too big for your graphics card. In
  the first file, write qwen3.5:4b in place of qwen3.5:9b, then type the
  line with "create" again. This smaller model is faster, but it makes more
  mistakes: check its answers.
- **It answers without looking at your photos.** Name *rangée* in your
  question: “With *rangée*, which albums do I have from last year?”
