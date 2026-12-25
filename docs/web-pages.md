---
after: command-line, scene
---

# Scenes in web pages

After this page you can put a project into a web page, where it runs live, and pass values between the page and the project.

A film shows the same moments to everybody. A scene in a web page is worked out on the computer of the visitor, at the size of their window. So it stays sharp, and it can follow the pointer and the scroll.

## Export it

Click the empty canvas with the right mouse button. Then choose "Project", "Export" and "Web page". The menu of a node that gives a picture has "Web page" under "Export" too.

Gemma chooses the picture that a Screen shows. Without a Screen it takes the picture with the most nodes behind it. The right side of the window shows it, with the size of all files, and a sentence for every node that stays empty in a web page. Click a sentence to go to the node.

[`gemma page`](command-line.md#make-a-web-page) does the same without the editor.

## The files

```files
site/
  index.html  your page
  gemma.js  what your page loads
  engine-1f0c93a2be.js  the engine of Gemma
  nodes-77b20c4d19.js  the code of the nodes
  evening.json  the scene
  evening.svg  a still picture of it
```

Several scenes can lie in one folder. Then they share the engine, and Gemma replaces only what belongs to the scene that you export again. Pictures, models and letters that the scene uses lie beside it.

"Copy HTML" gives you the two lines for your page:

```terminal
<script type="module" src="gemma.js"></script>
<gemma-scene src="evening.json"></gemma-scene>
```

The first line stands once in a page, however many scenes follow. Put the name of the folder before both names when the page lies elsewhere.

A browser opens such a page only from a server. A page that you open from your disk shows nothing.

## How it looks in the page

The scene is as wide as the place it stands in. Give it a height with CSS, or it takes the shape of its still picture. `object-fit` says what happens when the shapes differ, as for a picture.

The node Page Area gives the size of the scene in pixels. Connect it to the size of the Camera or the Render, and the scene has no edges to cut.

Where the picture is clear, the page shows through. A material that shows only the shadow on it lets a scene stand on the color of the page.

A scene far from the window doesn't run, and one in which nothing changes doesn't draw. Its clock goes on when it comes back.

### WebGPU

The way in which a browser uses the graphics card. A browser without it shows the still picture instead. That is the moment at which you exported the scene.

## Follow the page

These nodes are for web pages. In the editor you play the page yourself: pull the window on the face of Scroll, or press the buttons on Preferences.

| Node | What it gives |
| --- | --- |
| Scroll | how far the page and its section have scrolled |
| Page Area | the size of the scene and of the window, and where the scene stands |
| Pointer | where the mouse or the finger is, and whether it is pressed |
| Preferences | whether the visitor wants dark colors, or less motion |
| Page Value | a value that the page sets |
| Page Out | tells the page a value |

## Talk with the page

```js
const scene = document.querySelector("gemma-scene");
scene.set("warmth", 0.8);
scene.addEventListener("value", event => console.log(event.detail.name, event.detail.value));
```

The names are the ones on the faces of Page Value and Page Out.

| In the page | What it does |
| --- | --- |
| `scene.set(name, value)` | gives a value to all Page Values with this name. `null` takes it back. |
| `scene.get(name)` | the last value that a Page Out with this name told |
| `scene.live` | whether the scene is running |
| `scene.failed` | a sentence when the scene can't run, or `null` |

| Event | When it comes |
| --- | --- |
| `live` | with the first picture |
| `value` | whenever a Page Out has a new value |
| `fault` | when the scene can't run. `event.detail` says why. |

## What stays empty

A web page can't play films or sounds yet, show a camera, or reach devices and the network. The nodes that need them give nothing, and Gemma names them before the export. Everything else runs as it does in the editor.
