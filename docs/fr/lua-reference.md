# Référence Lua

Tout ce qu’un script peut utiliser dans *rangée*, avec chaque fois un exemple. Comment écrire un script et le lancer est expliqué dans [la documentation](rangee.md#scripts).

Ce qui suit `-->` dans un exemple est ce qu’il affiche.

![La mascotte de rangée](../../bowerbird.svg)

## Sommaire

- [La photo › À lire](#la-photo--à-lire)
- [La photo › À lire et à changer](#la-photo--à-lire-et-à-changer)
- [La photo › Mots-clés](#la-photo--mots-clés)
- [La photo › Album et corbeille](#la-photo--album-et-corbeille)
- [La photo › Le modèle qui regarde les photos](#la-photo--le-modèle-qui-regarde-les-photos)
- [La photo › Autres programmes](#la-photo--autres-programmes)
- [Pour afficher une ligne](#pour-afficher-une-ligne)
- [Le langage Lua › Pour construire un script](#le-langage-lua--pour-construire-un-script)
- [Le langage Lua › Listes et erreurs](#le-langage-lua--listes-et-erreurs)
- [Le langage Lua › Textes : string](#le-langage-lua--textes--string)
- [Le langage Lua › Listes : table](#le-langage-lua--listes--table)
- [Le langage Lua › Nombres : math](#le-langage-lua--nombres--math)
- [Le langage Lua › Lettres accentuées : utf8](#le-langage-lua--lettres-accentuées--utf8)

## La photo › À lire

### `image.filename`

Le nom du fichier de la photo.

```lua
print(image.filename)
```

### `image.exif_datetime_taken`

Quand la photo a été prise : année, mois, jour, heures, minutes et secondes.

```lua
print(image.exif_datetime_taken)
```

### `image.exif_model`

L’appareil, ou nil s’il n’est pas connu.

```lua
if image.exif_model then
    image:attach_tag(image.exif_model)
end
```

### `image.exif_lens`

L’objectif, ou nil s’il n’est pas connu.

```lua
if image.exif_lens then
    print(image.exif_lens)
end
```

### `image.latitude`

La latitude en degrés, ou nil si le lieu n’est pas connu.

```lua
if image.latitude and image.latitude < 0 then
    print("South of the equator")
end
```

### `image.longitude`

La longitude en degrés, ou nil si le lieu n’est pas connu.

```lua
if image.longitude and image.longitude < 0 then
    print("West of Greenwich")
end
```

### `image.country`

Le pays, ou nil s’il n’est pas connu.

```lua
if image.country then
    image:attach_tag(image.country)
end
```

### `image.city`

La ville, ou nil si elle n’est pas connue.

```lua
if image.city and image.title == "" then
    image.title = image.city
end
```

### `image.album`

Le nom de l’album, ou nil pour une photo sans album.

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

### `image.people`

La liste des personnes nommées sur la photo.

```lua
for _, name in ipairs(image.people) do
    print(name)
end
```

### `image.marked`

Si la photo est marquée pour la corbeille : true (oui) ou false (non).

```lua
if image.marked then
    print(image.filename)
end
```

## La photo › À lire et à changer

### `image.rating`

Vos cœurs, de 0 à 5.

```lua
if image.rating == 0 then
    image.rating = 3
end
```

### `image.title`

Le titre. C’est "" quand il n’y en a pas.

```lua
if image.title == "" then
    image.title = "On stage"
end
```

### `image.description`

La légende. C’est "" quand il n’y en a pas.

```lua
image.description = "The band plays its last song"
```

### `image.red`

L’étiquette rouge : true (oui) ou false (non). Une photo a une seule étiquette au plus.

```lua
image.red = true
```

### `image.yellow`

L’étiquette jaune : true (oui) ou false (non). Une photo a une seule étiquette au plus.

```lua
image.yellow = image.rating == 3
```

### `image.green`

L’étiquette verte : true (oui) ou false (non). Une photo a une seule étiquette au plus.

```lua
if image.rating == 5 then
    image.green = true
end
```

### `image.blue`

L’étiquette bleue : true (oui) ou false (non). Une photo a une seule étiquette au plus.

```lua
image.blue = image.album == nil
```

### `image.purple`

L’étiquette violette : true (oui) ou false (non). Une photo a une seule étiquette au plus.

```lua
image.purple = false
```

## La photo › Mots-clés

### `image:has_tag()`

Si la photo a ce mot-clé : true (oui) ou false (non).

```lua
if image:has_tag("concert") then
    image.rating = 3
end
```

### `image:get_tags()`

La liste des mots-clés de la photo.

```lua
for _, word in ipairs(image:get_tags()) do
    print(word)
end
```

### `image:attach_tag()`

Ajoute un mot-clé.

```lua
image:attach_tag("concert")
```

### `image:detach_tag()`

Enlève un mot-clé.

```lua
image:detach_tag("concert")
```

## La photo › Album et corbeille

### `image:move_to()`

Déplace la photo dans cet album, qui est créé s’il n’existe pas.

```lua
if image.rating == 5 then
    image:move_to("Best photos")
end
```

### `image:mark()`

Marque la photo pour la corbeille.

```lua
if image.rating == 1 then
    image:mark()
end
```

### `image:unmark()`

Enlève la marque pour la corbeille.

```lua
if image.rating > 3 then
    image:unmark()
end
```

## La photo › Le modèle qui regarde les photos

### `image:ask()`

Pose au LLM une question sur la photo et donne sa réponse. Avec une liste, la réponse est l’une de la liste ; sans liste, c’est un texte. Chaque question prend quelques secondes.

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

## La photo › Autres programmes

### `image:run()`

Lance un autre programme, avec les mots qu’il lui faut. Seulement si vous l’avez permis dans les paramètres, sous Scripts.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

### `image.copy`

Où trouver la copie de la photo faite pour les autres programmes. Elle est supprimée quand ils ont fini.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

## Pour afficher une ligne

### `print()`

Affiche une ligne : sous le script quand vous l’essayez, dans le Journal quand vous le lancez.

```lua
print(image.filename, image.rating)
```

## Le langage Lua › Pour construire un script

### `--`

Une note pour vous : le reste de la ligne ne fait rien.

```lua
-- Only the best photos
print(image.filename)
```

### `if … then … end`

Ne fait quelque chose que si une condition est vraie.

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

Compare : égal, différent, moins, plus, moins ou égal, plus ou égal.

```lua
print(image.rating >= 4)
```

### `and, or, not`

Réunit des conditions.

```lua
if image.rating == 5 and not image.marked then
    image.green = true
end
```

### `..`

Réunit deux textes.

```lua
image.title = "Photo " .. image.filename
```

### `+ - * / // % ^`

Calcule. // divise sans décimales, % donne ce qui reste, ^ est la puissance.

```lua
print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0
```

### `#`

La longueur d’un texte ou d’une liste.

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

### `local`

Donne un nom à quelque chose, pour s’en servir plus bas.

```lua
local word = "concert"
if image:has_tag(word) then
    image.title = word
end
```

### `for … in ipairs() do … end`

Fait la même chose avec chaque élément d’une liste.

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

### `for … = 1, 5 do … end`

Fait la même chose plusieurs fois, en comptant.

```lua
for number = 1, 3 do
    print(number)
end
```

### `while … do … end`

Fait la même chose tant qu’une condition est vraie.

```lua
local left = 3
while left > 0 do
    left = left - 1
end
print(left)  --> 0
```

### `break`

Quitte une boucle avant sa fin.

```lua
for _, word in ipairs(image:get_tags()) do
    if word == "concert" then
        image.rating = 5
        break
    end
end
```

### `function … end`

Donne un nom à plusieurs lignes, pour s’en servir plus d’une fois.

```lua
local function twice(number)
    return number * 2
end
print(twice(4))  --> 8
```

### `return`

Termine le script pour cette photo, ou donne le résultat d’une fonction.

```lua
if image.rating < 3 then
    return
end
image.green = true
```

### `{ }`

Une liste, ou un tableau de noms et de valeurs.

```lua
local short = { Paris = "PAR", Tokyo = "TYO" }
print(short["Tokyo"])  --> TYO
```

## Le langage Lua › Listes et erreurs

### `ipairs()`

Parcourt une liste dans son ordre, avec le numéro de chaque élément.

```lua
for number, name in ipairs(image.people) do
    print(number, name)
end
```

### `pairs()`

Parcourt un tableau de noms et de valeurs, sans ordre.

```lua
for city, code in pairs({ Paris = "PAR" }) do
    print(city, code)
end
```

### `next()`

Le premier élément d’un tableau, ou nil s’il est vide.

```lua
if next(image.people) == nil then
    print("Nobody")
end
```

### `select()`

Les valeurs à partir de ce numéro.

```lua
print(select(2, "a", "b", "c"))  --> b c
```

### `type()`

Ce qu’est une valeur : "string" (texte), "number" (nombre), "boolean" (vrai ou faux), "table", "function" ou "nil" (rien).

```lua
print(type("Paris"))  --> string
```

### `tostring()`

Change une valeur en texte.

```lua
print(tostring(12) .. " photos")  --> 12 photos
```

### `tonumber()`

Change un texte en nombre, ou donne nil si ce n’en est pas un.

```lua
print(tonumber("12") + 1)  --> 13
```

### `assert()`

Arrête le script avec ce message quand la valeur est false ou nil.

```lua
assert(#image.filename > 0, "a file has a name")
```

### `error()`

Arrête le script avec ce message.

```lua
if image.rating > 5 then
    error("this cannot be")
end
```

### `pcall()`

Lance une fonction et continue si elle échoue : donne false et l’erreur.

```lua
local well = pcall(function() image.rating = 9 end)
print(well)  --> false
```

## Le langage Lua › Textes : string

### `string.len()`

La longueur d’un texte, en octets : une lettre accentuée compte pour deux ou plus.

```lua
print(string.len("Tour"))  --> 4
```

### `string.lower()`

En minuscules. Les lettres accentuées restent telles quelles.

```lua
print(string.lower("Paris"))  --> paris
```

### `string.upper()`

En majuscules. Les lettres accentuées restent telles quelles.

```lua
print(string.upper("Paris"))  --> PARIS
```

### `string.sub()`

Une partie d’un texte, d’une place à une autre.

```lua
print(string.sub("DSCF0001", 1, 4))  --> DSCF
```

### `string.find()`

Où un texte se trouve dans un autre, ou nil.

```lua
print(string.find("DSCF0001", "0001"))  --> 5 8
```

### `string.match()`

La partie d’un texte qui a cette forme, ou nil. %d est un chiffre, %a une lettre, + veut dire plusieurs.

```lua
print(string.match("DSCF0001", "%d+"))  --> 0001
```

### `string.gmatch()`

Parcourt toutes les parties qui ont cette forme.

```lua
for word in string.gmatch("On stage", "%a+") do
    print(word)
end
```

### `string.gsub()`

Remplace un texte par un autre, et dit combien de fois.

```lua
print(string.gsub("on_the_stage", "_", " "))  --> on the stage 2
```

### `string.format()`

Écrit des valeurs sous une forme donnée : %03d est un nombre à trois chiffres, %.1f à une décimale, %s un texte.

```lua
print(string.format("%03d", 7))  --> 007
```

### `string.rep()`

Le même texte plusieurs fois.

```lua
print(string.rep("-", 5))  --> -----
```

### `string.reverse()`

Le texte de la fin au début.

```lua
print(string.reverse("abc"))  --> cba
```

### `string.byte()`

Le code d’une lettre.

```lua
print(string.byte("A"))  --> 65
```

### `string.char()`

La lettre d’un code.

```lua
print(string.char(65))  --> A
```

## Le langage Lua › Listes : table

### `table.concat()`

Réunit les éléments d’une liste en un seul texte.

```lua
image.description = table.concat(image:get_tags(), ", ")
```

### `table.insert()`

Ajoute un élément à une liste.

```lua
local words = { "stage" }
table.insert(words, "concert")
print(#words)  --> 2
```

### `table.remove()`

Enlève un élément d’une liste, par son numéro.

```lua
local words = { "stage", "concert" }
table.remove(words, 1)
print(words[1])  --> concert
```

### `table.sort()`

Met une liste en ordre.

```lua
local words = { "stage", "concert" }
table.sort(words)
print(words[1])  --> concert
```

### `table.unpack()`

Les éléments d’une liste, un par un.

```lua
print(table.unpack({ 1, 2, 3 }))  --> 1 2 3
```

### `table.pack()`

Fait une liste de valeurs, avec leur nombre dans n.

```lua
print(table.pack("a", "b").n)  --> 2
```

### `table.move()`

Copie des éléments d’une liste à une autre place de celle-ci.

```lua
local words = { "a", "b" }
table.move(words, 1, 2, 3)
print(table.concat(words))  --> abab
```

## Le langage Lua › Nombres : math

### `math.floor()`

Le nombre entier en dessous.

```lua
print(math.floor(2.7))  --> 2
```

### `math.ceil()`

Le nombre entier au-dessus.

```lua
print(math.ceil(2.1))  --> 3
```

### `math.min()`

Le plus petit des nombres.

```lua
print(math.min(3, 8))  --> 3
```

### `math.max()`

Le plus grand des nombres.

```lua
print(math.max(3, 8))  --> 8
```

### `math.abs()`

Le nombre sans son signe moins.

```lua
print(math.abs(-3))  --> 3
```

### `math.random()`

Un nombre entier au hasard, entre deux autres.

```lua
print(math.random(1, 6))
```

### `math.randomseed()`

Fait que math.random() donne chaque fois les mêmes nombres.

```lua
math.randomseed(42)
print(math.random(1, 6))
```

### `math.sqrt()`

La racine carrée.

```lua
print(math.sqrt(9))  --> 3.0
```

### `math.exp()`

Le nombre e à cette puissance.

```lua
print(math.exp(0))  --> 1.0
```

### `math.log()`

Le logarithme, dans la base que vous donnez.

```lua
print(math.log(8, 2))  --> 3.0
```

### `math.fmod()`

Ce qui reste d’une division.

```lua
print(math.fmod(7, 2))  --> 1
```

### `math.modf()`

La partie entière d’un nombre, et ses décimales.

```lua
print(math.modf(2.5))  --> 2 0.5
```

### `math.type()`

Si un nombre est entier ("integer") ou a des décimales ("float").

```lua
print(math.type(3))  --> integer
```

### `math.tointeger()`

Le nombre sans décimales, ou nil s’il en a.

```lua
print(math.tointeger(3.0))  --> 3
```

### `math.pi`

Le nombre pi.

```lua
print(math.floor(math.pi * 100))  --> 314
```

### `math.huge`

Plus que tout nombre.

```lua
print(1 < math.huge)  --> true
```

### `math.maxinteger`

Le plus grand nombre entier.

```lua
print(math.maxinteger)
```

### `math.mininteger`

Le plus petit nombre entier.

```lua
print(math.mininteger)
```

### `math.rad()`

Change des degrés en radians.

```lua
print(math.rad(180) == math.pi)  --> true
```

### `math.deg()`

Change des radians en degrés.

```lua
print(math.deg(math.pi))  --> 180.0
```

### `math.sin()`

Le sinus d’un angle en radians.

```lua
print(math.sin(0))  --> 0.0
```

### `math.cos()`

Le cosinus d’un angle en radians.

```lua
print(math.cos(0))  --> 1.0
```

### `math.tan()`

La tangente d’un angle en radians.

```lua
print(math.tan(0))  --> 0.0
```

### `math.asin()`

L’angle qui a ce sinus, en radians.

```lua
print(math.asin(0))  --> 0.0
```

### `math.acos()`

L’angle qui a ce cosinus, en radians.

```lua
print(math.acos(1))  --> 0.0
```

### `math.atan()`

L’angle qui a cette tangente, en radians.

```lua
print(math.atan(0))  --> 0.0
```

## Le langage Lua › Lettres accentuées : utf8

### `utf8.len()`

Combien de lettres a un texte, avec les lettres accentuées.

```lua
print(utf8.len("rangée"))  --> 6
```

### `utf8.char()`

La lettre d’un numéro Unicode.

```lua
print(utf8.char(233))  --> é
```

### `utf8.codepoint()`

Le numéro Unicode d’une lettre.

```lua
print(utf8.codepoint("é"))  --> 233
```

### `utf8.codes()`

Parcourt les lettres d’un texte, avec leur place et leur numéro Unicode.

```lua
for place, number in utf8.codes("é") do
    print(place, number)
end
```

### `utf8.offset()`

L’octet où commence une lettre, par son numéro.

```lua
print(utf8.offset("rangée", 6))  --> 7
```

### `utf8.charpattern`

La forme d’une lettre, pour string.gmatch().

```lua
for letter in string.gmatch("né", utf8.charpattern) do
    print(letter)
end
```
