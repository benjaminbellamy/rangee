# Referencia de Lua

Todo lo que un script puede usar en *rangée*, cada cosa con un ejemplo. Cómo escribir un script y ejecutarlo se explica en [la documentación](rangee.md#scripts).

Lo que sigue a `-->` en un ejemplo es lo que muestra.

![La mascota de rangée](../../bowerbird.svg)

## Índice

- [La foto › Para leer](#la-foto--para-leer)
- [La foto › Para leer y cambiar](#la-foto--para-leer-y-cambiar)
- [La foto › Palabras clave](#la-foto--palabras-clave)
- [La foto › Álbum y papelera](#la-foto--álbum-y-papelera)
- [La foto › El modelo que mira las fotos](#la-foto--el-modelo-que-mira-las-fotos)
- [La foto › Otros programas](#la-foto--otros-programas)
- [Para mostrar una línea](#para-mostrar-una-línea)
- [El lenguaje Lua › Para construir un script](#el-lenguaje-lua--para-construir-un-script)
- [El lenguaje Lua › Listas y errores](#el-lenguaje-lua--listas-y-errores)
- [El lenguaje Lua › Textos: string](#el-lenguaje-lua--textos-string)
- [El lenguaje Lua › Listas: table](#el-lenguaje-lua--listas-table)
- [El lenguaje Lua › Números: math](#el-lenguaje-lua--números-math)
- [El lenguaje Lua › Letras con acento: utf8](#el-lenguaje-lua--letras-con-acento-utf8)

## La foto › Para leer

### `image.filename`

El nombre del archivo de la foto.

```lua
print(image.filename)
```

### `image.exif_datetime_taken`

Cuándo se hizo la foto: año, mes, día, horas, minutos y segundos.

```lua
print(image.exif_datetime_taken)
```

### `image.exif_model`

La cámara, o nil si no se conoce.

```lua
if image.exif_model then
    image:attach_tag(image.exif_model)
end
```

### `image.exif_lens`

El objetivo, o nil si no se conoce.

```lua
if image.exif_lens then
    print(image.exif_lens)
end
```

### `image.latitude`

La latitud en grados, o nil si no se conoce el lugar.

```lua
if image.latitude and image.latitude < 0 then
    print("South of the equator")
end
```

### `image.longitude`

La longitud en grados, o nil si no se conoce el lugar.

```lua
if image.longitude and image.longitude < 0 then
    print("West of Greenwich")
end
```

### `image.country`

El país, o nil si no se conoce.

```lua
if image.country then
    image:attach_tag(image.country)
end
```

### `image.city`

La ciudad, o nil si no se conoce.

```lua
if image.city and image.title == "" then
    image.title = image.city
end
```

### `image.album`

El nombre del álbum, o nil para una foto sin álbum.

```lua
if image.title == "" and image.album then
    image.title = image.album
end
```

### `image.people`

La lista de las personas nombradas en la foto.

```lua
for _, name in ipairs(image.people) do
    print(name)
end
```

### `image.marked`

Si la foto está marcada para la papelera: true (sí) o false (no).

```lua
if image.marked then
    print(image.filename)
end
```

## La foto › Para leer y cambiar

### `image.rating`

Tus corazones, de 0 a 5.

```lua
if image.rating == 0 then
    image.rating = 3
end
```

### `image.title`

El título. Es "" cuando no hay.

```lua
if image.title == "" then
    image.title = "On stage"
end
```

### `image.description`

El pie de foto. Es "" cuando no hay.

```lua
image.description = "The band plays its last song"
```

### `image.red`

La etiqueta roja: true (sí) o false (no). Una foto tiene una etiqueta como máximo.

```lua
image.red = true
```

### `image.yellow`

La etiqueta amarilla: true (sí) o false (no). Una foto tiene una etiqueta como máximo.

```lua
image.yellow = image.rating == 3
```

### `image.green`

La etiqueta verde: true (sí) o false (no). Una foto tiene una etiqueta como máximo.

```lua
if image.rating == 5 then
    image.green = true
end
```

### `image.blue`

La etiqueta azul: true (sí) o false (no). Una foto tiene una etiqueta como máximo.

```lua
image.blue = image.album == nil
```

### `image.purple`

La etiqueta morada: true (sí) o false (no). Una foto tiene una etiqueta como máximo.

```lua
image.purple = false
```

## La foto › Palabras clave

### `image:has_tag()`

Si la foto tiene esta palabra clave: true (sí) o false (no).

```lua
if image:has_tag("concert") then
    image.rating = 3
end
```

### `image:get_tags()`

La lista de las palabras clave de la foto.

```lua
for _, word in ipairs(image:get_tags()) do
    print(word)
end
```

### `image:attach_tag()`

Añade una palabra clave.

```lua
image:attach_tag("concert")
```

### `image:detach_tag()`

Quita una palabra clave.

```lua
image:detach_tag("concert")
```

## La foto › Álbum y papelera

### `image:move_to()`

Mueve la foto a este álbum, que se crea si no existe.

```lua
if image.rating == 5 then
    image:move_to("Best photos")
end
```

### `image:mark()`

Marca la foto para la papelera.

```lua
if image.rating == 1 then
    image:mark()
end
```

### `image:unmark()`

Quita la marca para la papelera.

```lua
if image.rating > 3 then
    image:unmark()
end
```

## La foto › El modelo que mira las fotos

### `image:ask()`

Hace al LLM una pregunta sobre la foto y da su respuesta. Con una lista, la respuesta es una de la lista; sin ella, es un texto. Cada pregunta tarda unos segundos.

```lua
if image:ask("Is there a dog?", {"yes", "no"}) == "yes" then
    image:attach_tag("dog")
end
```

## La foto › Otros programas

### `image:run()`

Ejecuta otro programa, con las palabras que necesita. Solo si lo has permitido en la configuración, en Scripts.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

### `image.copy`

Dónde está la copia de la foto hecha para los otros programas. Se elimina cuando terminan.

```lua
image:run("cp", image.copy, "/home/me/website/" .. image.filename)
```

## Para mostrar una línea

### `print()`

Muestra una línea: debajo del script cuando lo pruebas, en el Registro cuando lo ejecutas.

```lua
print(image.filename, image.rating)
```

## El lenguaje Lua › Para construir un script

### `--`

Una nota para ti: el resto de la línea no hace nada.

```lua
-- Only the best photos
print(image.filename)
```

### `if … then … end`

Hace algo solo cuando una condición es verdadera.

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

Compara: igual, distinto, menor, mayor, menor o igual, mayor o igual.

```lua
print(image.rating >= 4)
```

### `and, or, not`

Une condiciones.

```lua
if image.rating == 5 and not image.marked then
    image.green = true
end
```

### `..`

Une dos textos.

```lua
image.title = "Photo " .. image.filename
```

### `+ - * / // % ^`

Calcula. // divide sin decimales, % da lo que sobra, ^ es la potencia.

```lua
print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0
```

### `#`

La longitud de un texto o de una lista.

```lua
if #image:get_tags() == 0 then
    print(image.filename)
end
```

### `local`

Da un nombre a algo, para usarlo más abajo.

```lua
local word = "concert"
if image:has_tag(word) then
    image.title = word
end
```

### `for … in ipairs() do … end`

Hace lo mismo con cada elemento de una lista.

```lua
for _, name in ipairs(image.people) do
    image:attach_tag(name)
end
```

### `for … = 1, 5 do … end`

Hace lo mismo varias veces, contando.

```lua
for number = 1, 3 do
    print(number)
end
```

### `while … do … end`

Hace lo mismo mientras una condición es verdadera.

```lua
local left = 3
while left > 0 do
    left = left - 1
end
print(left)  --> 0
```

### `break`

Sale de un bucle antes de su final.

```lua
for _, word in ipairs(image:get_tags()) do
    if word == "concert" then
        image.rating = 5
        break
    end
end
```

### `function … end`

Da un nombre a varias líneas, para usarlas más de una vez.

```lua
local function twice(number)
    return number * 2
end
print(twice(4))  --> 8
```

### `return`

Termina el script para esta foto, o da el resultado de una función.

```lua
if image.rating < 3 then
    return
end
image.green = true
```

### `{ }`

Una lista, o una tabla de nombres y valores.

```lua
local short = { Paris = "PAR", Tokyo = "TYO" }
print(short["Tokyo"])  --> TYO
```

## El lenguaje Lua › Listas y errores

### `ipairs()`

Recorre una lista en su orden, con el número de cada elemento.

```lua
for number, name in ipairs(image.people) do
    print(number, name)
end
```

### `pairs()`

Recorre una tabla de nombres y valores, sin orden.

```lua
for city, code in pairs({ Paris = "PAR" }) do
    print(city, code)
end
```

### `next()`

El primer elemento de una tabla, o nil si está vacía.

```lua
if next(image.people) == nil then
    print("Nobody")
end
```

### `select()`

Los valores a partir de este número.

```lua
print(select(2, "a", "b", "c"))  --> b c
```

### `type()`

Qué es un valor: "string" (texto), "number" (número), "boolean" (verdadero o falso), "table", "function" o "nil" (nada).

```lua
print(type("Paris"))  --> string
```

### `tostring()`

Convierte un valor en texto.

```lua
print(tostring(12) .. " photos")  --> 12 photos
```

### `tonumber()`

Convierte un texto en número, o da nil si no lo es.

```lua
print(tonumber("12") + 1)  --> 13
```

### `assert()`

Para el script con este mensaje cuando el valor es false o nil.

```lua
assert(#image.filename > 0, "a file has a name")
```

### `error()`

Para el script con este mensaje.

```lua
if image.rating > 5 then
    error("this cannot be")
end
```

### `pcall()`

Ejecuta una función y sigue si falla: da false y el error.

```lua
local well = pcall(function() image.rating = 9 end)
print(well)  --> false
```

## El lenguaje Lua › Textos: string

### `string.len()`

La longitud de un texto, en bytes: una letra con acento cuenta por dos o más.

```lua
print(string.len("Tour"))  --> 4
```

### `string.lower()`

En minúsculas. Las letras con acento se quedan como están.

```lua
print(string.lower("Paris"))  --> paris
```

### `string.upper()`

En mayúsculas. Las letras con acento se quedan como están.

```lua
print(string.upper("Paris"))  --> PARIS
```

### `string.sub()`

Una parte de un texto, de un lugar a otro.

```lua
print(string.sub("DSCF0001", 1, 4))  --> DSCF
```

### `string.find()`

Dónde está un texto dentro de otro, o nil.

```lua
print(string.find("DSCF0001", "0001"))  --> 5 8
```

### `string.match()`

La parte de un texto que tiene esta forma, o nil. %d es una cifra, %a una letra, + significa varias.

```lua
print(string.match("DSCF0001", "%d+"))  --> 0001
```

### `string.gmatch()`

Recorre todas las partes que tienen esta forma.

```lua
for word in string.gmatch("On stage", "%a+") do
    print(word)
end
```

### `string.gsub()`

Sustituye un texto por otro, y dice cuántas veces.

```lua
print(string.gsub("on_the_stage", "_", " "))  --> on the stage 2
```

### `string.format()`

Escribe valores con una forma dada: %03d es un número de tres cifras, %.1f con un decimal, %s un texto.

```lua
print(string.format("%03d", 7))  --> 007
```

### `string.rep()`

El mismo texto varias veces.

```lua
print(string.rep("-", 5))  --> -----
```

### `string.reverse()`

El texto del final al principio.

```lua
print(string.reverse("abc"))  --> cba
```

### `string.byte()`

El código de una letra.

```lua
print(string.byte("A"))  --> 65
```

### `string.char()`

La letra de un código.

```lua
print(string.char(65))  --> A
```

## El lenguaje Lua › Listas: table

### `table.concat()`

Une los elementos de una lista en un solo texto.

```lua
image.description = table.concat(image:get_tags(), ", ")
```

### `table.insert()`

Añade un elemento a una lista.

```lua
local words = { "stage" }
table.insert(words, "concert")
print(#words)  --> 2
```

### `table.remove()`

Quita un elemento de una lista, por su número.

```lua
local words = { "stage", "concert" }
table.remove(words, 1)
print(words[1])  --> concert
```

### `table.sort()`

Ordena una lista.

```lua
local words = { "stage", "concert" }
table.sort(words)
print(words[1])  --> concert
```

### `table.unpack()`

Los elementos de una lista, uno por uno.

```lua
print(table.unpack({ 1, 2, 3 }))  --> 1 2 3
```

### `table.pack()`

Hace una lista de valores, con su número en n.

```lua
print(table.pack("a", "b").n)  --> 2
```

### `table.move()`

Copia elementos de una lista a otro lugar de ella.

```lua
local words = { "a", "b" }
table.move(words, 1, 2, 3)
print(table.concat(words))  --> abab
```

## El lenguaje Lua › Números: math

### `math.floor()`

El número entero por debajo.

```lua
print(math.floor(2.7))  --> 2
```

### `math.ceil()`

El número entero por encima.

```lua
print(math.ceil(2.1))  --> 3
```

### `math.min()`

El menor de los números.

```lua
print(math.min(3, 8))  --> 3
```

### `math.max()`

El mayor de los números.

```lua
print(math.max(3, 8))  --> 8
```

### `math.abs()`

El número sin su signo menos.

```lua
print(math.abs(-3))  --> 3
```

### `math.random()`

Un número entero al azar, entre otros dos.

```lua
print(math.random(1, 6))
```

### `math.randomseed()`

Hace que math.random() dé cada vez los mismos números.

```lua
math.randomseed(42)
print(math.random(1, 6))
```

### `math.sqrt()`

La raíz cuadrada.

```lua
print(math.sqrt(9))  --> 3.0
```

### `math.exp()`

El número e elevado a esta potencia.

```lua
print(math.exp(0))  --> 1.0
```

### `math.log()`

El logaritmo, en la base que indicas.

```lua
print(math.log(8, 2))  --> 3.0
```

### `math.fmod()`

Lo que sobra de una división.

```lua
print(math.fmod(7, 2))  --> 1
```

### `math.modf()`

La parte entera de un número, y sus decimales.

```lua
print(math.modf(2.5))  --> 2 0.5
```

### `math.type()`

Si un número es entero ("integer") o tiene decimales ("float").

```lua
print(math.type(3))  --> integer
```

### `math.tointeger()`

El número sin decimales, o nil si los tiene.

```lua
print(math.tointeger(3.0))  --> 3
```

### `math.pi`

El número pi.

```lua
print(math.floor(math.pi * 100))  --> 314
```

### `math.huge`

Más que cualquier número.

```lua
print(1 < math.huge)  --> true
```

### `math.maxinteger`

El mayor número entero.

```lua
print(math.maxinteger)
```

### `math.mininteger`

El menor número entero.

```lua
print(math.mininteger)
```

### `math.rad()`

Convierte grados en radianes.

```lua
print(math.rad(180) == math.pi)  --> true
```

### `math.deg()`

Convierte radianes en grados.

```lua
print(math.deg(math.pi))  --> 180.0
```

### `math.sin()`

El seno de un ángulo en radianes.

```lua
print(math.sin(0))  --> 0.0
```

### `math.cos()`

El coseno de un ángulo en radianes.

```lua
print(math.cos(0))  --> 1.0
```

### `math.tan()`

La tangente de un ángulo en radianes.

```lua
print(math.tan(0))  --> 0.0
```

### `math.asin()`

El ángulo que tiene este seno, en radianes.

```lua
print(math.asin(0))  --> 0.0
```

### `math.acos()`

El ángulo que tiene este coseno, en radianes.

```lua
print(math.acos(1))  --> 0.0
```

### `math.atan()`

El ángulo que tiene esta tangente, en radianes.

```lua
print(math.atan(0))  --> 0.0
```

## El lenguaje Lua › Letras con acento: utf8

### `utf8.len()`

Cuántas letras tiene un texto, también las que llevan acento.

```lua
print(utf8.len("rangée"))  --> 6
```

### `utf8.char()`

La letra de un número Unicode.

```lua
print(utf8.char(233))  --> é
```

### `utf8.codepoint()`

El número Unicode de una letra.

```lua
print(utf8.codepoint("é"))  --> 233
```

### `utf8.codes()`

Recorre las letras de un texto, con su lugar y su número Unicode.

```lua
for place, number in utf8.codes("é") do
    print(place, number)
end
```

### `utf8.offset()`

El byte donde empieza una letra, por su número.

```lua
print(utf8.offset("rangée", 6))  --> 7
```

### `utf8.charpattern`

La forma de una letra, para string.gmatch().

```lua
for letter in string.gmatch("né", utf8.charpattern) do
    print(letter)
end
```
