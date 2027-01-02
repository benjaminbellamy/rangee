# *rangée*

Your own photo software to import, sort, share, back up. Running on your computer only.

![The mascot of rangée](../../bowerbird.svg)

## Contents

- [What *rangée* is for](#what-rangée-is-for)
- [Words used here](#words-used-here)
- [Getting started](#getting-started)
- [A typical workflow](#a-typical-workflow)
- [Your libraries](#your-libraries)
- [Copies of a library](#copies-of-a-library)
- [Bringing home the photos of a trip](#bringing-home-the-photos-of-a-trip)
- [Accounts](#accounts)
- [Backing up online](#backing-up-online)
- [Importing](#importing)
- [Tasks, and quitting while they run](#tasks-and-quitting-while-they-run)
- [Messages](#messages)
- [Memories](#memories)
- [Browsing](#browsing)
- [Sorting photos](#sorting-photos)
- [What *rangée* works out of photos](#what-rangée-works-out-of-photos)
- [People](#people)
- [Places and the map](#places-and-the-map)
- [Cameras](#cameras)
- [Searching](#searching)
- [Other software](#other-software)
- [Scripts](#scripts)
- [Letting an AI assistant in](#letting-an-ai-assistant-in)
- [Sharing on Immich](#sharing-on-immich)
- [Sharing on Pixelfed](#sharing-on-pixelfed)
- [Sharing an album as a web page](#sharing-an-album-as-a-web-page)
- [Licence, text and watermark on shared photos](#licence-text-and-watermark-on-shared-photos)
- [Verifying, and the health of disks](#verifying-and-the-health-of-disks)
- [How photos are filed in the library](#how-photos-are-filed-in-the-library)
- [Privacy and the network](#privacy-and-the-network)
- [Settings](#settings)
- [Keyboard](#keyboard)
- [What works where](#what-works-where)
- [Not there yet](#not-there-yet)
- [Names and brands](#names-and-brands)

## What *rangée* is for

![rangée, what it takes in, where it keeps photos and what it works with](overview.svg)

*rangée* is meant to replace online photo services with something you own: one
program that imports, sorts, shares and backs up, and that runs on your own
computer, with no account and no subscription.

![A cloud of the features of rangée](features.svg)

*rangée* is not an online service (SaaS), and there is no server to install,
none at all. Install it on your computer: that is all. Only if you want an
online backup, or to share an album as a web page, give it the keys of **your**
S3 bucket, or the login of **your** FTP server. You rent them from the company
you choose, or run them yourself. No server of *rangée* ever holds your photos.

The encrypted backup goes to your own S3-compatible storage, that you rent or
run yourself, or to your server by SFTP, FTPS or FTP, such as the one of your
website. An album can be shared as a web page through the same places. With your
library, a synced copy on a second disk or a NAS, and that backup elsewhere,
your photos follow the [3-2-1
rule](https://en.wikipedia.org/wiki/Backup#3-2-1_backup_rule): three copies, on
two kinds of storage, one of them away from home.

*rangée* takes the photos out of a memory card, a phone or a camera, puts them
in a library of yours, proves that each copy is the same as its original, and
then helps you find, sort and share them. A phone or a camera that shows up as
a regular disk is read like a memory card. One that does not is read through
[PTP](https://en.wikipedia.org/wiki/Picture_Transfer_Protocol).

It rests on a few choices:

- **Your photos stay yours, and stay readable.** They are ordinary files in
  ordinary folders, named by date and album. Nothing needs *rangée* to be
  opened, moved or checked.
- **A copy counts only once it is proven.** Each file is read back from the
  library and compared with its original before *rangée* says it is imported,
  and before anything is deleted from the card.
- **The library is complete on its own.** Everything *rangée* knows about your
  photos is kept in the library, beside them. The computer keeps only
  preferences and, for the home page, a few small pictures and the numbers of
  your libraries. Plug its disk into another computer and everything is there.
- **Originals are never changed.** What you say of a photo goes in a small
  standard file beside it.
- **It works without the internet.** On a train, on a plane or in the middle of
  nowhere, *rangée* imports, checks, browses, searches, sorts, finds faces,
  writes captions and copies to another disk, with no connection at all. Only
  online backup and online sharing need one, of course. Even the map of the
  world and the names of towns come with *rangée*. An LLM is downloaded once,
  then works offline.
- **Nothing leaves the computer unless you ask.** Faces, quality and
  descriptions are worked out on your computer. The exceptions are named
  under [Privacy and the network](#privacy-and-the-network).
- **Nothing is deleted behind your back.** Photos go to a trash you can
  take them back from; emptying it is the only way *rangée* deletes a photo.

*rangée* is at an early stage: version 0.1.0, developed and tested on Linux.

### Why it matters that all is local

- **Your data stays yours, and yours only.** Your photos, the faces of your
  family and friends and the places you go are on your own disks. No company
  reads them, sells them or trains an AI on them.
- **No data breach at *rangée*.** *rangée* has no account and no server that
  holds your photos: there is nothing there to steal. The little that goes
  over the network is told under [Privacy and the
  network](#privacy-and-the-network).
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
  measured](https://github.com/benjaminbellamy/rangee/blob/main/docs/benchmark.md#all-the-analyses-of-1000-photos)

### Your freedom

*rangée* is free software, under the GNU GPL, version 3 or later. You have the
right to:

- **use it**, free of charge, as much as you want and for anything;
- **study it**: all its source code is public;
- **modify it** as you want;
- **distribute it**, and your modified versions too, as long as you give the
  source code and respect the GPL. Those who receive it then have the same
  rights as you.

## Words used here

- **Library**: the folder that holds your photos. It can be on your
  computer, on an external disk or on the network.
- **Open library**: a library whose albums you see and change. Several can be
  open at once.
- **Import library**: the open library your new photos go to. There is only
  one.
- **Synced copy**: a library that holds the albums of another one. **Sync**
  brings it up to date.
- **Source**: where photos come from: a memory card, a phone or a camera
  plugged by USB, or any folder.
- **Album**: a named group of photos, which is a folder in the library. Photos
  without an album are filed by day.
- **Photo**: a picture with all its files. A raw file and the JPEG of the
  same name are one photo.
- **Checksum**: a fingerprint of a file's content. Two files with the same
  checksum are the same.
- **Trash**: a hidden folder where removed photos wait until you empty it.
- **Tasks**: the panel at the bottom of the window that shows what *rangée*
  is doing, did, and has waiting.

### Copies and backups take albums, sharing takes photos

![Where your albums are: libraries, copies, backups and shared photos](places.svg)

- **A copy in another library takes albums.** All the photos of an album go
  there, or none of them.
- **An online backup takes albums.** All the photos of an album go there, or
  none of them.
- **Sharing takes any photos.** One photo, several, or a whole album.

You choose album by album. There is no group of albums to copy or to back up
as one: each album has its own choice, for each copy and each backup. To keep
a photo out of a copy or of a backup, move it to another album.

One name is one album over all your libraries. *rangée* refuses to make an
album with the name of another one, even when its library is not connected: it
tells which library has it. When two libraries that never met each have an
album of one name, with other photos, a message asks you to rename one of them.

## Getting started

The first time it opens, *rangée* shows **Getting started**: nine steps that
help you begin. You can skip any of them, leave at any moment, and open it again
from the menu at the top right or from the home page.

The steps, in order:

1. **Welcome**: what *rangée* does.
2. **Ollama**: it is needed only for titles, captions, keywords, posts and
   scripts written for you. The step says whether it is there, and can install
   it. See [Installing Ollama](ai.md#installing-ollama).
3. **A model**: eight to choose from, with their size and what each is good at.
   One is enough.
4. **The detailed map**: a rough map is already there. The detailed one is of
   use only if your photos hold their position. See [Places and the
   map](#places-and-the-map).
5. **Music** for the slideshows.
6. **Your library**: start one, then import your first photos.
7. **What *rangée* then does by itself**: quality, look-alikes, faces.
8. **Copies and backup**, so that no photo is ever lost.
9. **Sharing**, if you want to.

Nothing is downloaded until you press a button. A download goes on while you
read the next steps: it is shown in the Tasks panel, where you can stop it. Only
the installation of Ollama cannot be stopped.

## A typical workflow

![A typical workflow](workflow.svg)

1. Plug in the memory card, and the disk of the import library.
2. On the Import page, tick the days to import and name an album for the
   ones that go together.
3. Press Import. Each file is copied and verified; then, if you asked, the
   card is emptied of what was verified.
4. *rangée* works out the quality of the photos, groups those that look
   alike, finds faces, and can write captions, as ticked on the Import
   page.
5. Open the album. The look-alikes stand together in a frame: click its mark
   to select them, compare them side by side, and mark the bad ones for the
   trash.
6. Give stars, colour labels, a title, a caption and keywords. Name the
   people.
7. Develop the raw files in darktable or another program; *rangée* shows the
   edited copy.
8. Share the chosen photos on your Immich server, on Pixelfed, or as a web page.
9. Now and then, verify the libraries: every file is read again and compared
   with its checksum.

## Your libraries

The home page lists the libraries *rangée* knows, the sources plugged in, and
the sharing place once one is set.

- **Open a library…** asks for a folder. If it is a library of *rangée*, it is
  opened. If not, *rangée* asks whether to keep your new photos there: it then
  creates a hidden `.rangee` folder in it, changes nothing else that is already
  there, and this library becomes the import library.
- A library's card says first what it is: **This computer**, **External disk**
  or **NAS**; then its state: import library, open library, synced copy,
  connected but not open, not plugged in, not connected; and whether it is
  locked. It says so when the library is away too, with what to do to see its
  photos. **Connected, no *rangée* photos here** means that the disk is there,
  but holds no library.
- The switch on a library's card opens it, beside those already open: you then
  see the albums, dates, places and people of all of them together. Turning it
  off closes the library. This changes nothing in it and does not eject its
  disk.
- **Import here**, on the card of an open library, sends your new photos there
  from then on. If you close the import library or unplug its disk, no other
  takes its place: *rangée* never chooses for you.
- The card of a library shows the size and the free room of its disk, its
  latest photos, and its health. Under it, **Open**, **Import** or **Import
  here** do the usual things. **More** holds the rest: its health reports,
  **Close this library**, or removing it from the list (nothing in the library
  is deleted). The pictures stay on the card, in grey, while the library is not
  connected.
- A network folder must first be connected in the file manager; *rangée* can
  then connect it again with a click. It is slower, and its databases can
  be damaged if the connection drops while *rangée* writes.
- While *rangée* works in a library it leaves a mark there that names the
  computer. A library marked by another computer is not opened by itself:
  *rangée* tells which computer and since when, and asks before using it
  anyway. This keeps two computers from working on the same network folder at
  once.

### What each library can do

- **Import library**: you see, change, share and back up its albums, and your
  new photos go there.
- **Open library**: the same, without the new photos.
- **Synced copy**: **Sync** fills it. You can open it in place of its
  original.
- **A library that is not connected**: its albums stay in the list, in grey. A
  search tells which library has them.
- **A library you locked**: you see, share and back up its albums, but nothing
  in it changes. See [Locking a library](#locking-a-library).

An online backup is not a library: it is never opened, only
[browsed](#browsing-the-backup) and [restored](#restoring-the-photos), whole or
in part.

The memories and your AI assistant look at the import library only.

Each library also carries the list of the albums of your other libraries, with
four small pictures of each, but never your keys nor your passwords. On a new
computer, open the library you used last: *rangée* then knows them all.

### Starting a new library

When your disk is nearly full, press **Start a new library…** on the home page
and choose an empty folder on the new one. Your new photos go there from then
on. The old library stays open, and nothing is copied: its albums stay where
they are.

The folder must be empty. It can be a whole disk: what the system puts there by
itself, such as its trash or `lost+found`, does not count.

An album is in one library only. To go on with an old one, give the new one
another name, such as “Family 2027” after “Family 2026”.

### Moving photos to another library

When both libraries are open, select the photos, press **Move**, and choose an
album of the other library. The photos are copied there and checked. The first
ones then go to the trash of the album they leave.

### Locking a library

You can lock a library to protect it: it is then only looked at, and no mistake
can change it. *rangée* never locks one by itself. Lock an old library that is
full, or one you lend: tick **Lock this library** in the **More** menu of its
card, on the home page; untick it to unlock it. The card says **Locked by you**
meanwhile.

- Nothing can be added, moved, renamed, marked, moved to the trash or deleted.
  Hearts, captions, keywords, people and places stay as they are. *rangée* says
  that the library is locked when you try.
- You can still look at the photos, search, verify the files, back up and
  share. Of a shared photo, its link alone is written in the library.
- Sync is refused when one of the two libraries is locked.
- Photos waiting to be analysed wait until the library is unlocked.
- The lock is kept in the library: it holds on any computer. It does not stop
  other programs, nor the file manager.

### The numbers of the home page

The tiles at the top of the home page tell where your photos stand. Press
one to see more.

- **3 copies, 2 kinds of disk, 1 somewhere else** are the three parts of the
  3-2-1 rule. Green: all your photos follow it. Red: none does. Yellow: some
  do, and *rangée* tells how many albums follow it whole, such as **1 of 3
  albums**; or how many photos do not, when they are in no album or not in the
  open libraries. Two folders of the same disk count as one copy, and a sharing
  place is not one.
- The encrypted backup online counts as a copy kept somewhere else, on a
  kind of disk of its own. Photos not sent yet turn the rule yellow.
- *rangée* cannot know where a disk is kept. To say it, tick **Kept somewhere
  else** in the **More** menu of its card.
- **Photos** counts the photos of the open libraries; then those you can reach
  now, in all the libraries that are connected; then all those *rangée* knows,
  also in the libraries that are away. Each photo counts once, however many
  copies it has.
- **Free** is the room left on all your disks, with what your photos take and
  what other files do.
- **online storage** is what your storages at OVH really cost, this month so
  far and the month before. The tile is there only once *rangée* could read
  it: see [What it really costs](#what-it-really-costs).
- Albums, cameras, lenses, countries, faces and keywords are those of the open
  libraries.
- A press on the 3-2-1 tile tells how many photos lack a copy, and one on
  **Free** gives the room in detail. **Photos** opens the Timeline, faces
  open the People page, and the others show their section of the left panel.
- A card **Trash** beside the first library shows four of the photos of the
  open libraries that are marked for the trash or in the trash of their album.
  It tells how many there are, how many albums have photos in the trash, and
  what room they take, or that the trash is empty. Its button is the next step:
  **Move all to trash**, then **Empty the trash…**, which asks first. **Unmark
  all** and **Restore all** are under **More**. A press on the card shows all
  the photos in the trash.
- A press on an open library opens the album you last looked at there.
- A card **Shared albums** stands for each account you share albums from as
  a web page. It shows four of their photos, and tells how many albums and photos
  are there. A press on it lists them.
- A place that holds nothing says so. A question mark means that *rangée* does
  not know its photos, and the card tells why.

For the libraries that are not connected, the numbers are those of the last
time they were. *rangée* keeps them on your computer, and removes them when you
remove the library from the list.

## Copies of a library

A copy is a second library, or a folder on a NAS, that holds the same albums
as one of your libraries, its original: the same folders, readable without
*rangée* like the first. Nothing moves between the two by itself: you ask for
each sync.

- **Make a synced copy…**, on the home page, asks for an empty folder. With
  several libraries open, it first asks which one to copy: a copy is that of
  one library only. **Copy everything** copies all the albums at once, and at
  each sync those you make later. **Choose the albums** copies nothing yet: you
  say first which ones.
- The card of a copy says **Synced copy**. It tells what a sync would do:
  files to bring, files to move to the trash, things said of photos to carry;
  or that it is the same as its original.
- **Sync**, on that card, starts a sync. It runs as a task, shows its progress
  and can be stopped; what is left is done the next time. **Back up everything
  now**, under **More** on the card of the first library, syncs every copy that
  is connected, one after the other, then sends the online backups.
- **Check**, under **More** on that card, reads every photo of the copy
  again and compares it with its checksum. Damaged and missing files are
  listed in the Log. It can take hours, and can be stopped; the next check
  then starts from the beginning.
- To open a copy in place of its original, turn on the switch of its card, or
  choose **Open this copy** under **More**. When the two are the same, it is
  done at once. Otherwise you are asked, and told what each lacks: **Sync, then
  switch**, **Switch now** or **Cancel**. A sync that is stopped or fails
  leaves the open library as it is.
- When the library you leave is away, the two cannot be compared: the switch is
  done, and the card says so. The card of a copy tells when it was last synced.
- A copy that holds only some albums can be opened too: its card tells how many
  it holds. What you import there goes, at the next sync, to a library that
  keeps all the albums.

What a sync does:

- It brings to each copy the files the other has more. Every file is read
  back and compared with its checksum.
- A photo thrown away on one copy goes to the trash of the other, from
  where it can be taken back.
- What is said of a photo goes to the other copy: stars, label, texts and
  keywords; its mark; its position; the names of faces. When both copies
  changed the same kind of thing, the later one stays; two different kinds
  are both kept.
- What was worked out (quality, faces, captions) and where photos were
  shared is carried too.
- A copy marked as in use by another computer is not synced.

### Choosing the albums of a copy

A copy can hold only some albums, for a smaller disk or a NAS. **An album is
copied whole or not at all**, never only some of its photos.

No library is above the others: each holds all the albums, or only some. In the
settings, under General, **Each sync also brings the missing albums into** has a
switch for each open library. Turn it on for the library that is to hold
everything, such as the one on your big disk: each sync copies into it the
albums that only its copies hold. It is on at first. Turned off, the library
keeps the albums it holds, and gets only those you choose.

Each album has a status for each copy, as it has for each online backup:

- **Default**: it does as the copy says. **Copy all the albums by default**,
  in the settings of the copy, is yes or no, and holds for the albums you
  make later too.
- **Copy**: it goes there, whatever the default is.
- **Do not copy**: it is not kept there, whatever the default is.

The status is set at the same places as the one of the online backup: on the
page of the albums; in the menu of the album, under **Local copies**; in the
right panel, when the album is open and no photo is selected; and on the Import
page, for a new album. It can be set from any of your libraries. Nothing is
copied nor deleted before the next sync.

**“Do not copy” deletes the album from the copy.** The online backup is
different: there, an album you no longer back up stays online.

- You are asked first. At the next sync the album is synced, then each photo is
  read again in the original library and compared. A photo that is missing or
  damaged there stays on the copy, and you are told which.
- An album stays whole on the copy, and you are told why, when its trash there
  still holds photos, or when it holds files the original library lacks, such
  as those of darktable.
- Turning off **Copy all the albums by default** asks whether the albums
  already on the copy are kept or deleted.
- An album made on the copy goes to the original library if that one keeps all
  the albums, and stays on the copy.
- An album that is to leave both libraries stays in one of them.

**Settings**, under **More** on the card of a copy, opens a window with its
folder, its room, what the next sync does, and whether all the albums go
there by default. A sync does not start when there is not enough room.
**Remove from this list**, under **More** too, takes a copy off the home
page, and what it holds stays on its disk. While a copy is away, the albums
show what was last seen on it, with the date, and nothing can be chosen for
it.

Not carried yet: what is in the trash, the files other software writes
beside the photos, and edited copies.

## Bringing home the photos of a trip

On a trip, you can work in a library of the laptop, then bring its photos to
the library you use at home. The two are separate, not copies of each other.

1. Connect the library at home. If it is not the import library, press **Import
   here** on its card.
2. On the card of the laptop's library, open **More**, then **Bring its photos
   to the import library…**.
3. Tick the albums to bring. Each tells how many of its photos are new.
4. Follow it in **Tasks**. It can be stopped; do the same again to bring the
   rest.
5. At the end, choose to keep the photos on the laptop or to move them to
   its trash.

What is brought, and how:

- A photo is known by its content. One the library at home holds already, even
  in another album or under another name, is not copied again. One that is in
  its trash is left out.
- Every file is read back and compared. A file that was damaged on the
  laptop is not copied, and the **Log** names it.
- When both libraries have an album of the same name, with other photos, a
  window asks you: **Rename** the one of the laptop, or **Merge** the two.
  Merging copies the photos of the laptop to the album at home. Then you choose
  what happens on the laptop: change nothing, move its photos to its trash, or
  copy to it the photos it lacks.
- A different photo that has the same name gets a number, with its raw file.
- What is said of a photo and what was worked out come along. When both
  libraries say the same kind of thing, the later one stays.
- The edits of darktable and the exported copies come along. When both
  libraries have different ones, those of the library at home stay as they are.
- Nothing changes on the laptop during the copy. Only photos that are in the
  library at home with all that goes with them can move to the laptop's trash,
  from where they can be put back.

### Emptying the laptop for the next trip

Once the photos are in the library at home and in the laptop's trash, the
laptop can be made empty in one go. The library at home must be connected and
be the import library: the photos are checked there first.

- On the card of the laptop's library, open **More**, then **Empty this library
  for the next trip…**. A window tells how many photos would go and how much
  room that frees, and asks first.
- Only photos in the trash are deleted, and only after each file of their copy
  in the library at home was read and found the same. One whose copy is missing
  or damaged stays, and so does one that was changed on the laptop since. The
  **Log** names them.
- Photos you threw away on the trip never went to the library at home. A box,
  not ticked at first, deletes them too.
- An album left with no photo goes to the trash of the library.
- The laptop remembers the photos it deleted this way. If they are still on
  the card at the next trip, the Import page shows them as already imported.

The card of the laptop's library tells how many of its photos are not in the
import library.

## Accounts

An account is a place online that *rangée* can reach. You add your accounts in
the settings, under **Accounts**. The list is empty at first: *rangée* needs
none to import, sort and annotate your photos.

Which albums are backed up is chosen on each album. What goes with the photos
you share is set under **Sharing**.

- **Your S3**: your own storage, that you rent at OVH or elsewhere, or run
  yourself. For the backup, and for albums shared as a web page.
- **SFTP**: files on a server, encrypted on the way, through SSH. For both
  too.
- **FTPS**: files on a server, by FTP with encryption. For both too.
- **FTP**: files on a server, without encryption. For both too.
- **Immich**: your own photo server. For sharing.
- **Pixelfed**: a social network for photos. For sharing.
- **Wikimedia Commons**: free photos, for Wikipedia. For sharing, not
  finished yet.
- **OVH API**: the key that reads what your storages at OVH really cost.
  Neither for the backup nor for sharing. See [What it really
  costs](#what-it-really-costs).

You can have several accounts of each kind, and one account can serve for
both the backup and the shared albums.

### Adding an account

Press **Add an account**, choose the kind, then fill in what it needs. *rangée*
tries the account before it adds it, and says why when it does not work. You
can correct what you typed, or press **Keep it anyway** to correct it later.
Every kind can be given a name of your choice.
**Test** tries the account at any time, as it is typed, and saves nothing.
For a server with a web address, it also sends a tiny page, looks at it in
the way anyone would, and takes it away.

- **Your S3**: the endpoint, which is the address the company gives for the
  storage; the name of the container, which others call a bucket; and the two
  keys. For OVH, the window says what to do there, step by step.
- **SFTP**: the server, the user, and a password or an SSH key. For a key,
  choose the file of the private one, whose name does not end with `.pub`.
  *rangée* remembers where the file is and never copies it. The server first
  shows its own key, and no password is sent before you accept it.
- **FTPS** and **FTP**: the server, the user and the password. The company
  that hosts your website gives these three, often under “FTP access”.
  **With FTP, others on the way can read your password and your files.**
  Prefer SFTP or FTPS when the server offers one of them.
- **The port**, for SFTP, FTPS and FTP: leave it empty for the usual one, 22
  for SFTP, 21 for FTPS and FTP. Type another one if the company gives it. A
  server that only takes FTPS on port 990 does not work with *rangée*.
- **The web address and the two folders**, for SFTP, FTPS and FTP: a server
  often has one address to send files and another one to see them in a
  browser. Type both, each with its folder. The two folders are the same
  place: often, the folder `www/photos` of `ftp.example.org` is seen at
  `https://www.example.org/photos`. Only albums shared as a web page need them: a
  backup does without.
- **Immich**: see [Setting it up](#setting-it-up).
- **Pixelfed**: see [Connecting your account](#connecting-your-account).

Passwords and keys are kept in the keyring of the computer, never in the
library.

### Changing or removing an account

The list says of each account what uses it, with a link to go there.
**Edit** changes its address, its keys or its password. **Remove** first
tells you what uses the account, and asks. What it holds online stays there.

### Taking your accounts to another computer

Adding them by hand on a new laptop is long. In **Settings**, **Accounts**:

- **Export the accounts…** makes one file with all of them: their keys, their
  passwords, and your backups with their passphrases. You choose a master
  password, which encrypts the file.
- **Import accounts…**, on the other computer, asks for that file and for its
  password. It adds the accounts that are not there yet.
- **When an account is on both sides but differs**, *rangée* says what differs
  and asks which one to keep: the one on your computer, or the one in the file.

If you forget the master password, nobody can open the file. Anyone who has
both can use your accounts: keep them apart, and delete the file once it is
imported. The files of your SSH keys are not in it: copy them yourself.
Wikimedia Commons may ask you to connect again.

## Backing up online

*rangée* can send a copy of the albums you choose, and of what you say of their
photos, to your own S3 storage, or to your server by SFTP, FTPS or FTP.
Everything is encrypted on your computer before it leaves. The company that
keeps it sees neither your photos nor their names; it sees how many files there
are, their size and when they arrive.

Backing up and restoring were both tried at OVH, on the S3 storage of the
author, with a single album of 20 photos, but not yet with a large library. The
backup by SFTP, FTPS and FTP was not tried yet with a real hosting company.
Until then, do not make it your only copy.

### Setting up the backup

In the settings, under Accounts, [add the account](#adding-an-account) if it
is not there. Then press **Edit** beside it, and **Back up to this
account…**. A window asks:

1. For a server, the folder the backup goes in. Best is a folder that no
   website shows. *rangée* makes it if it is not there.
2. The passphrase, of 12 characters or more, typed twice. Or press
   **Generate**: *rangée* draws six English words at random and shows them. If
   the account already holds a backup of these photos, type the passphrase of
   that one.

Press **Add this backup**. The window of the account opens again, with its
backup: choose from there [which albums](#choosing-the-albums) go to it. No
photo is sent yet: press **Back up now** for that.

One container, or one folder of a server, holds the backup of all your
libraries, with one passphrase. What two libraries both hold is sent once.

Write the passphrase on paper and keep it away from the computer. Nobody can
open the backup without it, not even you, and nothing can replace it.

**Copy** and **Save as text…** take the passphrase elsewhere: to a password
manager, to a printer, to a USB stick. They are beside it in this window and
in that of the account, as long as the keyring keeps it. Anybody can read the
text file: do not leave it on the computer.

The passphrase is kept in the keyring of the computer, never in the library.
**Forget** takes it out. The backup stays online, but *rangée* cannot use it
until you type the passphrase again.

A server does not check what it receives. So *rangée* reads each file back after
sending it by SFTP, FTPS or FTP: this is slower than your S3 storage.

### Several backups

Each online backup has its card on the home page, beside those of your
copies: it tells which kind of storage it is, how many albums it holds and
how it stands.

**Back up everything now**, under **More** on the card of the first library,
runs them all: the copies that are connected first, then the online backups,
one after the other. A storage that costs little can hold everything, and a
faster one only a few albums: each has its own passphrase and its own albums.

**Settings**, under **More** on the card, opens the window of the account, where
all of it can be changed: the passphrase, whether all the albums go there by
default and, on your S3, the kind of storage and its price. **Remove**, at the
end of that window, stops this backup and forgets its passphrase. What it holds
stays online, and its account stays under Accounts. In the 3-2-1 rule, the
photos sent to each online backup count.

### Choosing the albums

**An album is backed up whole or not at all.** All its photos and films go,
with what you say of them. There is no way to back up only some of the
photos of an album: to keep some of them out, move them to another album.

Each album has a status for each storage. One that another container fills is
not shown with the albums: it holds what the other sends it.

- **Default**: it does as the storage says. **Back up all the albums by
  default**, in the window of its account, is yes or no, and holds for the
  albums you make later too. It is no at first.
- **Back up**: it goes there, whatever the default is.
- **Do not back up**: it does not go there, whatever the default is.

The status is set at three places: on the page of the albums, which a click
on **Albums** in the left panel opens and which tells of each album how its
backup stands; in the menu of the album, under **Online backup**; and in the
right panel, when the album is open and no photo is selected.

When photos are imported into a new album, the Import page asks the same
under the name of the album, for each copy and each storage.

**Back up this album now**, in the same menu, sends this album without the
others. If it was not to be backed up there, its status becomes **Back up**.

An album you no longer back up is not sent any more. What was sent of it
stays online, and is restored with the rest. When a backup is stopped in the
middle of an album, the next one sends what is left of it.

### The kind of storage

The page of a backup on your S3 offers three kinds, for the photos sent from
then on. **Standard** has no conditions. **Infrequent Access** and **Active
Archive** are meant for what is seldom read: OVH charges for getting photos
back, and for at least 30 or 90 days. Not every region has them. Compare the
prices first. The slowest kind, Cold Archive, is not offered: its photos must be
asked for, then waited for.

### Sending the photos

Press **Back up now**, on the home page or in the settings. Only what the
backup does not hold yet is sent. The Tasks show how many files and how much
are sent, and the time left. You can stop at any time: the next backup goes
on from there. A file that could not be sent is named in the Log, and sent
the next time.

The home page has a card **Online backup** for each storage. It tells how
many photos are left to send, when the last backup was done and what the
storage costs in a month. *rangée* never backs up by itself: press the button
after each import. The card shows four of the photos the storage holds, from
the small pictures kept on your computer.

A backup sends the albums of all the open libraries, one library after the
other. A library that is not connected is named at the end: its albums stay
online as they were last sent. With several libraries open, the date on the
card is that of the library backed up the longest ago.

If you changed an album on a copy of a library and backed it up from there,
*rangée* asks you to sync the two first. Otherwise, the older titles and hearts
of this library would replace the newer ones online.

An icon shows how each backup stands: backed up, waiting for the next
backup, being sent, interrupted, failed, not backed up, or no longer backed
up but still online. The pointer over it says which.

### Browsing the backup

To find a photo again, you do not need to restore an album. In the **More**
menu of the card of the backup, press **Browse…**. A window shows the albums
that are online, with their small pictures and their texts.

- **Which backup** goes back to an earlier day, to find a photo or an album
  deleted since.
- A double click opens a photo at its full size. Left and Right go to the
  previous and the next one, Escape goes back to the list.
- To get photos back, tick them and press **Bring back**. They are copied to
  their album, in the library they come from when it is open, otherwise in the
  import library. Their raw files, your texts and your hearts come too, and
  each file is checked. An album that is gone is made again.

A photo that is still in the library is not copied twice, and one that is in
the trash of its album leaves it. When another photo of the album has the same
name, nothing is replaced, and the **Log** says so. A file that is in the
library but damaged is not repaired: restore its album to an empty folder
instead.

The small pictures and the texts are kept on your computer, so that an album
opens at once the next time, even without a network. **Delete the small
pictures** removes them. Photos seen at their full size are deleted when the
window closes. The backup itself never changes.

At OVH, with **Infrequent Access** and **Active Archive**, opening a photo or
bringing it back is charged. Looking at the albums and at the small pictures
is not. This window was tried on a test storage only, not yet at OVH.

### Restoring the photos

Press **Restore…** on the card of the backup, on the home page. A window asks:

- **Which library**, when the storage holds the backup of several: a restore
  brings back the albums of one of them. For another one, restore again into
  another folder.
- **Which backup**: the last one, or an earlier one by its date.
- **Which albums**: all of them, or those you tick. Each shows its number of
  photos and its size.
- **Where to**: an empty folder, or an empty disk.

The window tells how much there is to restore and how much room is free.
Nothing starts if it does not fit. The photos are downloaded, decrypted and
compared with their checksum one by one. Nothing changes in your libraries, nor
online.

The Tasks show the progress, and you can stop. To go on, restore the same
albums into the same folder again: what is already there is not downloaded
twice. At the end, *rangée* tells how many photos came back, and names each
file that did not, with the reason.

The folder is then a library of *rangée* like any other: press **Open this
library** to see its albums. If you restored only some albums, it is a copy
that holds only those. It can be synced and backed up online like any other.

The company may charge for getting photos back, mostly from the kinds of
storage meant for what is seldom read.

### How your S3 storage works, and what is invoiced

![How your S3 storage works, and what is invoiced](s3.svg)

S3 is a way to keep files on the computers of a company, and to pay for what
you use. Amazon made it first; many other companies now offer storage that
works the same way, OVH among them. Your files are in a **container**, also
called a bucket. It has no size to choose: it grows with what you put in it.
Two keys open it, and its endpoint tells where it is.

There is no single price. The invoice adds up several things, and each company
has its own prices:

- **Storage**: what you keep, for as long as you keep it. The price is that of
  1 GB for a month: 100 GB kept for half a month cost as much as 50 GB for a
  whole one. With **Versioning** on, the old versions a container keeps are
  counted too.
- **Upload**, also called “ingress” or incoming traffic: what you send. Most
  companies do not charge for it.
- **Download**, also called “egress” or outgoing traffic: all that leaves the
  container towards the internet. It is what you read when you browse or
  restore a backup, and also each photo seen by those who open an album you
  share as a web page. Some companies charge for each GB, and it may cost more
  than keeping that GB for a month. It is the usual surprise of an invoice.
- **Requests**: each file sent, read or listed is a request. Some companies
  charge for them, by the thousand.
- **Cold storage**: the kinds meant for what is seldom read cost less to keep.
  But each GB you read back has a price, on top of the download, and a file
  deleted early is charged as if it had stayed a number of days.

At OVH, with the **Standard** kind, only the storage is paid: upload, download
and requests are free. **Infrequent Access** and **Active Archive** add the
price of reading back, and at least 30 or 90 days. This is what [the page of
OVH](https://www.ovhcloud.com/en-ie/public-cloud/object-storage/classes/) said
in December 2026. Amazon, for example, also charges for [download and
requests](https://aws.amazon.com/s3/pricing/). Look at the prices of your
company before you choose.

An example, with made-up prices: at 0.01 € for 1 GB a month, a backup of 500
GB costs 5 € each month. If download costs 0.05 € for 1 GB, restoring all of
it costs 25 €, once. Where download is free, it costs nothing more.

### What it costs

*rangée* estimates what each storage costs in a month: for each album on the
page of the albums and in the right panel, and for each storage on the home
page. Of an album that does not go to a storage, the page says what it would
cost there.

The estimate counts everything that is to be there once the backup is
complete. For OVH, *rangée* uses its public prices of December 2026, without
tax. For another company, type the price of 1 GiB for a month in the window
of its account; what you type there also replaces the price of OVH. Nothing
is estimated for a server by SFTP, FTPS or FTP.

Getting photos back, the older versions a container keeps, and the days OVH
charges at least are not counted. The bill of the company is the one that is
right.

### What it really costs

The estimate is only a calculation. If your storages are at OVH, *rangée* can
also read what OVH really counts for them. It knows no other company yet.

The keys of a storage cannot read what it costs: OVH asks for another key. When
you add your S3 storage at OVH, *rangée* offers to add that key too. You can
also do it later:

1. In **Settings**, **Accounts**, press **Add an account** and choose **OVH
   API**.
2. Press **Open the page of OVH**, and sign in there with the account that
   holds your containers.
3. Give the key a name, and choose how long it is valid. Leave the two lines
   that begin with GET as they are: with them, the key can only read your
   projects and their use. It cannot order, change or delete anything.
4. If the internet address of your home never changes, you can allow this
   address only. The key is then useless to anybody elsewhere, but *rangée*
   cannot read the costs on a trip either.
5. Press **Create keys** at OVH, and copy the three codes into *rangée*. OVH
   shows them only once. They are kept in the keyring of your computer.

A tile of the home page then shows the total of this month so far, and that
of the month before. Press it to see each container, month by month. Only
the containers *rangée* uses are counted, not the others you may have there.

*rangée* asks OVH once a day. **Read the costs**, in that window, asks again
at once.

The amounts are those OVH counts. They may differ from your invoice, for
example by the tax.

### A container OVH copies to another region

OVH can copy a container to another region by itself, which it calls
replication. You turn it on at OVH. In the window of the account, press
**Duplicate**, then type the endpoint and the name of the other container. It
becomes one more account. Everything else is copied; the keys must be able to
read the other container.

The duplicate is a storage like the others, but **OVH fills it from another
container** is on: *rangée* sends nothing there. After each backup, *rangée*
looks at which photos arrived there, and looks again every five minutes for
an hour until all have. **Check** looks at once. A photo counts there, as one
more copy in the 3-2-1 rule, once all its files have arrived. Both containers
still depend on your one account at OVH.

Should the first container be lost, open the window of the duplicate's
account and turn off **OVH fills it from another container**: the backups go
on there. The first one is not needed for that.

OVH does not copy by itself what was sent before replication was on: ask it
there to replicate the existing objects. When you change the passphrase of
the first container, type the new one in the duplicate too.

### Changing the passphrase

Type or generate another passphrase and press **Change the passphrase**. The
photos are not sent again. A container that keeps versions still has its
earlier key, which the earlier passphrase opens: if somebody saw that
passphrase, begin again in a new container.

## Importing

### From a card or a folder

A source is a volume with a `DCIM` folder, or any folder you choose, subfolders
included. Each file is copied, read back from the library and compared by
SHA-256 checksum before it counts as imported. An import stops as soon as the
disk refuses a file, or when three copies in a row come back different from
their source.

![What an import does to one file](import.svg)

### From a phone or a camera by USB

The device appears on the home page and among the sources of the Import page. A
phone must be unlocked, with "Transferring images" (PTP) chosen as what USB is
used for. Its picture folders are listed, each with a box: the camera folder of
a phone starts ticked. What was taken from a device is remembered in the import
library, so only what is new is shown the next time. Files are copied, verified
and deleted by the rules of a memory card.

Not yet: films from a device show no preview before they are imported, and
an import from a device that was stopped does not start again by itself.

### Choosing what to import

- The source is shown as **one line per event**, with a few of its
  photos. An event is what was taken at one place without a pause of more
  than a day: a night that runs past midnight stays on one line. Photos
  that do not say where they were taken are cut after six hours without
  one. The list can be ordered by date then place, or by place then
  date.
- The boxes **JPEG/HEIF**, **Raw** and **Videos** choose which files are
  imported; *rangée* remembers them. A photo that has only a JPEG is left out
  when JPEG/HEIF is not ticked, and the page tells how many are. What is
  left out stays on the card and is never deleted. You can import it later:
  a raw file then joins its photo.
- Tick the lines to import by clicking or dragging over them.
- Type an **album name**, then click the lines that go in it. Lines given
  the same name share the album; lines without an album are filed by day.
- Under the album name, three optional fields take a **title, a caption and
  keywords**. They are written on every photo imported into that album. Photos
  already in the library are left as they are.
- Lines **already imported** say so, and when. A file whose content is already
  in the library is not copied again, so importing the same card twice is
  harmless. A photo in the trash of an album counts as imported until that
  trash is emptied.
- When another of your libraries holds the photos, the line says so and starts
  unticked, even if that library is not connected. Tick it to have them in this
  library too.

### After the import

Four boxes at the top of the Import page say what is worked out of the
photos once they are imported: **Quality and look-alikes**, **Describe
photos**, **Find people**, **Read text**. Describing needs the first one.
Their starting state is set in the settings. Nothing is worked out unless a
box is ticked; older albums are processed from their menu. See [What *rangée*
works out of photos](#what-rangée-works-out-of-photos).

### Copying or moving

At the top of the Import page, choose **Copy** or **Move**:

- **Copy**: the photos also stay where they are. This is the choice at first;
  for a card, a phone or a camera, you can change that in the settings.
- **Move** from the same disk: the photos change folder and nothing is written
  again. It is faster and takes no more room. Each file is read once, for its
  checksum.
- **Move** from elsewhere: each photo is copied. Once all are copied and
  verified, they are deleted from where they were. Nothing is deleted after an
  import that was stopped or cancelled, nor a file that changed since, nor one
  that took another name because its own was taken.

**Move** is not offered for a write-protected source. Folders left empty stay
where they are. If the power is cut while photos move, *rangée* finds them
again the next time it opens the library, and puts back those that are not in
an album yet.

XMP files, such as those of darktable, go with their photo. When the photo is
already in the library, its XMP file stays where it was.

### Photos you already have in folders

*rangée* does not work in a folder that already holds photos: a new library
starts empty. To put old folders in order:

1. Press **Start a new library…** and choose an empty folder, on the same disk
   if you like.
2. On the Import page, press **Choose a folder…** and choose the old one.
3. Choose **Move**, then name the albums as for any import.

## Tasks, and quitting while they run

The Tasks panel, at the bottom of the window, shows each job with its
progress, the time elapsed, the time left and when it should end. A task can
be stopped; what it has done stays done. The Log beside it lists what
happened file by file. While a task runs, a circle around the icon of the
**Tasks** button shows how far it has gone.

Albums that wait to be processed form a queue in the same panel, one line per
album. Arrows move an album earlier or later, a button pauses it, and another
stops what is left to do for it. The queue is kept in the library.

![The queue of albums to process](queue.svg)

Quitting while a job runs asks first:

- **Do not quit.**
- **Quit and stop the tasks**: nothing goes on next time, and the queue of
  albums is emptied.
- **Quit and resume at next launch**: an import, a verification and the albums
  that wait start again where they stopped, the next time their library is
  opened.

## Messages

The bell, at the top right of the window just left of the menu, keeps what
you should know. A dot on it says that there is a message you have not read.
A click on it, or Ctrl+M, opens the list, grouped by nature:

- **Problems**: a task failed, or files need a look. Told even when the task
  was short.
- **From *rangée***: a new version, or an important message, written on the
  website of *rangée*. It is read once a day. Nothing is sent about you or
  your photos; the website sees your internet address, as for any page. A
  switch in **Settings**, **General**, turns it off.
- **Late copies and backups**: photos have been waiting for more than a
  month to go to one of your copies or of your online backups.
- **Disks nearly full**: less than 5 % is free on the disk of the import
  library or on a connected copy.
- **Albums still shared**: an album was shared as a web page, or last updated,
  more than 6 months ago, and whoever has the link still sees it. A click
  opens the list where you can stop sharing it.
- **Finished tasks**: photos you shared are there, or another task you
  started took more than a minute, and is done.
- **Photo challenge**: the themes that Wikimedia Commons, the photo library
  of Wikipedia, proposes each month. Anyone can take part, with photos that
  are not there yet. One message a month; a click opens the page of the
  challenge in your browser. A switch in **Settings**, **General**, turns it
  off.
- **Memories**: your memories of the day. One message a day, which takes the
  place of the one of the day before.

A click on a problem opens the Log; a click on another message opens the page
it is about. A message counts as new until you open it or mark it as read; it
is then shown in grey, and its first button marks it as unread again. The two
buttons beside a message mark it as read and delete it; **Mark all as read**
and **Delete all** do so for the whole list. A notification on the desktop has
the same two buttons. Messages stay until you delete them, even when *rangée*
was closed in between. They are kept on your computer, not in your libraries. A
task you stop yourself gives no message.

### Reminders

The month starts at the last backup or sync, or on the last day nothing was
waiting: a photo imported today is never late today. A copy that is not
connected is reminded of too. A storage that another container fills gives
no reminder: there is nothing for you to do.

A reminder goes by itself once the backup or the sync is done, or once the
disk has room again. If you remove it before that, it comes back after a
month. The reminder of an album shared as a web page goes once you update the
album or stop sharing it. Removed before that, it comes back after 6 months.

### On the desktop

While you use another program, problems and finished tasks also show as a
notification of your desktop. A click on it brings *rangée* back and opens
what it is about. *rangée* must be open: once closed, it tells nothing.

In the settings, under **General**, you choose which messages you want,
whether the desktop shows them too, and when a copy or a backup is late:
after 1, 3 or 6 months.

## Memories

Each day, *rangée* brings back a few of your old photos, up to four memories.
They are cards on the home page, and lines under **Memories** in the left
panel. A click plays the photos of a memory, fifteen at most, as a sliding
mosaic (see [Slideshow](#slideshow)). Escape then shows its page, like any
other: you can rate the photos, share them or see them full screen. The
settings, under **Memories**, let you choose another slideshow, or the page
only.

No AI picks them. *rangée* goes by what it already knows: dates, places,
people, albums, your hearts, then its own rating. With a bit of chance, each
day is different, but the choice stays the same all day long.

Only the best photos come back: those with four or five hearts, or those
*rangée* gave four or five sparkles when you gave no heart. With three hearts,
a photo also needs four sparkles, if it was analysed. When an album was not
analysed, *rangée* cannot tell its best photos and picks by chance: analyse it
for better memories.

### What comes back

- **On this day**: photos taken around the same date, one year ago or more.
  Three photos are enough; all other memories need an album, a place or a
  time with eight.
- **People over the years**: someone you named, in at least two different
  years.
- **People often together**: two people or more you named, on the same photos
  on at least three different days. Those who have been together over the
  most years come first.
- **Trips and albums**: an album, or a few days in one city, at least six
  months old.
- **Years and seasons**: a year or a season that is over. The year that ends
  counts from 26 December.

A memory that was shown rests for three months, while there are others. When
there is nothing to show, there is no card. Videos, photos that do not say
when they were taken and photos marked for the trash never come back. A
memory never holds two photos that show nearly the same thing, nor two taken
within a minute: it would rather be short. With fewer than three photos
left, there is no memory.

### Hiding a memory or a person

Some photos are better left alone. The button with three dots on a card
offers **Do not show this memory again**, and, for someone, not to show that
person again. The photos of a hidden person come back in no memory at all,
but they stay in their albums. The settings, under **Memories**, list what
you hid; **Show again** brings it back. There you also choose which kinds
you want, or turn all memories off.

What was shown and what you hid are kept on your computer, not in your
libraries.

### The small line under the title

It tells the dates or the number of photos. If you prefer, a model can write
it, to recall what the photos show: turn on **Have the LLM write the small
line** in the settings, under **Memories**. It is off at first, and needs
Ollama. The model for posts writes the line from the captions, never from
the photos. A memory with fewer than three different captions keeps its
plain line. Point at a card to see which model wrote its line. Like all that
a model writes, it can be wrong.

## Browsing

### The left panel

It lists the library by albums, dates, memories, places, people, keywords and
cameras. A click on **Albums** opens the page of the albums, one on **Dates**
the Timeline, one on **Memories** the cards of the day, one on **Places** the
map, and one on **Keywords** the keyword cloud.

**Albums** shows the albums by year, the latest year first. The latest year
is open at first, the others are folded: the arrow opens them. A click on a
year shows all its photos. An album over several years stands above the
years. Photos in no album are at the end of their year, by day. An album
that has several folders is a tree: the album, then its years, months and
days.

The small button at the right of **Albums** sorts them: by date, by name, by
number of photos, or by the average of the hearts you gave, up or down. By
anything but the date the years go away: the albums are one list, and the
photos in no album are together at its end, under **No album**. Capitals and
accents do not count in a name. An album where no photo has hearts comes
last; leave the pointer on an album to read its average. The automatic
rating is not offered: it compares the photos of one album with each other,
so that every album has about the same average.

**Dates** shows the years, their months, then the days of each month. The
button at its right puts the oldest or the latest first.

### The location field

At the top of the window. Type part of an album name, a date such as
`2026-08`, a search, or a command such as `import`, then press Enter. Back
and forward work as in a web browser, and any page can be bookmarked.
**Home** and **History** are on its left, after Back and Forward. On its
right are **Bookmarks**, **Import**, **Settings**, the bell and the menu.
What is planned and not built yet is shown in grey, at its future place.

**Documentation**, in the menu and on the home page, opens this text in a
window of its own, which stays above that of *rangée*. Its index is on the
left. The list at the top changes its language: **Automatic** is that of
*rangée*.

The field at the top left, or Ctrl+F, searches the text. It finds the texts
that hold all the words you type; the beginning of a word is enough, and
accents and capitals do not matter. Enter goes to the next one, Shift+Enter
to the one before. The index keeps only the parts where something was found.

### The Timeline

Every photo of the library on one page, the oldest first, or the latest: the
button at the right of **Dates** chooses. The first photo of each day carries
its date. Small pictures are read as the page comes to them, so a library of
tens of thousands of photos opens as fast as a small one.

### The ruler

On the Timeline, and on the page of a year, a month or a day, a ruler
between the photos and the scroll bar shows the time from the first photo of
the page to the last.

- The date and the time of the first photo and of the last one are always
  written, at its two ends. The oldest is at the top when the oldest photos
  come first.
- A mark tells the date of the photos you are looking at, and moves as you
  scroll. Around it time is stretched, so that days and hours can be read.
  Everywhere else it is even: a year takes as much room as another, with
  photos or without.
- The grey bars tell when you took photos: one bar for each day, longer when
  there are more photos. No bar: no photo that day. On a page of a few days,
  there is a bar for each hour.
- Click on a date, or drag along the ruler, to go there.

### The page of the albums

A table of all the albums: their dates, their photos, their size, how many
photos are analysed and how many are marked for the trash. For each copy, a
column tells whether the album is there; for each storage, a column tells how
its backup stands and what it costs. Both let you choose whether the album
goes there. A click on an album opens it; a click on the title of one of the
first columns sorts the table. The **3-2-1 rule** column tells whether each
album follows it.

### The list of photos

- Photos are shown as a grid of pictures; a slider at the bottom right sets
  their size. At its right end, each row holds one photo.
- Left and Right make the photos smaller or larger. Up and Down go one row
  up or down. Page Up and Page Down go to the photo before or after, one by
  one.
- Above them, the first line changes what is seen: photos, videos or both,
  look-alikes together or apart, quality or not. Each is a box to tick;
  photos and videos cannot both be left out. The second line acts on the
  selected photos: rating, label, **Compare**, **Analyse**, **Share**,
  **Copy**, **Move**, **Open with** and the trash. A right click on a photo
  offers the same.
- Pointing at a photo tells its size, date, album and when it was last
  verified.
- The tick at the lower right of a photo selects it along with those already
  selected. Once several are selected, a click on another adds it and a
  click on a selected one takes it away. Shift and a click select all the
  photos from the last one selected to this one. Escape unselects them all.
- A double click opens the photo: in *rangée*, or in the program chosen in
  the settings.

### Filtering a page

**Filter**, on the first line above the photos, shows only some photos of
the page: by your rating (so many hearts or more, or none), by the automatic
rating (so many sparkles), by colour label, camera, lens, keyword and
person. What is offered is what the photos of the page have.

- A photo must match each kind of thing you ask for. Of several labels,
  cameras, lenses, keywords or people, one is enough.
- Keywords are a tree, as in the left panel. An arrow opens a branch or a
  group; its box ticks all the keywords under it, and shows a dash when only
  some are ticked.
- When there are more than ten people, they are in groups of ten at most, by
  alphabetical order. A group is named by the first letters of its first
  person and of its last, such as **BEN…CHL**. It opens and is ticked like a
  group of keywords.
- The title tells how many photos are shown, such as "12 of 340 photos".
  **Clear the filter** shows them all again; so does going to another page.
- A photo you rate or label while the filter is on stays there until you
  change the filter or the page.
- What acts on the whole page, such as **Analyse** without a selection or
  the trash, acts on the photos shown only.

### One photo

The viewer shows the photo as large as the window. The arrows go to the
previous and next photo; Ctrl and the wheel, or two fingers on a trackpad,
enlarge it. A video opens the same way, with a play button and a time
bar: Space plays or pauses.

The screen button, or F11, shows the photo alone on the whole screen; from
the list, F11 opens the selected photo that way, and so does the screen icon
at the top right of the photo under the pointer. The arrows and the star
keys work there; once you press a star key, the hearts and the sparkles show
until you leave the whole screen. F11 or Escape comes back to the window.

### Slideshow

**Slideshow**, in the bar at the bottom beside the slider for the size of
the pictures, plays the photos of the page on the whole screen. If several
are selected, only those play; if one is, it starts from that one. Videos
are left out. After the last photo it starts again, and the screen does not
go to sleep.

The small arrow beside the button lists three modes; *rangée* remembers the
last one you used:

- **Photos**: each photo is shown whole and does not move.
- **Moving photos**: each photo fills the screen and comes closer, goes away
  or slides, towards the faces if *rangée* found some. Its edges may leave the
  screen.
- **Sliding mosaic**: photos of different sizes fill a grid of three squares
  by three. Others slide into their place, most often one by one, here and
  there. With fewer than ten photos the grid is smaller, so that none is
  seen twice. The edges of a photo may be cut; faces stay in view when
  *rangée* found them.

The title of the page or of the memory shows over the first photo, in all
three modes. Under it is when the photos were taken, or how many they are
when the title is a date.

The name of the place where a photo was taken shows at the bottom right, when
the photo holds its position. The mosaic does not show it: it has several photos
at once.

Space pauses. The Left and Right arrows go to the photo before and after, or
have one photo of the mosaic come or leave. 1, 2 and 3 change the mode, and
Escape comes back to the page. Moving the mouse shows a bar with the same
choices.

How long each photo stays, from 1 to 12 seconds, is set in the settings,
under **General**. It is 3 seconds at first. The mosaic changes faster or
slower with it.

#### Music

Slideshows play music, in random order, once you have downloaded it: under
**General** in the settings, **Download music** lists the pieces, each with its
author and its licence, and waits for you to accept them. For now
there are two piano pieces, in the public domain: more music comes later.

Whose piece it is shows for a moment when it starts. It shows again when you
move the mouse. Click the title, the author or the licence to open its page: the
slideshow pauses meanwhile. The speaker in the bar, or M, turns the music off
and on; pausing the slideshow pauses it too. The full list, with its links, is
in **About rangée**, under **Legal**. To have silent slideshows again, press
**Delete the music** in the window where you downloaded it.

### Mosaic

**Mosaic**, beside **Slideshow**, puts several photos together in one
picture, to print it, send it or keep it. If two or more photos are
selected, it takes those; otherwise the 30 best of the page, by your hearts,
then by the automatic rating, and only one of those that look alike. You can
ask for fewer, or more, up to 200; if more are selected, it takes the 200
best of them. It works for a memory too. Videos and photos marked for the
trash are left out.

All squares of the grid are the same. A photo takes one, or two side by side
or one above the other. It is cut to fill them, but never through the eyes
or the mouth of someone: a photo that cannot be cut that much keeps an empty
band on two sides. With **Disable all AI**, *rangée* does not know where the
faces are, and every photo is shown whole.

The title goes in a bar below the photos, in a tile among them, or nowhere.
You can change it, and the caption under it. The caption tells the dates;
with **Enable LLM for everything**, a model proposes another one if enough
photos have a caption of their own. It sees no photo, and what you type
stays.

**Background** is black or white, between the photos and around them. White
suits a picture to print, and takes less ink.

**Another arrangement** places the same photos differently. Then:

- **Save to an album…**: the mosaic becomes a photo of the album you choose,
  so it is seen, shared, copied and backed up with it. It takes the date of
  its latest photo. *rangée* never puts one of its mosaics in another, nor
  in a memory.
- **Copy**: to paste it in a message or a document.
- **Export…**: a JPEG file in the folder you choose.

Your photos are not changed.

### The right panel

Ctrl+I shows what is known of the selected photos: name, formats, size,
dates, album, position with a small map and the name of the place, what the
camera wrote (camera, lens, exposure), what *rangée* worked out, and the
fields you can fill.

When no photo is selected, the panel tells of the whole page: how many
photos, when they were taken, their size, how many you and *rangée* rated,
their albums, their cameras and the people named on them. With a filter on,
it tells of the photos shown. A map shows where they were taken. At the end,
very small pictures show the best photos first: by your rating, then by
*rangée*'s. Those that look like a better one come last. A click on one goes to
that photo.

For an album, the panel also tells of each copy whether the album is there,
and of each storage how its backup stands and what it costs. Both let you
choose whether the album goes there.

The panel is in nine sections: Annotations, Quality, People, Text in the
photo, Shared and described, File, Camera, Other EXIF fields and Place. A
click on a title folds or opens its section, and each stays as you left it. A
section with nothing to say is not shown. Without a selected photo, the
sections are Details, Places, Sharing, Copies and backups, Wikimedia Commons
and Best photos.

### Anamorphic lenses

Such a lens squeezes the picture along its length. Under **Analysis**, the
settings have a table of these lenses with their ratio; *rangée* then shows
their photos as they should be, small pictures included. With 1.6, 7728×5152
becomes 7728×3220. **Add a lens…** offers the other lenses of the photos you
imported, and the bin takes a lens out of the table. A lens whose name says
"anamorphic" and a number is added by itself.

The files are never changed. The ratios are kept in the library, in
`.rangee/LENSES`. Immich is sent a corrected copy, as a JPEG that keeps the
date, the camera and the position; raw files are sent as they are. Other
software still shows the picture squeezed. A picture that is already more than
twice as long as wide is taken for one put right elsewhere.

### Photos that name the wrong lens

A lens without contacts tells the camera nothing: the camera writes the lens
last chosen in its menu, which may not be the one you used. *rangée* looks at
the photos that say no aperture, and only at those. When their faces are
analysed, it judges them together with the photos taken along with them:

- faces squeezed or not tell an anamorphic lens from the others;
- a face that fills the picture hardly comes from a very wide lens;
- photos taken a few seconds apart have the same lens.

The photo itself then asks **Wrong lens?**, with the lens it names. Below,
**Ignore** keeps that lens and ends the doubt, the next button accepts the
lens it probably was. **Other** lists your other lenses without contacts,
then **No lens**, for a photo that is to name none, and **Add a new one…**.
A lens you add can be chosen for the other photos at once. An answer may
settle the photos taken along with it.

The right panel says too **Probably wrong lens**, why, and has the same
choices, for one photo or all those selected. On a photo that is not
doubted, **Choose the lens** offers them all, the one the camera wrote
included. The filter shows only the doubted photos with **Probably wrong
lens**.

The photo files are not changed. The lens you choose is written in the XMP
file (`exifEX:LensModel` and `exif:FocalLength`), and used everywhere:
lists, search, filter, and the ratio of an anamorphic lens. Nothing is said
of photos without a face nor a neighbour to judge them by, and *rangée* can be
wrong: nothing changes until you accept.

### Copying a photo

**Copy**, above the photos or in the menu of a photo, offers two copies:

- **Image to clipboard** makes a JPEG of the photo, whatever its format, to
  paste into a message or a document. Under **General**, the settings say how:
  its largest size (2048 pixels at first; the choices are those of the shared
  photos), its quality (85 %), and whether it carries metadata: all of it, all
  but the location, or none, which is the usual choice. They also tell what
  such an image weighs, from a few photos of the library.
- **Files to clipboard** copies the original files of the selected photos,
  as they are, to paste into a file manager.

## Sorting photos

### Stars and colour labels

Click one of the five hearts on a photo to give it that many stars, without
selecting it first; a click on the same one takes the stars away. The line
above the photos and the right panel do it, and the labels, for all the
selected photos. Keys 0 to 5 give the selected photos that many stars. F1 to
F5 give a colour label (red, yellow, green, blue, purple); the same key
takes it away. Both work in the list, in the viewer and when comparing.

### Title, caption and keywords

The right panel has a field for each, kept when Enter is pressed or the
field is left, for one photo or several at once. Keywords are typed with
commas between them. The left panel lists every keyword in use. *rangée* knows
about 11,000 common words: it shows them in your language and writes them in
English in the files, so that a thing has one word whoever wrote it. Typed
in French, “ceinture” is written “belt”. A word it does not know, such as a
name, is written as you typed it.

### Keywords in a tree

Keywords are sorted in ten branches: People, Activity and event, Place and
setting, Nature, Object, Building and art, Brand and text, Look, Mood, and
Unsorted. All but the last have groups, so that a keyword is on the third
level: Object, then Furniture, then `chair`. A click on a branch or a group
shows its photos; its arrow opens it.

A click on **Keywords**, in the left panel, shows them all in one cloud, in
alphabetical order. The more photos a keyword has, the larger it is, and its
colour is that of its branch. Branches and groups stand there too: branches
are in very bold letters, groups in bold ones, keywords in thin ones. A
click on a word shows its photos, and the left panel opens at the place of
that word in the tree.

- *rangée* knows the place of the 11,000 words it can give, and sorts them by
  itself, without a model. The other keywords, such as names you type, are
  sorted by the model that writes texts, from the words alone; without a
  model they stay in Unsorted.
- To move a keyword, drag it onto a branch or a group, or right click it and
  choose **Move to…**, where you can also make a group. The model never
  moves it again.
- The tree is kept once in the library, in `.rangee/KEYWORDS`. The XMP files
  hold the plain keywords as before, and beside them the sorted ones with their
  parents (`Object|Furniture|chair`), for software that shows a tree. There the
  names of the branches are always in English.

### Comparing side by side

With 2 to 16 photos selected, the C key or the Compare button shows them
together.

- The wheel, the keys `+` and `-`, or the buttons above enlarge and shrink;
  `*` shows whole photos again. Dragging moves.
- With **Enlarge and move together** on, all photos follow the one you act
  on. Switch it off to handle one alone.
- A click chooses a photo, shown by its frame: stars, labels and Delete
  act on it.
- The screen button at the top right of the photo under the pointer shows
  that photo alone on the whole screen. There the arrows go through the
  photos compared; F11 or Escape comes back to the comparison.
- Escape goes back to the list.

### Throwing away, in two steps

**Why mark first?** To sort a big shoot fast. With hundreds of photos to go
through, you mark those you do not want without stopping to be sure of each.
Then you think again: the marked photos are still there, beside the others,
and one key takes the mark back. You move them to the trash all at once,
when you are sure.

1. Delete or Backspace **marks** the selected photos: a dashed red frame and
   a trash icon. The same key takes the mark away. The **Mark for the
   trash** button does it too, and says **Unmark** for photos already
   marked. They stay in place, greyed.
2. **Move to trash** moves all marked photos, each with all its files, to
   the trash of their album. **Unmark all** takes every mark away instead.

**Trash of this album…**, above the photos of an album, lists what its trash
holds, puts photos back as they were, and empties it. Emptying the trash is the
only way *rangée* deletes a photo from the library.

The three buttons have three icons: a closed bin marks, an arrow going into
a bin moves, and an arrow coming out of a bin opens the trash.

### Albums

A right click in the album list makes a new album, renames one, or deletes
one after asking. See below what copying and deleting do. Photos dragged
from the list onto an album move there with all their files; image files
dragged from elsewhere onto an album are imported into it.

**Move**, above the photos or in their menu, asks which album the selected
photos go to: type part of its name, or the name of a new album. **No
album** puts them back in the folders by day. A photo is in one album only,
so it leaves the one it was in. What you and *rangée* know of it goes along.
A photo stays where it is when the album already holds one of that name.

**Undo**, at the bottom of the window, puts the photos back, dragged ones too.
It stays there until *rangée* has something else to say. An album made for
them, now empty, goes to the trash of the library.

### Albums and the other libraries

*rangée* remembers the albums of every library it opened, with four small
pictures of each. Those that no open library holds are in grey, in the left
panel and on the page of the albums. The eye, beside **Albums**, shows or hides
them.

A click on a grey album opens a page about it: its pictures, the libraries and
the online backups that hold it, and whether it follows the 3-2-1 rule. If one
of these libraries is connected, **Open this library and the album** shows it;
your new photos keep going to the import library. The right panel tells the
3-2-1 rule for the albums of the open libraries.

In the menu of an album, with a right click:

- **Copy to another library** copies it to a connected copy of the library. On
  a grey album, **Copy to this library** brings it here.
- **Delete this album…** asks from where. **Delete from this library only**
  reads each photo again in another connected library that holds the album,
  then deletes it here for good. A photo that is missing or damaged there stays
  here. **Delete from everywhere** moves the album to the trash of this library
  and of the connected copies. It can then only be taken back by hand.
  Unplugged copies follow at their next sync, and online backups keep it.
- **Forget the disconnected libraries that hold it…** has *rangée* no longer
  count these copies. On a grey album, **Forget this album…** takes it off the
  list. No photo is deleted, and what was forgotten comes back when the library
  is connected again.

Copying an album, or deleting it from this library only, syncs the two
libraries entirely, not only this album. **Delete from this library only** is
grey in a library that keeps all the albums, and when no other library that
holds the album is connected.

## What *rangée* works out of photos

Four jobs can run on an album. Each is asked for on the Import page, or
later from the menu of an album.

### Quality and look-alikes

This helps you sort when there are many photos. After a burst, or a day with
hundreds of photos, ten pictures may look the same, and finding the one that
is sharp and where nobody blinks means opening them one by one. *rangée* looks
at them all first: it groups those that look alike, puts the best first, and
shows which are blurred, too dark or with closed eyes. It is only a help. It
throws nothing away: you choose, and a blurred photo may be the one you love.

Each photo is measured on a reduced picture: how sharp it is, how much of
it is too bright or too dark, and, when a face is found, how sharp its
eyes are and how wide its smile. The photos of an album are then compared
with one another and given 1 to 5 stars, the best always 5.

- These stars are drawn as a row of five sparkles, full then hollow. The
  stars you give are a row of five hearts above them. They are hollow when
  you gave none.
- Photos of one album taken within a minute of each other, whose pictures
  match but for a small move, form a group of **look-alikes**, and each
  shows how many they are (`≈ 7`).
- **Group**, above the photos, puts the photos of a group side by side, each
  in a frame of the same colour. The first says how many they are. The best
  comes first. No other photo is on their line. Nothing is hidden: you see
  them all and choose. Clicking the mark selects the whole group, and C then
  compares it. Unticked, each photo stays at its own time.
- The settings have a slider for how alike photos must be.

What was measured can be seen in two places:

- The **Quality** section of the right panel has a spider web and eleven
  bars, then a histogram of the colours. Three of the bars are about the
  face, when there is one: how sharp the eyes are, how open they are, and
  the smile. In a group, the most closed eyes count: one person looking down
  is enough.
- **Quality**, above the photos, lays the same over each photo of the list,
  with its colours under it. Each click, or Q, goes from nothing to the web,
  then to the bars, then to nothing again; its box shows which. Over a photo
  opened alone, on the whole screen too, it is at the bottom left.

Each bar compares the photo with its album alone. The worst of the album has
a tiny red bar, the best a full green one. In between, the bar grows and
goes from red to yellow, then to green. A bar is not a mark: in an album of
sharp photos, the least sharp still has a red one.

With the web or the bars, small squares show on the photo what was measured:
one around each eye, and one around the mouth of the main face. Their colour
is that of the bar: red for the most closed eyes or the smallest smile of
the album, then yellow, and green for the best. On a group photo, the eyes
of every face that is clear enough have their squares. On photos analysed
before *rangée* drew squares, choose **Analyse**, then **What is missing**,
once.

Two more bars are told by the photo at its full size and by the camera.
**Little grain** looks at the smooth parts of the picture. It says nothing
when the camera was asked to add grain, as on film. **Straight** says by how
many degrees the camera leaned. Only some cameras write it, such as the
Fujifilm X-T6. It is only shown, and never counts in the stars.

The percentage over the photo, also in the right panel, is its **average
score**: all its measures taken together, the sharpness of the subject and
the eyes counting most. The sparkles are given from it.

A photo that has look-alikes also shows its rank among them: `#2/5 · 73 %`
is the second best of five. The percentage tells how good it is next to
those five only, all measures taken together.

### Find people

Faces are looked for in each photo, and kept to group them by person. See
[People](#people).

### Read text

*rangée* reads what is written on your photos: signs, menus, posters, tickets.
You then find a photo by a word you saw on it. See [Searching](#searching).

- The right panel shows what was read, under **Text in the photo**, with a
  button to copy it.
- This text is kept apart. It never goes into your titles, captions or
  keywords, nor into the XMP files.
- *rangée* reads languages written in Latin letters, Chinese and Japanese. It
  does not read other letters, such as Korean, Arabic or Russian ones.
- It makes mistakes: a wrong letter, a word cut in two, small or blurred
  text missed. Searching accepts a few wrong letters.
- It takes about 2 seconds per photo. That is why its box on the Import page
  is not ticked at first. Videos are not read.
- What is written on a photo of a passport or of a letter becomes searchable
  too. It stays in your libraries and in your copies.
- The reading is done by a small model inside *rangée*, PP-OCRv5, not by an
  LLM. In our tests, the LLMs sometimes wrote words that were not on the
  photo.

### Describe photos

A model that sees pictures writes a title (a few words), a caption (one factual
sentence) and up to twelve keywords for each photo. *rangée* holds no such
model: it asks [Ollama](https://ollama.com), a separate program that runs
models on your computer. The settings list the models Ollama holds that can
look at a picture. [How to install it](ai.md#installing-ollama).

- Only an empty title, an empty caption and empty keywords are filled: what
  you typed is never replaced. Photos described before *rangée* wrote titles
  get one when you choose **Analyse › What is missing**.
- Photos that are nearly the same picture get one description, written for
  the sharpest. This is stricter than for look-alikes.
- The model may only use words of the list of Open Images: “belts” becomes
  “belt”, and a word that is not in the list is dropped. A word without a
  translation is shown in English.
- The right panel names the model that wrote a text. A text you changed is
  yours from then on.

### Choosing what AI does

AI does four things in *rangée*. You choose which ones it may do.

- **Recognising faces**: it finds the faces in your photos, groups the
  photos of the same person, and sees smiles and open eyes. This is part of
  *rangée*: there is nothing to install.
- **Reading**: it reads what is written on your photos, such as a sign or a
  menu, so that you find them by it. This too is part of *rangée*.
- **Understanding**: it looks at a photo and finds its keywords, sorts the
  keywords you typed, understands the sentences you type in the address bar,
  helps you write scripts, and answers the questions of your scripts.
- **Writing texts**: it writes captions, titles and the text of your posts,
  translates them, and can write a line about your memories. An AI that
  understands and writes is called an LLM. It runs in Ollama, a separate
  program that you install.

The settings, under AI, offer four choices:

- **Disable all AI**: AI recognises no faces, reads no text on photos and
  writes nothing. You write captions, keywords and posts yourself.
- **Disable LLM**: AI recognises faces and reads the text on photos, but
  writes nothing. You write captions, keywords and posts yourself. Ollama is
  not used.
- **Enable LLM, but not to write texts**: AI recognises faces and reads the
  text on photos. The LLM finds and sorts keywords, understands what you type
  in the address bar, and helps with scripts. You write captions, titles and
  posts yourself. Ollama must be installed.
- **Enable LLM for everything**: The same, and the LLM also writes texts:
  captions, titles, posts and the lines of memories. Ollama must be
  installed.

![What AI does in rangée, depending on your choice](ai.svg)

Sharpness, light, the automatic rating and look-alikes work in all four
cases: they are calculated, without AI. Turning AI off erases nothing:
names, captions and keywords stay.

What needs the AI you turned off is switched off too. A small text under it
says why, with a link to this choice. When you turn the AI on again,
everything is back as you had set it, and the albums that were waiting go
on.

In all four cases, the AI runs on your computer only. No photo and no text
is sent to an AI online. Only you can change that, by typing the address of
another computer under Ollama. The only other exception is [an AI assistant
of your own](#letting-an-ai-assistant-in), if you let one look at your
photos.

[AI tools for *rangée*](ai.md) tells how to install Ollama, which models to
choose from, which languages they write, and what the temperature is.

### Asking, redoing, erasing

- **Analyse**, then **What is missing**, above the photos, or the A key,
  runs the four jobs on the selected photos, or on all those shown when none
  is selected. Only what is missing is worked out.
- A photo not analysed yet shows five grey sparkles: a click on them
  analyses that photo. Once its quality is known they take the accent
  colour, one to five of them full.
- A whole album waits in the queue of the Tasks panel; a few photos are
  processed at once.
- **Analyse** is also in the menu of an album and of a photo. **All again**
  and **Erase the results** ask which of the four jobs is meant. **All
  again** takes all the photos shown when none is selected; **Erase the
  results** only acts on selected photos.
- **All four**, under **All again**, does the four jobs again in one go. Those
  that need an AI you turned off are left out.
- **Erase the results** takes away what *rangée* worked out and keeps what
  you said: your stars, the texts you typed, the faces you named.
- The right panel has a line for each job: its result, "Not analysed",
  "Waiting to be analysed", "Paused", or "Being analysed" with the time it
  should end. A right click on a waiting line offers **Analyse this album
  first**.

## People

The left panel has a People section: the people you named, then the groups
of faces that look like one person and that nobody named yet, then the
faces like no other, then those you set aside.

A line opens a page with the faces:

- **Save name** gives the name typed to the selected faces, or to every
  face of the page when none is selected. Giving the name of someone else
  makes one person of the two.
- Faces that look like someone you named are shown on that person's page
  with a "?". Nothing is named without you: **Yes, it is** names them, **No,
  it is not** sends them back for good.
- **Set aside** is for what is not a face, or for people you do not want to
  name; **Take back** undoes it.
- **Photos** shows the photos of the person.
- A right click on a face offers the same, plus **Show the photo** and
  **Mark the photo for the trash**.
- A right click on a line of the People section offers **Rename…**,
  **Merge with…** and the rest for all its faces.

The People section of the right panel does it too, for the photo selected:
beside each face found, type the name and press Enter. The names you use
already are offered as you type; an empty name takes it away. Where *rangée*
thinks it knows the face, it asks.

What you say is used at once:

- Each face named or confirmed helps *rangée* know that person. From five
  faces on, it asks for faces as alike as theirs are to one another.
- A face refused also keeps away the faces that look more like it than like
  that person.

Limits: two people who look alike may be put in one group; a face far
away, hidden or seen from behind is not found; a photo moved to another
album is looked at again there, and the names of its faces are lost.

## Places and the map

- When a photo says where it was taken, *rangée* files it under its country and
  its town. It finds them by itself, among the 160,000 towns that come with it:
  nothing is sent, and no connection is needed.
- A rough map comes with *rangée* too: countries, larger towns, main roads and
  rivers, in your language. Nobody learns which places you look at.
- For more towns and roads, press **Download the detailed map** under **Places**
  in the settings. It weighs about 65 MB, then works without the internet too.
  Many cameras do not write where a photo was taken: if yours does not, you do
  not need it. **Delete the detailed map** takes you back to the rough one.
- To see the streets, and to name the district or the village, turn on **Use the
  online map and place names** in the settings. The map then comes from
  OpenStreetMap, and a place-name service names the places. Places that already
  have a name keep it.
- The **Map** shows the photos where they were taken. Photos close to each
  other share a circle that tells how many they are; a click opens the
  place.
- A photo **without a position** takes, when imported, the position of the
  photo nearest in time (an hour at most by default), and is marked as
  having borrowed it.
  Why: many cameras get their position from your phone, over Bluetooth. That
  connection sometimes drops for a while: some photos then have no position,
  though those taken just before and just after have the right one.
  Borrowing fills these gaps.
- Photos already in the library that could borrow one are listed under **Can
  borrow**: accept for all or one by one, refuse, or set the position by typing
  coordinates or a place name.
- Positions are written in *rangée*'s own files, never in the photos.

## Cameras

At import *rangée* keeps what each photo says of the camera, the lens, the
focal length, the aperture, the exposure time, the ISO and the flash. The left
panel has a Cameras section: each camera with its photos, which is how photos
of a phone are told from those of a camera. Under each camera come its lenses.
Albums imported before this was kept are read once, when their library is
opened.

## Searching

Type in the location field. Several terms narrow the result: a photo must
match them all.

- `stars:4` (exactly 4), `stars:4+` (4 or more), `stars:0` (none).
- `label:red`, or `yellow`, `green`, `blue`, `purple`, `none`.
- `person:Lou`, or `person:"Sarah B."`.
- `camera:x-t4`, `camera:none`, `lens:23mm`, `lens:none`.
- `iso:400`, `iso:3200+`, `iso:100-400`.
- `focal:23-35`, `aperture:2.8`, `exposure:1/250`, `flash:yes`.
- `date:2024`, `date:2024-07`, `date:2024-07-14`, or from one to another:
  `date:2023-2024`, `date:2024-06..2024-08`.
- `place:Paris`: the country, the city or the district, or part of its name.
- `text:miyako`: only what is written on the photo itself. Capitals and
  accents do not count. A word of 6 letters or more may have one letter read
  wrong, and from 9 letters two. Quotes keep several words together:
  `text:"mon cher Watson"`.
- `kind:video` for videos only, `kind:photo` for everything else.
- Plain words find the photos that have the word as a keyword, or inside
  their title, their caption, the name of someone they show or the text
  written on them. Quotes keep several words together. A keyword is found in
  your language and in English.

Capitals and accents do not count: `heloise` finds the photos of Héloïse, and
`foret` those of a forêt. If both a Zoe and a Zoé are named, `person:` tells
them apart.

A search is a page like another: it can be bookmarked.

### Typing a sentence

With the LLM enabled, the address bar also reads sentences: four words or
more, or a question that ends with a question mark. **Ask the AI** then
comes first in the list, and Enter chooses it. A switch in the settings,
under AI, turns this off.

“photos of Amélie in Paris in 2024” becomes the search `person:Amélie
date:2024 place:Paris`. The address bar shows it, so you see what was
understood and can correct it. Words no photo has are left out, and the
bottom bar names them.

“how do I create a backup?” gets a short answer, written from this
documentation, with a button that opens the right page of *rangée* and another
that opens the documentation there. The model makes mistakes: when in doubt,
read the documentation.

The model for posts reads the sentence. It runs on your computer, like all
the AI of *rangée*.

## Other software

### Opening a photo elsewhere

The settings choose what a double click does, and which installed program
develops a raw file, edits a photo, or views it.

### XMP files

What you say of a photo (stars, colour label, title, caption, keywords,
names of people) is kept in a standard XMP file beside it, which other
software reads. When another program keeps its own XMP file for a photo,
the right panel shows what it says, and a setting decides what *rangée* does
with it: fill what the photo does not have, let the latest file win, or
show only. *rangée* never writes to the other program's file.

### Edited copies

A copy exported by another program is grouped with its photo when it sits
in `exported/` or `darktable_exported/` inside the photo's folder and has
the photo's name. The viewer shows the edited copy first; the E key goes
to the next version, the camera's photo being the last.

### Render with darktable

When darktable keeps edits for a photo and no copy was exported, the
viewer has a button that asks darktable for a full-size JPEG with those
edits. Your darktable, its settings and its files are left untouched.

## Scripts

A script is a small program that you write, in the Lua language, to do the
same thing to many photos. It can change their hearts, label, title,
caption, keywords and album, and mark them for the trash. It never deletes a
photo and never changes the file of a photo.

![What a script can do in rangée, and how](scripts.svg)

### Using a script

**Settings**, **Scripts** lists your scripts. Three examples are there to
begin with. **New script** makes one, and **Edit** opens it: see [The script
editor](#the-script-editor).

- Switch a script on, then select photos, right-click, and choose it under
  **Scripts**.
- **Key** gives it a key: F7, F9 or F12, alone or with Shift or Ctrl.
- **After each import** runs it on the photos that were just imported.

*rangée* first shows you the list of what would change. Nothing is written
until you choose **Change the photos**. **Undo**, in the bottom bar, takes
everything back, until you change something else.

A script that lasts too long can be stopped in the Tasks panel. Its errors
go to the Log and to the bell.

### Writing a script

A script is run once for each photo, which is called `image`:

```lua
if image.rating == 5 then
    image.green = true
    image:attach_tag("best")
end
```

The names are those of darktable wherever darktable has the same thing. A
script made for darktable does not run here as it is.

The [cheat sheet](https://github.com/benjaminbellamy/rangee/raw/main/docs/en/lua-cheatsheet.pdf)
holds all of it on two pages, to print.

The [Lua reference](lua-reference.md) explains every word a script can use,
with an example. In the application, it is beside this manual, at the top of
the window.

- To read and write: `image.rating`, `image.title`, `image.description` (the
  caption), and the labels `image.red`, `image.yellow`, `image.green`,
  `image.blue`, `image.purple`.
- To read only: `image.filename`, `image.album`, `image.people`,
  `image.country`, `image.city`, `image.latitude`, `image.longitude`,
  `image.exif_datetime_taken`, `image.exif_model`, `image.exif_lens`,
  `image.marked`.
- Keywords: `image:attach_tag("…")`, `image:detach_tag("…")`,
  `image:has_tag("…")`, `image:get_tags()`.
- Album and trash: `image:move_to("…")`, `image:mark()`, `image:unmark()`.
- A question to the LLM: `image:ask("…", {"…", "…"})`.
- `print("…")` writes a line in the Log.

### The script editor

**New script** and **Edit** open the script in a window of its own.

- On one side, everything a script can use is listed as a tree: the photo,
  its keywords, its album, and the Lua language. A click on a word explains
  it, with an example. A double click writes it in the script.
- **Try** lists what the script would change on the photos selected in
  *rangée*. Nothing is written, and no other program is run. A mistake is
  shown with its line.
- **Save** keeps the script. It changes no photo.
- **Undo**, **Redo** and a search are there too. **Open in another editor**
  opens the script in the text editor of your computer.

An LLM can help, if you have [enabled it](#choosing-what-ai-does):

- **Ask**: say in your own words what the script should do, or what to change
  in it.
- **Correct**: it puts the mistake of the last try right.
- **Explain**: it says in plain words what the script does.

You see what it would change in the script, then press **Accept** or
**Refuse**. It never runs a script nor saves one, and it never sees your
photos. It makes mistakes: once you accepted, try the script. A larger model
often writes better scripts: choose it under **Settings**, **AI**, **Model for
scripts**.

### Asking the LLM about a photo

A script can ask a question about a photo, and use the answer:

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
image.description = image:ask("Describe this photo in one sentence.") or image.description
```

- **With a list of answers**, the answer is always one of the list. Give
  answers of which only one can be true: for a house in a field, “building”
  and “landscape” both are.
- **Without a list**, the answer is a text, in the language of the question.
- **For a video**, the answer is `nil`, which means nothing: there is no
  picture to show. In the example, `or image.description` then keeps the
  caption as it is.

The LLM must be [enabled](#choosing-what-ai-does). With **Enable LLM, but
not to write texts**, only the questions with a list are answered.

The model that looks at photos answers. It gets a small copy of the photo.
Each question takes a few seconds: on 1,000 photos, half an hour or more.
You can stop the script at any time in the Tasks panel. If Ollama no longer
answers, the script stops, and nothing is written.

An LLM makes mistakes: read the list of the changes before you agree.

### Running other programs

A script can ask for another program to be run, once you switched on **Let
it run other programs** for that script:

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

The program gets a copy of the photo, never the photo itself, and the copy
is deleted afterwards. *rangée* cannot prevent, nor undo, what a program does
elsewhere on the computer: allow it only to a script you trust. In the
Flatpak, a script finds only the programs that are inside it.

### From a terminal

A script can also be run without the window:

```
rangee --run green-label --on "date:2026 stars:5"
```

A script is named by its file or by its name. After `--on` comes a search, as
in [Searching](#searching). `--library FOLDER` takes another library than the
import library. The changes are listed, and you are asked before anything is
done. *rangée* must be closed, and these changes cannot be undone in *rangée*.

## Letting an AI assistant in

An AI assistant is a program of your own, that you talk to. It can look into
*rangée* to answer you: “show me my best photos of last summer”. It must know
MCP, the common language between assistants and other programs.

**MCP is disabled by default.** You must enable it first, in **Settings**,
**AI**: until then, no assistant sees anything.

[AI tools for *rangée*](ai.md#setting-up-mcp) tells how to enable MCP, what the
assistant may see and change, what to ask it, and how to use one that stays on
your computer.

## Sharing on Immich

*rangée* can send photos to an [Immich](https://immich.app/) server of
yours, for others to see. Nothing is sent unless you press Share and
confirm.

Sharing is apart from storage. A place photos are shared on holds copies to
show: it is neither a library of yours nor a backup, and *rangée* never reads
your library back from it.

### Setting it up

In the settings, under Accounts, press **Add an account** and choose Immich.
Give the address of the server and a key made in Immich, in your account
settings. Give the key these permissions and no other:

- `asset.upload`: asks the server which files it holds already, and sends
  the others.
- `album.read`: finds the album you named.
- `album.create`: makes that album when none has that name.
- `albumAsset.create`: puts the photos sent in the album.
- `stack.create`: stacks the raw file under its picture.
- `asset.read`, `asset.view`, `asset.statistics`: optional, for the home
  page to show the latest photos of the server and count them.

*rangée* asks the server whether it takes the key, then puts the key in the
keyring of the computer, never in the library of the photos.

You can add several accounts, on several servers or on the same one. Two
accounts on the same server need different names, and *rangée* cannot tell
which of them received a photo. The home page has a card for each account.
What is proposed when you share is set in the Sharing settings, at **Immich**.

### Sharing photos

Select photos, press **Share** and choose the account under Immich. Or do the
same from **Share** in the menu of an album. With no photo selected, Share on
Immich takes all the photos shown. The window lists the albums of Immich, the
last made first: choose one, type the name of a new one, or "No album" for
the timeline only. It also asks whether to send the raw files too: the
settings, under Sharing, say whether that box starts ticked. With each file
goes what you said of the photo: the caption, the stars, the keywords and the
names of the people.

Photos marked for the trash, or in it, are never shared.

A file the server holds already is not sent again. With a watermark, each share
sends new copies. If you edited a photo since you shared it, the new version is
stacked on top of the old one, and nothing is deleted on the server. A shared
photo carries a "↑", and the right panel links to it on the server. Every link
is kept. A photo shared in several places, or several times in the same one,
shows them all in the right panel, the latest first.

Limits: videos are not sent; a caption, stars, keywords or names you change
after a photo was sent are not sent again; a photo removed on one side is
not removed on the other.

## Sharing on Pixelfed

*rangée* can share a few photos in a post on
[Pixelfed](https://pixelfed.org/), where people follow each other's photos.
No photo and no text is sent until you press Share and confirm. Only the
name of the town goes when the window opens, to look for it on your server.

### Connecting your account

In the settings, under Accounts, press **Add an account** and choose Pixelfed.
Type the address of your Pixelfed server, such as `https://pixelfed.social`,
and press **Connect**. Your browser opens on that server. Say yes there:
*rangée* is then connected by itself. *rangée* never sees your password. The key
the server gives is kept in the keyring of the computer. **Remove**, under
Accounts, takes it out.

You can add several accounts. For a second one on the same server, first sign
out of the first one in your browser: otherwise the server gives the same
account again, and *rangée* says so.

### Sharing photos in a post

Select photos, then press **Share** and choose the account under Pixelfed. A
window asks:

- The text. A model writes a short one from the captions of the photos and
  the name of their album. Without a model, it is their titles and captions.
  Your keywords follow as hashtags: untick those you do not want.
- A description of each photo, for blind people. It starts with the caption.
  The arrows change the order of the photos.
- What took each photo: camera, lens, focal length, aperture, speed, ISO,
  exposure, flash and the software it was edited with. It is filled from the
  file. Change or empty what you want, or untick **Tell the camera and its
  settings**.
- The place. When the photos say where they were taken, and *rangée* knows the
  name of the town, it is looked for on your server and filled. Choose **No
  place** to say nothing.
- Who can see the post: everyone, anyone with the link, or your followers
  only. A post for anyone with the link is not private: it can be seen
  without an account.
- Whether the post stays only on your server, its language, who can quote
  it, whether it is sensitive, and whether comments are allowed or
  protected. Protected comments are shown only once you let them in.

The model writes the text when the window opens. The **clockwise arrow** has
it write another one, as many times as you want. The **anticlockwise arrow**
goes back to the text before, without limit. After that, the clockwise arrow
first goes forward through the texts already written, and asks for a new one
only after the last. The **square** stops the wait and leaves the texts as
they are. Read and correct what a model wrote before you share.

The settings, under Sharing, have a **Language of your posts**. When it is
not the language of your captions, the model translates the descriptions
too. Choose another language in the window and the texts are written again
in it. When the model does not answer, the texts stay as they are and the
window says why. Your photos keep their captions.

The server gets a JPEG copy of each photo, made smaller when it is too heavy
for it. The copy itself says nothing of where, when, who or which camera:
only what you see in the window is sent, and your name if you ask for it. An
older server lacks some of these choices: they are grey. Your files are not
changed.

Each server says how many photos and letters it takes in a post: the window
tells you before anything is sent. A post is made with all its photos or not
at all.

A shared photo carries a "↑", and the right panel links to the post. Every
link is kept. A photo shared in several places, or several times in the same
one, shows them all in the right panel, the latest first.

Limits: videos are not sent; *rangée* does not change or delete a post. This
has been tried on one real Pixelfed server so far.

## Sharing an album as a web page

*rangée* can make a web page of an album, or of photos you choose, and give
you a link to send. Whoever opens it sees the photos in a browser, with no
account and no app.

- **Anyone who has the link sees the photos.** There is no password. The
  link cannot be guessed, unless you take its random letters away. But
  whoever has it can pass it on, and save the photos.
- **These photos are not encrypted**, unlike the backup: the company that
  keeps them could look at them.
- **The link works until you stop it.** Stopping deletes the copies that
  *rangée* put online, not those that others saved.

### Choosing where shared albums go

There is nothing to choose in advance. **Share** lists all the places where you
can share, under Web page, Immich, Pixelfed and Wikimedia Commons: you choose
one each time. Every account of yours, S3, SFTP, FTPS or FTP, can hold shared
albums, also the one of your backup. You add them under Accounts.

- **Your S3**: the links begin with the address the company gives. Best is a
  container only for shared albums, with Versioning off: what you stop sharing
  is then really deleted. A backup needs Versioning on: in the same container,
  what you stop sharing can no longer be seen, but it is kept and you go on
  paying for it. At OVH, let the user of your keys administer the container:
  without that, nobody can open the photos. The name of the container shows in
  the links: choose one that says nothing private.
- **SFTP, FTPS and FTP**: the links begin with the web address of the
  account. To change it, edit the account.

To try an account on a server, edit it and press **Test**: *rangée* sends a
tiny page, looks at it as anyone would, and takes it away. A server does not
tell what your subscription allows: type it under **Room your subscription
allows**, for example 100 MB. *rangée* then takes off what it put there itself,
tells what is left, and warns before a backup or a shared album that would
not fit. It does not count the other files of your website.

### Sharing an album or some photos

In the menu of an album, open **Share** and choose the account under Web
page. Or select photos and do the same with the **Share** button: with no
photo selected, all the photos shown are taken. A window asks:

- The title of the page, and a line of text if you like.
- The address of the page: the words the link is made of. **Add random
  letters** puts ten letters after them, and is ticked at first. Without
  these letters, anybody can guess the link and see the photos.
- What the page shows: the dates, the titles and captions, and the places.
  All are ticked at first. Places can show where you live: untick them if
  you prefer.
- **Add a map**, for visitors to see at a glance where you went. It comes
  after the photos, with one pin for each town, and the names of the towns
  under it. It is not ticked at first. When it is grey, no photo says where it
  was taken, or no town is near. The window shows the map before you share it.
- Whether visitors get buttons to download a photo, or all of them in a ZIP
  file. That file is made by their browser: it takes no room on the website.
  It is not ticked at first.
- The licence, the text, the watermark, the largest size and the JPEG quality:
  see [Licence, text and watermark on shared
  photos](#licence-text-and-watermark-on-shared-photos). The licence is also
  shown at the bottom of the page.

The window tells how heavy the copies are, and how much room is left when you
typed what your subscription allows, before you press **Share**. *rangée* then
sends them, and shows the link, with a button to copy it and one to open it.
Only JPEG copies are sent. The files say neither where nor when they were
taken, nor with which camera: only the page does, if you ask for it.

On the page, visitors can open a photo large and play a slideshow. The title,
the caption, the date and the place of a photo are hidden at first: the **i**
button, over the large photo, shows them, by hovering or clicking. The page
is in their language when it is one of the six of *rangée*, in English
otherwise. It loads nothing from other websites and does not count its
visitors. It asks search engines not to list it. At its foot, a link leads to
the website of *rangée*.

The page never tells the exact place of a photo: only the name of the town, or
of the country when no town is near. The pins of the map are in the middle of
the towns. *rangée* draws the map itself, as a picture kept beside the photos:
nothing comes from another website. A press on the map, or on the name of a
town, opens OpenStreetMap. Under **Places** in the settings, you can download
a detailed map: the picture then shows more roads and towns.

Limits: videos and raw files are not sent. Photos marked for the trash, or
in it, are never shared.

### Updating an album, and stopping

You find your shared albums at three places:

- On the home page, each account that holds shared albums has a card, with four
  of its photos. A press on it lists all the albums shared there, whatever
  library holds their photos.
- The right panel of an album lists where it is shared, even while its library
  is away.
- The Sharing settings list, at **Web page**, the albums shared from the open
  libraries.

Another computer knows of these albums once it has read a library they are
written on. There are three buttons:

- **Edit…** changes the title, the text, the address and what the page shows,
  or takes photos out. It does not need the library of the photos. After a
  change of address, the old link shows nothing any more, unless you tick
  **Send the old link to the new one**.
- **Update…** sends what changed since, such as new photos, and lets you change
  the licence, the text, the watermark and the size. It needs the library of
  the photos. The link stays the same. Nothing is updated by itself.
- **Stop sharing…** deletes the page and the copies online. The link then
  shows nothing.

For all three, *rangée* must reach the account where the album is. If you lost
your keys or your password, delete the photos there yourself, on the website
of the company.

## Licence, text and watermark on shared photos

The photos you share on Immich, on Pixelfed or as a web page can say who took
them, what others may do with them, and where each copy was shared. The
settings, under Sharing, have these choices for each place. The licence, the
text and the watermark are off at first. Photos keep their full size, but in
albums shared as a web page: 2048 pixels. The Share window starts with them,
lets you change them for that time, and shows the photo as it will be shared.
The photos of your library are never marked.

- **Licence**: all rights reserved, CC0, or one of the six Creative Commons
  licences, with the name of the author. It is written in the JPEG files that
  are sent and, on Pixelfed, at the end of the text too. Websites often
  remove what is written in files. You cannot take a licence back for the
  copies already shared.
- **Text on the photo**: what you type, such as “For Anna”, “Draft” or your
  name. Leave it empty to write nothing. All the photos shared together get the
  same text.
- **Position, font, size, colour and opacity** of the text. There are six
  positions, at the top or at the bottom. The font is one of those on your
  computer. The size is how wide the text is, in percent of the width of the
  photo. The colour is automatic at first: light on a dark photo, dark on a
  light one. The photo in the Share window shows each change.
- **Invisible watermark**: nobody sees it, and it tells where a copy was
  shared. It is still there in most copies made smaller, cut, or taken as a
  screenshot. Each photo gets a new one each time it is shared.
- **Largest size**: the most pixels of the longer side. Choose one of the
  list, or **Other** to type yours. A smaller photo is never made larger.
- **JPEG quality**, in percent: a lower one weighs less and shows more
  flaws. At first it is 95 on Immich, 90 on Pixelfed and 88 for a web page. On
  Immich it only counts when copies are sent in place of your files. After a
  change, the next update of a shared album sends all its photos again.

The name that goes with the licence is the one your camera or another
application wrote in each photo. When a photo holds none, it gets the name
typed in the settings, or in the window that shares. When photos shared
together have several authors, the web page or the text of the post names them
all. On Wikimedia Commons, you type the author yourself.

With a text, a watermark or a smaller size, Immich gets JPEG copies in place of
your files, without the raw files. With a watermark, a photo shared again is
sent again, as a new copy. In an album shared as a web page, each photo keeps
its watermark.

### Check a watermark

You find one of your photos on a website and wonder where it was taken from.
Press **Share**, then **Check a watermark…**.

Give the picture to *rangée*, or a screenshot of it:

- drop it in the window;
- or copy it elsewhere, then press **Paste**;
- or save it, then press **Choose a picture…**.

*rangée* shows which photo it is, where you shared that copy, and when.
Everything happens on your computer.

Limits: only the photos shared from the open libraries are searched. A copy
without a watermark is recognised too, but *rangée* can only tell all the
places where you shared the photo. A very small piece of a photo, or a copy
changed a lot, may not be recognised.

## Verifying, and the health of disks

### Verifying

**Verify the libraries**, on the home page, reads every file again and compares
it with the checksum recorded at import. Choose all the open libraries, one of
them, or one album. Damaged, missing and unknown files are listed in the Log. A
whole library takes hours; a check can be stopped and resumed.

### Health of your disk

When a library is opened, then every hour, *rangée* reads what its disk says of
itself and shows it on the library's card. It warns when the disk says it is
failing, when it has more damaged areas than before, or when its last self-test
found a fault, and again before an import into that library.

### Health reports

**Health reports…**, under **More** on a library's card, opens its reports and
makes a new one. For a library it is the full report of the disk (the system
asks for the administrator password). A memory card gives no health data, so it
is read instead: all its files, or the whole card. The report tells what could
not be read and the reading speed. Nothing is written on the card.

### Speed test

**Speed test**, under **More** on the card of a library or of a memory card,
measures how fast it is. Each result is kept with the health reports, and tells
how long 64 GB of photos would take. When the speed has halved since the first
test, the report says so: the disk or the card may be wearing out.

- **A library**: *rangée* writes a temporary file of up to 1 GB, reads it back
  and deletes it, in 30 seconds at most. Your photos are not touched. It needs
  5 GB of free room. On a NAS, the network counts too.
- **A memory card**: *rangée* only reads photos, for 15 seconds at most. The
  reader of the card counts too: compare tests made with the same one.
- **Writing on a memory card**: **Test writing too…**, in the health reports
  of the card, asks first, then writes a temporary file and deletes it. Do
  not do it if you deleted photos by mistake and still hope to recover them.
  The button is grey when the card is locked or too full.

Some cards have no number to be known by. Their reports are kept together
with those of other such cards of the same size.

## How photos are filed in the library

![How a library is laid out](drive.svg)

Photos are filed by the date they were taken:

- No album: `2026/2026-06/2026-06-22/`
- Album shot in one day: `2026/2026-06 Concert Paris/`
- Album over several days of one month:
  `2026/2026-06 Concert Paris/2026-06-22/`
- Album over several months of one year:
  `2026/Concert Paris/2026-06/2026-06-22/`
- Album over several years: `Concert Paris/2026/2026-06/2026-06-22/`

One name is one album over all your libraries. An album that gains a day, a
month or a year changes folder by itself. Camera file names are kept.

In each folder, raw files go to a `raw/` subfolder, so that the folder
itself shows the JPEGs when browsed without *rangée*:

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    DSCF1234.xmp
    raw/
        DSCF1234.RAF
    .rangee/
        SHA256SUMS
```

### Without *rangée*

Each photo folder carries a hidden `.rangee` folder with its own database
and a `SHA256SUMS` file. A folder can be checked with no other tool:

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

Every folder can be read with common tools. All the commands below are run
from the photo folder; none of them writes anything.

List the files with their size, their checksum and when they were
imported. The database is a SQLite file:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, size, sha256, imported_at FROM files ORDER BY name"
```

List the photos by the time they were taken, with where:

```
sqlite3 -readonly .rangee/folder.db "SELECT stem, taken_at, latitude, longitude FROM photos ORDER BY taken_at"
```

Stars, colour label, title and caption of the photos with four stars or
more, then the keywords of each photo:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, a.stars, a.label, a.title, a.caption FROM annotations a JOIN photos p ON p.id = a.photo_id WHERE a.stars >= 4"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, group_concat(k.word, ', ') FROM keywords k JOIN photos p ON p.id = k.photo_id GROUP BY p.stem"
```

Camera, lens and settings of each photo:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, h.camera, h.lens, h.focal_length, h.aperture, h.exposure_time, h.iso FROM how_taken h JOIN photos p ON p.id = h.photo_id"
```

Who is on each photo, and what a model wrote of it:

```
sqlite3 -readonly .rangee/folder.db "SELECT DISTINCT p.stem, f.person FROM faces f JOIN photos p ON p.id = f.photo_id WHERE f.person <> ''"
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, d.title, d.caption, d.keywords FROM described d JOIN photos p ON p.id = d.photo_id"
```

Sharpness and burnt or blocked areas, the least sharp first:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, m.sharpness, m.blown, m.crushed FROM measures m JOIN photos p ON p.id = m.photo_id ORDER BY m.sharpness"
```

Where each photo was shared:

```
sqlite3 -readonly .rangee/folder.db "SELECT p.stem, s.service, s.at, s.link FROM published s JOIN photos p ON p.id = s.photo_id"
```

What is in the trash of the folder, and since when. The files themselves
are in `.rangee/trash/`:

```
sqlite3 -readonly .rangee/folder.db "SELECT name, trashed_at FROM trashed ORDER BY name"
ls .rangee/trash
```

Write the small picture of every photo as JPEG files in `/tmp/small`:

```
mkdir -p /tmp/small
sqlite3 -readonly .rangee/thumbs.db "SELECT writefile('/tmp/small/' || stem || '.jpg', jpeg) FROM thumbs"
```

What is said of a photo is also in its XMP file, which any software that
reads XMP shows. With ExifTool:

```
exiftool -Rating -Label -Title -Description -Subject -PersonInImage *.xmp
```

What the photos themselves say, for a whole folder:

```
exiftool -T -FileName -Model -LensModel -DateTimeOriginal .
```

Do not change `folder.db` by hand while *rangée* runs. *rangée* records what
it knows there; the photos and the XMP files never depend on it.

The `.rangee` folder at the root of the library holds an index of all folders.
It is only a copy: *rangée* rebuilds it from the folders when they differ.

## Privacy and the network

*rangée* works without a network, with these exceptions:

- **The online map and place names**, only if you turn them on. The positions of
  photos, rounded to about a kilometre, are then sent to a place-name service
  (OpenStreetMap Nominatim by default), which answers with the name of each
  place. Each place is asked once. The pictures of the map are downloaded from
  the OpenStreetMap tile server, which thus learns which areas are looked at.
- **What you download yourself**, when you press its button: the detailed map
  and the music, from the website of *rangée*; Ollama and its models, from
  Ollama. Each sees your internet address. Nothing is sent about your photos.
- **The messages of *rangée*.** Once a day, a file is read on the website of
  *rangée*, which sees your internet address. Nothing is sent. A switch in the
  settings stops it.
- **The photo challenge.** Once a day, a page is read on Wikimedia Commons,
  which sees your internet address. Nothing is sent. A switch in the
  settings stops it.
- **Sharing**, when you ask for it.
- **The backup**, when you ask for it: everything is encrypted before it is
  sent.
- **The costs at OVH**, only if you added an account for that: once a day,
  *rangée* asks OVH what your storages cost. Nothing is sent about your
  photos.
- **Describing**, only if you set the address of Ollama to another
  computer: photos are then sent there, reduced.
- **An AI assistant**, only if you let one in: what it sees goes where it
  runs, which is often the computers of a company. See [Letting an AI
  assistant in](#letting-an-ai-assistant-in).

Faces are found, and text is read, by models compiled into *rangée*: nothing
is sent anywhere and nothing is downloaded. No photo is ever sent to name a
place or draw a map.

## Settings

- **General**: light or dark theme; the accent colour, that of the system or one
  of nine; whether buttons show an icon, text or both (those of the top bar are
  always icons, those of the bottom bar and the links of the home page always
  both); the language (English, French, German, Spanish, Italian, Dutch),
  applied at the next start; what to do with what other software wrote; what a
  double click does and which programs open photos; how a copied image is made;
  how long each photo of a slideshow stays, and the music to download; which of
  the open libraries keep all the albums; which messages the bell gives, those
  of the website of *rangée* and the photo challenge included, and whether the
  desktop shows them too; and a button that rebuilds the index of the open
  libraries.
- **Import**: whether an import starts by keeping or deleting the files of
  the source; sounds when an import is done or a task meets a problem.
- **Accounts**: the places online *rangée* can reach: your S3, SFTP, FTPS, FTP,
  Immich, Pixelfed and Wikimedia Commons, with their addresses, keys and
  passwords, what uses each of them and, for the backup, its passphrase, whether
  all the albums go there by default and, on your S3, the kind of storage and
  its price; and one file to take them all to another computer.
- **Sharing**: your name first; then, on the same page, all that is set for
  **Web page**, **Immich**, **Pixelfed** and **Wikimedia Commons**: the
  licence, the text, the watermark, the largest size and the JPEG quality of
  the shared photos. Web page also has the list of the shared albums.
- **Places**: the detailed map to download; whether the map and the names of
  places come from the internet, off at first; then the place-name service, with
  a button that puts back the usual one; whether photos without a position
  borrow one, and within how many minutes.
- **Analysis**: which boxes start ticked on the Import page; how alike
  photos must be to go together; the table of anamorphic lenses.
- **Memories**: whether old photos come back, which kinds, how a memory
  opens, and whether the bell tells of them; whether a model writes their
  small line; what you hid.
- **Scripts**: your scripts, and their editor; for each, whether it runs
  after each import, its key, and whether it may run other programs.
- **AI**: what AI may do; the address of Ollama, its three models, the
  language of the captions, the temperature, and what an AI assistant may
  see and propose.

### Starting again from nothing

**Reset the settings…**, at the bottom of **General**, **never erases your
photos**. Your libraries, with their albums, hearts, keywords and names, are not
touched, nor are your online backup and what you shared.

It erases what *rangée* keeps on your computer: your settings, your messages,
the list of your libraries, your backups with their passphrases, and your
accounts with their keys and passwords.

**Export your accounts first**, with **Export the accounts…**: the window that
asks has a button for it. The file holds your accounts and the passphrases of
your backups, and you can import it afterwards. Without its passphrase, nobody
can open your online backup again.

*rangée* asks twice, and the second time you type `RESET`. It then closes, and
opens again as on the first day.

## Keyboard

- Ctrl+L: location field.
- Alt+Left, Alt+Right: back and forward.
- Ctrl+I: the right panel.
- Ctrl+M: the messages.
- F11: the photo on the whole screen, and back.
- Shift+F11: play the photos of the page. Then Space: pause, or go on. Left,
  Right: previous, next photo. 1, 2, 3: photos, moving photos, mosaic. M: the
  music, off or on. Escape: back to the page.
- Ctrl+Shift+M: put the photos of the page together in a mosaic.
- 0 to 5: stars. F1 to F5: colour label.
- Delete or Backspace: mark for the trash, or unmark.
- P: photos or not. V: videos or not. G: look-alikes together or apart. Q:
  quality as a web, as bars, or not. F: the filter. Shift+F: clear it.
- C: compare. A: analyse. E: next version of an edited photo.
- Ctrl+D: develop the raw file of the selected photo.
- F7, F9, F12: the scripts you gave these keys.
- Among the photos: Left, Right: smaller, larger. Up, Down: one row up,
  down. Page Up, Page Down: previous, next photo.
- One photo open: Left, Right: previous and next photo.
- Escape: back to the list, or unselect.
- When comparing: `+`, `-` and `*`.

## What works where

*rangée* runs on Linux only today. What it can do depends on how it is
installed.

- **Built from source or installed from the `.deb`**: everything described
  here, given the system has what each feature leans on: libgphoto2 for
  phones and cameras, a keyring service for sharing, `smartmontools`
  and `pkexec` for full health reports, darktable for rendering, GStreamer
  plugins for videos.
- **Flatpak**: it starts and opens a library. It cannot import from a phone or
  a camera, make full health reports, read a whole memory card, list the
  programs of the computer, or render with darktable. The rest has not been
  tried that way yet.
- **macOS and Windows**: no version yet. A port is planned.

## Not there yet

![Your libraries, their copies and where photos are shared](copies.svg)

These are planned and not built:

- Sharing on Wikimedia Commons.

## Your feedback

Your feedback matters: open source is all about what its users say. But this
project is made for free, and nobody funds it. Please keep that in mind when
you write.

[Write your message on GitHub](https://github.com/benjaminbellamy/rangee/issues/new)

- All ideas are welcome: none is bad.
- Feel free to write a pull request.
- Aggressive messages are deleted without any warning.
- AI-generated messages about a security issue are ignored, unless they come
  with a complete fix, verified by a human.

## Names and brands

*rangée* is an independent project. It has no relation with the companies, the
projects and the brands named in its documentation. None of them made it, pays
for it, approves it or answers for it. Their names and brands belong to their
owners, and are only quoted to say what *rangée* works with, what it uses or
what it was tried on:

- **Online services**: [OVHcloud](https://www.ovhcloud.com), [Amazon
  S3](https://aws.amazon.com/s3/), [Immich](https://immich.app),
  [Pixelfed](https://pixelfed.org), [Wikimedia
  Commons](https://commons.wikimedia.org), [Wikidata](https://www.wikidata.org),
  [Wikipedia](https://www.wikipedia.org),
  [WikiPortraits](https://wikiportraits.org),
  [OpenStreetMap](https://www.openstreetmap.org),
  [Nominatim](https://nominatim.org), [Protomaps](https://protomaps.com),
  [GeoNames](https://www.geonames.org), [Unicode](https://home.unicode.org),
  [GitHub](https://github.com), [Creative Commons](https://creativecommons.org).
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
  ([ODbL](https://opendatacommons.org/licenses/odbl/)), as tiles by
  [Protomaps](https://protomaps.com). The list of towns is that of
  [GeoNames](https://www.geonames.org) ([CC BY
  4.0](https://creativecommons.org/licenses/by/4.0/)), and some names of
  countries are those of the [Unicode CLDR](https://cldr.unicode.org).
- **Words of the passphrases**: the English list of [BIP
  39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki).
