# 🧪 Which Ollama models for *rangée*

Eight models of Ollama did all the work *rangée* can ask of an LLM, on
2027-01-01, on a laptop.

> **This is not a comprehensive benchmark.** It is only there to give an idea.
> New models are published very often: it is probably already outdated.

![How the models did: speed, energy, mistakes and memory of the eight models, the best of each row in green](en/results.svg)

## In short

**On a graphics card with 8 GB, `qwen3.5:4b` for everything is a good start**,
and it is what *rangée* starts with. It made few mistakes on photos, is among
the first for scripts and the assistant, and needs less than 4 GB.

- **Fewest mistakes on photos:** `qwen3.5:9b`, `qwen3-vl:4b-instruct` and
  `qwen3.5:4b`, with 1 to 3 wrong captions out of 80. `qwen3-vl:4b-instruct`
  finds the most things, but often says something else when asked again.
- **The fastest:** `lfm3-vl:2b`, three times faster than `qwen3.5:4b`, for a
  third of the energy. Take it for English only: most of its captions in other
  languages are badly written, and it fails at the address bar and at scripts.
- **The best translations:** `ministral-3:8b`, then `gemma4:e4b-it-qat`. Both
  make more mistakes on photos, and `ministral-3:8b` is slow.
- **The least memory for a model of that size:** `bonsai-2:9b`, a strongly
  compressed one. It is good at scripts, and bad at translations.
- **The assistant:** `mimo-v2.6:9b` gave one right answer more than the next
  ones, but it is the slowest, and it invents places on the pages for Commons.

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

## The results

### Photos

40 photos, described in English, then some of them in five other languages.

![Bars for each model: minutes and watt-hours for 1,000 photos, expected things found, captions with a mistake](models/photos.svg)

![Table of the results on photos, the best of each row in green](models/photos-table.svg)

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
| The same, in bad language, of 40 | 4 | 3 | 4 | 8 | **0** | 2 | **0** | 30 |
| Pages for Commons with a mistake, of 8 | 1 | **0** | **0** | 2 | 1 | 1 | 6 | 2 |
| Right answers to a question on a photo, of 30 | **30** | **30** | **30** | **30** | 28 | **30** | **30** | **30** |
| Same answer when asked again, of 20 | **20** | **20** | 9 | **20** | 13 | 13 | **20** | 12 |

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

### Writing, scripts and the assistant

![Table of the results on texts, scripts and the assistant, the best of each row in green](models/texts-table.svg)

![Table of the seconds for each work, the best of each row in green](models/times-table.svg)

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

### Memory

![Bars of the memory each model needs, against the 8 GB of the card](models/memory.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| It needs, for photos | 3.1 GB | 5.6 GB | 3.4 GB | 2.8 GB | 3.1 GB | 5.6 GB | 5.6 GB | **1.6 GB** |
| It needs, for the assistant | 3.7 GB | 6.0 GB | 5.7 GB | 3.4 GB | 3.2 GB | 7.0 GB | 6.0 GB | **1.7 GB** |
| Most in use on the card | 4.5 GB | 7.1 GB | 6.6 GB | 4.3 GB | 4.6 GB | 7.2 GB | 7.1 GB | **2.4 GB** |
| Memory of the laptop, just loaded | 1.7 GB | 1.7 GB | 1.4 GB | 1.6 GB | 3.7 GB | **1.3 GB** | 1.8 GB | **1.3 GB** |
| Memory of the laptop, at most | 7.1 GB | 7.0 GB | 7.5 GB | 7.0 GB | 6.2 GB | 9.6 GB | 7.2 GB | **2.1 GB** |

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

### Energy, and the power mode of the laptop

The laptop was in its “balanced” mode, the one most people use. Two models then
described the same photos in “performance” mode:

| | `qwen3.5:4b` | `qwen3.5:9b` |
|---|---|---|
| Balanced | 3.5 s, 34 Wh | 4.7 s, 47 Wh |
| Performance | 1.9 s, 41 Wh | 2.2 s, 50 Wh |

Seconds are for a photo, and Wh for 1,000 photos, graphics card only. The
answers are the same, word for word. “Performance” is about twice as fast, for
6 to 22 % more energy, and more heat: up to 75 °C in place of 62 °C. The card
draws about 80 W in place of 35 W.

### All the analyses of 1,000 photos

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
  AI 7 350 processor (8 cores), 32 GB of memory and an NVIDIA GeForce RTX 5050
  Laptop graphics card (8 GB), on Ubuntu 26.04, with Ollama 0.40.26. Nobody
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
- **Memory:** what Ollama says a model needs, what the graphics card has in use,
  and what the programs of Ollama hold.

## Limits

- Forty photos are few. A difference of one or two mistakes means little.
- The texts were read once, by one reader, who is not a native speaker of every
  language.
- It is one laptop, one version of Ollama, and one version of each model, as
  compressed by Ollama. Others give other numbers.
- Runs of hundreds of photos were not tried.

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
