# Riferimento Lua

Tutto ciò che uno script può usare in *rangée*, ogni volta con un esempio. Come scrivere uno script ed eseguirlo è spiegato nella [documentazione](rangee.md#script).

Ciò che segue `-->` in un esempio è quello che mostra.

![La mascotte di rangée](../../bowerbird.svg)

## Indice

- [La foto › Da leggere](#la-foto--da-leggere)
- [La foto › Da leggere e cambiare](#la-foto--da-leggere-e-cambiare)
- [La foto › Parole chiave](#la-foto--parole-chiave)
- [La foto › Album e cestino](#la-foto--album-e-cestino)
- [La foto › Il modello che guarda le foto](#la-foto--il-modello-che-guarda-le-foto)
- [La foto › Altri programmi](#la-foto--altri-programmi)
- [Per mostrare una riga](#per-mostrare-una-riga)
- [Il linguaggio Lua › Per costruire uno script](#il-linguaggio-lua--per-costruire-uno-script)
- [Il linguaggio Lua › Elenchi ed errori](#il-linguaggio-lua--elenchi-ed-errori)
- [Il linguaggio Lua › Testi: string](#il-linguaggio-lua--testi-string)
- [Il linguaggio Lua › Elenchi: table](#il-linguaggio-lua--elenchi-table)
- [Il linguaggio Lua › Numeri: math](#il-linguaggio-lua--numeri-math)
- [Il linguaggio Lua › Lettere accentate: utf8](#il-linguaggio-lua--lettere-accentate-utf8)

## La foto › Da leggere

### `image.filename`

Il nome del file della foto.

```lua
print(image.filename)
```

### `image.exif_datetime_taken`

Quando è stata scattata la foto: anno, mese, giorno, ore, minuti e secondi.

```lua
print(image.exif_datetime_taken)
```

### `image.exif_model`

La fotocamera, o nil se non è nota.

```lua
if image.exif_model then
    image:attach_tag(image.exif_model)
end
```

### `image.exif_lens`

L'obiettivo, o nil se non è noto.

```lua
if image.exif_lens then
    print(image.exif_lens)
end
```

### `image.latitude`

La latitudine in gradi, o nil se il luogo non è noto.

```lua
if image.latitude and image.latitude < 0 then
    print("South of the equator")
end
```

### `image.longitude`

La longitudine in gradi, o nil se il luogo non è noto.

```lua
if image.longitude and image.longitude < 0 then
    print("West of Greenwich")
end
```

### `image.country`

Il paese, o nil se non è noto.

```lua
if image.country then
    image:attach_tag(image.country)
end
```

### `image.city`

La città, o nil se non è nota.

```lua
if image.city and image.title == "" then
    image.title = image.city
end
```

### `image.album`

Il nome dell'album, o nil per una foto senza album.

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

### `image.people`

L'elenco delle persone nominate nella foto.

```lua
for _, name in ipairs(image.people) do
    print(name)
end
```

### `image.marked`

Se la foto è contrassegnata per il cestino: true (sì) o false (no).

```lua
if image.marked then
    print(image.filename)
end
```

## La foto › Da leggere e cambiare

### `image.rating`

I tuoi cuori, da 0 a 5.

```lua
if image.rating == 0 then
    image.rating = 3
end
```

### `image.title`

Il titolo. È "" quando non c'è.

```lua
if image.title == "" then
    image.title = "On stage"
end
```

### `image.description`

La didascalia. È "" quando non c'è.

```lua
image.description = "The band plays its last song"
```

### `image.red`

L'etichetta rossa: true (sì) o false (no). Una foto ha al massimo un'etichetta.

```lua
image.red = true
```

### `image.yellow`

L'etichetta gialla: true (sì) o false (no). Una foto ha al massimo un'etichetta.

```lua
image.yellow = image.rating == 3
```

### `image.green`

L'etichetta verde: true (sì) o false (no). Una foto ha al massimo un'etichetta.

```lua
if image.rating == 5 then
    image.green = true
end
```

### `image.blue`

L'etichetta blu: true (sì) o false (no). Una foto ha al massimo un'etichetta.

```lua
image.blue = image.album == nil
```

### `image.purple`

L'etichetta viola: true (sì) o false (no). Una foto ha al massimo un'etichetta.

```lua
image.purple = false
```

## La foto › Parole chiave

### `image:has_tag()`

Se la foto ha questa parola chiave: true (sì) o false (no).

```lua
if image:has_tag("concert") then
    image.rating = 3
end
```

### `image:get_tags()`

L'elenco delle parole chiave della foto.

```lua
for _, word in ipairs(image:get_tags()) do
    print(word)
end
```

### `image:attach_tag()`

Aggiunge una parola chiave.

```lua
image:attach_tag("concert")
```

### `image:detach_tag()`

Toglie una parola chiave.

```lua
image:detach_tag("concert")
```

## La foto › Album e cestino

### `image:move_to()`

Sposta la foto in questo album, che viene creato se non esiste.

```lua
if image.rating == 5 then
    image:move_to("Best photos")
end
```

### `image:mark()`

Contrassegna la foto per il cestino.

```lua
if image.rating == 1 then
    image:mark()
end
```

### `image:unmark()`

Toglie il contrassegno per il cestino.

```lua
if image.rating > 3 then
    image:unmark()
end
```

## La foto › Il modello che guarda le foto

### `image:ask()`

Fa all'LLM una domanda sulla foto e dà la sua risposta. Con un elenco, la risposta è una dell'elenco; senza, è un testo. Ogni domanda richiede qualche secondo.

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

## La foto › Altri programmi

### `image:run()`

Avvia un altro programma, con le parole che gli servono. Solo se lo hai permesso nelle impostazioni, sotto Script.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

### `image.copy`

Dove si trova la copia della foto fatta per gli altri programmi. Viene eliminata quando finiscono.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

## Per mostrare una riga

### `print()`

Mostra una riga: sotto lo script quando lo provi, nel Registro quando lo esegui.

```lua
print(image.filename, image.rating)
```

## Il linguaggio Lua › Per costruire uno script

### `--`

Una nota per te: il resto della riga non fa nulla.

```lua
-- Only the best photos
print(image.filename)
```

### `if … then … end`

Fa qualcosa solo quando una condizione è vera.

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

Confronta: uguale, diverso, minore, maggiore, minore o uguale, maggiore o uguale.

```lua
print(image.rating >= 4)
```

### `and, or, not`

Unisce delle condizioni.

```lua
if image.rating == 5 and not image.marked then
    image.green = true
end
```

### `..`

Unisce due testi.

```lua
image.title = "Photo " .. image.filename
```

### `+ - * / // % ^`

Calcola. // divide senza decimali, % dà il resto, ^ è la potenza.

```lua
print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0
```

### `#`

La lunghezza di un testo o di un elenco.

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

### `local`

Dà un nome a qualcosa, per usarlo più in basso.

```lua
local word = "concert"
if image:has_tag(word) then
    image.title = word
end
```

### `for … in ipairs() do … end`

Fa la stessa cosa con ogni elemento di un elenco.

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

### `for … = 1, 5 do … end`

Fa la stessa cosa più volte, contando.

```lua
for number = 1, 3 do
    print(number)
end
```

### `while … do … end`

Fa la stessa cosa finché una condizione è vera.

```lua
local left = 3
while left > 0 do
    left = left - 1
end
print(left)  --> 0
```

### `break`

Esce da un ciclo prima della fine.

```lua
for _, word in ipairs(image:get_tags()) do
    if word == "concert" then
        image.rating = 5
        break
    end
end
```

### `function … end`

Dà un nome a più righe, per usarle più di una volta.

```lua
local function twice(number)
    return number * 2
end
print(twice(4))  --> 8
```

### `return`

Termina lo script per questa foto, o dà il risultato di una funzione.

```lua
if image.rating < 3 then
    return
end
image.green = true
```

### `{ }`

Un elenco, o una tabella di nomi e valori.

```lua
local short = { Paris = "PAR", Tokyo = "TYO" }
print(short["Tokyo"])  --> TYO
```

## Il linguaggio Lua › Elenchi ed errori

### `ipairs()`

Percorre un elenco nel suo ordine, con il numero di ogni elemento.

```lua
for number, name in ipairs(image.people) do
    print(number, name)
end
```

### `pairs()`

Percorre una tabella di nomi e valori, senza ordine.

```lua
for city, code in pairs({ Paris = "PAR" }) do
    print(city, code)
end
```

### `next()`

Il primo elemento di una tabella, o nil se è vuota.

```lua
if next(image.people) == nil then
    print("Nobody")
end
```

### `select()`

I valori a partire da questo numero.

```lua
print(select(2, "a", "b", "c"))  --> b c
```

### `type()`

Che cos'è un valore: "string" (testo), "number" (numero), "boolean" (vero o falso), "table", "function" o "nil" (nulla).

```lua
print(type("Paris"))  --> string
```

### `tostring()`

Trasforma un valore in testo.

```lua
print(tostring(12) .. " photos")  --> 12 photos
```

### `tonumber()`

Trasforma un testo in numero, o dà nil se non lo è.

```lua
print(tonumber("12") + 1)  --> 13
```

### `assert()`

Ferma lo script con questo messaggio quando il valore è false o nil.

```lua
assert(#image.filename > 0, "a file has a name")
```

### `error()`

Ferma lo script con questo messaggio.

```lua
if image.rating > 5 then
    error("this cannot be")
end
```

### `pcall()`

Esegue una funzione e continua se fallisce: dà false e l'errore.

```lua
local well = pcall(function() image.rating = 9 end)
print(well)  --> false
```

## Il linguaggio Lua › Testi: string

### `string.len()`

La lunghezza di un testo, in byte: una lettera accentata conta per due o più.

```lua
print(string.len("Tour"))  --> 4
```

### `string.lower()`

In minuscolo. Le lettere accentate restano come sono.

```lua
print(string.lower("Paris"))  --> paris
```

### `string.upper()`

In maiuscolo. Le lettere accentate restano come sono.

```lua
print(string.upper("Paris"))  --> PARIS
```

### `string.sub()`

Una parte di un testo, da un punto a un altro.

```lua
print(string.sub("DSCF0001", 1, 4))  --> DSCF
```

### `string.find()`

Dove si trova un testo dentro un altro, o nil.

```lua
print(string.find("DSCF0001", "0001"))  --> 5 8
```

### `string.match()`

La parte di un testo che ha questa forma, o nil. %d è una cifra, %a una lettera, + vuol dire più di una.

```lua
print(string.match("DSCF0001", "%d+"))  --> 0001
```

### `string.gmatch()`

Percorre tutte le parti che hanno questa forma.

```lua
for word in string.gmatch("On stage", "%a+") do
    print(word)
end
```

### `string.gsub()`

Sostituisce un testo con un altro, e dice quante volte.

```lua
print(string.gsub("on_the_stage", "_", " "))  --> on the stage 2
```

### `string.format()`

Scrive dei valori in una forma data: %03d è un numero di tre cifre, %.1f con un decimale, %s un testo.

```lua
print(string.format("%03d", 7))  --> 007
```

### `string.rep()`

Lo stesso testo più volte.

```lua
print(string.rep("-", 5))  --> -----
```

### `string.reverse()`

Il testo dalla fine all'inizio.

```lua
print(string.reverse("abc"))  --> cba
```

### `string.byte()`

Il codice di una lettera.

```lua
print(string.byte("A"))  --> 65
```

### `string.char()`

La lettera di un codice.

```lua
print(string.char(65))  --> A
```

## Il linguaggio Lua › Elenchi: table

### `table.concat()`

Unisce gli elementi di un elenco in un solo testo.

```lua
image.description = table.concat(image:get_tags(), ", ")
```

### `table.insert()`

Aggiunge un elemento a un elenco.

```lua
local words = { "stage" }
table.insert(words, "concert")
print(#words)  --> 2
```

### `table.remove()`

Toglie un elemento da un elenco, in base al numero.

```lua
local words = { "stage", "concert" }
table.remove(words, 1)
print(words[1])  --> concert
```

### `table.sort()`

Mette in ordine un elenco.

```lua
local words = { "stage", "concert" }
table.sort(words)
print(words[1])  --> concert
```

### `table.unpack()`

Gli elementi di un elenco, uno per uno.

```lua
print(table.unpack({ 1, 2, 3 }))  --> 1 2 3
```

### `table.pack()`

Crea un elenco di valori, con il loro numero in n.

```lua
print(table.pack("a", "b").n)  --> 2
```

### `table.move()`

Copia elementi di un elenco in un altro punto dello stesso.

```lua
local words = { "a", "b" }
table.move(words, 1, 2, 3)
print(table.concat(words))  --> abab
```

## Il linguaggio Lua › Numeri: math

### `math.floor()`

Il numero intero inferiore.

```lua
print(math.floor(2.7))  --> 2
```

### `math.ceil()`

Il numero intero superiore.

```lua
print(math.ceil(2.1))  --> 3
```

### `math.min()`

Il più piccolo dei numeri.

```lua
print(math.min(3, 8))  --> 3
```

### `math.max()`

Il più grande dei numeri.

```lua
print(math.max(3, 8))  --> 8
```

### `math.abs()`

Il numero senza il segno meno.

```lua
print(math.abs(-3))  --> 3
```

### `math.random()`

Un numero intero a caso, tra altri due.

```lua
print(math.random(1, 6))
```

### `math.randomseed()`

Fa sì che math.random() dia ogni volta gli stessi numeri.

```lua
math.randomseed(42)
print(math.random(1, 6))
```

### `math.sqrt()`

La radice quadrata.

```lua
print(math.sqrt(9))  --> 3.0
```

### `math.exp()`

Il numero e elevato a questa potenza.

```lua
print(math.exp(0))  --> 1.0
```

### `math.log()`

Il logaritmo, nella base che indichi.

```lua
print(math.log(8, 2))  --> 3.0
```

### `math.fmod()`

Il resto di una divisione.

```lua
print(math.fmod(7, 2))  --> 1
```

### `math.modf()`

La parte intera di un numero, e i suoi decimali.

```lua
print(math.modf(2.5))  --> 2 0.5
```

### `math.type()`

Se un numero è intero ("integer") o ha decimali ("float").

```lua
print(math.type(3))  --> integer
```

### `math.tointeger()`

Il numero senza decimali, o nil se ne ha.

```lua
print(math.tointeger(3.0))  --> 3
```

### `math.pi`

Il numero pi greco.

```lua
print(math.floor(math.pi * 100))  --> 314
```

### `math.huge`

Più di qualsiasi numero.

```lua
print(1 < math.huge)  --> true
```

### `math.maxinteger`

Il più grande numero intero.

```lua
print(math.maxinteger)
```

### `math.mininteger`

Il più piccolo numero intero.

```lua
print(math.mininteger)
```

### `math.rad()`

Trasforma i gradi in radianti.

```lua
print(math.rad(180) == math.pi)  --> true
```

### `math.deg()`

Trasforma i radianti in gradi.

```lua
print(math.deg(math.pi))  --> 180.0
```

### `math.sin()`

Il seno di un angolo in radianti.

```lua
print(math.sin(0))  --> 0.0
```

### `math.cos()`

Il coseno di un angolo in radianti.

```lua
print(math.cos(0))  --> 1.0
```

### `math.tan()`

La tangente di un angolo in radianti.

```lua
print(math.tan(0))  --> 0.0
```

### `math.asin()`

L'angolo che ha questo seno, in radianti.

```lua
print(math.asin(0))  --> 0.0
```

### `math.acos()`

L'angolo che ha questo coseno, in radianti.

```lua
print(math.acos(1))  --> 0.0
```

### `math.atan()`

L'angolo che ha questa tangente, in radianti.

```lua
print(math.atan(0))  --> 0.0
```

## Il linguaggio Lua › Lettere accentate: utf8

### `utf8.len()`

Quante lettere ha un testo, anche quelle accentate.

```lua
print(utf8.len("rangée"))  --> 6
```

### `utf8.char()`

La lettera di un numero Unicode.

```lua
print(utf8.char(233))  --> é
```

### `utf8.codepoint()`

Il numero Unicode di una lettera.

```lua
print(utf8.codepoint("é"))  --> 233
```

### `utf8.codes()`

Percorre le lettere di un testo, con la loro posizione e il numero Unicode.

```lua
for place, number in utf8.codes("é") do
    print(place, number)
end
```

### `utf8.offset()`

Il byte in cui comincia una lettera, in base al numero.

```lua
print(utf8.offset("rangée", 6))  --> 7
```

### `utf8.charpattern`

La forma di una lettera, per string.gmatch().

```lua
for letter in string.gmatch("né", utf8.charpattern) do
    print(letter)
end
```
