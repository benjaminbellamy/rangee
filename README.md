
# rangée

![rangée](rangee.svg)

> rangée \\ʁɑ̃.ʒe\\  
> French. Feminine singular past participle of *ranger* (arrange things in a specific order).  
> 1. Arranged in rows.  
> 2. Ordered.  
> 3. Characterized by temperance.

Copy, verify, find.

Rangée copies photos (JPEG, HEIF and raw) from a memory card, or from any folder, to
a working drive, checks every copy against its original, and lets you browse
what the drive holds.

It is at an early stage: version 0.1.0, developed and tested on Linux only.

## What it does today

- **Import** from a source drive (a volume with a `DCIM` folder) or from any
  folder, subfolders included. Each file is copied, read back from the drive
  and compared by SHA-256 checksum before it counts as imported. An import
  stops as soon as the drive refuses a file, or when three copies in a row
  come back different from their source.
- **Import from a phone or a camera plugged by USB.** It appears on the home
  page and among the sources of the Import page; a phone must be unlocked,
  with "Transferring images" (PTP) chosen as what USB is used for. Its
  picture folders are listed, each with a box: the camera folder of a phone
  starts ticked, and screenshots stay greyed. Reading when and where each
  file was taken comes first: under two minutes for five thousand files. What was taken
  from a device is kept on the working drive, in `.rangee/taken`, so that
  only what is new is shown the next time. Files are copied, verified and
  deleted by the rules of a memory card. Not yet: films show no preview
  before they are imported, and an import from a device that was stopped
  does not start again by itself.
- **Choose what to import.** The source is shown as one line per day and
  place, with a few of its photos, listed by date or by place. Click or drag
  over the lines to tick them, and name an album to put several days or
  places in it.
- **Say something of an album as you import it.** Under the album name,
  three optional fields take a title, a caption and keywords (separated by
  commas). They belong to the album named above them, each album its own,
  and are written on every photo imported into it. Photos the drive already
  holds are left as they are, and lines without an album get nothing.
- **Skip what is already there.** Lines already imported say so, and when,
  before the import starts, and a file whose content is already on the drive
  is not copied again. A photo in the trash of an album counts as imported
  until that trash is emptied.
- **Delete from the source drive, if you ask.** Files are deleted only once
  the whole import has finished, and only those whose copy was verified:
  nothing is deleted after an import that was stopped or cancelled. The
  choice is not offered for a write-protected source.
- **Follow long jobs** in the Tasks panel: progress, speed, time elapsed, time
  left and when the job should end. Quitting while a job runs asks first: do
  not quit, quit and stop it, or quit and resume it at the next launch (an
  import or a verification then starts again where it stopped, once its
  working drive is opened).
- **Verify** an album or the whole drive later: every file is hashed again and
  corrupt, missing or untracked files are reported.
- **Browse** by folder, album, date or place (country, city, district), with
  a location field, back and forward history, and bookmarks. Photos are shown
  as a grid of pictures; pointing at one tells its size, date, album and when
  it was last verified. The tick at the lower right of a photo selects it
  along with those already selected; once several photos are selected, a
  plain click on another adds it, a click on a selected one takes it away,
  and Escape unselects them all. A panel (Ctrl+I) tells more about the selected photo:
  what Rangée recorded of it and what the camera wrote (camera, lens,
  exposure, position), with a small map of where it was taken.
- **Organise albums**: a right click in the album tree makes a new album
  (filed under the current month), renames one, or deletes one after asking.
  A deleted album is not erased: its folder moves to `.rangee/trash` on the
  drive. Photos dragged from the grid onto an album move there with all
  their files, each to the folder of the day it was taken; image files
  dragged from elsewhere onto an album are imported into it.
- **See every photo of the drive on one page**: the Timeline of the left
  panel lists them all, the latest first. The first photo of each day
  carries its date, and the day the page is scrolled to is told beside the
  title. Small pictures are read album by album as the page comes to them,
  so a drive of tens of thousands of photos opens as fast as a small one.
- **Play videos in the viewer**: a video opens where a photo would, with a
  play button and a time bar. It waits for you: Space plays or pauses, and
  leaving the video stops it. In the grid a video shows its first frame,
  taken the first time its album is looked at. Rangée plays what the
  system's GStreamer can play. An MP4 or MOV video is filed under the day it
  says it was recorded, as told in the time of this computer; any other
  video under the day of its file.
- **Rate and label photos**: keys 0 to 5 give the selected photos that many
  stars (the top-row keys work without Shift on a French keyboard), and F1
  to F5 a colour label (red, yellow, green, blue, purple; the same key takes
  it away), in the grid and in the viewer. Stars show on each photo, in the
  colour of its label, and are kept in a standard XMP file beside the photo.
- **Stars given by Rangée**: in the background (task "Measuring photos",
  which can be stopped), each photo is measured on a reduced picture: how
  sharp it is as a whole and in its sharpest areas, how much of it is blown
  or crushed, how bright it is, its contrast, and, when a face is found
  (the largest one), how sharp its eyes are, how open, and how wide its
  smile. Sharpness on the subject and the eyes weigh the most; a photo
  without a face is ranked on its other measures. The photos of an album are
  then compared with one another and given 1 to 5 stars by fifths, the best
  always 5. These stars are always drawn as five, filled then hollow
  (★★★★☆ for 4), and give way to the stars you give, drawn without the
  hollow ones (★★★★). They are kept in Rangée's databases on the drive, not in the
  XMP files, and change when the album gains or loses photos. A search by
  stars counts them for the photos that have none of yours.
- **Photos that look alike**: measured photos of one album whose pictures
  nearly match (several shots of the same scene) form a group, and each
  shows how many they are (`≈ 7`). A button above the photos folds the
  groups: only the best of each is shown, the one with the most stars, or
  failing that the sharpest; clicking its count shows the whole group, and
  clicking again folds it back. What is done to a folded group is done to
  the photo shown only. Settings has a slider for how alike photos must be.
- **Compare photos side by side**: with 2 to 16 photos selected, the C key
  or the Compare button shows them together in place of the list. Ctrl and
  the wheel, or two fingers pinching on a trackpad, enlarge them all around the same point, and scrolling or
  dragging one moves them all; the button "Enlarge and move together" can
  be switched off to handle one alone. A click chooses a photo, shown by
  its frame: keys 0 to 5, F1 to F5 and Delete act on it. Escape goes back
  to the list. Up to 4 photos are shown with all their pixels, more with
  3200 on their longer side, to spare memory.
- **Descriptions by a model**: with photos selected, the D key, or the
  Describe button above the photos, asks a model that sees pictures for a
  caption (one factual sentence) and up to ten keywords for each. Rangée
  holds no such model and downloads none: it asks
  [Ollama](https://ollama.com), a separate program that runs models on this
  computer, and Settings lists the models Ollama holds that can look at a
  picture. Only an empty caption and empty keywords are filled: what you
  typed is never replaced. Rangée remembers what a model wrote: the info
  panel names the model, asking again writes it again (with another model
  if you chose one), and a text you changed is yours from then on. The work
  shows under Tasks and can be stopped. A setting, off at first, describes
  after each import the photos no model was asked about. Each photo is
  sent, reduced to 1024 pixels, to Ollama's address: on this computer
  unless you set another one in Settings, in which case photos are sent
  there. The language to write in is a setting (English at first).
- **Title, caption and keywords**: the panel about the selected photos
  (Ctrl+I) has a field for each, kept when Enter is pressed or the field is
  left, for one photo or several at once. Keywords are typed with commas
  between them, and the left panel lists every keyword in use with its
  photos.
- **Search by stars, label, person and words**, typed in the location
  field: `stars:4` (exactly 4 stars), `stars:4+` (4 or more), `stars:0`
  (none), `label:red` (or `yellow`, `green`, `blue`, `purple`, `none`),
  `person:Lou` or `person:"Sarah B."` (a face of the photo was given that
  name), and plain words, which find the photos that have the word as a
  keyword or inside their title, their caption or the name of someone
  they show. Several terms narrow the result: a photo must
  match them all. Quotes keep several words together
  (`"jardin des plantes"`). Words match whatever the case of their
  unaccented letters. A search is a page like another: it can be bookmarked.
- **What took each photo.** At import Rangée keeps what each photo says of
  the camera (maker and model), the lens, the focal length, the aperture,
  the exposure time, the ISO and the flash. The left panel has a Cameras
  section: each camera with its photos, which is how photos of a phone are
  told from those of a camera, then the photos and films that name no
  camera. The same can be typed in the location field, together with the
  other search terms: `camera:x-t4` (part of the name), `camera:="FUJIFILM
  X-T3"` (that name and no other, where `camera:x-t3` also finds an X-T30),
  `camera:none`, `lens:23mm`, `iso:400`, `iso:3200+` (3200 or more),
  `iso:100-400`, `focal:23-35` (millimetres), `aperture:2.8`,
  `exposure:1/250` (seconds; `exposure:0-1/1000` for 1/1000 s or shorter)
  and `flash:yes` or `flash:no`. Films say nothing of what took them yet,
  and photos imported before this was kept say nothing until they are
  imported again.
- **Throw photos away in two steps.** Delete or Backspace marks the selected
  photos (red frame and a trash icon; the same key takes the mark away,
  and "Unmark all" takes every mark of the page away), and
  "Move to trash" moves all
  marked photos, each with its raw file, to the trash of their album: the
  hidden folder `.rangee/trash` inside the album folder. The trash button of
  an album lists what its trash holds, puts photos back as they were, and
  empties it; for an album that has several folders it shows their trashes
  together, each photo staying in the trash of its own folder. Emptying
  the trash is the only way Rangée deletes a photo from the drive.
- **Watch the health of the working drive**: when the drive is opened, then
  every hour, Rangée reads what the drive says of itself (the system's disk
  service gives it, no password is asked) and shows it on the drive's card.
  It warns when the drive says it is failing, when it has more damaged areas
  than at the previous check, or when its last self-test found a fault, and
  again before an import onto that drive. What changed is recorded on the
  drive, in `.rangee/health`. Network folders and memory cards give no such
  data.
- **Keep health reports over time**: the thermometer on a drive's card opens
  its reports, the latest first, and makes a new one. For a working drive it
  is the full report of the disk (the system asks for the administrator
  password), kept on that drive in `.rangee/health-reports`. A memory card
  gives no health data, so it is read instead: either all its files (no
  password), or the whole card, its empty room included (administrator
  password). The report tells what could not be read and the reading speed.
  Nothing is written on the card: its reports are kept on the working drive,
  under the card's serial number.
- **See the photos on a map**: photos close to each other share a circle that
  tells how many they are, a photo alone is shown in its circle, and a click
  opens the place they were taken at.
- **Fill in missing positions**: a photo that does not say where it was taken
  takes, when imported, the position of the photo nearest in time (an hour at
  most by default), and is marked as having borrowed it. Photos already on the
  working drive that could borrow one are listed under "Can borrow": accept
  the position for all or one by one, refuse it, or set the position yourself
  by typing coordinates or a place name. Positions are written in Rangée's own
  files, never in the photos.
- **Open a photo** in Rangée itself, or in the raw developer, the editor and
  the image viewer you chose in the settings. A raw file and a JPEG with the
  same name are one photo.
- **Publish photos to an Immich server**: the Publish button above the
  photos sends the selected ones, with what you said of them, and Rangée
  remembers where each went. See "Publishing to Immich" below.

## How photos are filed

The working drive is any folder the system mounts: an external disk, a local
folder or a network folder. Photos are filed by shooting date, read from EXIF:

| Case | Folder |
|---|---|
| No album | `2026/2026-06/2026-06-22/` |
| Album shot in one day | `2026/2026-06 Concert Paris/` |
| Album over several days of one month | `2026/2026-06 Concert Paris/2026-06-22/` |
| Album over several months of one year | `2026/Concert Paris/2026-06/2026-06-22/` |
| Album over several years | `Concert Paris/2026/2026-06/2026-06-22/` |

One name is one album on the whole drive: photos imported or moved into an
album of a name that exists join that album, whatever their date. An album
that gains a day, a month or a year changes folder by itself: its day
folders are moved, each with its own `.rangee/`, so its photos stay
verifiable. It never goes back to a shorter form. If the drive is unplugged
meanwhile, the album is brought together the next time the drive is opened;
an album that cannot be is told in the Log. Other software that remembers
paths, such as darktable, has to be shown the new folder. An album cannot be
named like a year (`2026`) or a month (`2026-06`).

In the left panel an album that has several folders is a tree: the album,
then its years and months if it has them, then its days. A click on the
album, a year or a month shows all the photos under it.

Camera file names are kept. Original files are never modified.

In each of these folders, raw files go to a `raw/` subfolder, so that the
folder itself shows the JPEGs (and videos) when browsed without Rangée:

```
2026/2026-06 Concert Paris/
    DSCF1234.JPG
    raw/
        DSCF1234.RAF
```

Rangée shows a JPEG and its raw file as one photo. A HEIF file (`.hif`,
`.heif`, `.heic`) is handled like a JPEG.

Each photo folder carries a hidden `.rangee/` folder with its own database and
a `SHA256SUMS` file, so a folder can be checked without Rangée:

```
cd "2026/2026-06 Concert Paris/.rangee"
sha256sum -c SHA256SUMS
```

The same hidden folder holds `thumbs.db`, one small picture (512 pixels) per
photo, made when the photo is imported, or in the background for folders
imported before. It can be deleted: Rangée makes it again.

XMP files are kept beside the photos and are not in `SHA256SUMS`, since
they change: `DSCF1234.xmp` is where Rangée keeps what is said of a photo
(stars, colour label, keywords, title, caption), and `DSCF1234.RAF.xmp` is
darktable's own file, which Rangée never writes to. In a `DSCF1234.xmp`
written by other software, Rangée changes only those five things and keeps
the rest. Both follow their photo
when it moves to another album or to the trash, and a `DSCF1234.xmp` written
by other software is read again when the drive is opened. A photo that has an XMP file, Rangée's or another program's, says so in
its label (`jpg+raw+xmp`). The panel also gives the author and the rights
the camera wrote in the photo, and a folding part with the other EXIF fields. For one selected photo, the panel has a folding
part for each XMP file another program keeps for it, with what Rangée
understands of it: what wrote it, stars, colour label, title, caption,
keywords, author, rights and, for darktable, the names of the edit steps
turned on. Rangée finds these files when it checks the drive at opening.
What they say can also be taken into the photo's own stars, colour label,
title, caption and keywords: Settings has three rules, "Fill what the photo
does not have" (the default), "The latest file wins" and "Show only, copy
nothing". The rule is applied each time a drive is opened, to the XMP files
that are new or changed since. A value the other file leaves empty never
takes anything away. Keywords kept with their parents (`places|Paris`) are
taken without them (`Paris`), and those darktable adds by itself are left
out. Rangée never writes to the other program's file, so what you set in
Rangée does not go back to darktable.

**Edited copies.** A copy of a photo exported by another program is grouped
with it when it sits in `exported/` or `darktable_exported/` inside the
photo's folder (or in `raw/darktable_exported/`, where darktable exports a
raw file by default) and has the photo's name, or that name followed by `_`
and a number. The photo's label then ends with `+edit`. The viewer shows the
exported copy first and says so; the E key goes to the next version, the
camera's photo being the last. Exported copies follow their photo to another
album and to the trash. They are not covered by the checksums: Rangée does
not verify them. The grid still shows the camera's picture. Only JPEG and
HEIF copies are shown; others are counted in the label.

**Render with darktable.** When darktable keeps edit steps for a photo
(`DSCF1234.RAF.xmp`) and no copy of it was exported, the viewer has a
button, "Render with darktable". It asks darktable's command line
(`darktable-cli`, installed on the computer or as darktable's Flatpak) for a
full-size JPEG with the edits, written where darktable itself exports:
`raw/darktable_exported/DSCF1234.jpg`. It is then an exported copy like any
other. darktable is given settings and cache folders of its own in Rangée's
cache, and no library: your darktable, its settings and the XMP file are
left untouched, and it may be open meanwhile. What darktable keeps outside
the XMP file (colour profiles or LUT files you added to its settings folder)
is not seen by this rendering.

The drive root holds `.rangee/library.db`, an index of all folders. It is only
a copy and is rebuilt from the folders when they differ. Nothing about your
photos is stored on the computer; only preferences are.

Beside it, `.rangee/IDENTITY` says which library the drive holds and which
copy of it the drive is: two lines of random letters and digits, written the
first time the drive is opened and never changed. On the home page, a
connected drive that holds the same library as the active working drive reads
"Synced working drive". Nothing syncs two drives yet.

Each album database also keeps when what you say of a photo last changed,
separately for its annotations, its mark for the trash, its position and
the names of its faces. It also keeps which files left the album, for its
trash or for another album, and when; a file that comes back is forgotten
there. Each file also says since when it is where it is: since it was
imported, moved or put back, or since its album was last renamed or changed
shape. And the drive keeps, in `.rangee/GONE` at its root, the files of the
albums that were deleted, which go to its trash whole. An album folder taken
back from that trash by hand stays listed there. Nothing uses these records
yet: they are what a sync of two drives will compare, so that a photo
deleted on one is not put back from the other, and a photo found at two
places goes where it was placed last.

While Rangée works on a drive it leaves a mark there, `.rangee/IN_USE`,
that names the computer and says since when; the mark goes when the drive
is made not active, when another is chosen, and when Rangée quits. A drive
that carries the mark of another computer is not opened by itself: choosing
it on the home page tells which computer marked it and since when, and asks
before using it anyway. That is what keeps two computers from working on the
same network drive at once. A mark left by this computer, after a crash or a
power cut, is taken back without a question.

Once the address of Immich is set in the settings, the home page also lists
it, after the drives, as a "Publishing place", laid out as a drive. Rangée
asks Immich itself, with the saved key, for its four latest photos and how
many photos and films it holds: they show whatever drive is active, or none,
and whoever sent them there. Under them: its address, whether its key is
saved, and how many photos of the active working drive Rangée sent there.
The permissions it needs are listed under Publishing. Pressing the card
opens the settings.

## Faces

Faces are found on this computer, by two models of Google's MediaPipe Face
Landmarker (a face detector and a model that places 478 points on a face),
compiled into Rangée: nothing is sent anywhere and nothing is downloaded.
The models are under the Apache License 2.0; they are in
`rangee-core/models/` with their licence and where they come from. They are
run by `tract`, a library written in Rust. The detector is made for faces
fairly close to the camera: Rangée shows it the whole picture, then parts of
it, to find smaller ones, but a face far away, hidden or seen from behind is
not found, and the photo then counts as having none.

Rangée also keeps, for each face of a photo that is clear enough (wide
enough and sharp enough), where it is and 128 numbers that are close for
two pictures of the same person. These come from a third model compiled
into Rangée, SFace of the OpenCV Zoo (Apache License 2.0; OpenCV does not
say which photos it was trained on). They are kept in each album's
database, to group faces by person.

## People

The left panel has a People section: the people you named, then the groups
of faces that look like one person and that nobody named yet, then the
faces like no other, then those you set aside. Faces are grouped across the
whole drive, once their photos are measured.

A line opens a page with the small pictures of its faces:

- Faces are selected as photos are: the tick at the lower right of a face
  selects it along with those already selected; once several are selected,
  a plain click on another adds it and a click on a selected one takes it
  away. With the keyboard, the arrows move from face to face, Shift with
  an arrow selects several, Ctrl+A selects all and Escape none.
- **Save name** gives the name typed to the selected faces, or to every
  face of the page when none is selected. On the page of a person it
  renames them; giving the name of someone else makes one person of the
  two.
- Faces that look like someone you named are shown on that person's page
  with a "?". Nothing is named without you: **Yes, it is** names them,
  **No, it is not** sends them back, and they are not proposed for that
  person again.
- **Set aside** is for what is not a face, or for people you do not want to
  name; **Take back**, on the page of the faces set aside, undoes it.
- **Photos** shows the photos of the person.
- A right click on a face opens a menu about the selected faces, or about
  that face when it is not one of them: Yes, it is; No, it is not; Name…,
  which asks whose they are; Set aside or Take back; **Show the photo**,
  which opens the photo the face was found in; and **Mark the photo for
  the trash**, which marks the photos of the selected faces as the Delete
  key does on a page of photos. Nothing is moved before "Move to trash" is
  pressed there.

The heading "People" of the left panel opens a page with one face for each
person and each group; a click on a person shows their photos. A right
click on a line of the People section offers the same actions for all its
faces: Photos, Rename…, Name…, Set aside, Take back, and **Merge with…**,
which makes the faces those of another person you named.

Rangée does not retrain anything, but what you say is used at once: a new
face is compared with the faces you gave a name to, so each face named or
confirmed makes the next proposals for that person better, and a face you
refused for someone is never proposed for them again.

The names are kept in each album's database, with the faces, and written
in the XMP file Rangée keeps for the photo, in the standard IPTC field
"Person shown" (`Iptc4xmpExt:PersonInImage`), which other software reads.
That field is Rangée's: it holds the names given to the faces of the
photo and nothing else, so a name typed there by other software is taken
out the next time Rangée writes the file.

Limits: two people who look alike may be put in one group (name the faces
of each to tell them apart); the numbers of the groups not named change as
faces are named; a photo moved to another album is looked at again there,
and the names of its faces are lost.

## Publishing to Immich

Rangée can send photos to an [Immich](https://immich.app/) server of yours.
Nothing is sent unless you press Publish and confirm.

**Setting it up.** In the settings, under Publishing, give the address of
the server (`https://photos.example.org`) and a key. The key is made in
Immich, in your account settings, under API keys. Immich asks what the key
may do; tick these eight permissions and no other:

| Permission | What Rangée does with it |
|---|---|
| `asset.upload` | Asks the server which files it holds already, and sends the others |
| `album.read` | Lists your albums, to find the one you named; the Test button of the settings uses it too |
| `album.create` | Makes that album when none has that name |
| `albumAsset.create` | Puts the photos sent in the album |
| `stack.create` | Stacks the raw file under its picture, when you send both |
| `asset.read` | Home page: finds the four latest photos of the account |
| `asset.view` | Home page: fetches the small picture of each of them |
| `asset.statistics` | Home page: counts the photos and films of the account |

With these, the key cannot download the full files, change or delete a
photo, nor touch anything else of the account. Rangée asks the server for
nothing else. Without the last three, publishing works all the same: only
the home page says what the server answered instead of showing photos. A key that lacks one of them is refused by the server when that
permission is needed: publishing stops there and tells what the server
answered.

**Save** puts the key in the keyring of the computer (the Secret Service,
GNOME Keyring or KWallet), never on the drive of the photos nor in
Rangée's settings. The field then shows dots, and never the key itself.
**Test** asks the server whether it takes the key that is saved, and tells
its version. **Forget** takes the key out of the keyring.

**Publishing.** Select photos and press Publish, or right-click an album
and choose "Publish…" for all its photos. A window asks two things:

- the Immich album to put them in. The name of the Rangée album is
  proposed when the photos are all of one album; an album of that name is
  made on the server when there is none. Leave it empty to send to the
  timeline only.
- whether to send the raw files too. Without it, one file goes for each
  photo: the latest exported copy when there is one, else its JPEG or HEIF,
  else its raw file. With it, the photo's other files follow, stacked under
  the first.

With each file goes what you said of the photo, in an XMP file made for
Immich: the caption as description, the stars, and the keywords and the
names of the people as tags. The XMP files on the drive are not changed.

A file the server holds already (same content) is not sent again, so
publishing twice is harmless. A file the server refuses, for its format
for instance, is named in the Log and the others still go. The job runs in
the Tasks panel and can be stopped.

**What is remembered.** Each album's database records, for each photo,
that it went to Immich, when, and the link to it on the server. A
published photo carries a "↑" beside its formats, and the panel about the
selected photo (Ctrl+I) has a "Published" line with that link.

Limits: videos are not sent; a photo taken away from Immich is not taken
away here, nor the other way round; what you change of a photo after it
was sent (stars, caption, keywords, names) is not sent again. This was
written from Immich's published interface, the same in versions 3.4.3 and
4.0.0, and checked against a stand-in server only: it has not been tried
on a real Immich server yet.

## Place names, the map and the network

Rangée works without a network, with three exceptions: naming places,
drawing the map, and publishing to Immich when you ask for it (see above).

The positions of the photos of a source drive, and of the photos on the working
drive, rounded to about a kilometre, are sent to an
[OpenStreetMap Nominatim](https://nominatim.org/) service, which answers with
the name of each place. Each place is asked once: the answer is kept on the
working drive. When you set the position of a photo by typing a place name,
that name is sent to the same service to find where it is; typing coordinates
sends nothing. Nothing else is sent, and no photo ever is.

The address of the service is a setting; leave it empty to send nothing.
Place names from the default service are © OpenStreetMap contributors.

The map page downloads the pictures of the map, its tiles, from the
OpenStreetMap tile server, which thus learns which areas are looked at.
Tiles are kept in the computer's cache folder so that they are asked once.
The panel about the selected photos (Ctrl+I) shows a small map with a pin
where each was taken, and downloads tiles in the same way. Nothing is
downloaded before the map page is opened, or before that panel shows a photo
that has a position, and no photo or position is sent.

## What works where

Rangée runs on Linux only today. What it can do depends on how it is
installed.

| Feature | Linux, built from source or `.deb` | Linux, Flatpak | macOS, Windows |
|---|---|---|---|
| Import, verify, browse, albums, map, positions | Yes | It starts and opens a working drive; the rest is not tried yet | No |
| Health of the working drive on its card | Yes, with the UDisks2 service running | Allowed by the package, not tried yet | No |
| Full health report (administrator password) | Yes, with `smartmontools` and `pkexec` installed | No: a Flatpak cannot run a program as administrator | No |
| Import from a phone or a camera by USB | Yes, with libgphoto2 installed | No: the package holds no libgphoto2 and asks for no USB device yet | No |
| Reading all the files of a memory card | Yes | Not tried yet | No |
| Reading a whole memory card (administrator password) | Yes, with `pkexec` installed | No: a Flatpak cannot run a program as administrator | No |
| Connecting a network drive with a click | Yes, for SMB shares opened through the file manager (gvfs) | Not tried yet | No |
| Choosing the programs that open a photo | Yes | No: the programs installed on the computer are not listed | No |
| Render with darktable | Yes, with darktable installed (package or Flatpak) | No: a Flatpak cannot start a program of the computer; the button is not shown | No |
| Publishing to Immich | Yes, with a keyring service running (GNOME Keyring, KWallet) | Not tried yet: the package does not ask for the keyring yet | No |
| HEIF photos | Yes, faster with `libheif-plugin-jpegdec` | Not tried yet | No |
| Playing videos in the viewer | Yes, for the formats the installed GStreamer plugins read (`gstreamer1.0-plugins-good` and `gstreamer1.0-libav` play a camera's MP4) | Not tried yet | No |

"Not tried yet" means the code is there and nothing is known to prevent it,
but nobody has run it that way.

There is no macOS or Windows version: Rangée does not build there (the code
refuses to compile on anything but Linux). A port is planned. The drive
health, the full health report and the click that connects a network drive
rest on Linux services, so they will be left out there or done another way.

## Build and run

Requirements:

- Rust with Cargo, edition 2024.
- The development files of GTK 4 (4.22 or later), libadwaita (1.6 or
  later) and libshumate (`libshumate-dev` on Debian and Ubuntu).
- The development files of libgphoto2 (`libgphoto2-dev`), to import from
  phones and cameras by USB, and libclang with its own headers, which the
  build uses to read them (on Ubuntu, `libclang-common-21-dev` was missing).
- The development files of libheif, 1.20 or later (`libheif-dev`), to read
  HEIF photos. With the plugin `libheif-plugin-jpegdec` installed, the small
  pictures of HEIF photos from a camera are made much faster.

```
cargo run --release -p rangee
```

Options, mostly useful for trying Rangée without touching a real drive:

```
rangee [--card FOLDER]... [--library FOLDER]... [--go PLACE]
```

- `--card FOLDER` treats a folder (which must contain `DCIM`) as a memory
  card.
- `--library FOLDER` treats a folder as a working drive.
- `--go PLACE` opens on a place, written as in the bookmarks file.

## Packages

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

Both fetch by themselves what Rangée needs and the computer lacks: the
`.deb` names the system libraries it uses (GTK, libadwaita, the map library,
the HEIF library and its HEVC reader), and the Flatpak file says where the
GNOME runtime is found (Flathub). The face models and all the Rust code are
inside the program. The `.deb` is built against the libraries of the
computer that builds it, and installs on that system or a newer one.

The Flatpak build needs `flatpak-builder`, the GNOME 50 SDK and its Rust
extension. The first time, it downloads the crates, and the sources of the
map library (libshumate) and of protobuf-c, which the GNOME runtime lacks. What the Flatpak cannot
do is listed under "What works where".

## Tests

```
cargo test
```

## Code

- `rangee-core`: scanning, copying, hashing, databases and verification. It
  does not depend on GTK.
- `rangee`: the GTK 4 and libadwaita application.

## Licence

Rangée is free software, licensed under the GNU General Public License,
version 3 or (at your option) any later version. See [LICENSE](LICENSE).

What is compiled into the program is under licences that allow it: the Rust
packages (MIT, Apache 2.0, BSD, ISC, Zlib, Unicode and the like; LGPL 2.1
for `gphoto2`, which that licence lets a GPL program hold) and the
face models (Apache 2.0). Apache 2.0 goes with version 3 of the GPL, not
with version 2. The system libraries it uses are under the LGPL (GTK,
libadwaita, libshumate, libheif, libde265, libgphoto2), BSD (protobuf-c) or in the
public domain (SQLite). The packages carry the licence texts of all that is
compiled in, gathered by `packaging/third-party-licences.py`: under
`/usr/share/doc/rangee/third-party` for the `.deb`, under
`share/licenses/rangee/third-party` in the Flatpak.
