# Lua-naslag

Alles wat een script in *rangée* kan gebruiken, telkens met een voorbeeld. Hoe u een script schrijft en uitvoert, staat in [de documentatie](rangee.md#scripts).

Wat in een voorbeeld op `-->` volgt, is wat het toont.

![De mascotte van rangée](../../bowerbird.svg)

## Inhoud

- [De foto › Om te lezen](#de-foto--om-te-lezen)
- [De foto › Om te lezen en te wijzigen](#de-foto--om-te-lezen-en-te-wijzigen)
- [De foto › Trefwoorden](#de-foto--trefwoorden)
- [De foto › Album en prullenbak](#de-foto--album-en-prullenbak)
- [De foto › Het model dat naar de foto’s kijkt](#de-foto--het-model-dat-naar-de-fotos-kijkt)
- [De foto › Andere programma’s](#de-foto--andere-programmas)
- [Om een regel te tonen](#om-een-regel-te-tonen)
- [De taal Lua › Om een script op te bouwen](#de-taal-lua--om-een-script-op-te-bouwen)
- [De taal Lua › Lijsten en fouten](#de-taal-lua--lijsten-en-fouten)
- [De taal Lua › Teksten: string](#de-taal-lua--teksten-string)
- [De taal Lua › Lijsten: table](#de-taal-lua--lijsten-table)
- [De taal Lua › Getallen: math](#de-taal-lua--getallen-math)
- [De taal Lua › Letters met een accent: utf8](#de-taal-lua--letters-met-een-accent-utf8)

## De foto › Om te lezen

### `image.filename`

De naam van het bestand van de foto.

```lua
print(image.filename)
```

### `image.exif_datetime_taken`

Wanneer de foto is gemaakt: jaar, maand, dag, uren, minuten en seconden.

```lua
print(image.exif_datetime_taken)
```

### `image.exif_model`

De camera, of nil als die niet bekend is.

```lua
if image.exif_model then
    image:attach_tag(image.exif_model)
end
```

### `image.exif_lens`

Het objectief, of nil als dat niet bekend is.

```lua
if image.exif_lens then
    print(image.exif_lens)
end
```

### `image.latitude`

De breedtegraad, of nil als de plaats niet bekend is.

```lua
if image.latitude and image.latitude < 0 then
    print("South of the equator")
end
```

### `image.longitude`

De lengtegraad, of nil als de plaats niet bekend is.

```lua
if image.longitude and image.longitude < 0 then
    print("West of Greenwich")
end
```

### `image.country`

Het land, of nil als dat niet bekend is.

```lua
if image.country then
    image:attach_tag(image.country)
end
```

### `image.city`

De stad, of nil als die niet bekend is.

```lua
if image.city and image.title == "" then
    image.title = image.city
end
```

### `image.album`

De naam van het album, of nil voor een foto zonder album.

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

### `image.people`

De lijst van de personen die op de foto een naam hebben.

```lua
for _, name in ipairs(image.people) do
    print(name)
end
```

### `image.marked`

Of de foto is gemarkeerd voor de prullenbak: true (ja) of false (nee).

```lua
if image.marked then
    print(image.filename)
end
```

## De foto › Om te lezen en te wijzigen

### `image.rating`

Uw hartjes, van 0 tot 5.

```lua
if image.rating == 0 then
    image.rating = 3
end
```

### `image.title`

De titel. Die is "" als er geen is.

```lua
if image.title == "" then
    image.title = "On stage"
end
```

### `image.description`

Het bijschrift. Dat is "" als er geen is.

```lua
image.description = "The band plays its last song"
```

### `image.red`

Het rode label: true (ja) of false (nee). Een foto heeft hoogstens één label.

```lua
image.red = true
```

### `image.yellow`

Het gele label: true (ja) of false (nee). Een foto heeft hoogstens één label.

```lua
image.yellow = image.rating == 3
```

### `image.green`

Het groene label: true (ja) of false (nee). Een foto heeft hoogstens één label.

```lua
if image.rating == 5 then
    image.green = true
end
```

### `image.blue`

Het blauwe label: true (ja) of false (nee). Een foto heeft hoogstens één label.

```lua
image.blue = image.album == nil
```

### `image.purple`

Het paarse label: true (ja) of false (nee). Een foto heeft hoogstens één label.

```lua
image.purple = false
```

## De foto › Trefwoorden

### `image:has_tag()`

Of de foto dit trefwoord heeft: true (ja) of false (nee).

```lua
if image:has_tag("concert") then
    image.rating = 3
end
```

### `image:get_tags()`

De lijst van de trefwoorden van de foto.

```lua
for _, word in ipairs(image:get_tags()) do
    print(word)
end
```

### `image:attach_tag()`

Voegt een trefwoord toe.

```lua
image:attach_tag("concert")
```

### `image:detach_tag()`

Haalt een trefwoord weg.

```lua
image:detach_tag("concert")
```

## De foto › Album en prullenbak

### `image:move_to()`

Verplaatst de foto naar dit album, dat wordt gemaakt als het niet bestaat.

```lua
if image.rating == 5 then
    image:move_to("Best photos")
end
```

### `image:mark()`

Markeert de foto voor de prullenbak.

```lua
if image.rating == 1 then
    image:mark()
end
```

### `image:unmark()`

Haalt de markering voor de prullenbak weg.

```lua
if image.rating > 3 then
    image:unmark()
end
```

## De foto › Het model dat naar de foto’s kijkt

### `image:ask()`

Stelt het LLM een vraag over de foto en geeft het antwoord. Met een lijst is het antwoord er een uit de lijst; zonder lijst is het een tekst. Elke vraag duurt enkele seconden.

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

## De foto › Andere programma’s

### `image:run()`

Start een ander programma, met de woorden die het nodig heeft. Alleen als u dat hebt toegestaan in de instellingen, onder Scripts.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

### `image.copy`

Waar de kopie van de foto staat die voor de andere programma’s is gemaakt. Die wordt verwijderd als ze klaar zijn.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

## Om een regel te tonen

### `print()`

Toont een regel: onder het script als u het probeert, in het Logboek als u het start.

```lua
print(image.filename, image.rating)
```

## De taal Lua › Om een script op te bouwen

### `--`

Een notitie voor uzelf: de rest van de regel doet niets.

```lua
-- Only the best photos
print(image.filename)
```

### `if … then … end`

Doet iets alleen als een voorwaarde waar is.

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

Vergelijkt: gelijk, verschillend, kleiner, groter, kleiner of gelijk, groter of gelijk.

```lua
print(image.rating >= 4)
```

### `and, or, not`

Voegt voorwaarden samen.

```lua
if image.rating == 5 and not image.marked then
    image.green = true
end
```

### `..`

Voegt twee teksten samen.

```lua
image.title = "Photo " .. image.filename
```

### `+ - * / // % ^`

Rekent. // deelt zonder decimalen, % geeft wat overblijft, ^ is de macht.

```lua
print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0
```

### `#`

De lengte van een tekst of van een lijst.

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

### `local`

Geeft iets een naam, om het verderop te gebruiken.

```lua
local word = "concert"
if image:has_tag(word) then
    image.title = word
end
```

### `for … in ipairs() do … end`

Doet hetzelfde met elk onderdeel van een lijst.

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

### `for … = 1, 5 do … end`

Doet hetzelfde meerdere keren, en telt daarbij.

```lua
for number = 1, 3 do
    print(number)
end
```

### `while … do … end`

Doet hetzelfde zolang een voorwaarde waar is.

```lua
local left = 3
while left > 0 do
    left = left - 1
end
print(left)  --> 0
```

### `break`

Verlaat een lus voor het einde.

```lua
for _, word in ipairs(image:get_tags()) do
    if word == "concert" then
        image.rating = 5
        break
    end
end
```

### `function … end`

Geeft meerdere regels een naam, om ze meer dan eens te gebruiken.

```lua
local function twice(number)
    return number * 2
end
print(twice(4))  --> 8
```

### `return`

Beëindigt het script voor deze foto, of geeft het resultaat van een functie.

```lua
if image.rating < 3 then
    return
end
image.green = true
```

### `{ }`

Een lijst, of een tabel van namen en waarden.

```lua
local short = { Paris = "PAR", Tokyo = "TYO" }
print(short["Tokyo"])  --> TYO
```

## De taal Lua › Lijsten en fouten

### `ipairs()`

Doorloopt een lijst op volgorde, met het nummer van elk onderdeel.

```lua
for number, name in ipairs(image.people) do
    print(number, name)
end
```

### `pairs()`

Doorloopt een tabel van namen en waarden, zonder volgorde.

```lua
for city, code in pairs({ Paris = "PAR" }) do
    print(city, code)
end
```

### `next()`

Het eerste onderdeel van een tabel, of nil als die leeg is.

```lua
if next(image.people) == nil then
    print("Nobody")
end
```

### `select()`

De waarden vanaf dit nummer.

```lua
print(select(2, "a", "b", "c"))  --> b c
```

### `type()`

Wat een waarde is: "string" (tekst), "number" (getal), "boolean" (waar of onwaar), "table", "function" of "nil" (niets).

```lua
print(type("Paris"))  --> string
```

### `tostring()`

Maakt van een waarde een tekst.

```lua
print(tostring(12) .. " photos")  --> 12 photos
```

### `tonumber()`

Maakt van een tekst een getal, of geeft nil als het er geen is.

```lua
print(tonumber("12") + 1)  --> 13
```

### `assert()`

Stopt het script met deze melding als de waarde false of nil is.

```lua
assert(#image.filename > 0, "a file has a name")
```

### `error()`

Stopt het script met deze melding.

```lua
if image.rating > 5 then
    error("this cannot be")
end
```

### `pcall()`

Voert een functie uit en gaat door als die mislukt: geeft false en de fout.

```lua
local well = pcall(function() image.rating = 9 end)
print(well)  --> false
```

## De taal Lua › Teksten: string

### `string.len()`

De lengte van een tekst, in bytes: een letter met een accent telt voor twee of meer.

```lua
print(string.len("Tour"))  --> 4
```

### `string.lower()`

In kleine letters. Letters met een accent blijven zoals ze zijn.

```lua
print(string.lower("Paris"))  --> paris
```

### `string.upper()`

In hoofdletters. Letters met een accent blijven zoals ze zijn.

```lua
print(string.upper("Paris"))  --> PARIS
```

### `string.sub()`

Een deel van een tekst, van de ene plaats tot de andere.

```lua
print(string.sub("DSCF0001", 1, 4))  --> DSCF
```

### `string.find()`

Waar een tekst in een andere staat, of nil.

```lua
print(string.find("DSCF0001", "0001"))  --> 5 8
```

### `string.match()`

Het deel van een tekst met dit patroon, of nil. %d is een cijfer, %a een letter, + betekent meerdere.

```lua
print(string.match("DSCF0001", "%d+"))  --> 0001
```

### `string.gmatch()`

Doorloopt alle delen met dit patroon.

```lua
for word in string.gmatch("On stage", "%a+") do
    print(word)
end
```

### `string.gsub()`

Vervangt een tekst door een andere, en zegt hoe vaak.

```lua
print(string.gsub("on_the_stage", "_", " "))  --> on the stage 2
```

### `string.format()`

Schrijft waarden in een bepaalde vorm: %03d is een getal met drie cijfers, %.1f met één decimaal, %s een tekst.

```lua
print(string.format("%03d", 7))  --> 007
```

### `string.rep()`

Dezelfde tekst meerdere keren.

```lua
print(string.rep("-", 5))  --> -----
```

### `string.reverse()`

De tekst van het einde naar het begin.

```lua
print(string.reverse("abc"))  --> cba
```

### `string.byte()`

De code van een letter.

```lua
print(string.byte("A"))  --> 65
```

### `string.char()`

De letter van een code.

```lua
print(string.char(65))  --> A
```

## De taal Lua › Lijsten: table

### `table.concat()`

Voegt de onderdelen van een lijst samen tot één tekst.

```lua
image.description = table.concat(image:get_tags(), ", ")
```

### `table.insert()`

Voegt een onderdeel toe aan een lijst.

```lua
local words = { "stage" }
table.insert(words, "concert")
print(#words)  --> 2
```

### `table.remove()`

Haalt een onderdeel uit een lijst, op nummer.

```lua
local words = { "stage", "concert" }
table.remove(words, 1)
print(words[1])  --> concert
```

### `table.sort()`

Zet een lijst op volgorde.

```lua
local words = { "stage", "concert" }
table.sort(words)
print(words[1])  --> concert
```

### `table.unpack()`

De onderdelen van een lijst, één voor één.

```lua
print(table.unpack({ 1, 2, 3 }))  --> 1 2 3
```

### `table.pack()`

Maakt een lijst van waarden, met hun aantal in n.

```lua
print(table.pack("a", "b").n)  --> 2
```

### `table.move()`

Kopieert onderdelen van een lijst naar een andere plaats erin.

```lua
local words = { "a", "b" }
table.move(words, 1, 2, 3)
print(table.concat(words))  --> abab
```

## De taal Lua › Getallen: math

### `math.floor()`

Het gehele getal eronder.

```lua
print(math.floor(2.7))  --> 2
```

### `math.ceil()`

Het gehele getal erboven.

```lua
print(math.ceil(2.1))  --> 3
```

### `math.min()`

Het kleinste van de getallen.

```lua
print(math.min(3, 8))  --> 3
```

### `math.max()`

Het grootste van de getallen.

```lua
print(math.max(3, 8))  --> 8
```

### `math.abs()`

Het getal zonder het minteken.

```lua
print(math.abs(-3))  --> 3
```

### `math.random()`

Een willekeurig geheel getal, tussen twee andere.

```lua
print(math.random(1, 6))
```

### `math.randomseed()`

Zorgt dat math.random() elke keer dezelfde getallen geeft.

```lua
math.randomseed(42)
print(math.random(1, 6))
```

### `math.sqrt()`

De vierkantswortel.

```lua
print(math.sqrt(9))  --> 3.0
```

### `math.exp()`

Het getal e tot deze macht.

```lua
print(math.exp(0))  --> 1.0
```

### `math.log()`

De logaritme, met het grondtal dat u geeft.

```lua
print(math.log(8, 2))  --> 3.0
```

### `math.fmod()`

Wat overblijft van een deling.

```lua
print(math.fmod(7, 2))  --> 1
```

### `math.modf()`

Het gehele deel van een getal, en de decimalen.

```lua
print(math.modf(2.5))  --> 2 0.5
```

### `math.type()`

Of een getal geheel is ("integer") of decimalen heeft ("float").

```lua
print(math.type(3))  --> integer
```

### `math.tointeger()`

Het getal zonder decimalen, of nil als het die heeft.

```lua
print(math.tointeger(3.0))  --> 3
```

### `math.pi`

Het getal pi.

```lua
print(math.floor(math.pi * 100))  --> 314
```

### `math.huge`

Meer dan elk getal.

```lua
print(1 < math.huge)  --> true
```

### `math.maxinteger`

Het grootste gehele getal.

```lua
print(math.maxinteger)
```

### `math.mininteger`

Het kleinste gehele getal.

```lua
print(math.mininteger)
```

### `math.rad()`

Rekent graden om naar radialen.

```lua
print(math.rad(180) == math.pi)  --> true
```

### `math.deg()`

Rekent radialen om naar graden.

```lua
print(math.deg(math.pi))  --> 180.0
```

### `math.sin()`

De sinus van een hoek in radialen.

```lua
print(math.sin(0))  --> 0.0
```

### `math.cos()`

De cosinus van een hoek in radialen.

```lua
print(math.cos(0))  --> 1.0
```

### `math.tan()`

De tangens van een hoek in radialen.

```lua
print(math.tan(0))  --> 0.0
```

### `math.asin()`

De hoek met deze sinus, in radialen.

```lua
print(math.asin(0))  --> 0.0
```

### `math.acos()`

De hoek met deze cosinus, in radialen.

```lua
print(math.acos(1))  --> 0.0
```

### `math.atan()`

De hoek met deze tangens, in radialen.

```lua
print(math.atan(0))  --> 0.0
```

## De taal Lua › Letters met een accent: utf8

### `utf8.len()`

Hoeveel letters een tekst heeft, ook die met een accent.

```lua
print(utf8.len("rangée"))  --> 6
```

### `utf8.char()`

De letter van een Unicode-nummer.

```lua
print(utf8.char(233))  --> é
```

### `utf8.codepoint()`

Het Unicode-nummer van een letter.

```lua
print(utf8.codepoint("é"))  --> 233
```

### `utf8.codes()`

Doorloopt de letters van een tekst, met hun plaats en Unicode-nummer.

```lua
for place, number in utf8.codes("é") do
    print(place, number)
end
```

### `utf8.offset()`

De byte waar een letter begint, op nummer.

```lua
print(utf8.offset("rangée", 6))  --> 7
```

### `utf8.charpattern`

Het patroon van één letter, voor string.gmatch().

```lua
for letter in string.gmatch("né", utf8.charpattern) do
    print(letter)
end
```
