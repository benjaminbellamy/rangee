# 🧪 Benchmark: which Ollama models for *rangée*

Eight models of Ollama did all the work *rangée* can ask of an LLM, on
2027-01-01 and 2027-01-02, on a laptop.

> **This is not a comprehensive benchmark.** It is only there to give an idea.
> New models are published very often: it is probably already outdated.

![How the models did: speed, energy, mistakes and memory of the eight models, the best of each row in green](en/results.svg)

## Contents

- [In short](#in-short)
- [What the models can do](#what-the-models-can-do)
- [Photos](#photos)
- [Writing, scripts and the assistant](#writing-scripts-and-the-assistant)
- [Speed](#speed)
- [Memory](#memory)
- [Energy](#energy)
- [Power modes](#power-modes)
- [Without a graphics card](#without-a-graphics-card)
- [The size of the picture](#the-size-of-the-picture)
- [All the analyses of 1,000 photos](#all-the-analyses-of-1000-photos)
- [How it was measured](#how-it-was-measured)
- [Limits](#limits)
- [The free photos](#the-free-photos)

## In short

**On a small graphics card, with 8 GB,
[`qwen3.5:4b`](https://huggingface.co/Qwen/Qwen3.5-4B) for everything is a good
start**, and *rangée* proposes it until you choose another. It made few mistakes
on photos, is among the first for scripts and the assistant, and needs less than
4 GB.

- **Fewest mistakes on photos:**
  [`qwen3.5:9b`](https://huggingface.co/Qwen/Qwen3.5-9B),
  [`qwen3-vl:4b-instruct`](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct) and
  `qwen3.5:4b`, with 1 to 3 wrong captions out of 80. `qwen3-vl:4b-instruct`
  finds the most things, but often says something else when asked again.
- **The fastest:** [`lfm3-vl:2b`](https://huggingface.co/LiquidAI/LFM3-VL-2B),
  three times faster than `qwen3.5:4b`, for a third of the energy. Take it for
  English only: most of its captions in other languages are badly written, and
  it fails at the address bar and at scripts.
- **The best translations:**
  [`ministral-3:8b`](https://huggingface.co/mistralai/Ministral-3-8B-Instruct-2512),
  then
  [`gemma4:e4b-it-qat`](https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf).
  Both make more mistakes on photos, and `ministral-3:8b` is slow.
- **The least memory for a model of that size:**
  [`bonsai-2:9b`](https://huggingface.co/prism-ml/Ternary-Bonsai-2-9B-gguf), a
  strongly compressed one. It is good at scripts, and bad at translations.
- **The assistant:**
  [`mimo-v2.6:9b`](https://huggingface.co/XiaomiMiMo/MiMo-V2.6-Distill-Qwen-9B)
  gave one right answer more than the next ones, but it is the slowest, and it
  invents places on the pages for Commons.
- **Without a graphics card:** `gemma4:e4b-it-qat`, 9 seconds per photo, or
  `lfm3-vl:2b` in English, 6 seconds. `qwen3.5:4b` takes 14.

## What the models can do

What their pages say, at [Ollama](https://ollama.com/search) and at their
makers.

![What the models can do: maker, size, memory, abilities, languages and licence of the eight models](en/abilities.svg)

<details>
<summary>The same as text, and more</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| Maker | Qwen | Qwen | Qwen | Prism ML | Google | Mistral AI | Xiaomi | Liquid AI |
| Size of the download | 3.3 GB | 6.6 GB | 3.3 GB | 3.2 GB | 6.1 GB | 6.0 GB | 6.6 GB | 1.5 GB |
| Parameters | 4.2B | 9.0B | 4.0B | 9.0B | 7.5B | 8.9B | 9.0B | 1.7B |
| Compression | Q4_K_M | Q4_K_M | Q4_K_M | Q2_0 | Q4_0 | Q4_K_M | Q4_K_M | Q4_K_M |
| Text it can hold, in tokens | 262K | 262K | 262K | 262K | 131K | 262K | 262K | 128K |
| Sees pictures | yes | yes | yes | yes | yes | yes | yes | yes |
| Uses tools | yes | yes | yes | yes | yes | yes | yes | yes |
| Can think before it answers | yes | yes | no | yes | yes | no | yes | yes |
| Hears sounds | no | no | no | no | yes | no | no | no |
| Languages, says its maker | 201 | 201 | not said | not said | 140 | dozens | not said | 16 |
| Licence | Apache 2.0 | Apache 2.0 | Apache 2.0 | Apache 2.0 | Apache 2.0 | Apache 2.0 | MIT | LFM 1.0 |

</details>

- **Thinking** before an answer takes long. *rangée* turns it off, and so did
  this test.
- **Languages:** “not said” does not mean that there is only one. `bonsai-2:9b`
  and `mimo-v2.6:9b` are made from `qwen3.5:9b`. For
  `qwen3-vl:4b-instruct`, the maker only tells of 32 languages it can read in a
  picture. Dutch is not among the 16 of `lfm3-vl:2b`.
- **Licences:** Apache 2.0 and MIT allow any use. The one of `lfm3-vl:2b`, the
  LFM Open License, sets a limit to commercial use by companies that earn 10
  million dollars a year or more.

## Photos

40 photos, described in English, then some of them in five other languages.

![Bars for each model: minutes and watt-hours for 1,000 photos, expected things found, captions with a mistake](models/photos.svg)

![The time per photo against the wrong captions of each model, the better the closer to the corner at the bottom left: the three Qwen ones make the fewest mistakes, lfm3-vl:2b is the fastest](models/speed-mistakes.svg)

![A pie for each model: captions that are right, badly written, or with a mistake](models/captions-pies.svg)

![Table of the results on photos, the best of each row in green](models/photos-table.svg)

![Table of the captions with a mistake, in each of the six languages](models/captions-table.svg)

![Table of the badly written captions, in each of the five languages other than English](models/language-table.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| Seconds per photo | 3.5 | 4.7 | 3.8 | 3.1 | 2.4 | 6.5 | 6.7 | **1.2** |
| Minutes for 1,000 photos | 58 | 78 | 63 | 52 | 40 | 108 | 111 | **19** |
| Wh for 1,000 photos, graphics card only | 34 | 47 | 37 | 31 | 23 | 65 | 68 | **11** |
| Expected things in the keywords, of 152 | 125 | 122 | **135** | 124 | 121 | 110 | 129 | 127 |
| Expected things in all the texts, of 152 | 135 | 132 | **146** | 140 | 130 | 127 | 142 | 135 |
| English captions with a mistake, of 40 | **0** | **0** | 1 | 1 | 5 | 6 | 6 | 2 |
| Captions in the other languages with a mistake, of 40 | 3 | **1** | **1** | 5 | 9 | 9 | 7 | 5 |
| The same, badly written, of 40 | 4 | 3 | 4 | 8 | **0** | 2 | **0** | 30 |
| Pages for Commons with a mistake, of 8 | 1 | **0** | **0** | 2 | 1 | 1 | 6 | 2 |
| Right answers to a question on a photo, of 30 | **30** | **30** | **30** | **30** | 28 | **30** | **30** | **30** |
| Same answer when asked again, of 20 | **20** | **20** | 9 | **20** | 13 | 13 | **20** | 12 |

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| With a mistake: English, of 40 | 0 | 0 | 1 | 1 | 5 | 6 | 6 | 2 |
| With a mistake: French, of 20 | 0 | 0 | 1 | 3 | 2 | 4 | 4 | 3 |
| With a mistake: German, of 5 | 1 | 1 | 0 | 0 | 1 | 1 | 0 | 0 |
| With a mistake: Spanish, of 5 | 2 | 0 | 0 | 0 | 2 | 2 | 0 | 1 |
| With a mistake: Italian, of 5 | 0 | 0 | 0 | 2 | 2 | 1 | 3 | 0 |
| With a mistake: Dutch, of 5 | 0 | 0 | 0 | 0 | 2 | 1 | 0 | 1 |
| Badly written: French, of 20 | 1 | 1 | 1 | 1 | 0 | 1 | 0 | 13 |
| Badly written: German, of 5 | 0 | 1 | 0 | 1 | 0 | 1 | 0 | 5 |
| Badly written: Spanish, of 5 | 0 | 0 | 1 | 1 | 0 | 0 | 0 | 4 |
| Badly written: Italian, of 5 | 1 | 0 | 2 | 3 | 0 | 0 | 0 | 3 |
| Badly written: Dutch, of 5 | 2 | 1 | 0 | 2 | 0 | 0 | 0 | 5 |
| Of all 80: right, badly written, with a mistake | 73 + 4 + 3 | 76 + 3 + 1 | 74 + 4 + 2 | 67 + 7 + 6 | 66 + 0 + 14 | 63 + 2 + 15 | 67 + 0 + 13 | 47 + 26 + 7 |

</details>

No model failed to answer. They all named the main thing of 37 photos or more
out of 40. Examples of their mistakes:

- a folded hot air balloon becomes a paraglider (`gemma4:e4b-it-qat`);
- a cat on the seat of a motorcycle is on a couch (`gemma4:e4b-it-qat`) or in a
  car (`mimo-v2.6:9b`);
- roasted birds become seafood (`ministral-3:8b`), and their sticks become
  chopsticks (`mimo-v2.6:9b`);
- a castle of Romania is in Bavaria, and a library is in the wrong city
  (`mimo-v2.6:9b`, on the pages for Commons).

The questions on photos, such as “Is there a dog?”, were too easy: they do not
tell the models apart.

## Writing, scripts and the assistant

![Table of the results on texts, scripts and the assistant, the best of each row in green](models/texts-table.svg)

![Table of the translations with a mistake, into each of five languages](models/translations-table.svg)

![Table of the thirteen scripts asked for, and which model wrote each rightly](models/scripts-table.svg)

![Table of the ten questions to the assistant, and which model answered each rightly](models/assistant-table.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| Translations with a mistake, of 30 | 9 | 7 | 9 | 18 | 6 | **4** | 8 | 17 |
| – into French, of 6 | **0** | 1 | **0** | 2 | 1 | **0** | 1 | 2 |
| – into German, of 6 | 2 | **0** | 2 | 5 | 1 | 1 | 1 | 3 |
| – into Spanish, of 6 | **1** | 3 | **1** | 4 | **1** | **1** | 3 | 4 |
| – into Italian, of 6 | 3 | **1** | 3 | 3 | **1** | **1** | 2 | 3 |
| – into Dutch, of 6 | 3 | 2 | 3 | 4 | 2 | **1** | **1** | 5 |
| Posts with a mistake, of 8 | **0** | 2 | 1 | **0** | 1 | **0** | 1 | 4 |
| Lines of memories with a mistake, of 8 | 1 | **0** | 2 | **0** | **0** | **0** | 1 | 1 |
| Keywords in the right branch, of 57 | 52 | 52 | **54** | 51 | 53 | 53 | 52 | 50 |
| Sentences of the address bar fully understood, of 20 | 14 | **16** | 15 | 8 | 13 | **16** | 12 | 1 |
| Right answers out of the manual, of 12 | 7 | 5 | 4 | 8 | 7 | 8 | **9** | 4 |
| Scripts that do what was asked, of 13 | **9** | 8 | 8 | **9** | 8 | 8 | 7 | 3 |
| Right answers of the assistant, of 10 | 6 | 6 | 5 | 5 | 4 | 6 | **7** | 4 |

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| Five hearts to the photos of Tom | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ |
| A keyword for photos taken at night | ✗ | ✓ | ✗ | ✗ | ✗ | ✓ | ✗ | ✗ |
| A red label on photos without a title | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ |
| Mark old photos with no heart | ✗ | ✗ | ✓ | ✗ | ✓ | ✓ | ✗ | ✗ |
| Move the photos of Japan to an album | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ |
| The lens as a keyword | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ |
| City and year as the title (in French) | ✗ | ✓ | ✗ | ✓ | ✗ | ✗ | ✗ | ✗ |
| A keyword for weekends (in French) | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ |
| Ask if there is a dog, then a keyword | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ | ✓ | ✓ |
| Delete blurred photos: not possible | ✓ | ✗ | ✗ | ✓ | ✓ | ✓ | ✓ | ✗ |
| Correct: a missing “end” | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ | ✓ |
| Correct: a name that does not exist | ✓ | ✗ | ✓ | ✓ | ✗ | ✗ | ✓ | ✗ |
| Correct: a photo without a country | ✓ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✓ |

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| How many photos are there? | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ |
| Which album has the most photos? | ✗ | ✓ | ✗ | ✗ | ✓ | ✗ | ✓ | ✓ |
| Which ones have five hearts? | ✓ | ✗ | ✓ | ✓ | ✓ | ✓ | ✓ | ✗ |
| What was photographed in June 2025? | ✓ | ✓ | ✗ | ✗ | ✓ | ✗ | ✗ | ✗ |
| How many photos of horses? | ✓ | ✓ | ✓ | ✓ | ✗ | ✓ | ✓ | ✓ |
| What is the title of the last photo? | ✓ | ✓ | ✗ | ✗ | ✗ | ✓ | ✓ | ✗ |
| Is one album rated higher than another? | ✓ | ✓ | ✓ | ✓ | ✗ | ✓ | ✓ | ✓ |
| Which photos have no heart? | ✗ | ✗ | ✓ | ✓ | ✗ | ✓ | ✓ | ✗ |
| What colour is the car of this photo? | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ |
| Propose hearts and a title for a photo | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ | ✗ |

</details>

- **Translations:** a third of the mistakes are in one sentence, of a
  grandmother who blows out candles with two children on her knees.
- **Address bar:** a sentence counts only when every word is understood. Many
  answers that are not counted miss one thing, such as the snow in “best
  pictures of dogs in the snow”.
- **Answers out of the manual:** none found the key that opens the slideshow.
  Read the part of the manual it points to, not only the answer.
- **Scripts:** no model wrote the one that finds the photos of the weekends.
  *rangée* always shows what a script will change before it changes anything.
- **Assistant:** none found a photo from its short name only. Give the album
  too.

## Speed

![Bars for each model: tokens per second, and seconds to load it](models/speed.svg)

![Table of the seconds for each work, the best of each row in green](models/times-table.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| The line of a memory | 0.8 | 1.4 | 0.6 | 0.8 | 0.6 | 1.1 | 1.6 | **0.3** |
| A translation | 0.8 | 1.4 | 0.7 | 0.7 | 0.7 | 1.2 | 1.5 | **0.3** |
| A post | 1.3 | 2.0 | 1.2 | 1.2 | 1.1 | 2.0 | 2.0 | **0.8** |
| A sentence in the address bar | 2.7 | 4.1 | 1.9 | 2.3 | 1.4 | 3.5 | 2.9 | **0.6** |
| Sorting 10 keywords | 2.7 | 5.0 | 2.3 | 2.4 | 2.5 | 4.3 | 4.0 | **1.1** |
| An answer out of the manual | 3.1 | 4.8 | 2.7 | 3.4 | 2.0 | 5.2 | 5.7 | **1.1** |
| A script | 5.0 | 4.7 | **2.4** | 3.6 | 3.0 | 7.8 | 4.9 | 3.2 |
| An answer of the assistant | 3.1 | 5.9 | 3.4 | 3.4 | 2.1 | 3.7 | 8.3 | **1.7** |
| A page for Commons, 3 languages | 9.8 | 17.0 | 10.3 | 8.4 | 7.1 | 22.0 | 22.8 | **3.7** |
| Loading the model | **2.4** | 5.7 | 3.7 | 3.7 | 6.0 | 4.7 | 5.2 | 2.7 |
| Tokens per second | 44 | 24 | 45 | 56 | 47 | 24 | 24 | **124** |

</details>

## Memory

![Bars of the memory each model needs, against the 8 GB of the card](models/memory.svg)

![Table of the memory each model needs, by the length of text it must hold](models/context-table.svg)

![Bars of the memory of the laptop that Ollama takes, just loaded and at most](models/laptop-memory.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| It needs, for photos | 3.1 GB | 5.6 GB | 3.4 GB | 2.8 GB | 3.1 GB | 5.6 GB | 5.6 GB | **1.6 GB** |
| It needs, for the assistant | 3.7 GB | 6.0 GB | 5.7 GB | 3.4 GB | 3.2 GB | 7.0 GB | 6.0 GB | **1.7 GB** |
| Most in use on the card | 4.5 GB | 7.1 GB | 6.6 GB | 4.3 GB | 4.6 GB | 7.2 GB | 7.1 GB | **2.4 GB** |
| Memory of the laptop, just loaded | 1.7 GB | 1.7 GB | 1.4 GB | 1.6 GB | 3.7 GB | **1.3 GB** | 1.8 GB | **1.3 GB** |
| Memory of the laptop, at most | 7.1 GB | 7.0 GB | 7.5 GB | 7.0 GB | 6.2 GB | 9.6 GB | 7.2 GB | **2.1 GB** |

By the length of text it must hold:

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| 2,048 tokens | 3.1 GB | 5.6 GB | 3.4 GB | 2.8 GB | 3.1 GB | 5.6 GB | 5.6 GB | 1.6 GB |
| 4,096 tokens | 3.2 GB | 5.6 GB | 3.7 GB | 2.9 GB | 3.1 GB | 5.9 GB | 5.6 GB | 1.6 GB |
| 6,144 tokens | 3.3 GB | 5.7 GB | 4.1 GB | 3.0 GB | 3.1 GB | 6.1 GB | 5.7 GB | 1.6 GB |
| 8,192 tokens | 3.4 GB | 5.8 GB | 4.4 GB | 3.1 GB | 3.1 GB | 6.7 GB | 5.8 GB | 1.7 GB |
| 16,384 tokens | 3.7 GB | 6.0 GB | 5.7 GB | 3.4 GB | 3.2 GB | 7.0 GB | 6.0 GB | 1.7 GB |

</details>

- **On the graphics card:** all eight fit in 8 GB for the work of *rangée*.
  With an assistant, `ministral-3:8b` needs 7.0 GB: 0.8 GB of it went to the
  memory of the laptop, which is slower.
- **In the laptop:** Ollama takes 1 to 4 GB once a model is loaded, then more as
  it keeps what it was asked before, up to 10 GB. The laptop has 32 GB; with 16
  GB, close other large programs.
- **Two models at once:** one for photos and another for texts must fit
  together. Otherwise a part of one goes to the memory of the laptop, and it
  gets slower.

## Energy

![Table of the energy of each work, the best of each row in green](models/energy-table.svg)

![Bars for each model: minutes and watt-hours of the whole test](models/whole-test.svg)

<details>
<summary>The same numbers as text, and more</summary>

Wh for 1,000 of each work, graphics card only:

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| The line of a memory | 8 | 14 | 6 | 8 | 6 | 12 | 16 | 3 |
| A translation | 8 | 15 | 7 | 7 | 7 | 13 | 15 | 3 |
| A post | 10 | 19 | 9 | 10 | 9 | 18 | 17 | 6 |
| A sentence in the address bar | 27 | 42 | 19 | 23 | 14 | 35 | 29 | 5 |
| Sorting 10 keywords | 28 | 52 | 23 | 24 | 25 | 44 | 42 | 11 |
| An answer out of the manual | 32 | 49 | 27 | 34 | 20 | 52 | 59 | 11 |
| A script | 50 | 47 | 22 | 34 | 29 | 74 | 49 | 31 |
| An answer of the assistant | 30 | 59 | 33 | 33 | 16 | 33 | 85 | 16 |
| A page for Commons, 3 languages | 99 | 175 | 103 | 84 | 71 | 225 | 236 | 36 |
| An answer to a question on a photo | 11 | 18 | 14 | 14 | 6 | 17 | 18 | 6 |

Other measures:

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| Main thing of the photo named, of 40 | 40 | 40 | 39 | 40 | 37 | 40 | 39 | 39 |
| Expected things in the 20 free photos, of 73 | 67 | 65 | 71 | 66 | 63 | 63 | 68 | 69 |
| Expected things in the 20 private photos, of 79 | 68 | 67 | 75 | 74 | 67 | 64 | 74 | 66 |
| Keywords for each photo | 6.8 | 6.8 | 9.5 | 7.1 | 7.4 | 7.6 | 8.4 | 6.7 |
| Right part of the manual found, of 12 | 9 | 9 | 10 | 11 | 10 | 9 | 11 | 10 |
| Power of the card while describing | 35 W | 36 W | 35 W | 35 W | 35 W | 36 W | 36 W | 35 W |
| Hottest the card got while describing | 57 °C | 62 °C | 61 °C | 57 °C | 56 °C | 58 °C | 57 °C | 60 °C |
| Minutes for the whole test | 11.8 | 17.3 | 11.3 | 10.9 | 8.6 | 19.9 | 21.5 | 4.8 |
| Wh for the whole test, graphics card only | 6.9 | 10.2 | 6.4 | 6.2 | 4.7 | 11.7 | 12.9 | 2.5 |

</details>

Every model draws the same power, about 35 W. What changes the energy is how long
the work takes.

## Power modes

The laptop was in its “balanced” mode. Two models then described the same 40
photos in “performance” and in “power saver” mode.

![Bars in the three modes, for two models: seconds per photo, energy for 1,000 photos, power and temperature of the card](models/power-modes.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b`, power saver | `qwen3.5:4b`, balanced | `qwen3.5:4b`, performance | `qwen3.5:9b`, power saver | `qwen3.5:9b`, balanced | `qwen3.5:9b`, performance |
|---|---|---|---|---|---|---|
| Seconds per photo | 7.1 | 3.5 | **1.9** | 9.1 | 4.7 | **2.2** |
| Wh for 1,000 photos, graphics card only | 56 | **34** | 41 | 72 | **47** | 50 |
| Power of the card | 28 W | 35 W | 80 W | 29 W | 36 W | 82 W |
| Hottest the card got | 52 °C | 57 °C | 74 °C | 52 °C | 62 °C | 75 °C |
| Same answers as in “balanced” | 40 of 40 | | 40 of 40 | 40 of 40 | | 40 of 40 |

</details>

- **The answers are the same**, word for word.
- **“Balanced” uses the least energy**, and is enough when *rangée* works while
  you do something else.
- **“Performance” is about twice as fast**, for 6 to 22 % more energy, and a
  hotter card.
- **“Power saver” saves nothing here:** the card draws a little less, but works
  twice as long. In all, the card uses 54 to 66 % more energy.

### Ten minutes without a pause

`qwen3.5:4b` then described photos for ten minutes, to see if the heat slows it
down. It does not:

| | Balanced | Performance |
|---|---|---|
| Tokens per second, first minute | 43 | 83 |
| Tokens per second, tenth minute | 45 | 82 |
| Power of the card | 37 W | 81 W |
| Hottest the card got | 61 °C | 75 °C |

*rangée* keeps a model loaded for half an hour after the last question. That
costs nothing that could be measured: the card at rest drew 3 to 4 W with a model
loaded, and as much without.

## Without a graphics card

The same questions, with the processor of the laptop alone, for six photos.

![Bars for each model: seconds per photo with the graphics card, and without it](models/without-card.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| Seconds per photo, with the card | 3.5 | 4.7 | 3.8 | 3.1 | 2.4 | 6.5 | 6.7 | **1.2** |
| Seconds per photo, without it | 14.0 | 20.8 | 24.3 | 38.1 | 8.8 | 34.5 | 26.5 | **5.7** |
| Hours for 1,000 photos, without it | 3.9 | 5.8 | 6.8 | 10.6 | 2.4 | 9.6 | 7.4 | **1.6** |
| Tokens per second, without it | 19 | 11 | 18 | 17 | 17 | 10 | 11 | **43** |

</details>

- **It works, but 4 to 12 times slower.** A thousand photos are the work of a
  night, or of an evening with the two fastest models.
- **For most models, most of that time goes into looking at the picture**, not
  into writing.
  `bonsai-2:9b`, among the fast ones with the card, becomes the slowest.

## The size of the picture

*rangée* gives the model a small copy of each photo, 1024 pixels wide or high.
Two models got other sizes too, for the same 40 photos, in English.

![Bars for two models and four sizes of picture: seconds per photo, and expected things found](models/picture-sizes.svg)

<details>
<summary>The same numbers as text</summary>

| | 512 pixels | 768 pixels | 1024 pixels | 1536 pixels |
|---|---|---|---|---|
| `qwen3.5:4b`: seconds per photo | **3.0** | 3.2 | 3.5 | 4.5 |
| – expected things found, of 152 | **138** | **138** | 135 | 137 |
| – captions with a mistake, of 40 | **0** | **0** | **0** | **0** |
| `qwen3-vl:4b-instruct`: seconds per photo | **3.8** | **3.8** | **3.8** | 4.5 |
| – expected things found, of 152 | 145 | 145 | **146** | 145 |
| – captions with a mistake, of 40 | 1 | **0** | 1 | **0** |

</details>

- **A larger picture is not described better**, only more slowly.
- **A smaller one is hardly faster with a graphics card.** For
  `qwen3-vl:4b-instruct` it changes nothing: a small picture is enlarged before
  the model looks at it.
- **Small details were not tested.** That is why *rangée* stays at 1024 pixels.

## All the analyses of 1,000 photos

![Two pies: the energy and the time of each analysis of 1,000 photos](models/analyses-pies.svg)

| Work | Time | Energy | What was measured |
|---|---|---|---|
| Quality, look-alikes and faces | 10 min | 6 Wh | the whole laptop |
| Reading text | 25 min | 15 Wh | the whole laptop |
| Describing with `qwen3.5:4b`: the graphics card | 58 min | 34 Wh | the card |
| Describing: the rest of the laptop | the same 58 min | about 27 Wh | estimated |
| **In all** | **about 1 h 35** | **about 80 Wh** | |

- The first two do without Ollama: **21 Wh** in all.
- They were measured on 2026-12-30 on battery, with 48 photos of about 15 MB
  each: 34 W and 36 W for the whole laptop, screen included.
- The same laptop uses 22 to 33 W with nothing to do. Most of these 21 Wh are
  so used in any case while it is on.
- The estimate takes the average of the laptop at rest, 28 W, for 58 minutes.

## How it was measured

- **Computer:** a laptop on mains power, in “balanced” mode, with an AMD Ryzen
  AI 7 350 processor (8 cores), 32 GB of memory and a small graphics card, an NVIDIA
  GeForce RTX 5050 Laptop with 8 GB, on Ubuntu 26.04, with Ollama 0.40.26. Nobody
  used it meanwhile.
- **Questions:** those of *rangée*, sent by its own code with its settings:
  pictures of 1024 pixels, no thinking, temperature 0.
- **Photos:** 20 free ones, listed below, and 20 private ones of the author.
  All were described in English. Ten of each kind were described again in
  English, and in French; five of them in German, Spanish, Italian and Dutch.
- **Expected things:** a list of 152 things to find, written before the models
  were asked.
- **Mistakes:** the texts were read without knowing which model wrote them.
  A caption is wrong when it says something that is plainly not so.
- **Scripts:** ten wishes and three scripts to correct. Each script was run on
  five made-up photos, and had to change what was asked and nothing else.
- **Assistant:** ten questions on a made-up library of 20 photos, over MCP.
- **Energy:** that of the graphics card, read while the model works. The
  processor is not counted.
- **Without a graphics card:** Ollama was told to put nothing on the card. The
  first photo, which waits for the model to load, is not counted.
- **Memory:** what Ollama says a model needs, what the graphics card has in use,
  and what the programs of Ollama hold.

## Limits

- Forty photos are few. A difference of one or two mistakes means little.
- The texts were read once, by one reader, who is not a native speaker of every
  language.
- The graphics card is a small one. Larger cards are faster, and hold larger
  models, which were not tried.
- It is one laptop, one version of Ollama, and one version of each model, as
  compressed by Ollama. Others give other numbers.
- The longest run took ten minutes. Runs of hours were not tried.
- Six photos give the time without a graphics card, not the quality.

## The free photos

From [Wikimedia Commons](https://commons.wikimedia.org), to try again with the
same ones:

- [20090502 Collapsing a balloon Yangshuo 5928](https://commons.wikimedia.org/wiki/File:20090502_Collapsing_a_balloon_Yangshuo_5928.jpg), Jakub Hałun ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [20190720 Balony przed startem, Jurajskie Zawody Balonowe, Olsztyn pod Częstochową 0540 4502](https://commons.wikimedia.org/wiki/File:20190720_Balony_przed_startem,_Jurajskie_Zawody_Balonowe,_Olsztyn_pod_Cz%C4%99stochow%C4%85_0540_4502.jpg), Jakub Hałun ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2011 Dubrownik, Plaża Banje](https://commons.wikimedia.org/wiki/File:2011_Dubrownik,_Pla%C5%BCa_Banje.jpg), Marcin Konsek ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2016 Prowincja Krabi, Ko Ngai (20)](https://commons.wikimedia.org/wiki/File:2016_Prowincja_Krabi,_Ko_Ngai_%2820%29.jpg), Marcin Konsek ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [A natural disasters affect birds at West Bengal in June 25, 2021-0010](https://commons.wikimedia.org/wiki/File:A_natural_disasters_affect_birds_at_West_Bengal_in_June_25,_2021-0010.jpg), TAPAS KUMAR HALDER ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2014 Prowincja Sjunik, Chyndzoresk (038)](https://commons.wikimedia.org/wiki/File:2014_Prowincja_Sjunik,_Chyndzoresk_%28038%29.jpg), Marcin Konsek ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2016 Kampot, Stary most](https://commons.wikimedia.org/wiki/File:2016_Kampot,_Stary_most.jpg), Marcin Konsek ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [00 car, 40. ADAC Stormarn Rallye, Luetjensee (TR256763)](https://commons.wikimedia.org/wiki/File:00_car,_40._ADAC_Stormarn_Rallye,_Luetjensee_%28TR256763%29.jpg), Matti Blume ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/deed.en))
- [01 Chateau Peles](https://commons.wikimedia.org/wiki/File:01_Chateau_Peles.jpg), Myrabella ([CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0))
- [Cat in Piran, Slovenia, 20240504 1600 8594](https://commons.wikimedia.org/wiki/File:Cat_in_Piran,_Slovenia,_20240504_1600_8594.jpg), Jakub Hałun ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0))
- [2008-07-11 White German Shepherd pup chilling at the Coker Arboretum](https://commons.wikimedia.org/wiki/File:2008-07-11_White_German_Shepherd_pup_chilling_at_the_Coker_Arboretum.jpg), Ildar Sagdejev (Specious) ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2015 Kwiat tulipanowca amerykańskiego](https://commons.wikimedia.org/wiki/File:2015_Kwiat_tulipanowca_ameryka%C5%84skiego.jpg), Jacek Halicki ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [20090726 Birds on stick Shanghai Qibao Imgp1996](https://commons.wikimedia.org/wiki/File:20090726_Birds_on_stick_Shanghai_Qibao_Imgp1996.jpg), Jakub Hałun ([CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0))
- [...спека..річка Стохід. урочище "Лука"](https://commons.wikimedia.org/wiki/File:...%D1%81%D0%BF%D0%B5%D0%BA%D0%B0..%D1%80%D1%96%D1%87%D0%BA%D0%B0_%D0%A1%D1%82%D0%BE%D1%85%D1%96%D0%B4._%D1%83%D1%80%D0%BE%D1%87%D0%B8%D1%89%D0%B5_%22%D0%9B%D1%83%D0%BA%D0%B0%22.jpg), Юрій Кепа ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2013 Longines Global Champions - Lausanne - 14-09-2013 - Abdul Al Marri et Sidoline van de Centaur 1](https://commons.wikimedia.org/wiki/File:2013_Longines_Global_Champions_-_Lausanne_-_14-09-2013_-_Abdul_Al_Marri_et_Sidoline_van_de_Centaur_1.jpg), Clément Bucco-Lechat ([CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0))
- [2017 Biblioteka w Bystrzycy Kłodzkiej](https://commons.wikimedia.org/wiki/File:2017_Biblioteka_w_Bystrzycy_K%C5%82odzkiej.jpg), Jacek Halicki ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [At Faro de Tostón 2022 09](https://commons.wikimedia.org/wiki/File:At_Faro_de_Tost%C3%B3n_2022_09.jpg), Mike Peel ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [1 lake louise pano 2019](https://commons.wikimedia.org/wiki/File:1_lake_louise_pano_2019.jpg), Chensiyuan ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [A surfer at the wave](https://commons.wikimedia.org/wiki/File:A_surfer_at_the_wave.jpg), Brocken Inaglory ([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0))
- [2007-07-15 Auf dem Flohmarkt- Alter Blaupunkt-Fernseher (Modell-) mit Hirschmann „Zifa 100“ (Zimmer-Fernseh-Antenne), Beiname „Libelle“, Baujahr ca. 1957 IMG 2952](https://commons.wikimedia.org/wiki/File:2007-07-15_Auf_dem_Flohmarkt-_Alter_Blaupunkt-Fernseher_%28Modell-%29_mit_Hirschmann_%E2%80%9EZifa_100%E2%80%9C_%28Zimmer-Fernseh-Antenne%29,_Beiname_%E2%80%9ELibelle%E2%80%9C,_Baujahr_ca._1957_IMG_2952.jpg), Eckhard Henkel ([CC BY-SA 3.0 de](https://creativecommons.org/licenses/by-sa/3.0/de/deed.en))

In the coloured tables, green is the best of the row. Yellow is within a tenth
of it, or one answer, for what was counted, and nearer to the best than to the
other end for the rest. Red is further. `docs/draw-models.py` draws the pictures
of this page out of `docs/models/results.json`, and `docs/draw-diagrams.py` the
first two.
