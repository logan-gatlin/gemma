# Write in these docs

After this page you can change these pages, write a new one, and put nodes into it that run.

## See what you change

```terminal
$ just website
http://127.0.0.1:8318/
```

The pages are Markdown files in the folder `docs` of Gemma. The website is made from them. While `just website` runs, open `/docs/` under this address. When you save a file, the page in the browser changes too.

```files
docs/
  index.md  the first page, with the list of all others
  time.md  one file for each page
  words.json  more words for the search
  examples/  every node, project and shader that the pages show
  check.js  looks for faults
```

## A page

```terminal
---
after: ports, time
---

# Lists

After this page you can write a node that ...
```

A page begins with its title. The first paragraph says what one can do after reading it. It also stands wherever another page speaks of this one.

The lines between `---` can be missing. `after` names the pages that one has to know first.

A new page needs a line in `index.md`. There the groups and the order of the pages are written down.

Parts of a page begin with `##`, and smaller parts with `###`. The place of a part is its title in small letters, with a hyphen for everything that is not a letter or a digit. So `[a tick](time.md#ticks)` leads to the part "Ticks" of the page `time.md`.

## Explain a name

````terminal
### .padding(n)

Leaves `n` pixels free inside the box.
````

When the title of a small part is a name, that part explains the name. Its first paragraph is the sentence that appears everywhere else, when somebody rests on the name or searches for it.

Write a name in backticks, and it leads to its explanation by itself. So a name is explained in one place only.

In a table, the first column can hold names too. Then every row explains one, and the second column is its sentence.

## Show a node

````md
```bench nodes/breath pace=20
```
````

A block begins with three backticks and a word, and ends with three backticks. This one shows a node with its code beside it. The reader can use the node and change the code.

After the word comes the path of a file in `docs/examples`, without `.js`. Then come values for inputs and settings. A text with spaces needs quotation marks, as in `name="Good evening"`.

Three other words show nodes in other ways.

````md
```node Oscillator rate=2
```
````

`node` shows it without the code. Several nodes can stand on lines of their own. A node of Gemma is called by its title.

`at=2` shows a node as it is after two seconds. It works in every block that shows a node.

````md
```ticks nodes/counter
add = false, true, -, true
```
````

`ticks` shows what a node does tick by tick. Every line has a port and its values. A `-` is [nothing](nothing.md).

`step` is for pages that build a node bit by bit, such as [Make a node](make-a-node.md). The code stays in view, and what is new in it is marked. The files are called `breath-1`, `breath-2` and so on.

## Show code

````md
```js nodes/breath#execute
```
````

`js` shows a file, or one part of it after a `#`. The code comes out of the example, so it is never older than the node.

The words `wgsl` and `json` show the other two languages.

````md
```shader shaders/disc
```
````

`shader` shows a file such as `docs/examples/shaders/disc.wgsl` in the node Shader, with its code beside it. In a block that shows a node, `source=@shaders/sway.wgsl` puts such a file into the setting `source`.

## Show nodes with cables

````md
```graph
wave: Oscillator rate=0.5
twice: nodes/double
wave.value -> twice.value
```
````

A line with a colon is a node. A line with an arrow is a cable.

For anything larger, put a whole project into `docs/examples/projects`. `graph projects/petals` shows it, and `project projects/first` shows its files as well. `panel projects/lantern` shows the control panel of a project, with the part of the file that describes it beside it.

## Let somebody repair it

````md
```repair repairs/no-such-field
Gemma refuses this file. Find out why.
One letter is missing in the name of a field.
```
````

The folder has three files. `broken.js` is what the reader gets, and `fixed.js` is how it should be. `tries.json` is a list of inputs with which both are compared.

The first line is the task. Every other line is a hint.

## Show what fits

````md
```fit
number() -> string()
vector(3) -> number()
```
````

Gemma itself says whether a cable from the first kind of port to the second one is possible.

## Folders, commands and lists

````md
```files
Evening/
  workspace.json  the nodes and the cables
  nodes/
    breath.js
```
````

In `files`, two spaces at the beginning put something into the folder above. Two spaces after a name begin a remark.

````md
```terminal
$ gemma version
Gemma Barium 0.0.1
```
````

In `terminal`, a line with a `$` is something to type.

````md
```exports
glance typeOf withGaps
```
````

`exports` lists names with their sentences. `exports ui` lists everything that begins with `ui.`, and `exports methods` all methods of a box.

## Words for the search

```terminal
"ui.select": "dropdown menu options radio picker",
"films.md#the-film-file": "codec h264 mp4 aac"
```

`words.json` has words that somebody may search for and that the page itself does not say. The key is a name, a page or a part of a page.

## Look for faults

```terminal
$ just website-engine
$ bun docs/check.js
```

The first command builds the engine that the check works with. The second reads all pages and compares them with Gemma. It tells about a link that leads nowhere, an example that does not exist, and a name that Gemma has and no page explains. It also opens every example once and draws its face. A node that stops with an error is a fault.

`just docs` does the same, and then makes a picture of every example with the program itself. Only this runs the code of the shaders.
