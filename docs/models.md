# 🧪 Which Ollama models for *rangée*

*rangée* asks two kinds of work of the models in Ollama, and each can have its
own model:

- **Looking at photos**: keywords, captions, titles, the page of a photo on
  Wikimedia Commons.
- **Writing**: posts, translations, the lines of the memories, sorting the
  keywords, understanding the address bar.

Three choices were compared on 2026-12-29.

![Table of the three choices, the best of each row in green](models/summary.svg)

| | Looks at photos | Writes |
|---|---|---|
| **A** | `qwen3.5:9b` | `qwen3.5:9b` |
| **B** | `qwen3.5:4b` | `qwen3.5:4b` |
| **C** | `qwen3-vl:4b-instruct` | `qwen3.5:4b` |

## In short

**On a graphics card with 8 GB, take B: `qwen3.5:4b` for both.** It makes
as few mistakes on photos as the bigger `qwen3.5:9b`, takes the least memory,
and there is only one model to load.

- **C** finds a few more keywords and is the fastest on photos, but it
  makes up more: an office, a conference. Its two models do not fit
  together on the card, so writing gets more than twice slower.
- **A** works on 8 GB, but fills most of it and is slower. Its pages for
  Commons are more detailed. Its other texts are not better.

## The results

### Photos

![Bars for each model: minutes and watt-hours for 1,000 photos, expected things found, captions with a mistake](models/photos.svg)

![Table of the results on photos, the best of each row in green](models/photos-table.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:9b` | `qwen3.5:4b` | `qwen3-vl:4b-instruct` |
|---|---|---|---|
| Time per photo | 2.7 s | 2.2 s | **1.8 s** |
| 1,000 photos | 45 min | 37 min | **30 min** |
| Energy per photo (card only) | 135 J | 108 J | **94 J** |
| Energy for 1,000 photos | 38 Wh | 30 Wh | **26 Wh** |
| Expected things found | 51 of 66 | 51 of 66 | **55 of 66** |
| Keywords that are plainly wrong | **0 of 89** | **0 of 87** | 5 of 113 |
| Captions with a plain mistake | **1 of 24** | **1 of 24** | 5 of 24 |
| Answers that failed or were cut | 0 of 36 | 0 of 36 | 0 of 36 |
| Same answer when asked again | **12 of 12** | **12 of 12** | 8 of 12 |

</details>

The mistakes:

- `qwen3-vl:4b-instruct`: the keywords "convention", "office", "desk",
  "scarf" and "cupboard", for photos taken in a sushi restaurant, and
  captions that say the same.
- `qwen3.5:4b`: a maple leaf becomes the leaf of a palm tree, in French.
- `qwen3.5:9b`: the steam of a cup becomes folded paper.

### Texts

![Bars for two models: seconds for each kind of text](models/texts.svg)

![Table of the results on texts, the best of each row in green](models/texts-table.svg)

<details>
<summary>The same numbers as text</summary>

| | `qwen3.5:9b` | `qwen3.5:4b` |
|---|---|---|
| A post | 1.1 s | **0.7 s** |
| The line of a memory | 1.0 s | **0.6 s** |
| A translation | 1.3 s | **0.8 s** |
| A sentence in the address bar | 2.4 s | **1.8 s** |
| Sorting 10 keywords | 3.1 s | **2.0 s** |
| A page for Commons, in 3 languages | 12 s | **6 s** |
| Keywords put in the right branch | 39 of 40 | **40 of 40** |
| Sentences of the address bar fully understood | 5 of 8 | **7 of 8** |
| Answers that failed or were cut | 0 of 34 | 0 of 34 |

</details>

- **Posts**: both write short and simple ones. Both sometimes add what
  nobody told them, such as "this morning".
- **Translations**: French is good with both. Both make small mistakes in
  German. In Dutch, `qwen3.5:4b` is good and `qwen3.5:9b` is not.
- **Address bar**: both forget the snow in "best pictures of dogs in the
  snow". `qwen3.5:9b` also takes a beach for the name of a place, and
  forgets a birthday.
- **Commons**: `qwen3.5:9b` gives more categories and longer descriptions.

### Memory on the card

![Bars of the memory each choice needs, against the 8 GB of the card](models/memory.svg)

<details>
<summary>The same numbers as text</summary>

| | Memory of the card in use for the work of *rangée*, at most |
|---|---|
| **A**: `qwen3.5:9b` | 6.3 GB |
| **B**: `qwen3.5:4b` | **3.9 GB** |
| `qwen3-vl:4b-instruct` alone | 4.2 GB |
| **C**: both models loaded | 6.7 GB, and it is not enough |

</details>

The two models of **C** need 4.2 + 3.9 = 8.1 GB. To make them fit, Ollama
puts about 40 % of `qwen3.5:4b` in the memory of the computer. It then
writes 26 tokens per second instead of 63.

### Power and heat

All three use the card fully: 45 to 50 W while they work, which is the
usual limit of this card, against 7 W at rest. The card stays at 65 °C or
less. What changes the energy used is how long the work takes.

### All the analyses of 1,000 photos

| Work | Time | Energy | What was measured |
|---|---|---|---|
| Quality, look-alikes and faces | 10 min | 6 Wh | the whole laptop |
| Reading text | 25 min | 15 Wh | the whole laptop |
| Describing with `qwen3.5:4b`: the graphics card | 37 min | 30 Wh | the card |
| Describing: the rest of the laptop | the same 37 min | about 17 Wh | estimated |
| **In all** | **about 1 h 15** | **about 70 Wh** | |

- The first two do without Ollama: **21 Wh** in all.
- They were measured on 2026-12-30 on battery, with 48 photos of about 15 MB
  each: 34 W and 36 W for the whole laptop, screen included.
- The same laptop uses 22 to 33 W with nothing to do. Most of these 21 Wh are
  so used in any case while it is on.
- The estimate takes the average of the laptop at rest, 28 W, for 37 minutes.

### Many photos

- **One after the other**, as *rangée* does: 36 photos in a row with each
  model, without a failure and without slowing down.
- **Several in one question**: three photos at once work with all three
  models, which described each photo rightly and in order. *rangée* does not
  do this: one photo per question keeps the memory low, and a photo that
  fails does not spoil the others.

### Starting

The first photo takes 3 to 5 seconds more, the time to load the model. *rangée*
asks Ollama to keep it ready for 30 minutes.

## How it was measured

- **Computer**: a laptop on mains power, with an NVIDIA GeForce RTX 5050
  Laptop GPU (8 GB), an AMD Ryzen AI 7 350 and 32 GB of memory, on Linux,
  with Ollama 0.40.26. The models are the ones Ollama gives by default
  (Q4_K_M).
- **Questions**: those of *rangée*, with its settings: pictures of 1024 pixels,
  no reasoning, temperature 0.
- **Photos**: 12, each asked about in English, in French, then in English
  again. Six were taken in a sushi restaurant and are private. Six are
  wallpapers of Ubuntu: a forest, a leaf, an aurora, stars, a storm and a
  drawing of a cup.
- **Expected things**: a list of 4 to 7 things to find per photo, written
  before the models were asked. Only the keywords *rangée* keeps are counted.
- **Power**: that of the graphics card, read five times a second. The rest
  of the computer is not counted, but in the table of all the analyses.

## Limits

- Twelve photos are few, and half of them show the same place. A difference
  of four things out of 66 is small.
- The captions, posts and translations were judged by reading them once, not by
  several people.
- Longer runs, of hundreds of photos, were not tried.
- Another card, or another version of Ollama, gives other numbers.

In the coloured tables, green is the best of the row, yellow is up to half as
much again, and red is further. `docs/draw-models.py` draws the pictures.
