//! All that can be written in a script, as the tree of the editor shows it.

use gettextrs::gettext as tr;

#[derive(Clone)]
pub enum Entry {
    Group { title: String, under: Vec<Entry> },
    Word(Word),
}

#[derive(Clone)]
pub struct Word {
    /// As the tree calls it.
    pub name: &'static str,
    /// What is written in the script by a double click.
    pub writes: &'static str,
    pub about: String,
    /// What follows `-->` in it is what it prints.
    pub example: &'static str,
}

fn word(name: &'static str, writes: &'static str, about: String, example: &'static str) -> Entry {
    Entry::Word(Word {
        name,
        writes,
        about,
        example,
    })
}

fn group(title: String, under: Vec<Entry>) -> Entry {
    Entry::Group { title, under }
}

pub fn tree() -> Vec<Entry> {
    vec![
        Entry::Group {
            title: tr("The photo"),
            under: vec![
                group(
                    tr("To read"),
                    vec![
                        word(
                            "image.filename",
                            "image.filename",
                            tr("The name of the file of the photo"),
                            "print(image.filename)",
                        ),
                        word(
                            "image.exif_datetime_taken",
                            "image.exif_datetime_taken",
                            tr(
                                "When the photo was taken: year, month, day, hours, minutes and seconds",
                            ),
                            "print(image.exif_datetime_taken)",
                        ),
                        word(
                            "image.exif_model",
                            "image.exif_model",
                            tr("The camera, or nil when it is not known"),
                            "if image.exif_model then\n    image:attach_tag(image.exif_model)\nend",
                        ),
                        word(
                            "image.exif_lens",
                            "image.exif_lens",
                            tr("The lens, or nil when it is not known"),
                            "if image.exif_lens then\n    print(image.exif_lens)\nend",
                        ),
                        word(
                            "image.latitude",
                            "image.latitude",
                            tr("The latitude in degrees, or nil when the place is not known"),
                            "if image.latitude and image.latitude < 0 then\n    print(\"South of the equator\")\nend",
                        ),
                        word(
                            "image.longitude",
                            "image.longitude",
                            tr("The longitude in degrees, or nil when the place is not known"),
                            "if image.longitude and image.longitude < 0 then\n    print(\"West of Greenwich\")\nend",
                        ),
                        word(
                            "image.country",
                            "image.country",
                            tr("The country, or nil when it is not known"),
                            "if image.country then\n    image:attach_tag(image.country)\nend",
                        ),
                        word(
                            "image.city",
                            "image.city",
                            tr("The city, or nil when it is not known"),
                            "if image.city and image.title == \"\" then\n    image.title = image.city\nend",
                        ),
                        word(
                            "image.album",
                            "image.album",
                            tr("The name of the album, or nil for a photo in no album"),
                            "if image.title == \"\" and image.album then\n    image.title = image.album\nend",
                        ),
                        word(
                            "image.people",
                            "image.people",
                            tr("The list of the people named on the photo"),
                            "for _, name in ipairs(image.people) do\n    print(name)\nend",
                        ),
                        word(
                            "image.marked",
                            "image.marked",
                            tr("Whether the photo is marked for the trash: true or false"),
                            "if image.marked then\n    print(image.filename)\nend",
                        ),
                    ],
                ),
                group(
                    tr("To read and change"),
                    vec![
                        word(
                            "image.rating",
                            "image.rating = 5",
                            tr("Your hearts, from 0 to 5"),
                            "if image.rating == 0 then\n    image.rating = 3\nend",
                        ),
                        word(
                            "image.title",
                            "image.title = \"\"",
                            tr("The title. It is \"\" when there is none"),
                            "if image.title == \"\" then\n    image.title = \"On stage\"\nend",
                        ),
                        word(
                            "image.description",
                            "image.description = \"\"",
                            tr("The caption. It is \"\" when there is none"),
                            "image.description = \"The band plays its last song\"",
                        ),
                        word(
                            "image.red",
                            "image.red = true",
                            tr("The red label: true or false. A photo has one label at most"),
                            "image.red = true",
                        ),
                        word(
                            "image.yellow",
                            "image.yellow = true",
                            tr("The yellow label: true or false. A photo has one label at most"),
                            "image.yellow = image.rating == 3",
                        ),
                        word(
                            "image.green",
                            "image.green = true",
                            tr("The green label: true or false. A photo has one label at most"),
                            "if image.rating == 5 then\n    image.green = true\nend",
                        ),
                        word(
                            "image.blue",
                            "image.blue = true",
                            tr("The blue label: true or false. A photo has one label at most"),
                            "image.blue = image.album == nil",
                        ),
                        word(
                            "image.purple",
                            "image.purple = true",
                            tr("The purple label: true or false. A photo has one label at most"),
                            "image.purple = false",
                        ),
                    ],
                ),
                group(
                    tr("Keywords"),
                    vec![
                        word(
                            "image:has_tag()",
                            "image:has_tag(\"concert\")",
                            tr("Whether the photo has this keyword: true or false"),
                            "if image:has_tag(\"concert\") then\n    image.rating = 3\nend",
                        ),
                        word(
                            "image:get_tags()",
                            "image:get_tags()",
                            tr("The list of the keywords of the photo"),
                            "for _, word in ipairs(image:get_tags()) do\n    print(word)\nend",
                        ),
                        word(
                            "image:attach_tag()",
                            "image:attach_tag(\"concert\")",
                            tr("Adds a keyword"),
                            "image:attach_tag(\"concert\")",
                        ),
                        word(
                            "image:detach_tag()",
                            "image:detach_tag(\"concert\")",
                            tr("Takes a keyword away"),
                            "image:detach_tag(\"concert\")",
                        ),
                    ],
                ),
                group(
                    tr("Album and trash"),
                    vec![
                        word(
                            "image:move_to()",
                            "image:move_to(\"Best photos\")",
                            tr("Moves the photo to this album, which is made if it does not exist"),
                            "if image.rating == 5 then\n    image:move_to(\"Best photos\")\nend",
                        ),
                        word(
                            "image:mark()",
                            "image:mark()",
                            tr("Marks the photo for the trash"),
                            "if image.rating == 1 then\n    image:mark()\nend",
                        ),
                        word(
                            "image:unmark()",
                            "image:unmark()",
                            tr("Takes the mark for the trash away"),
                            "if image.rating > 3 then\n    image:unmark()\nend",
                        ),
                    ],
                ),
                group(
                    tr("The model that looks at photos"),
                    vec![word(
                        "image:ask()",
                        "image:ask(\"Is there a dog?\", {\"yes\", \"no\"})",
                        tr(
                            "Asks the LLM about the photo, and gives its answer. With a list, the answer is one of the list; without one, it is a text. Each question takes a few seconds",
                        ),
                        "if image:ask(\"Is there a dog?\", {\"yes\", \"no\"}) == \"yes\" then\n    image:attach_tag(\"dog\")\nend",
                    )],
                ),
                group(
                    tr("Other programs"),
                    vec![
                        word(
                            "image:run()",
                            "image:run(\"cp\", image.copy, \"/home/me/website/\")",
                            tr(
                                "Runs another program, with the words it needs. Only once you allowed it in the settings, under Scripts",
                            ),
                            "image:run(\"cp\", image.copy, \"/home/me/website/\" .. image.filename)",
                        ),
                        word(
                            "image.copy",
                            "image.copy",
                            tr(
                                "Where to find the copy of the photo made for the other programs. It is deleted when they end",
                            ),
                            "image:run(\"cp\", image.copy, \"/home/me/website/\" .. image.filename)",
                        ),
                    ],
                ),
            ],
        },
        group(
            tr("To show a line"),
            vec![word(
                "print()",
                "print(image.filename)",
                tr("Shows a line: under the script when you try it, in the Log when you run it"),
                "print(image.filename, image.rating)",
            )],
        ),
        Entry::Group {
            title: tr("The Lua language"),
            under: vec![
                group(
                    tr("To build a script"),
                    vec![
                        word(
                            "--",
                            "-- ",
                            tr("A note for yourself: the rest of the line does nothing"),
                            "-- Only the best photos\nprint(image.filename)",
                        ),
                        word(
                            "if … then … end",
                            "if image.rating == 5 then\n    \nend",
                            tr("Does something only when a condition is true"),
                            "if image.rating == 5 then\n    image.green = true\nelseif image.rating == 4 then\n    image.blue = true\nelse\n    print(image.filename)\nend",
                        ),
                        word(
                            "== ~= < > <= >=",
                            "==",
                            tr(
                                "Compares: equal, different, less, more, less or equal, more or equal",
                            ),
                            "print(image.rating >= 4)",
                        ),
                        word(
                            "and, or, not",
                            "and",
                            tr("Joins conditions"),
                            "if image.rating == 5 and not image.marked then\n    image.green = true\nend",
                        ),
                        word(
                            "..",
                            "..",
                            tr("Joins two texts"),
                            "image.title = \"Photo \" .. image.filename",
                        ),
                        word(
                            "+ - * / // % ^",
                            "+",
                            tr(
                                "Counts. // divides without decimals, % gives what is left, ^ is the power",
                            ),
                            "print(7 // 2, 7 % 2, 2 ^ 3)  --> 3 1 8.0",
                        ),
                        word(
                            "#",
                            "#",
                            tr("The length of a text or of a list"),
                            "if #image:get_tags() == 0 then\n    print(image.filename)\nend",
                        ),
                        word(
                            "local",
                            "local name = ",
                            tr("Gives a name to something, to use it further down"),
                            "local word = \"concert\"\nif image:has_tag(word) then\n    image.title = word\nend",
                        ),
                        word(
                            "for … in ipairs() do … end",
                            "for _, word in ipairs(image:get_tags()) do\n    print(word)\nend",
                            tr("Does the same with each item of a list"),
                            "for _, name in ipairs(image.people) do\n    image:attach_tag(name)\nend",
                        ),
                        word(
                            "for … = 1, 5 do … end",
                            "for number = 1, 5 do\n    print(number)\nend",
                            tr("Does the same several times, counting"),
                            "for number = 1, 3 do\n    print(number)\nend",
                        ),
                        word(
                            "while … do … end",
                            "while false do\n    \nend",
                            tr("Does the same as long as a condition is true"),
                            "local left = 3\nwhile left > 0 do\n    left = left - 1\nend\nprint(left)  --> 0",
                        ),
                        word(
                            "break",
                            "break",
                            tr("Leaves a loop before its end"),
                            "for _, word in ipairs(image:get_tags()) do\n    if word == \"concert\" then\n        image.rating = 5\n        break\n    end\nend",
                        ),
                        word(
                            "function … end",
                            "local function twice(number)\n    return number * 2\nend",
                            tr("Gives a name to several lines, to use them more than once"),
                            "local function twice(number)\n    return number * 2\nend\nprint(twice(4))  --> 8",
                        ),
                        word(
                            "return",
                            "return",
                            tr("Ends the script for this photo, or gives the result of a function"),
                            "if image.rating < 3 then\n    return\nend\nimage.green = true",
                        ),
                        word(
                            "{ }",
                            "{ }",
                            tr("A list, or a table of names and values"),
                            "local short = { Paris = \"PAR\", Tokyo = \"TYO\" }\nprint(short[\"Tokyo\"])  --> TYO",
                        ),
                    ],
                ),
                group(
                    tr("Lists and errors"),
                    vec![
                        word(
                            "ipairs()",
                            "ipairs(image.people)",
                            tr("Goes through a list in its order, with the number of each item"),
                            "for number, name in ipairs(image.people) do\n    print(number, name)\nend",
                        ),
                        word(
                            "pairs()",
                            "pairs({ Paris = \"PAR\" })",
                            tr("Goes through a table of names and values, in no order"),
                            "for city, code in pairs({ Paris = \"PAR\" }) do\n    print(city, code)\nend",
                        ),
                        word(
                            "next()",
                            "next(image.people)",
                            tr("The first item of a table, or nil when it is empty"),
                            "if next(image.people) == nil then\n    print(\"Nobody\")\nend",
                        ),
                        word(
                            "select()",
                            "select(2, \"a\", \"b\", \"c\")",
                            tr("The values from this number on"),
                            "print(select(2, \"a\", \"b\", \"c\"))  --> b c",
                        ),
                        word(
                            "type()",
                            "type(image.album)",
                            tr(
                                "What a value is: \"string\", \"number\", \"boolean\", \"table\", \"function\" or \"nil\"",
                            ),
                            "print(type(\"Paris\"))  --> string",
                        ),
                        word(
                            "tostring()",
                            "tostring(12)",
                            tr("Turns a value into a text"),
                            "print(tostring(12) .. \" photos\")  --> 12 photos",
                        ),
                        word(
                            "tonumber()",
                            "tonumber(\"12\")",
                            tr("Turns a text into a number, or gives nil when it is none"),
                            "print(tonumber(\"12\") + 1)  --> 13",
                        ),
                        word(
                            "assert()",
                            "assert(image.rating, \"no hearts\")",
                            tr("Stops the script with this message when the value is false or nil"),
                            "assert(#image.filename > 0, \"a file has a name\")",
                        ),
                        word(
                            "error()",
                            "error(\"this cannot be\")",
                            tr("Stops the script with this message"),
                            "if image.rating > 5 then\n    error(\"this cannot be\")\nend",
                        ),
                        word(
                            "pcall()",
                            "pcall(error, \"no\")",
                            tr(
                                "Runs a function and goes on if it fails: gives false and the error",
                            ),
                            "local well = pcall(function() image.rating = 9 end)\nprint(well)  --> false",
                        ),
                    ],
                ),
                group(
                    tr("Texts: string"),
                    vec![
                        word(
                            "string.len()",
                            "string.len(\"Tour\")",
                            tr(
                                "The length of a text, in bytes: a letter with an accent counts for two or more",
                            ),
                            "print(string.len(\"Tour\"))  --> 4",
                        ),
                        word(
                            "string.lower()",
                            "string.lower(image.title)",
                            tr("In small letters. Letters with accents stay as they are"),
                            "print(string.lower(\"Paris\"))  --> paris",
                        ),
                        word(
                            "string.upper()",
                            "string.upper(image.title)",
                            tr("In capitals. Letters with accents stay as they are"),
                            "print(string.upper(\"Paris\"))  --> PARIS",
                        ),
                        word(
                            "string.sub()",
                            "string.sub(image.filename, 1, 4)",
                            tr("A part of a text, from one place to another"),
                            "print(string.sub(\"DSCF0001\", 1, 4))  --> DSCF",
                        ),
                        word(
                            "string.find()",
                            "string.find(image.filename, \"DSCF\")",
                            tr("Where a text is found in another one, or nil"),
                            "print(string.find(\"DSCF0001\", \"0001\"))  --> 5 8",
                        ),
                        word(
                            "string.match()",
                            "string.match(image.filename, \"%d+\")",
                            tr(
                                "The part of a text that has this pattern, or nil. %d is a figure, %a a letter, + means several",
                            ),
                            "print(string.match(\"DSCF0001\", \"%d+\"))  --> 0001",
                        ),
                        word(
                            "string.gmatch()",
                            "string.gmatch(image.title, \"%a+\")",
                            tr("Goes through all the parts that have this pattern"),
                            "for word in string.gmatch(\"On stage\", \"%a+\") do\n    print(word)\nend",
                        ),
                        word(
                            "string.gsub()",
                            "string.gsub(image.title, \"_\", \" \")",
                            tr("Replaces a text by another one, and tells how many times"),
                            "print(string.gsub(\"on_the_stage\", \"_\", \" \"))  --> on the stage 2",
                        ),
                        word(
                            "string.format()",
                            "string.format(\"%03d\", 7)",
                            tr(
                                "Writes values in a given form: %03d is a number with three figures, %.1f one decimal, %s a text",
                            ),
                            "print(string.format(\"%03d\", 7))  --> 007",
                        ),
                        word(
                            "string.rep()",
                            "string.rep(\"-\", 5)",
                            tr("The same text several times"),
                            "print(string.rep(\"-\", 5))  --> -----",
                        ),
                        word(
                            "string.reverse()",
                            "string.reverse(\"abc\")",
                            tr("The text from its end to its beginning"),
                            "print(string.reverse(\"abc\"))  --> cba",
                        ),
                        word(
                            "string.byte()",
                            "string.byte(\"A\")",
                            tr("The code of a letter"),
                            "print(string.byte(\"A\"))  --> 65",
                        ),
                        word(
                            "string.char()",
                            "string.char(65)",
                            tr("The letter of a code"),
                            "print(string.char(65))  --> A",
                        ),
                    ],
                ),
                group(
                    tr("Lists: table"),
                    vec![
                        word(
                            "table.concat()",
                            "table.concat(image:get_tags(), \", \")",
                            tr("Joins the items of a list into one text"),
                            "image.description = table.concat(image:get_tags(), \", \")",
                        ),
                        word(
                            "table.insert()",
                            "table.insert(words, \"concert\")",
                            tr("Adds an item to a list"),
                            "local words = { \"stage\" }\ntable.insert(words, \"concert\")\nprint(#words)  --> 2",
                        ),
                        word(
                            "table.remove()",
                            "table.remove(words, 1)",
                            tr("Takes an item away from a list, by its number"),
                            "local words = { \"stage\", \"concert\" }\ntable.remove(words, 1)\nprint(words[1])  --> concert",
                        ),
                        word(
                            "table.sort()",
                            "table.sort(words)",
                            tr("Puts a list in order"),
                            "local words = { \"stage\", \"concert\" }\ntable.sort(words)\nprint(words[1])  --> concert",
                        ),
                        word(
                            "table.unpack()",
                            "table.unpack(words)",
                            tr("The items of a list, one by one"),
                            "print(table.unpack({ 1, 2, 3 }))  --> 1 2 3",
                        ),
                        word(
                            "table.pack()",
                            "table.pack(1, 2, 3)",
                            tr("Makes a list of values, with their number in n"),
                            "print(table.pack(\"a\", \"b\").n)  --> 2",
                        ),
                        word(
                            "table.move()",
                            "table.move(words, 1, 2, 3)",
                            tr("Copies items of a list to another place of it"),
                            "local words = { \"a\", \"b\" }\ntable.move(words, 1, 2, 3)\nprint(table.concat(words))  --> abab",
                        ),
                    ],
                ),
                group(
                    tr("Numbers: math"),
                    vec![
                        word(
                            "math.floor()",
                            "math.floor(2.7)",
                            tr("The whole number below"),
                            "print(math.floor(2.7))  --> 2",
                        ),
                        word(
                            "math.ceil()",
                            "math.ceil(2.1)",
                            tr("The whole number above"),
                            "print(math.ceil(2.1))  --> 3",
                        ),
                        word(
                            "math.min()",
                            "math.min(3, 8)",
                            tr("The smallest of the numbers"),
                            "print(math.min(3, 8))  --> 3",
                        ),
                        word(
                            "math.max()",
                            "math.max(3, 8)",
                            tr("The largest of the numbers"),
                            "print(math.max(3, 8))  --> 8",
                        ),
                        word(
                            "math.abs()",
                            "math.abs(-3)",
                            tr("The number without its minus sign"),
                            "print(math.abs(-3))  --> 3",
                        ),
                        word(
                            "math.random()",
                            "math.random(1, 6)",
                            tr("A whole number at random, between two others"),
                            "print(math.random(1, 6))",
                        ),
                        word(
                            "math.randomseed()",
                            "math.randomseed(42)",
                            tr("Makes math.random() give the same numbers each time"),
                            "math.randomseed(42)\nprint(math.random(1, 6))",
                        ),
                        word(
                            "math.sqrt()",
                            "math.sqrt(9)",
                            tr("The square root"),
                            "print(math.sqrt(9))  --> 3.0",
                        ),
                        word(
                            "math.exp()",
                            "math.exp(0)",
                            tr("The number e to this power"),
                            "print(math.exp(0))  --> 1.0",
                        ),
                        word(
                            "math.log()",
                            "math.log(8, 2)",
                            tr("The logarithm, in the base you give"),
                            "print(math.log(8, 2))  --> 3.0",
                        ),
                        word(
                            "math.fmod()",
                            "math.fmod(7, 2)",
                            tr("What is left of a division"),
                            "print(math.fmod(7, 2))  --> 1",
                        ),
                        word(
                            "math.modf()",
                            "math.modf(2.5)",
                            tr("The whole part of a number, and its decimals"),
                            "print(math.modf(2.5))  --> 2 0.5",
                        ),
                        word(
                            "math.type()",
                            "math.type(3)",
                            tr(
                                "Whether a number is whole (\"integer\") or has decimals (\"float\")",
                            ),
                            "print(math.type(3))  --> integer",
                        ),
                        word(
                            "math.tointeger()",
                            "math.tointeger(3.0)",
                            tr("The number without decimals, or nil when it has some"),
                            "print(math.tointeger(3.0))  --> 3",
                        ),
                        word(
                            "math.pi",
                            "math.pi",
                            tr("The number pi"),
                            "print(math.floor(math.pi * 100))  --> 314",
                        ),
                        word(
                            "math.huge",
                            "math.huge",
                            tr("More than any number"),
                            "print(1 < math.huge)  --> true",
                        ),
                        word(
                            "math.maxinteger",
                            "math.maxinteger",
                            tr("The largest whole number"),
                            "print(math.maxinteger)",
                        ),
                        word(
                            "math.mininteger",
                            "math.mininteger",
                            tr("The smallest whole number"),
                            "print(math.mininteger)",
                        ),
                        word(
                            "math.rad()",
                            "math.rad(180)",
                            tr("Turns degrees into radians"),
                            "print(math.rad(180) == math.pi)  --> true",
                        ),
                        word(
                            "math.deg()",
                            "math.deg(math.pi)",
                            tr("Turns radians into degrees"),
                            "print(math.deg(math.pi))  --> 180.0",
                        ),
                        word(
                            "math.sin()",
                            "math.sin(0)",
                            tr("The sine of an angle in radians"),
                            "print(math.sin(0))  --> 0.0",
                        ),
                        word(
                            "math.cos()",
                            "math.cos(0)",
                            tr("The cosine of an angle in radians"),
                            "print(math.cos(0))  --> 1.0",
                        ),
                        word(
                            "math.tan()",
                            "math.tan(0)",
                            tr("The tangent of an angle in radians"),
                            "print(math.tan(0))  --> 0.0",
                        ),
                        word(
                            "math.asin()",
                            "math.asin(0)",
                            tr("The angle that has this sine, in radians"),
                            "print(math.asin(0))  --> 0.0",
                        ),
                        word(
                            "math.acos()",
                            "math.acos(1)",
                            tr("The angle that has this cosine, in radians"),
                            "print(math.acos(1))  --> 0.0",
                        ),
                        word(
                            "math.atan()",
                            "math.atan(0)",
                            tr("The angle that has this tangent, in radians"),
                            "print(math.atan(0))  --> 0.0",
                        ),
                    ],
                ),
                group(
                    tr("Letters with accents: utf8"),
                    vec![
                        word(
                            "utf8.len()",
                            "utf8.len(image.title)",
                            tr("How many letters a text has, those with accents too"),
                            "print(utf8.len(\"rangée\"))  --> 6",
                        ),
                        word(
                            "utf8.char()",
                            "utf8.char(233)",
                            tr("The letter of a Unicode number"),
                            "print(utf8.char(233))  --> é",
                        ),
                        word(
                            "utf8.codepoint()",
                            "utf8.codepoint(\"é\")",
                            tr("The Unicode number of a letter"),
                            "print(utf8.codepoint(\"é\"))  --> 233",
                        ),
                        word(
                            "utf8.codes()",
                            "utf8.codes(image.title)",
                            tr(
                                "Goes through the letters of a text, with their place and Unicode number",
                            ),
                            "for place, number in utf8.codes(\"é\") do\n    print(place, number)\nend",
                        ),
                        word(
                            "utf8.offset()",
                            "utf8.offset(image.title, 3)",
                            tr("The byte where a letter begins, by its number"),
                            "print(utf8.offset(\"rangée\", 6))  --> 7",
                        ),
                        word(
                            "utf8.charpattern",
                            "utf8.charpattern",
                            tr("The pattern of one letter, for string.gmatch()"),
                            "for letter in string.gmatch(\"né\", utf8.charpattern) do\n    print(letter)\nend",
                        ),
                    ],
                ),
            ],
        },
    ]
}

/// The same for a model: what the photo gives with its explanation and an
/// example, and of Lua, which models know, the names alone.
pub fn in_words() -> String {
    fn words_of(entries: Vec<Entry>, words: &mut Vec<Word>) {
        for entry in entries {
            match entry {
                Entry::Group { under, .. } => words_of(under, words),
                Entry::Word(word) => words.push(word),
            }
        }
    }
    let mut words = Vec::new();
    words_of(tree(), &mut words);
    let (own, lua): (Vec<Word>, Vec<Word>) = words
        .into_iter()
        .partition(|word| word.name.starts_with("image"));
    let mut told = String::new();
    for word in own {
        told += &format!(
            "{}: {}. Example:\n{}\n\n",
            word.name, word.about, word.example
        );
    }
    let lua: Vec<&str> = lua.iter().map(|word| word.name).collect();
    told + "Of Lua: " + &lua.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rangee_core::script::{Asking, Photo, names_of_an_image, run};
    use rangee_core::xmp::Annotations;
    use std::collections::BTreeSet;

    /// Those a script can use too, but that serve to write programs or are out of date.
    const LEFT_OUT: [&str; 24] = [
        "_G",
        "_VERSION",
        "collectgarbage",
        "getmetatable",
        "setmetatable",
        "rawequal",
        "rawget",
        "rawlen",
        "rawset",
        "warn",
        "xpcall",
        "string.dump",
        "string.pack",
        "string.packsize",
        "string.unpack",
        "math.ult",
        // Kept by Lua for scripts of older versions.
        "math.atan2",
        "math.cosh",
        "math.sinh",
        "math.tanh",
        "math.frexp",
        "math.ldexp",
        "math.log10",
        "math.pow",
    ];

    fn words() -> Vec<Word> {
        fn gather(entries: Vec<Entry>, words: &mut Vec<Word>) {
            for entry in entries {
                match entry {
                    Entry::Group { under, .. } => gather(under, words),
                    Entry::Word(word) => words.push(word),
                }
            }
        }
        let mut words = Vec::new();
        gather(tree(), &mut words);
        words
    }

    fn printed(text: &str) -> Vec<String> {
        let photo = Photo {
            filename: "DSCF0001.JPG".to_string(),
            copy: Some("/cache/0/DSCF0001.JPG".to_string()),
            said: Annotations {
                keywords: vec!["concert".to_string()],
                people: vec!["Amélie".to_string()],
                ..Annotations::default()
            },
            ..Photo::default()
        };
        run(
            text,
            "a.lua",
            &[photo],
            Asking::Pretended,
            &Default::default(),
            &mut |_| {},
        )
        .unwrap_or_else(|error| panic!("{text}: {error}"))
        .expect("nothing stopped it")
        .printed
    }

    #[test]
    fn the_tree_holds_all_that_a_script_can_use_and_nothing_else() {
        // Those of the language itself are no function: "if", "..".
        let name_of = |word: &Word| {
            let name = word.name.trim_end_matches("()");
            let like_one = |letter: char| letter.is_alphanumeric() || "._:".contains(letter);
            let written = ["break", "return", "local", ".."];
            (name.chars().all(like_one) && !written.contains(&name)).then(|| name.to_string())
        };
        let shown: BTreeSet<String> = words().iter().filter_map(name_of).collect();

        let mut there: BTreeSet<String> = names_of_an_image()
            .into_iter()
            .filter(|name| !name.ends_with(" ="))
            .collect();
        let of_lua = printed(
            r#"
            for name, value in pairs(_G) do
                if type(value) == "table" and name ~= "_G" then
                    for inside in pairs(value) do print(name .. "." .. inside) end
                elseif name ~= "image" then
                    print(name)
                end
            end
            "#,
        );
        for name in LEFT_OUT {
            assert!(of_lua.iter().any(|known| known == name), "{name}");
        }
        there.extend(
            of_lua
                .into_iter()
                .filter(|name| !LEFT_OUT.contains(&name.as_str())),
        );
        assert_eq!(shown, there);
    }

    #[test]
    fn what_can_be_changed_is_written_as_a_change() {
        let written: BTreeSet<String> = words()
            .iter()
            .filter_map(|word| Some(format!("{} =", word.writes.split_once(" = ")?.0)))
            .filter(|name| name.starts_with("image."))
            .collect();
        let there: BTreeSet<String> = names_of_an_image()
            .into_iter()
            .filter(|name| name.ends_with(" ="))
            .collect();
        assert_eq!(written, there);
    }

    #[test]
    fn the_examples_run_and_print_what_they_say() {
        for word in words() {
            let printed = printed(word.example);
            if let Some((_, said)) = word.example.split_once("--> ") {
                assert_eq!(
                    printed.last().map(String::as_str),
                    Some(said),
                    "{}",
                    word.name
                );
            }
        }
    }

    #[test]
    fn the_cheat_sheet_tells_all_that_a_photo_gives_and_its_scripts_run() {
        let sheet = include_str!("../../docs/en/lua-cheatsheet.md");
        for name in names_of_an_image() {
            let name = name.trim_end_matches(" =");
            let label = name
                .strip_prefix("image.")
                .map(|label| format!("`{label}`"));
            let told = sheet.contains(name) || label.is_some_and(|label| sheet.contains(&label));
            assert!(told, "{name}");
        }
        let scripts = sheet.split("```lua\n").skip(1);
        let scripts: Vec<&str> = scripts
            .filter_map(|text| text.split("```").next())
            .collect();
        assert!(scripts.len() > 5);
        for script in scripts {
            printed(script);
        }
        let (_, results) = sheet.split_once("## Texts and numbers").unwrap();
        let (results, _) = results.split_once("##").unwrap();
        let rows = results.lines().filter(|line| line.starts_with("| `"));
        let rows: Vec<Vec<&str>> = rows.map(|row| row.split('`').collect()).collect();
        assert!(rows.len() > 5);
        for row in rows {
            assert_eq!(
                printed(&format!("print({})", row[1])),
                [row[3]],
                "{}",
                row[1]
            );
        }
    }

    #[test]
    fn a_model_is_told_all_that_a_photo_gives() {
        let told = in_words();
        for name in names_of_an_image() {
            let name = name.trim_end_matches(" =").replace(':', ".");
            assert!(told.replace(':', ".").contains(&name), "{name} is not told");
        }
    }
}
