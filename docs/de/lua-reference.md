# Lua-Referenz

Alles, was ein Skript in *rangée* verwenden kann, jeweils mit einem Beispiel. Wie man ein Skript schreibt und ausführt, steht in [der Dokumentation](rangee.md#skripte).

Was in einem Beispiel auf `-->` folgt, ist das, was es ausgibt.

![Das Maskottchen von rangée](../../bowerbird.svg)

## Inhalt

- [Das Foto › Zum Lesen](#das-foto--zum-lesen)
- [Das Foto › Zum Lesen und Ändern](#das-foto--zum-lesen-und-ändern)
- [Das Foto › Stichwörter](#das-foto--stichwörter)
- [Das Foto › Album und Papierkorb](#das-foto--album-und-papierkorb)
- [Das Foto › Das Modell, das die Fotos ansieht](#das-foto--das-modell-das-die-fotos-ansieht)
- [Das Foto › Andere Programme](#das-foto--andere-programme)
- [Um eine Zeile anzuzeigen](#um-eine-zeile-anzuzeigen)
- [Die Sprache Lua › Um ein Skript aufzubauen](#die-sprache-lua--um-ein-skript-aufzubauen)
- [Die Sprache Lua › Listen und Fehler](#die-sprache-lua--listen-und-fehler)
- [Die Sprache Lua › Texte: string](#die-sprache-lua--texte-string)
- [Die Sprache Lua › Listen: table](#die-sprache-lua--listen-table)
- [Die Sprache Lua › Zahlen: math](#die-sprache-lua--zahlen-math)
- [Die Sprache Lua › Buchstaben mit Akzent: utf8](#die-sprache-lua--buchstaben-mit-akzent-utf8)

## Das Foto › Zum Lesen

### `image.filename`

Der Dateiname des Fotos.

```lua
print(image.filename)
```

### `image.exif_datetime_taken`

Wann das Foto aufgenommen wurde: Jahr, Monat, Tag, Stunden, Minuten und Sekunden.

```lua
print(image.exif_datetime_taken)
```

### `image.exif_model`

Die Kamera, oder nil, wenn sie nicht bekannt ist.

```lua
if image.exif_model then
    image:attach_tag(image.exif_model)
end
```

### `image.exif_lens`

Das Objektiv, oder nil, wenn es nicht bekannt ist.

```lua
if image.exif_lens then
    print(image.exif_lens)
end
```

### `image.latitude`

Die Breite in Grad, oder nil, wenn der Ort nicht bekannt ist.

```lua
if image.latitude and image.latitude < 0 then
    print("South of the equator")
end
```

### `image.longitude`

Die Länge in Grad, oder nil, wenn der Ort nicht bekannt ist.

```lua
if image.longitude and image.longitude < 0 then
    print("West of Greenwich")
end
```

### `image.country`

Das Land, oder nil, wenn es nicht bekannt ist.

```lua
if image.country then
    image:attach_tag(image.country)
end
```

### `image.city`

Die Stadt, oder nil, wenn sie nicht bekannt ist.

```lua
if image.city and image.title == "" then
    image.title = image.city
end
```

### `image.album`

Der Name des Albums, oder nil bei einem Foto ohne Album.

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

### `image.people`

Die Liste der Personen, die auf dem Foto benannt sind.

```lua
for _, name in ipairs(image.people) do
    print(name)
end
```

### `image.marked`

Ob das Foto für den Papierkorb markiert ist: true (ja) oder false (nein).

```lua
if image.marked then
    print(image.filename)
end
```

## Das Foto › Zum Lesen und Ändern

### `image.rating`

Ihre Herzen, von 0 bis 5.

```lua
if image.rating == 0 then
    image.rating = 3
end
```

### `image.title`

Der Titel. Er ist "", wenn es keinen gibt.

```lua
if image.title == "" then
    image.title = "On stage"
end
```

### `image.description`

Die Bildunterschrift. Sie ist "", wenn es keine gibt.

```lua
image.description = "The band plays its last song"
```

### `image.red`

Die rote Markierung: true (ja) oder false (nein). Ein Foto hat höchstens eine Markierung.

```lua
image.red = true
```

### `image.yellow`

Die gelbe Markierung: true (ja) oder false (nein). Ein Foto hat höchstens eine Markierung.

```lua
image.yellow = image.rating == 3
```

### `image.green`

Die grüne Markierung: true (ja) oder false (nein). Ein Foto hat höchstens eine Markierung.

```lua
if image.rating == 5 then
    image.green = true
end
```

### `image.blue`

Die blaue Markierung: true (ja) oder false (nein). Ein Foto hat höchstens eine Markierung.

```lua
image.blue = image.album == nil
```

### `image.purple`

Die violette Markierung: true (ja) oder false (nein). Ein Foto hat höchstens eine Markierung.

```lua
image.purple = false
```

## Das Foto › Stichwörter

### `image:has_tag()`

Ob das Foto dieses Stichwort hat: true (ja) oder false (nein).

```lua
if image:has_tag("concert") then
    image.rating = 3
end
```

### `image:get_tags()`

Die Liste der Stichwörter des Fotos.

```lua
for _, word in ipairs(image:get_tags()) do
    print(word)
end
```

### `image:attach_tag()`

Fügt ein Stichwort hinzu.

```lua
image:attach_tag("concert")
```

### `image:detach_tag()`

Entfernt ein Stichwort.

```lua
image:detach_tag("concert")
```

## Das Foto › Album und Papierkorb

### `image:move_to()`

Verschiebt das Foto in dieses Album, das angelegt wird, wenn es nicht existiert.

```lua
if image.rating == 5 then
    image:move_to("Best photos")
end
```

### `image:mark()`

Markiert das Foto für den Papierkorb.

```lua
if image.rating == 1 then
    image:mark()
end
```

### `image:unmark()`

Entfernt die Markierung für den Papierkorb.

```lua
if image.rating > 3 then
    image:unmark()
end
```

## Das Foto › Das Modell, das die Fotos ansieht

### `image:ask()`

Stellt dem LLM eine Frage zum Foto und gibt seine Antwort. Mit einer Liste ist die Antwort eine aus der Liste, ohne Liste ist sie ein Text. Jede Frage dauert einige Sekunden.

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

## Das Foto › Andere Programme

### `image:run()`

Startet ein anderes Programm mit den Wörtern, die es braucht. Nur wenn Sie es in den Einstellungen unter Skripte erlaubt haben.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

### `image.copy`

Wo die Kopie des Fotos für die anderen Programme liegt. Sie wird gelöscht, wenn diese fertig sind.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

## Um eine Zeile anzuzeigen

### `print()`

Zeigt eine Zeile an: unter dem Skript, wenn Sie es ausprobieren, im Protokoll, wenn Sie es starten.

```lua
print(image.filename, image.rating)
```

## Die Sprache Lua › Um ein Skript aufzubauen

### `--`

Eine Notiz für Sie: Der Rest der Zeile bewirkt nichts.

```lua
-- Only the best photos
print(image.filename)
```

### `if … then … end`

Tut etwas nur, wenn eine Bedingung wahr ist.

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

Vergleicht: gleich, verschieden, kleiner, größer, kleiner oder gleich, größer oder gleich.

```lua
print(image.rating >= 4)
```

### `and, or, not`

Verbindet Bedingungen.

```lua
if image.rating == 5 and not image.marked then
    image.green = true
end
```

### `..`

Verbindet zwei Texte.

```lua
image.title = "Photo " .. image.filename
```

### `+ - * / // % ^`

Rechnet. // teilt ohne Nachkommastellen, % gibt den Rest, ^ ist die Potenz.

```lua
print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0
```

### `#`

Die Länge eines Textes oder einer Liste.

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

### `local`

Gibt etwas einen Namen, um es weiter unten zu verwenden.

```lua
local word = "concert"
if image:has_tag(word) then
    image.title = word
end
```

### `for … in ipairs() do … end`

Tut dasselbe mit jedem Element einer Liste.

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

### `for … = 1, 5 do … end`

Tut dasselbe mehrmals und zählt dabei.

```lua
for number = 1, 3 do
    print(number)
end
```

### `while … do … end`

Tut dasselbe, solange eine Bedingung wahr ist.

```lua
local left = 3
while left > 0 do
    left = left - 1
end
print(left)  --> 0
```

### `break`

Verlässt eine Schleife vor ihrem Ende.

```lua
for _, word in ipairs(image:get_tags()) do
    if word == "concert" then
        image.rating = 5
        break
    end
end
```

### `function … end`

Gibt mehreren Zeilen einen Namen, um sie mehr als einmal zu verwenden.

```lua
local function twice(number)
    return number * 2
end
print(twice(4))  --> 8
```

### `return`

Beendet das Skript für dieses Foto oder gibt das Ergebnis einer Funktion.

```lua
if image.rating < 3 then
    return
end
image.green = true
```

### `{ }`

Eine Liste oder eine Tabelle aus Namen und Werten.

```lua
local short = { Paris = "PAR", Tokyo = "TYO" }
print(short["Tokyo"])  --> TYO
```

## Die Sprache Lua › Listen und Fehler

### `ipairs()`

Geht eine Liste in ihrer Reihenfolge durch, mit der Nummer jedes Elements.

```lua
for number, name in ipairs(image.people) do
    print(number, name)
end
```

### `pairs()`

Geht eine Tabelle aus Namen und Werten durch, ohne Reihenfolge.

```lua
for city, code in pairs({ Paris = "PAR" }) do
    print(city, code)
end
```

### `next()`

Das erste Element einer Tabelle, oder nil, wenn sie leer ist.

```lua
if next(image.people) == nil then
    print("Nobody")
end
```

### `select()`

Die Werte ab dieser Nummer.

```lua
print(select(2, "a", "b", "c"))  --> b c
```

### `type()`

Was ein Wert ist: "string" (Text), "number" (Zahl), "boolean" (wahr oder falsch), "table", "function" oder "nil" (nichts).

```lua
print(type("Paris"))  --> string
```

### `tostring()`

Macht aus einem Wert einen Text.

```lua
print(tostring(12) .. " photos")  --> 12 photos
```

### `tonumber()`

Macht aus einem Text eine Zahl oder gibt nil, wenn es keine ist.

```lua
print(tonumber("12") + 1)  --> 13
```

### `assert()`

Hält das Skript mit dieser Meldung an, wenn der Wert false oder nil ist.

```lua
assert(#image.filename > 0, "a file has a name")
```

### `error()`

Hält das Skript mit dieser Meldung an.

```lua
if image.rating > 5 then
    error("this cannot be")
end
```

### `pcall()`

Führt eine Funktion aus und macht weiter, wenn sie scheitert: gibt false und den Fehler.

```lua
local well = pcall(function() image.rating = 9 end)
print(well)  --> false
```

## Die Sprache Lua › Texte: string

### `string.len()`

Die Länge eines Textes in Byte: Ein Buchstabe mit Akzent zählt für zwei oder mehr.

```lua
print(string.len("Tour"))  --> 4
```

### `string.lower()`

In Kleinbuchstaben. Buchstaben mit Akzent bleiben, wie sie sind.

```lua
print(string.lower("Paris"))  --> paris
```

### `string.upper()`

In Großbuchstaben. Buchstaben mit Akzent bleiben, wie sie sind.

```lua
print(string.upper("Paris"))  --> PARIS
```

### `string.sub()`

Ein Teil eines Textes, von einer Stelle bis zu einer anderen.

```lua
print(string.sub("DSCF0001", 1, 4))  --> DSCF
```

### `string.find()`

Wo ein Text in einem anderen steht, oder nil.

```lua
print(string.find("DSCF0001", "0001"))  --> 5 8
```

### `string.match()`

Der Teil eines Textes, der diesem Muster folgt, oder nil. %d ist eine Ziffer, %a ein Buchstabe, + bedeutet mehrere.

```lua
print(string.match("DSCF0001", "%d+"))  --> 0001
```

### `string.gmatch()`

Geht alle Teile durch, die diesem Muster folgen.

```lua
for word in string.gmatch("On stage", "%a+") do
    print(word)
end
```

### `string.gsub()`

Ersetzt einen Text durch einen anderen und sagt, wie oft.

```lua
print(string.gsub("on_the_stage", "_", " "))  --> on the stage 2
```

### `string.format()`

Schreibt Werte in einer bestimmten Form: %03d ist eine Zahl mit drei Ziffern, %.1f mit einer Nachkommastelle, %s ein Text.

```lua
print(string.format("%03d", 7))  --> 007
```

### `string.rep()`

Derselbe Text mehrmals.

```lua
print(string.rep("-", 5))  --> -----
```

### `string.reverse()`

Der Text vom Ende zum Anfang.

```lua
print(string.reverse("abc"))  --> cba
```

### `string.byte()`

Der Code eines Buchstabens.

```lua
print(string.byte("A"))  --> 65
```

### `string.char()`

Der Buchstabe eines Codes.

```lua
print(string.char(65))  --> A
```

## Die Sprache Lua › Listen: table

### `table.concat()`

Verbindet die Elemente einer Liste zu einem Text.

```lua
image.description = table.concat(image:get_tags(), ", ")
```

### `table.insert()`

Fügt einer Liste ein Element hinzu.

```lua
local words = { "stage" }
table.insert(words, "concert")
print(#words)  --> 2
```

### `table.remove()`

Entfernt ein Element aus einer Liste, nach seiner Nummer.

```lua
local words = { "stage", "concert" }
table.remove(words, 1)
print(words[1])  --> concert
```

### `table.sort()`

Ordnet eine Liste.

```lua
local words = { "stage", "concert" }
table.sort(words)
print(words[1])  --> concert
```

### `table.unpack()`

Die Elemente einer Liste, eines nach dem anderen.

```lua
print(table.unpack({ 1, 2, 3 }))  --> 1 2 3
```

### `table.pack()`

Macht eine Liste aus Werten, mit ihrer Anzahl in n.

```lua
print(table.pack("a", "b").n)  --> 2
```

### `table.move()`

Kopiert Elemente einer Liste an eine andere Stelle derselben Liste.

```lua
local words = { "a", "b" }
table.move(words, 1, 2, 3)
print(table.concat(words))  --> abab
```

## Die Sprache Lua › Zahlen: math

### `math.floor()`

Die ganze Zahl darunter.

```lua
print(math.floor(2.7))  --> 2
```

### `math.ceil()`

Die ganze Zahl darüber.

```lua
print(math.ceil(2.1))  --> 3
```

### `math.min()`

Die kleinste der Zahlen.

```lua
print(math.min(3, 8))  --> 3
```

### `math.max()`

Die größte der Zahlen.

```lua
print(math.max(3, 8))  --> 8
```

### `math.abs()`

Die Zahl ohne ihr Minuszeichen.

```lua
print(math.abs(-3))  --> 3
```

### `math.random()`

Eine zufällige ganze Zahl zwischen zwei anderen.

```lua
print(math.random(1, 6))
```

### `math.randomseed()`

Sorgt dafür, dass math.random() jedes Mal dieselben Zahlen gibt.

```lua
math.randomseed(42)
print(math.random(1, 6))
```

### `math.sqrt()`

Die Quadratwurzel.

```lua
print(math.sqrt(9))  --> 3.0
```

### `math.exp()`

Die Zahl e mit diesem Exponenten.

```lua
print(math.exp(0))  --> 1.0
```

### `math.log()`

Der Logarithmus zu der Basis, die Sie angeben.

```lua
print(math.log(8, 2))  --> 3.0
```

### `math.fmod()`

Der Rest einer Division.

```lua
print(math.fmod(7, 2))  --> 1
```

### `math.modf()`

Der ganze Teil einer Zahl und ihre Nachkommastellen.

```lua
print(math.modf(2.5))  --> 2 0.5
```

### `math.type()`

Ob eine Zahl ganz ist ("integer") oder Nachkommastellen hat ("float").

```lua
print(math.type(3))  --> integer
```

### `math.tointeger()`

Die Zahl ohne Nachkommastellen, oder nil, wenn sie welche hat.

```lua
print(math.tointeger(3.0))  --> 3
```

### `math.pi`

Die Zahl Pi.

```lua
print(math.floor(math.pi * 100))  --> 314
```

### `math.huge`

Mehr als jede Zahl.

```lua
print(1 < math.huge)  --> true
```

### `math.maxinteger`

Die größte ganze Zahl.

```lua
print(math.maxinteger)
```

### `math.mininteger`

Die kleinste ganze Zahl.

```lua
print(math.mininteger)
```

### `math.rad()`

Rechnet Grad in Bogenmaß um.

```lua
print(math.rad(180) == math.pi)  --> true
```

### `math.deg()`

Rechnet Bogenmaß in Grad um.

```lua
print(math.deg(math.pi))  --> 180.0
```

### `math.sin()`

Der Sinus eines Winkels im Bogenmaß.

```lua
print(math.sin(0))  --> 0.0
```

### `math.cos()`

Der Kosinus eines Winkels im Bogenmaß.

```lua
print(math.cos(0))  --> 1.0
```

### `math.tan()`

Der Tangens eines Winkels im Bogenmaß.

```lua
print(math.tan(0))  --> 0.0
```

### `math.asin()`

Der Winkel mit diesem Sinus, im Bogenmaß.

```lua
print(math.asin(0))  --> 0.0
```

### `math.acos()`

Der Winkel mit diesem Kosinus, im Bogenmaß.

```lua
print(math.acos(1))  --> 0.0
```

### `math.atan()`

Der Winkel mit diesem Tangens, im Bogenmaß.

```lua
print(math.atan(0))  --> 0.0
```

## Die Sprache Lua › Buchstaben mit Akzent: utf8

### `utf8.len()`

Wie viele Buchstaben ein Text hat, auch die mit Akzent.

```lua
print(utf8.len("rangée"))  --> 6
```

### `utf8.char()`

Der Buchstabe einer Unicode-Nummer.

```lua
print(utf8.char(233))  --> é
```

### `utf8.codepoint()`

Die Unicode-Nummer eines Buchstabens.

```lua
print(utf8.codepoint("é"))  --> 233
```

### `utf8.codes()`

Geht die Buchstaben eines Textes durch, mit ihrer Stelle und Unicode-Nummer.

```lua
for place, number in utf8.codes("é") do
    print(place, number)
end
```

### `utf8.offset()`

Das Byte, an dem ein Buchstabe beginnt, nach seiner Nummer.

```lua
print(utf8.offset("rangée", 6))  --> 7
```

### `utf8.charpattern`

Das Muster eines Buchstabens, für string.gmatch().

```lua
for letter in string.gmatch("né", utf8.charpattern) do
    print(letter)
end
```
