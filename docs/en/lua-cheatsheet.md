# Lua scripts in *rangée*: cheat sheet

A script is run once for each photo, which is called `image`. *rangée* lists
what would change, and nothing is written until you agree. A script never
deletes a photo and never changes its file.

## A whole script

```lua
-- name: Best of the concerts
-- about: Green label for the best ones
if image.rating < 4 or image.marked then
    return
end
if image:has_tag("concert") then
    image.green = true
    image:move_to("Best concerts")
end
```

The first two lines, which you can leave out, give its name and say what it
does.

## The photo: to read and change

| Write | What it is |
|---|---|
| `image.rating = 5` | Your hearts, from 0 to 5 |
| `image.title = "On stage"` | The title. `""` when there is none |
| `image.description = "…"` | The caption. `""` when there is none |
| `image.green = true` | A label: `red`, `yellow`, `green`, `blue` or `purple`. One at most |

## The photo: to read

| Write | What it is |
|---|---|
| `image.filename` | `"DSCF0001.JPG"` |
| `image.exif_datetime_taken` | `"2026:06:21 18:32:10"` |
| `image.exif_model` | The camera, or `nil` |
| `image.exif_lens` | The lens, or `nil` |
| `image.latitude`, `image.longitude` | In degrees, or `nil` |
| `image.country`, `image.city` | Or `nil` |
| `image.album` | Its name, or `nil` when in no album |
| `image.people` | The list of the people named |
| `image.marked` | `true` when marked for the trash |

## The photo: to do

| Write | What it does |
|---|---|
| `image:has_tag("concert")` | `true` when it has this keyword |
| `image:get_tags()` | The list of its keywords |
| `image:attach_tag("concert")` | Adds a keyword |
| `image:detach_tag("concert")` | Takes a keyword away |
| `image:move_to("Best photos")` | Moves it to an album, made if needed |
| `image:mark()` | Marks it for the trash |
| `image:unmark()` | Takes the mark away |
| `print(image.filename)` | Shows a line |

A dot reads or changes something: `image.title`. A colon does something:
`image:mark()`.

## Recipes

The album as title, when there is none:

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

The year and the month as keywords:

```lua
local year, month = string.match(
    image.exif_datetime_taken, "(%d+):(%d+)")
if year then
    image:attach_tag(year)
    image:attach_tag(year .. "-" .. month)
end
```

Each person as a keyword:

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

One keyword in place of another:

```lua
if image:has_tag("gig") then
    image:detach_tag("gig")
    image:attach_tag("concert")
end
```

The town and the country as caption:

```lua
if image.description == "" and image.city then
    image.description = image.city
        .. ", " .. (image.country or "")
end
```

What has no keyword yet:

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

## The language

| Write | What it does |
|---|---|
| `-- a note` | The rest of the line does nothing |
| `local word = "concert"` | Gives a name to something |
| `if … then … elseif … else … end` | Chooses |
| `== ~= < > <= >=` | Equal, different, less, more… |
| `and`, `or`, `not` | Joins conditions |
| `"Photo " .. image.filename` | Joins texts |
| `#image.people` | The length of a list or of a text |
| `for _, item in ipairs(list) do … end` | Goes through a list |
| `for number = 1, 5 do … end` | Counts |
| `while … do … end` | As long as it is true |
| `break` | Leaves a loop |
| `return` | Goes on to the next photo |
| `local function twice(x) … end` | Lines to use again |
| `{ "a", "b" }` | A list. The first item is `list[1]` |
| `{ Paris = "PAR" }` | Names and values |

## Texts and numbers

| Write | What it gives |
|---|---|
| `string.lower("Paris")` | `paris` |
| `string.upper("Paris")` | `PARIS` |
| `string.sub("DSCF0001", 1, 4)` | `DSCF` |
| `string.match("DSCF7", "%d+")` | `7` |
| `string.find("DSCF7", "SC")` | `2 3` |
| `string.gsub("a_b", "_", "-")` | `a-b 1` |
| `string.format("%03d", 7)` | `007` |
| `table.concat({ "a", "b" }, "+")` | `a+b` |
| `tostring(12)` | `12` |
| `tonumber("12") + 1` | `13` |
| `math.floor(2.7)` | `2` |
| `utf8.len("rangée")` | `6` |

In a pattern, `%d` is a figure, `%a` a letter, `.` anything, `+` several and
`%.` a dot. Brackets choose what is given back.

## Watch out

- What may be `nil` is checked first: `if image.city then`.
- `=` gives a value, `==` compares.
- `image.rating` is a number, `image.title` a text: `"5" == 5` is `false`.
- `string.lower()` leaves letters with accents as they are.
- Files, the network and the clock are out of reach.

## A question to the LLM

It looks at the photo and answers. With a list, the answer is one of the
list; without one, it is a text.

```lua
local dog = image:ask("A dog?", {"yes", "no"})
if dog == "yes" then
    image:attach_tag("dog")
end
```

It needs the LLM enabled, in **Settings**, **AI**. Each question takes a few
seconds. For a video, the answer is `nil`.

## Another program

Only once you allowed it, in **Settings**, **Scripts**:

```lua
image:run("cp", image.copy, "/home/me/website/")
```

It gets a copy of the photo, deleted afterwards. *rangée* cannot undo what a
program does.

## In *rangée* and in a terminal

**Settings**, **Scripts**, **New script** opens the editor. **Try** shows
what would change, and changes nothing. To run a script, select photos,
right-click, and choose it under **Scripts**.

```
rangee --run green-label --on "hearts:5"
```
