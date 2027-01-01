
# *rangée*

*One photo software to import, sort, share, back up. Running on your laptop only.*

<img src="rangee.svg" width="24" alt="rangée">

> *rangée* \\ʁɑ̃.ʒe\\  
> French. Feminine singular past participle of *ranger* (arrange things in a specific order).  
> 1. Arranged in rows.  
> 2. Ordered.  
> 3. Characterized by temperance.

<img src="bowerbird-animation.svg" width="310" alt="The mascot of rangée: a black bird that picks up photos and puts them on a pile">

*rangée* is meant to replace online photo services with something you own. It
takes photos (JPEG, HEIF and raw) and videos out of a memory card, a folder, a
phone or a camera, files them in a library of yours, proves every copy, and
lets you sort, annotate, find and share them.

*rangée* was developed with the help of generative AI.

![rangée, what it takes in, where it keeps photos and what it works with](docs/en/overview.svg)

## 🎯 The goal

- **All the features of the usual photo management websites.** Importing,
  albums, search, faces, places, memories, sharing, backup: what you are used
  to there, *rangée* aims to give you on your own computer. What comes next is
  in the [roadmap](#️-roadmap).
- **Local first.** Your photos live on a disk of yours. *rangée* needs no
  account, no subscription and no server to file, browse, sort and annotate
  them.
- **Three copies, two kinds of storage, one elsewhere.** The [3-2-1
  rule](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule): your library,
  a readable copy of it on another disk or a NAS, and an encrypted backup on
  S3-compatible storage that you rent or run yourself, or on a server by SFTP,
  FTPS or FTP, such as the one of your website. You say of each album whether
  it goes to each copy and each backup; an album goes whole or not at all. The
  copies and the backups are brought up to date when you ask. A backup is
  restored to an empty folder, all of it or some albums, each file checked. You
  can also browse it, and bring back only the photos you miss.
- **Sharing is apart from storage.** Chosen photos are sent to places where
  others see them: an Immich server, Pixelfed, or a web page anyone can open
  with its link; Wikimedia Commons is planned. Such a place holds copies to
  show: it is neither a library of yours nor a backup.
- **Local AI.** Rating, look-alikes, faces and captions are worked out on
  your computer. No photo is sent to an AI service, unless you let an AI
  assistant of your own look at them.

**Copies and backups work with albums. Sharing works with photos.**

![Where your albums are: libraries, copies, backups and shared photos](docs/en/places.svg)

| | What you can send |
|---|---|
| **Copy** in another library, by Sync | Whole albums only |
| **Backup** on S3 or FTP | Whole albums only |
| **Sharing** on Immich, Pixelfed or a web page | Any photos: one, several, or a whole album |

**An album is in one library, and on its copies. You can open several libraries
at once.**

| | Your new photos go there | You see, change and share its albums |
|---|---|---|
| **Import library**, only one | Yes | Yes |
| **Open library**, as many as you want | No | Yes |
| **Synced copy** of a library | No: Sync fills it | Once you open it in place of its original |
| **Locked** library | No | You see and share them, nothing changes |
| Library **not connected** | No | No, but a search tells what it holds |
| **Online backup** | No: Back up now fills it | No: you browse it, or restore it |

You choose album by album. There is no group of albums to copy or to back up
as one: each album has its own choice, for each copy and each backup.

## 🏠 Why it matters that all is local

**The faces of your family, your relatives and your friends are never sent to
big tech.** Face recognition runs on your computer, and so do all the analyses
of *rangée*. None of your photos, nor the names you give to faces, leaves your
laptop unless you decide it: when you share photos, back them up, or let an AI
assistant of your own look at them. What stays with you cannot be used to feed
any AI model.

- **Your data stays yours, and yours only.** Your photos, the names of the
  people on them and the places you go are on your own disks. No company reads
  them, sells them or trains an AI on them.
- **No data breach at *rangée*.** *rangée* has no account and no server that
  holds your photos: there is nothing there to steal. The little that goes
  over the network is told under [Privacy and the
  network](docs/en/rangee.md#privacy-and-the-network).
- **You still have backups.** Local does not mean a single copy: with the
  3-2-1 rule, one copy is away from home. The online backup is encrypted
  before it leaves, and who stores it cannot read it.
- **Small AI models, not huge ones.** Those that find faces and read text
  weigh about 70 MB. An LLM, if you want one, weighs a few gigabytes. They
  run on your computer, not in a data centre, work without a network, and
  nothing is paid per photo.
- **Little electricity.** On the laptop we measured, all the analyses of
  1,000 photos take about 80 Wh: 6 for quality, look-alikes and faces, 15
  for reading text, and about 61 for the LLM that describes them. That is a
  10 W bulb lit for 8 hours. [How it was
  measured](docs/models.md#all-the-analyses-of-1000-photos)

The AI is of two kinds: small models inside *rangée*, and an LLM that runs in
Ollama. You choose what it may do, among four choices. If you want no AI, one
click in the settings disables all of it. An AI assistant of your own, which
often runs on the computers of a company, sees your photos only if you let it.

![What AI does in rangée, depending on your choice](docs/en/ai.svg)

## 🕊️ Your freedom

*rangée* is free software, under the GNU GPL, version 3 or later. You have the
right to:

- **use it**, free of charge, as much as you want and for anything;
- **study it**: all its source code is public;
- **modify it** as you want;
- **distribute it**, and your modified versions too, as long as you give the
  source code and respect the GPL. Those who receive it then have the same
  rights as you.

What the licence asks in return is told under [Licence](#️-licence).

## 💬 Your feedback

Your feedback matters: open source is all about what its users say. But this
project is made for free, and nobody funds it. Please keep that in mind when
you write.

[Write your message on GitHub](https://github.com/benjaminbellamy/rangee/issues/new)

- All ideas are welcome: none is bad.
- Feel free to write a pull request.
- Aggressive messages are deleted without any warning.
- AI-generated messages about a security issue are ignored, unless they come
  with a complete fix, verified by a human.

## 💡 Why it is made this way

- **Why not an online photo service.** Privacy: photos and faces are not read by a
  company. Control: a service can change, close or lock an account, while
  plain folders stay. Cost and size: raw files and videos are large.
  Workflow: raw files, darktable and sharing elsewhere do not fit there.
- **Why every copy is read back and compared.** A bad copy or a dying disk
  loses photos without a word. A card is erased only of what is proven
  copied, and a file that changes years later is found.
- **Why each folder stands alone, with its own database.** So that it
  outlives *rangée*, can be copied anywhere with all that is known of it,
  and so that one broken database never loses the whole library.
- **Why it measures the quality of photos.** To help you sort when there are
  many. After a burst, or a day with hundreds of photos, ten pictures may look
  the same. *rangée* groups them, puts the best first, and shows which are
  blurred, too dark or with closed eyes, so you do not open them one by one.
  It only helps: it throws nothing away, and you choose.
- **Why what you say goes in XMP files.** darktable and others read and
  write them, they stay readable without *rangée*, and they travel with the
  photo.
- **Why nothing is computed unless you ask.** It heats the computer and
  drains the battery, it is only worth it on photos you keep, and you know
  what runs.
  One light exception: new keywords are sorted into their tree by
  themselves; the model you chose for descriptions is asked only about the
  words *rangée* does not know.
- **Why photos are marked before they go to the trash.** To sort a big shoot
  fast. With hundreds of photos to go through, you mark those you do not
  want without stopping to be sure of each. Then you think again: marked
  photos stay in place, greyed, and one key takes the mark back. You move
  them to the trash all at once, when you are sure, and from there they can
  still be restored.

It is at an early stage: version 0.1.0, developed and tested on Linux only.

## ✨ What it does

![A cloud of the features of rangée](docs/en/features.svg)

- Imports from a memory card, a folder, or a phone or camera plugged by USB,
  and verifies every copy by checksum. A phone or camera that shows up as a
  regular disk is read like a memory card. One that does not is read through
  [PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).
- Shows what is left to import as one line per event: what was taken at
  one place, even past midnight.
- Files photos by date and album in a library of yours, each folder standing
  alone with its own database and checksums.
- Opens several libraries at once, and shows their albums together. One of them
  receives your new photos: you choose which.
- Starts a new library when the disk is full, and still knows what was already
  imported.
- Moves photos to an album of another library, once each copy was checked.
- Browses by album, date, place, keyword, person, camera and lens, with a
  map, a cloud of the keywords and a search field.
- Shows a ruler of the dates beside the photos: it tells where you are and
  when you took many photos, and a click goes to a date.
- Moves photos from an album to another, or to a new one, and can undo it.
- Filters the photos of a page by rating, label, camera, lens, keyword or
  person.
- Marks videos, plays them, and finds or hides them.
- Lets you rate photos with one click, from one to five hearts, and give
  them colour labels, titles, captions and keywords.
- Analyses photos, all on your computer: gives its own rating, in sparkles
  beside yours, groups those that look alike, finds faces, reads the text on
  photos, and writes titles, captions and keywords with the help of Ollama.
  All of the AI, or only Ollama, can be turned off.
- Shows on the photo the eyes and the smiles it measured, in red, yellow or
  green.
- Finds a photo by what is written on it: a sign, a menu, a poster. No LLM
  is needed for that.
- Keeps to one word for one thing: described photos get keywords of a fixed
  list, shown in your language and written in English in the files.
- Files keywords in a tree by itself, and lets you move them.
- Shows a photo on the whole screen, compares photos side by side, and
  throws away in two steps.
- Plays photos as a slideshow: one by one, slowly moving towards the faces,
  or as a sliding mosaic.
- Puts the best photos of an album or a memory, or those you selected, in one
  picture: a mosaic with a title, never cut through eyes or a smile. To print,
  send, or save in an album.
- Puts right the photos of anamorphic lenses when showing and sharing
  them, without changing the files.
- Finds the photos that name the wrong lens, when the camera knew nothing
  of it, and suggests the right one.
- Opens photos in darktable and other programs, and reads and writes XMP
  files.
- Runs your own scripts, in Lua, on the photos you select, after an import or
  from a terminal. The changes are always listed first.
- Has an editor for these scripts, with a tree of all they can use. A script is
  tried on your photos without changing them, and an LLM can write, correct or
  explain it.
- Lets your AI assistant look at your photos over MCP, and propose changes
  you agree to or not. Off at first: you choose what it sees.
- Copies photos to the clipboard, as files or as a smaller JPEG, with or
  without its metadata.
- Shares chosen photos on an Immich server, or in a post on Pixelfed, at the
  size and the JPEG quality you choose.
- Shares an album as a web page, which opens in any browser without an account,
  until you stop it. The photos go to an S3 storage, or to the server of your
  own website by SFTP, FTPS or FTP.
- Changes an album already shared as a web page, its title, its address or its
  photos, even while the library that holds them is away.
- Writes a licence and the name of the author in the shared copies, if you ask
  for it. The name is the one your camera wrote in the photo, or yours when
  there is none.
- Writes a text on the shared copies, such as “Draft” or your name: you choose
  its position, font, size, colour and opacity.
- Hides an invisible watermark in the shared copies, if you want. Give *rangée*
  a copy of your photo found on a website: it tells which photo it is, and
  where and when you shared that copy.
- Keeps a second copy of each library, on another disk or a NAS, in sync when
  you ask. You say of each album whether it goes to each copy; an icon shows
  whether it is there.
- Remembers the albums of all your libraries, even those that are not
  connected: they stay in the list, in grey, with small pictures, the libraries
  that hold them, and whether they follow the 3-2-1 rule.
- Locks a library, if you ask: its photos can be seen and shared, but nothing
  in it can be changed or deleted by mistake.
- Copies an album to another library, and deletes one from a single library,
  once its photos were checked in another, or from everywhere.
- Backs up the albums you choose, encrypted, to one or more S3-compatible
  storages or servers (SFTP, FTPS, FTP). One storage holds the backups of all
  your libraries. Each album has its own choice for each backup, and an icon
  shows how its backup stands.
- Shows the photos of a backup without restoring it, as they were on the day
  you choose, and brings back to their album those deleted by mistake.
- Keeps all your accounts online on one page, several of the same kind if you
  want: S3, SFTP, FTPS, FTP, Immich, Pixelfed. Each is tried before it is
  added, and one storage can serve both to back up and to share.
- Estimates what each S3 storage, and each album on it, costs in a month. For
  storages at OVH, it also reads what they really cost, and shows it on the
  home page.
- Sorts the albums of the left panel by date, by name, by number of photos
  or by the average of your hearts, up or down.
- Shows all the albums in one table, with their dates, their size, their
  copies and their backups.
- Brings home the photos of a trip from the laptop, only what is new, with
  all that was said and done of them.
- Empties the laptop for the next trip, once each photo is proven to be in the
  library at home, and remembers what it held.
- Verifies all the open libraries, one of them or one album, and reports on the
  health of a disk.
- Tests how fast a disk or a memory card is, and tells when it has become much
  slower.
- Tells you, behind a bell, what went wrong, which copies and backups are late,
  which disks are nearly full, which albums have long been shared as a web
  page, and when photos are shared or a long task is done.
- Shows there too the messages of its website: a new version, something
  important. They are read once a day, nothing is sent about you, and a
  switch turns this off. The photo challenge of Wikimedia Commons is told
  once a month, with a switch too.
- Brings back a few old photos each day: a year ago, someone over the years,
  people often together, a trip, a season. They open as a slideshow. No AI
  picks them, and you can hide a memory or a person.
- Tells on its home page how many photos all your libraries hold, whether they
  follow the 3-2-1 rule, and how much room is left.

The interface is in English, French, Spanish, German, Italian and Dutch.
Its buttons show icons, text or both, as you prefer. What is planned is
already shown at its place, greyed and marked "later".

### Your own scripts

A script does the same thing to many photos. It is a few lines in
[Lua](https://www.lua.org), a small language, and *rangée* comes with three
examples. Whatever it asks for, you see the list of the changes before
anything is written.

You write it in *rangée*, in an editor that explains every word a script can
use. If you enabled the LLM, say in your own words what the script should do:
it writes the script, and you accept it or not.

A script can also ask the LLM about each photo, and use the answer. This one
gives the keyword "dog" to the photos that show a dog:

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

![What a script can do in rangée, and how](docs/en/scripts.svg)

All of it on two pages: the
[cheat sheet](docs/en/lua-cheatsheet.md), also
[as a PDF to print](https://github.com/benjaminbellamy/rangee/raw/main/docs/en/lua-cheatsheet.pdf).
The [Lua reference](docs/en/lua-reference.md) explains every word a script can
use, with an example. The application shows it too, beside its manual, in its
six languages.

### Your AI assistant, over MCP

If you talk to an AI assistant, it can look into *rangée* to answer you. They
speak through [MCP](https://modelcontextprotocol.io), a common language
between assistants and other programs.

**MCP is disabled by default.** No assistant can see anything until you
enable it in the settings.

![How your AI assistant works with rangée, over MCP](docs/en/mcp.svg)

Many assistants send what they see to the computers of a company: you choose
what yours may see, and whether it may propose changes. To keep all of it on
your computer, use a model of Ollama through [OpenCode](https://opencode.ai),
a free assistant that runs in a terminal.

[AI tools for *rangée*](docs/en/ai.md#setting-up-mcp) tells how to set it up,
step by step, what to ask, and what to do when it does not work.

## 🗺️ Roadmap

What is planned and not built yet, roughly in this order:

- **Sharing on Wikimedia Commons**, with all that Commons asks for: a unique
  title, subjects, captions and descriptions in several languages,
  categories, licence. A subject that Wikidata lacks is created there.
- **Music for the slideshows**, under Creative Commons licences.
- **macOS and Windows** versions.
- **Help with Ollama**: install it from *rangée* and fetch a model that can
  look at pictures.
- **The features YOU need**: this is free software, so [tell
  us](https://github.com/benjaminbellamy/rangee/issues/new), or write them.

## 📖 Documentation

[docs/en/rangee.md](docs/en/rangee.md) explains what *rangée* is for, a typical
workflow, every feature, how photos are filed in the library, what goes over
the network, and what works in which package. Its part "Without *rangée*" lists
the commands that read a photo folder with common tools (`sha256sum`,
`sqlite3`, `exiftool`), no *rangée* needed.

[docs/en/ai.md](docs/en/ai.md) tells how to install the AI programs *rangée*
can work with, and how to set them up: Ollama, its models, OpenCode and MCP.

Both are also written in [German](docs/de/rangee.md),
[Spanish](docs/es/rangee.md), [French](docs/fr/rangee.md),
[Italian](docs/it/rangee.md) and [Dutch](docs/nl/rangee.md), and the
application shows those of its language. `docs/draw-diagrams.py` draws
the diagrams of each language. `docs/write-lua-reference.py` writes the reference of
the Lua scripts out of what the script editor explains.

## 📦 Dependencies

Package names are those of Debian and Ubuntu.

To build:

- Rust with Cargo, edition 2024.
- GTK 4, 4.22 or later (`libgtk-4-dev`), libadwaita, 1.7 or later
  (`libadwaita-1-dev`), and libshumate, the map library
  (`libshumate-dev`).
- GtkSourceView, 5.18 or later (`libgtksourceview-5-dev`), for the editor of
  scripts.
- libheif, 1.20 or later (`libheif-dev`), to read HEIF photos.
- libgphoto2 (`libgphoto2-dev`), to import from phones and cameras by USB,
  and libclang with its own headers, which the build uses to read it (on
  Ubuntu, `libclang-common-21-dev` was missing).
- SQLite (`libsqlite3-dev`), for the databases.
- GStreamer (`libgstreamer1.0-dev` and `libgstreamer-plugins-base1.0-dev`),
  to read the first frame of videos.
- `msgfmt`, from `gettext`, which compiles the translations, and
  `glib-compile-resources`, which comes with the GTK development files.

To run, besides the libraries above:

- `libheif-plugin-libde265`, to read the HEIF photos that cameras and
  phones make. With `libheif-plugin-jpegdec` too, their small pictures are
  made much faster.
- GStreamer with `gstreamer1.0-plugins-good` and `gstreamer1.0-libav`, to
  show and play videos.

For some features only:

- [Ollama](https://ollama.com), to describe photos, and to write posts,
  keywords and scripts: see [which model to choose](#ollama-and-its-models).
- [darktable](https://www.darktable.org), to develop raw files and to
  render photos it holds edits for.
- `smartmontools` and `pkexec`, for the full health report of a disk.
- A keyring service, such as GNOME Keyring, to keep the keys of the places
  you share on.
- An [Immich](https://immich.app) server or a
  [Pixelfed](https://pixelfed.org) account, to share photos.
- An S3-compatible storage, or a server by SFTP, FTPS or FTP, to back up online
  and to share albums as a web page.
- The network, for the map (OpenStreetMap tiles) and the names of places
  (Nominatim). The documentation lists all that goes over the network.

Rust packages, fetched by Cargo:

- `rangee`: `gtk4`, `libadwaita`, `libshumate`, `gstreamer`,
  `gstreamer-app`, `async-channel`, `chrono`, `gettext-rs`, `oo7`,
  `serde_json`, `sourceview5`, and `glib-build-tools` to build.
- `rangee-core`: `age`, `base64`, `chrono`, `fast_image_resize`,
  `getrandom`, `gphoto2`, `hmac`, `jpeg-decoder`, `jpeg-encoder`,
  `kamadak-exif`, `libc`, `libheif-rs`, `mlua` (it brings Lua 5.4),
  `roxmltree`, `rusqlite`, `russh`, `russh-sftp`, `serde_json`, `sha1`,
  `sha2`, `suppaftp`, `thiserror`, `tokio`, `tract-onnx`, `tract-tflite`,
  `ureq`, `webpki-roots`.
- For the tests: `tempfile`.

`Cargo.toml` and `Cargo.lock` give their versions. The three models that find
faces and the three that read text, in `rangee-core/models`, are compiled
into the program.

To make the packages: `python3`, `dpkg-deb` and `dpkg-shlibdeps` for the
`.deb`; `flatpak-builder`, the GNOME 50 SDK and its Rust and LLVM 21
extensions for the Flatpak.

### Ollama and its models

*rangée* starts with one model for everything, `qwen3.5:4b`, a download of
3.3 GB. [AI tools for *rangée*](docs/en/ai.md) tells how to install Ollama, what
each work asks of a model, and which ones were tried.

Eight of them did all the work *rangée* can ask of an LLM, on 2027-01-01. **This
is not a comprehensive benchmark:** it is only there to give an idea. New models
are published very often, so it is probably already outdated.

![What the models can do: maker, size, memory, abilities, languages and licence of the eight models](docs/en/abilities.svg)

![How the models did: speed, energy, mistakes and memory of the eight models, the best of each row in green](docs/en/results.svg)

- **The computer:** a laptop with an AMD Ryzen AI 7 350 processor, 32 GB of
  memory and an NVIDIA GeForce RTX 5050 graphics card with 8 GB, in “balanced”
  power mode. The energy is that of the graphics card only.
- **A good start:** `qwen3.5:4b` for everything.
- **The fastest:** `lfm3-vl:2b`, but for English only.
- **The best translations:** `ministral-3:8b`.

<details>
<summary>Photos: all the numbers</summary>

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

<details>
<summary>Writing, scripts and the assistant: all the numbers</summary>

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

<details>
<summary>Memory: all the numbers</summary>

| | `qwen3.5:4b` | `qwen3.5:9b` | `qwen3-vl:4b-instruct` | `bonsai-2:9b` | `gemma4:e4b-it-qat` | `ministral-3:8b` | `mimo-v2.6:9b` | `lfm3-vl:2b` |
|---|---|---|---|---|---|---|---|---|
| It needs, for photos | 3.1 GB | 5.6 GB | 3.4 GB | 2.8 GB | 3.1 GB | 5.6 GB | 5.6 GB | **1.6 GB** |
| It needs, for the assistant | 3.7 GB | 6.0 GB | 5.7 GB | 3.4 GB | 3.2 GB | 7.0 GB | 6.0 GB | **1.7 GB** |
| Most in use on the card | 4.5 GB | 7.1 GB | 6.6 GB | 4.3 GB | 4.6 GB | 7.2 GB | 7.1 GB | **2.4 GB** |
| Memory of the laptop, just loaded | 1.7 GB | 1.7 GB | 1.4 GB | 1.6 GB | 3.7 GB | **1.3 GB** | 1.8 GB | **1.3 GB** |
| Memory of the laptop, at most | 7.1 GB | 7.0 GB | 7.5 GB | 7.0 GB | 6.2 GB | 9.6 GB | 7.2 GB | **2.1 GB** |

</details>

[The mistakes, how it was measured, and its limits](docs/models.md)

## 🔨 Build and run

```
cargo run --release -p rangee
```

Options, mostly useful for trying *rangée* without touching your photos:

```
rangee [--card FOLDER]... [--library FOLDER]... [--go PLACE]
rangee --run SCRIPT --on SEARCH [--library FOLDER]
rangee --mcp
```

- `--card FOLDER` treats a folder (which must contain `DCIM`) as a memory
  card.
- `--library FOLDER` treats a folder as a library of *rangée*.
- `--go PLACE` opens on a place, written as in the bookmarks file.
- `--run SCRIPT --on SEARCH` runs a script on the photos a search finds,
  without the window, and asks before it changes anything.
- `--mcp` answers an AI assistant, which starts it by itself.

## 🎁 Packages

Two scripts build packages from the source tree, under `target/`:

```
packaging/build-deb.sh        # target/deb/rangee_0.1.0_amd64.deb
packaging/build-flatpak.sh    # target/flatpak/rangee.flatpak
```

To install one:

```
sudo apt install ./target/deb/rangee_0.1.0_amd64.deb
flatpak install --user target/flatpak/rangee.flatpak
```

Both fetch by themselves what *rangée* needs and the computer lacks: the
`.deb` names the system libraries it uses (GTK, libadwaita, the map library,
the HEIF library and its HEVC reader), and the Flatpak file says where the
GNOME runtime is found (Flathub). The AI models and all the Rust code are
inside the program. The `.deb` is built against the libraries of the
computer that builds it, and installs on that system or a newer one.

The Flatpak build needs `flatpak-builder`, the GNOME 50 SDK and its Rust and
LLVM 21 extensions. The first time, it downloads the crates, and the sources
of the map library (libshumate), of protobuf-c and of libgphoto2, which the
GNOME runtime lacks. What the Flatpak cannot do is listed under "What works
where".

## 🧪 Tests

```
cargo test
```

The tests of the face finder need three portraits that are not in the
repository, because they show real people. Without them the tests of
`rangee-core` do not build. They go in `rangee-core/tests/faces/`, as JPEG
files 1920 pixels wide:

- `DSCF3792.jpg`: two faces, the larger one blurred by movement with the
  eyes down, the other one sharp and on the left.
- `DSCF3822.jpg`: one person alone, sharp, looking at the camera.
- `DSCF3851.jpg`: the same person on the left, smiling more, with another
  person.

The tests hold numbers measured on the original pictures (where the face
is, how wide), so other portraits need these numbers changed.

## 🗂️ Code

- `rangee-core`: scanning, copying, hashing, databases and verification. It
  does not depend on GTK.
- `rangee`: the GTK 4 and libadwaita application.

## ⚖️ Licence

*rangée* is free software, licensed under the GNU General Public License,
version 3 or (at your option) any later version. See [LICENSE](LICENSE).

In simple words (only the [LICENSE](LICENSE) itself has legal value):

- **Four freedoms:** use *rangée* for anything, study how it works and change it,
  share copies, share your changed versions. You may even sell them.
- **A "viral" licence:** if you give or sell a changed version, or a program
  that includes code of *rangée*, all of it must be under the GPL too. What was
  made free stays free.
- **Your obligations, only when you pass it on:** give the source code, or a
  way to get it, keep the licence and the copyright notices, and say what you
  changed. If you only use it, or change it for yourself, you owe nothing.
- **No warranty:** *rangée* comes as it is, without any guarantee.

What is compiled into the program is under licences that allow it: the Rust
packages (MIT, Apache 2.0, BSD, ISC, Zlib, Unicode and the like; LGPL 2.1
for `gphoto2`, which that licence lets a GPL program hold) and the
models that find faces and read text (Apache 2.0). Apache 2.0 goes with
version 3 of the GPL, not with version 2. The words given to described
photos come from [Open Images](https://github.com/openimages/dataset) by
Google (Apache 2.0, annotations [CC BY
4.0](https://creativecommons.org/licenses/by/4.0/)), their translations from
[Wikidata](https://www.wikidata.org) (CC0): see
[rangee-core/keywords](rangee-core/keywords/README.md). The words a
passphrase is drawn from are the English list of BIP 39, as `age` carries it
(MIT or Apache 2.0). The titles of the slideshows and the cloud of keywords are
written in [Montserrat](https://github.com/JulietaUla/Montserrat) (SIL Open
Font License 1.1): see [rangee/data/fonts](rangee/data/fonts/OFL.txt).

The system libraries it uses are under the LGPL (GTK,
libadwaita, libshumate, GtkSourceView, libheif, libde265, libgphoto2), BSD (protobuf-c) or in the
public domain (SQLite). The packages carry the licence texts of all that is
compiled in, gathered by `packaging/third-party-licences.py`: under
`/usr/share/doc/rangee/third-party` for the `.deb`, under
`share/licenses/rangee/third-party` in the Flatpak.

## 🏷️ Names and brands

*rangée* is an independent project. It has no relation with the companies, the
projects and the brands named in its documentation. None of them made it, pays
for it, approves it or answers for it. Their names and brands belong to their
owners, and are only quoted to say what *rangée* works with, what it uses or
what it was tried on:

- **Online services**: [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org),
  [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [GitHub](https://github.com), [Creative
  Commons](https://creativecommons.org).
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
- **Computers and cameras**: [Linux](https://www.kernel.org),
  [Ubuntu](https://ubuntu.com), [Debian](https://www.debian.org),
  [Windows](https://www.microsoft.com/windows),
  [macOS](https://www.apple.com/macos), [NVIDIA](https://www.nvidia.com),
  [AMD](https://www.amd.com), [Fujifilm](https://www.fujifilm.com),
  [Bluetooth](https://www.bluetooth.com).

*rangée* also uses resources made by others. Thank you to their authors:

- **Font**: [Montserrat](https://github.com/JulietaUla/Montserrat), for the
  titles of the slideshows, the mosaics and the cloud of keywords ([SIL Open
  Font License 1.1](https://openfontlicense.org)).
- **Keywords**: the words of [Open
  Images](https://storage.googleapis.com/openimages/web/index.html) by Google
  (Apache 2.0 and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)),
  and their translations from [Wikidata](https://www.wikidata.org)
  ([CC0](https://creativecommons.org/publicdomain/zero/1.0/)).
- **Models that find faces**:
  [MediaPipe](https://developers.google.com/edge/mediapipe/solutions/vision/face_landmarker)
  by Google and SFace by [OpenCV](https://opencv.org) (Apache 2.0).
- **Models that read text**: PP-OCRv5 by
  [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (Apache 2.0).
- **Maps and names of places**: © the contributors of
  [OpenStreetMap](https://www.openstreetmap.org/copyright)
  ([ODbL](https://opendatacommons.org/licenses/odbl/)).
- **Words of the passphrases**: the English list of [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
