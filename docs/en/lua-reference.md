# Lua reference

All that a script can use in *rangée*, each with an example. How to write a script and run it is told in [the documentation](rangee.md#scripts).

What follows `-->` in an example is what it prints.

![The mascot of rangée](../../bowerbird.svg)

## Contents

- [The photo › To read](#the-photo--to-read)
- [The photo › To read and change](#the-photo--to-read-and-change)
- [The photo › Keywords](#the-photo--keywords)
- [The photo › Album and trash](#the-photo--album-and-trash)
- [The photo › The model that looks at photos](#the-photo--the-model-that-looks-at-photos)
- [The photo › Other programs](#the-photo--other-programs)
- [To show a line](#to-show-a-line)
- [The Lua language › To build a script](#the-lua-language--to-build-a-script)
- [The Lua language › Lists and errors](#the-lua-language--lists-and-errors)
- [The Lua language › Texts: string](#the-lua-language--texts-string)
- [The Lua language › Lists: table](#the-lua-language--lists-table)
- [The Lua language › Numbers: math](#the-lua-language--numbers-math)
- [The Lua language › Letters with accents: utf8](#the-lua-language--letters-with-accents-utf8)

## The photo › To read

### `image.filename`

The name of the file of the photo.

```lua
print(image.filename)
```

### `image.exif_datetime_taken`

When the photo was taken: year, month, day, hours, minutes and seconds.

```lua
print(image.exif_datetime_taken)
```

### `image.exif_model`

The camera, or nil when it is not known.

```lua
if image.exif_model then
    image:attach_tag(image.exif_model)
end
```

### `image.exif_lens`

The lens, or nil when it is not known.

```lua
if image.exif_lens then
    print(image.exif_lens)
end
```

### `image.latitude`

The latitude in degrees, or nil when the place is not known.

```lua
if image.latitude and image.latitude < 0 then
    print("South of the equator")
end
```

### `image.longitude`

The longitude in degrees, or nil when the place is not known.

```lua
if image.longitude and image.longitude < 0 then
    print("West of Greenwich")
end
```

### `image.country`

The country, or nil when it is not known.

```lua
if image.country then
    image:attach_tag(image.country)
end
```

### `image.city`

The city, or nil when it is not known.

```lua
if image.city and image.title == "" then
    image.title = image.city
end
```

### `image.album`

The name of the album, or nil for a photo in no album.

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

### `image.people`

The list of the people named on the photo.

```lua
for _, name in ipairs(image.people) do
    print(name)
end
```

### `image.marked`

Whether the photo is marked for the trash: true or false.

```lua
if image.marked then
    print(image.filename)
end
```

## The photo › To read and change

### `image.rating`

Your hearts, from 0 to 5.

```lua
if image.rating == 0 then
    image.rating = 3
end
```

### `image.title`

The title. It is "" when there is none.

```lua
if image.title == "" then
    image.title = "On stage"
end
```

### `image.description`

The caption. It is "" when there is none.

```lua
image.description = "The band plays its last song"
```

### `image.red`

The red label: true or false. A photo has one label at most.

```lua
image.red = true
```

### `image.yellow`

The yellow label: true or false. A photo has one label at most.

```lua
image.yellow = image.rating == 3
```

### `image.green`

The green label: true or false. A photo has one label at most.

```lua
if image.rating == 5 then
    image.green = true
end
```

### `image.blue`

The blue label: true or false. A photo has one label at most.

```lua
image.blue = image.album == nil
```

### `image.purple`

The purple label: true or false. A photo has one label at most.

```lua
image.purple = false
```

## The photo › Keywords

### `image:has_tag()`

Whether the photo has this keyword: true or false.

```lua
if image:has_tag("concert") then
    image.rating = 3
end
```

### `image:get_tags()`

The list of the keywords of the photo.

```lua
for _, word in ipairs(image:get_tags()) do
    print(word)
end
```

### `image:attach_tag()`

Adds a keyword.

```lua
image:attach_tag("concert")
```

### `image:detach_tag()`

Takes a keyword away.

```lua
image:detach_tag("concert")
```

## The photo › Album and trash

### `image:move_to()`

Moves the photo to this album, which is made if it does not exist.

```lua
if image.rating == 5 then
    image:move_to("Best photos")
end
```

### `image:mark()`

Marks the photo for the trash.

```lua
if image.rating == 1 then
    image:mark()
end
```

### `image:unmark()`

Takes the mark for the trash away.

```lua
if image.rating > 3 then
    image:unmark()
end
```

## The photo › The model that looks at photos

### `image:ask()`

Asks the LLM about the photo, and gives its answer. With a list, the answer is one of the list; without one, it is a text. Each question takes a few seconds.

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

## The photo › Other programs

### `image:run()`

Runs another program, with the words it needs. Only once you allowed it in the settings, under Scripts.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

### `image.copy`

Where to find the copy of the photo made for the other programs. It is deleted when they end.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

## To show a line

### `print()`

Shows a line: under the script when you try it, in the Log when you run it.

```lua
print(image.filename, image.rating)
```

## The Lua language › To build a script

### `--`

A note for yourself: the rest of the line does nothing.

```lua
-- Only the best photos
print(image.filename)
```

### `if … then … end`

Does something only when a condition is true.

```lua
if image.rating == 5 then
    image.green = true
elseif image.rating == 4 then
    image.blue = true
else
    print(image.filename)
end
```

### `== ~= < > <= >=`

Compares: equal, different, less, more, less or equal, more or equal.

```lua
print(image.rating >= 4)
```

### `and, or, not`

Joins conditions.

```lua
if image.rating == 5 and not image.marked then
    image.green = true
end
```

### `..`

Joins two texts.

```lua
image.title = "Photo " .. image.filename
```

### `+ - * / // % ^`

Counts. // divides without decimals, % gives what is left, ^ is the power.

```lua
print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0
```

### `#`

The length of a text or of a list.

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

### `local`

Gives a name to something, to use it further down.

```lua
local word = "concert"
if image:has_tag(word) then
    image.title = word
end
```

### `for … in ipairs() do … end`

Does the same with each item of a list.

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

### `for … = 1, 5 do … end`

Does the same several times, counting.

```lua
for number = 1, 3 do
    print(number)
end
```

### `while … do … end`

Does the same as long as a condition is true.

```lua
local left = 3
while left > 0 do
    left = left - 1
end
print(left)  --> 0
```

### `break`

Leaves a loop before its end.

```lua
for _, word in ipairs(image:get_tags()) do
    if word == "concert" then
        image.rating = 5
        break
    end
end
```

### `function … end`

Gives a name to several lines, to use them more than once.

```lua
local function twice(number)
    return number * 2
end
print(twice(4))  --> 8
```

### `return`

Ends the script for this photo, or gives the result of a function.

```lua
if image.rating < 3 then
    return
end
image.green = true
```

### `{ }`

A list, or a table of names and values.

```lua
local short = { Paris = "PAR", Tokyo = "TYO" }
print(short["Tokyo"])  --> TYO
```

## The Lua language › Lists and errors

### `ipairs()`

Goes through a list in its order, with the number of each item.

```lua
for number, name in ipairs(image.people) do
    print(number, name)
end
```

### `pairs()`

Goes through a table of names and values, in no order.

```lua
for city, code in pairs({ Paris = "PAR" }) do
    print(city, code)
end
```

### `next()`

The first item of a table, or nil when it is empty.

```lua
if next(image.people) == nil then
    print("Nobody")
end
```

### `select()`

The values from this number on.

```lua
print(select(2, "a", "b", "c"))  --> b c
```

### `type()`

What a value is: "string", "number", "boolean", "table", "function" or "nil".

```lua
print(type("Paris"))  --> string
```

### `tostring()`

Turns a value into a text.

```lua
print(tostring(12) .. " photos")  --> 12 photos
```

### `tonumber()`

Turns a text into a number, or gives nil when it is none.

```lua
print(tonumber("12") + 1)  --> 13
```

### `assert()`

Stops the script with this message when the value is false or nil.

```lua
assert(#image.filename > 0, "a file has a name")
```

### `error()`

Stops the script with this message.

```lua
if image.rating > 5 then
    error("this cannot be")
end
```

### `pcall()`

Runs a function and goes on if it fails: gives false and the error.

```lua
local well = pcall(function() image.rating = 9 end)
print(well)  --> false
```

## The Lua language › Texts: string

### `string.len()`

The length of a text, in bytes: a letter with an accent counts for two or more.

```lua
print(string.len("Tour"))  --> 4
```

### `string.lower()`

In small letters. Letters with accents stay as they are.

```lua
print(string.lower("Paris"))  --> paris
```

### `string.upper()`

In capitals. Letters with accents stay as they are.

```lua
print(string.upper("Paris"))  --> PARIS
```

### `string.sub()`

A part of a text, from one place to another.

```lua
print(string.sub("DSCF0001", 1, 4))  --> DSCF
```

### `string.find()`

Where a text is found in another one, or nil.

```lua
print(string.find("DSCF0001", "0001"))  --> 5 8
```

### `string.match()`

The part of a text that has this pattern, or nil. %d is a figure, %a a letter, + means several.

```lua
print(string.match("DSCF0001", "%d+"))  --> 0001
```

### `string.gmatch()`

Goes through all the parts that have this pattern.

```lua
for word in string.gmatch("On stage", "%a+") do
    print(word)
end
```

### `string.gsub()`

Replaces a text by another one, and tells how many times.

```lua
print(string.gsub("on_the_stage", "_", " "))  --> on the stage 2
```

### `string.format()`

Writes values in a given form: %03d is a number with three figures, %.1f one decimal, %s a text.

```lua
print(string.format("%03d", 7))  --> 007
```

### `string.rep()`

The same text several times.

```lua
print(string.rep("-", 5))  --> -----
```

### `string.reverse()`

The text from its end to its beginning.

```lua
print(string.reverse("abc"))  --> cba
```

### `string.byte()`

The code of a letter.

```lua
print(string.byte("A"))  --> 65
```

### `string.char()`

The letter of a code.

```lua
print(string.char(65))  --> A
```

## The Lua language › Lists: table

### `table.concat()`

Joins the items of a list into one text.

```lua
image.description = table.concat(image:get_tags(), ", ")
```

### `table.insert()`

Adds an item to a list.

```lua
local words = { "stage" }
table.insert(words, "concert")
print(#words)  --> 2
```

### `table.remove()`

Takes an item away from a list, by its number.

```lua
local words = { "stage", "concert" }
table.remove(words, 1)
print(words[1])  --> concert
```

### `table.sort()`

Puts a list in order.

```lua
local words = { "stage", "concert" }
table.sort(words)
print(words[1])  --> concert
```

### `table.unpack()`

The items of a list, one by one.

```lua
print(table.unpack({ 1, 2, 3 }))  --> 1 2 3
```

### `table.pack()`

Makes a list of values, with their number in n.

```lua
print(table.pack("a", "b").n)  --> 2
```

### `table.move()`

Copies items of a list to another place of it.

```lua
local words = { "a", "b" }
table.move(words, 1, 2, 3)
print(table.concat(words))  --> abab
```

## The Lua language › Numbers: math

### `math.floor()`

The whole number below.

```lua
print(math.floor(2.7))  --> 2
```

### `math.ceil()`

The whole number above.

```lua
print(math.ceil(2.1))  --> 3
```

### `math.min()`

The smallest of the numbers.

```lua
print(math.min(3, 8))  --> 3
```

### `math.max()`

The largest of the numbers.

```lua
print(math.max(3, 8))  --> 8
```

### `math.abs()`

The number without its minus sign.

```lua
print(math.abs(-3))  --> 3
```

### `math.random()`

A whole number at random, between two others.

```lua
print(math.random(1, 6))
```

### `math.randomseed()`

Makes math.random() give the same numbers each time.

```lua
math.randomseed(42)
print(math.random(1, 6))
```

### `math.sqrt()`

The square root.

```lua
print(math.sqrt(9))  --> 3.0
```

### `math.exp()`

The number e to this power.

```lua
print(math.exp(0))  --> 1.0
```

### `math.log()`

The logarithm, in the base you give.

```lua
print(math.log(8, 2))  --> 3.0
```

### `math.fmod()`

What is left of a division.

```lua
print(math.fmod(7, 2))  --> 1
```

### `math.modf()`

The whole part of a number, and its decimals.

```lua
print(math.modf(2.5))  --> 2 0.5
```

### `math.type()`

Whether a number is whole ("integer") or has decimals ("float").

```lua
print(math.type(3))  --> integer
```

### `math.tointeger()`

The number without decimals, or nil when it has some.

```lua
print(math.tointeger(3.0))  --> 3
```

### `math.pi`

The number pi.

```lua
print(math.floor(math.pi * 100))  --> 314
```

### `math.huge`

More than any number.

```lua
print(1 < math.huge)  --> true
```

### `math.maxinteger`

The largest whole number.

```lua
print(math.maxinteger)
```

### `math.mininteger`

The smallest whole number.

```lua
print(math.mininteger)
```

### `math.rad()`

Turns degrees into radians.

```lua
print(math.rad(180) == math.pi)  --> true
```

### `math.deg()`

Turns radians into degrees.

```lua
print(math.deg(math.pi))  --> 180.0
```

### `math.sin()`

The sine of an angle in radians.

```lua
print(math.sin(0))  --> 0.0
```

### `math.cos()`

The cosine of an angle in radians.

```lua
print(math.cos(0))  --> 1.0
```

### `math.tan()`

The tangent of an angle in radians.

```lua
print(math.tan(0))  --> 0.0
```

### `math.asin()`

The angle that has this sine, in radians.

```lua
print(math.asin(0))  --> 0.0
```

### `math.acos()`

The angle that has this cosine, in radians.

```lua
print(math.acos(1))  --> 0.0
```

### `math.atan()`

The angle that has this tangent, in radians.

```lua
print(math.atan(0))  --> 0.0
```

## The Lua language › Letters with accents: utf8

### `utf8.len()`

How many letters a text has, those with accents too.

```lua
print(utf8.len("rangée"))  --> 6
```

### `utf8.char()`

The letter of a Unicode number.

```lua
print(utf8.char(233))  --> é
```

### `utf8.codepoint()`

The Unicode number of a letter.

```lua
print(utf8.codepoint("é"))  --> 233
```

### `utf8.codes()`

Goes through the letters of a text, with their place and Unicode number.

```lua
for place, number in utf8.codes("é") do
    print(place, number)
end
```

### `utf8.offset()`

The byte where a letter begins, by its number.

```lua
print(utf8.offset("rangée", 6))  --> 7
```

### `utf8.charpattern`

The pattern of one letter, for string.gmatch().

```lua
for letter in string.gmatch("né", utf8.charpattern) do
    print(letter)
end
```
