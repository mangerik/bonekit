Bonekit @VERSION@, the player for web pages
===========================================

It puts a drawing made with Bonekit into a web page, for example into a button. You need no Rust and no build tool.

See the example
---------------

A page that you open with a double click cannot load bonekit.wasm, because browsers forbid it for files on the disk. Serve
this folder instead, for example with Python:

    python3 -m http.server

Then open http://localhost:8000. Pip moves, and cheers when you click.

Use it in your page
-------------------

1. Copy bonekit.js, bonekit.wasm and NOTICES.txt into the folder of your page. They belong side by side.
2. Put your drawing beside them. "bonekit build send -o site" makes send.bonekit, or begin with pip.bonekit from here.
3. Write this into the page:

    <script type="module" src="bonekit.js"></script>
    <button><bonekit-view src="send.bonekit" style="width: 40px; height: 40px"></bonekit-view> Send</button>

Everything else, also a character of a game on a canvas, is in the guide:
https://github.com/mangerik/bonekit/blob/v@VERSION@/docs/guide.md#putting-it-into-a-web-page

What is in here
---------------

bonekit.js, bonekit.wasm   the player. The version stands in the first line of bonekit.js
index.html, pip.bonekit    the example, and Pip, the mascot of Bonekit's template, for you to use and to change
NOTICES.txt                the licences of the player and of the libraries in it. Keep it with the player
LICENSE-MIT, LICENSE-APACHE   the player, the page and Pip are under either of the two, at your option
