<img src="data/icons/hicolor/scalable/apps/run.prev.svg" width="128" alt="The prev icon: a signed document with a beach photo on it">

# prev

A fast, open source document and image viewer for Linux, Windows and
macOS, similar to macOS Preview. Built in Rust with [iced](https://iced.rs) and
[PDFium](https://pdfium.googlesource.com/pdfium/), at home on Wayland desktops such as Hyprland.

Website and downloads: **[prev.run](https://prev.run)**

> **Status:** [released](https://github.com/scrambletools/prev/releases/latest)
> for Linux and Windows on x86_64 and ARM64, and
> macOS on Apple Silicon and Intel, with the interface in 38 languages. PDF, image, SVG and Markdown viewing, image, Markdown and text
> editing, PDF markup, form filling, signatures, page editing, redaction and printing
> all work, and an assistant and outside AI agents can do them for you.
> See the [development plan](docs/PLAN.md) for what comes next.

![A PDF with its table of contents in the sidebar](docs/screenshots/table-of-contents.png)

![Searching a PDF, with matches highlighted and page thumbnails in the sidebar](docs/screenshots/search.png)

![A form filled in, marked up with a highlight, shapes, a text box and a note, and signed](docs/screenshots/markup.png)

![The Sign menu open over a garden plot application, listing a drawn and a typed signature](docs/screenshots/signatures.png)

<sub>Documents shown: a sample annual report and form made for prev.</sub>

For a walkthrough of every feature with more screenshots, see
[A tour of prev](https://prev.run/guide.html) on the website.

## Features

### Available now

- **PDF viewing**
  - Continuous, single page and two page layouts.
  - Zoom, fit to page or width, actual size, Ctrl+scroll zoom, and
    pinching on a Mac's trackpad.
  - Sharp at any zoom: pages render in tiles on background threads.
  - Password protected documents.
- **Sidebar:** page thumbnails, table of contents and bookmarks, resizable
  by dragging its edge.
- **Picks up where you left off:** a PDF opens at the page, zoom and
  layout you left it at, and the start window lists recent files, except
  those in the temporary folder. One switch in Settings turns this off
  and forgets them.
- **Search** with every match highlighted, next/previous navigation, and
  a sidebar list of the matches by page, each with the words around it.
- **Page colors:** read every PDF as it is, on warm paper or light on a
  dark page, with pictures and highlights in their own colors. The file,
  prints and exports stay as they are.
- **Text in scans:** with "Recognize text in scans" on in Settings, pages
  that are pictures of paper can be searched, selected, copied and
  highlighted too, in over 100 languages. prev reads them on your
  computer and leaves the file as it is. It is off at first; turning it
  on downloads your language and English.
- **PDF markup,** as in Preview's markup toolbar:
  - Highlight, underline and strikethrough text, in five colors.
  - Sketch (strokes become rectangles, ovals and lines when they look like
    one), draw, and shapes: rectangle, rounded rectangle, oval, line,
    arrow, star, polygon, speech bubble, loupe and mask.
  - Erase what is drawn, with a circle in four sizes or a whole stroke at
    a time.
  - Text boxes and notes, with fonts, sizes, colors and alignment; in a
    text box, selected text can be bold, italic or a color of its own,
    saved as PDF rich text that other readers show.
  - Line and fill colors, line widths and dashes.
  - Select, move, resize, restyle and delete annotations; undo and redo.
  - Paste an image or text from the clipboard onto the page, whatever
    tool is chosen (on Linux, images need wl-clipboard), or drop one
    where it should go.
  - Everything is saved as standard PDF annotations that other viewers
    show and edit.
- **Drag and drop** both ways, on Linux, Windows and macOS
  ([details](https://prev.run/guide.html#drag-and-drop)):
  - Drop images, text, files and pages from other windows and apps
    where they should go: images and text onto pages or an image's
    markup, pages, PDFs and images (as new pages) among the thumbnails,
    image files into an image window, and other files into windows of
    their own. A PDF file dropped on a page asks whether to add it to
    the end or open it on its own.
  - Ctrl (Control on macOS) sends a drop on the page view to the sidebar:
    among the pages, or with an image window's images.
  - Drag an image annotation onto the thumbnails to make it a page, or
    onto an image window's sidebar to save it as an image there.
  - Drag selected text, areas (as images), pages (to another document,
    or to the file manager as a PDF) and sidebar images (as their files)
    out of prev.
  - Shift (or Command on macOS) moves pages instead of copying them.
  - Pictures from web pages that join an image window are saved to
    Downloads first.
  - Pictures dragged from a browser arrive at full size; where a browser
    gives only their address, prev downloads them with curl if it is
    installed.
- **Forms:** fill in text fields, checkboxes, radio buttons and drop-down
  menus.
- **Signatures:** draw one (with a choice of ink and pen thickness), type
  your name in a handwriting font, or import a photo or scan; keep as many
  as you like and place them on any page.
- **Page editing:**
  - Select pages in the sidebar (Ctrl+click and Shift+click for more) and
    drag them to reorder.
  - Rotate, delete, crop to a selection, insert a blank page or the pages
    of another PDF, by choosing it or dropping it on the thumbnails.
  - Drag pages to another document window, or out as a PDF file.
  - Copy pages and paste them into the same or another document window,
    with their annotations and form fields.
  - Every page edit can be undone.
- **Redaction:** mark areas or selected text with the Redact tool, then
  apply: the text, images, drawings, form fields and notes underneath are
  removed from the file for good, not just covered, with the text screen
  readers use for them, and the file is rewritten so no earlier revision
  keeps them.
- **Export** the whole document or selected pages as PDF, optionally
  flattened (markup and filled-in fields drawn into the pages, no longer
  editable), encrypted with a password (AES-256) or made smaller by
  downsampling images, or as PNG, JPEG, multi-page TIFF, WebP or OpenEXR at 72 to
  600 dpi.
- **Highlights and notes** sidebar listing every annotation with its text.
- **Inspector** (Ctrl+I, [details](https://prev.run/guide.html#inspector)) with the file, the document information (title,
  author, dates, producer, PDF version, encryption) and page size.
- **Autosave:** edits are written in place a moment after you stop, with
  the original kept for Revert To, in the inspector. A new version is read
  back before it goes in the old one's place.
- **Text selection and copy**, including across pages; double-click selects a
  word, triple-click a line. A rectangular selection copies an area as an
  image (on Linux, this needs wl-clipboard).
- **Links** inside the document and to the web.
- **Slideshow**, full screen and printing through the system print dialog.
- **Images:** PNG, JPEG, GIF and animated GIF, WebP, AVIF, HEIC, TIFF, BMP,
  ICO, TGA, PNM, QOI, JPEG 2000, OpenEXR, Radiance HDR and camera RAW
  from the cameras [rawler](https://github.com/dnglab/dnglab) supports, or
  on macOS from [those Apple supports](https://support.apple.com/127493).
  RAW photos open looking like the camera's own JPEG: prev matches its
  tone curves to the preview the camera stores in the file.
  - Images opened together share one window with a thumbnail sidebar;
    drop more image files on the window to add them.
  - Zoom, fit, actual size, Ctrl+scroll zoom, pinching on a Mac's
    trackpad, and drag to pan.
  - Printing through the system print dialog, with edits and markup; an
    animation prints the frame shown.
  - HEIC and AVIF open through libheif, the system's on Linux and built in
    on Windows and in the Flatpak, and through macOS itself on a Mac.
- **Image editing:** rotate, flip, crop, resize and Adjust Color (exposure,
  contrast, saturation, temperature, tint, sepia, sharpness and levels),
  with undo.
  - Edits save automatically, keeping EXIF, color profiles and XMP (in
    JPEG, PNG, WebP and TIFF); the original is kept for Revert To. The
    preview pictures inside the old file are left out, as they show the
    photo before the edit.
  - Inspector with the file's details, camera details, Remove Location
    Info, keywords and description.
  - Markup with the PDF tools (draw, erase, shapes, text, notes,
    signatures), kept while the window is open and drawn into the image on
    export; closing asks first if markup hasn't been exported.
  - Export to PNG, JPEG, WebP, TIFF, BMP, TGA, QOI, PPM or OpenEXR.
- **SVG** drawings, sharp at any zoom; export them as PNG, JPEG and the
  other image formats at one, two or four times their size.
- **Markdown** with tables, task lists, syntax highlighted code and images;
  reloads when the file changes on disk. Text size, search and an
  inspector, as in the other windows, export as a picture, and printing
  on light pages that end between lines. Edit source puts the
  highlighted Markdown beside the document, which follows each
  keystroke; the file saves a moment after typing stops, and the
  original is kept for Revert To. Or click anywhere in the document and
  type there, with the marks hidden: a bar formats the selection and
  inserts tables, images and lines, and tables and images have bars of
  their own. Documents can be shown in a font of their own.
- **Text files** of any kind open straight into the same editor, with
  find, undo and the cursor's line and column under the text. It draws
  in a fixed width font chosen in Settings, where Vim motions can be
  turned on.
- **Material Design 3 interface:** an
  [M3 Expressive](https://m3.material.io) look with Roboto Flex, Material
  Symbols icons, spring motion and keyboard focus (Tab and Shift+Tab).
  - Colors are generated from the system's accent color (the desktop
    theme's on Linux, Windows' and macOS's own), or from prev's own blue,
    in light or dark.
  - Documents and images share one toolbar layout: what is shown and the
    view on the left, editing, panels and export on the right.
  - In narrow windows, toolbar groups that don't fit move into a More
    menu, which closes once you choose from it.
  - Optionally, the toolbar floats over the document as an M3 floating
    toolbar, with the markup bar along the bottom, and hides while the
    pointer is outside the window.
- **Settings** (the gear button or Ctrl+,), in tabs: appearance, the
  system accent color, the floating toolbar and its transparency,
  animations, corner radius, the interface and input languages, opening
  files in tabs, text recognition in scans and its languages, the
  assistant's models, the agents allowed to control prev, and where
  signatures, version history and bookmarks are kept. They are saved in `~/.config/prev.toml`
  (`%APPDATA%\prev\prev.toml` on Windows,
  `~/Library/Application Support/prev/prev.toml` on macOS).
- **Assistant**: a chat panel beside the document (the robot head on
  the toolbar) that answers about the file and works in it with the
  same tools as an outside agent: finding and pointing at things,
  marking up, editing, signing, redacting, exporting and printing, as
  you ask it, without asking again, except before it prints. It talks
  to a model you add in Settings: a local model, such as Ollama's, that
  stays on your
  computer, or a cloud model from Anthropic, OpenAI or Google with your
  API key,
  kept in the system's keychain. Each document has its own chat, and the
  model can be changed mid-chat. See
  [Using the assistant](#using-the-assistant).
- **AI agents**: `prev --mcp` serves prev's tools over MCP, so Claude
  Code or a local model in an MCP client can read, show, mark up, edit,
  sign, redact and export in the prev you are using, asking you first
  where Settings says to. prev bundles no model and listens on no
  network. See [Using prev with AI agents](#using-prev-with-ai-agents).
- **Desktop integration**
  - One window per document, or tabs, with a single running instance.
    Ctrl+T opens a new tab, tabs drag along the strip or out into
    windows of their own, and a setting opens every file in a tab.
  - Split View (Ctrl+\) puts two tabs side by side; two PDFs or two
    Markdown documents scroll together until you unlink them.
  - Open files from the file dialog or by dragging them onto a window.
  - Drag and drop with other apps both ways, on Wayland, Windows and
    macOS.
  - On macOS, a menu bar laid out like Preview's, ⌘ shortcuts, and files
    opened from Finder and the Dock go to the running prev.
  - Follows the system light or dark setting, accent color and reduced
    motion setting as they change.
  - On Windows and macOS, the toolbars, panels and dialogs take the
    system's title bar color, which runs on into prev's toolbar.
  - On Linux desktops that draw no title bars, such as Hyprland, niri
    and river, the toolbar ends with a button that closes the window.

### Planned

- Dragging annotations between documents.
- prev in Omarchy's packages.

The [development plan](docs/PLAN.md#not-built-yet) lists more.

## Install

prev runs on Linux under Wayland (X11 works too) and on Windows 10 and 11,
on 64-bit x86 and ARM, on Linux on 64-bit RISC-V, and on macOS 13 or later on
Apple Silicon and Intel. On ARM, that includes the Raspberry Pi 5 with
Raspberry Pi OS. It draws with the GPU through Vulkan, DirectX 12 on
Windows or Metal on macOS, and falls back to drawing on the CPU when
none is available.
Each [release](https://github.com/scrambletools/prev/releases) has these
packages:

| System | How |
|---|---|
| Arch | `sudo pacman -U ./prev-*-x86_64.pkg.tar.zst`, or build it from the release's PKGBUILD (below) |
| Debian and Ubuntu | `sudo apt install ./prev_*_amd64.deb` |
| Fedora | `sudo dnf install ./prev-*.x86_64.rpm` |
| Flatpak | `flatpak install --user prev-x86_64.flatpak` (or `prev-aarch64.flatpak`) |
| Any distribution | the AppImage: `chmod +x prev-*-x86_64.AppImage`, then run it |
| Any distribution | `prev-*-x86_64-linux.tar.gz`, the program, its PDFium library and data files to unpack under `/usr` or `~/.local` |
| Any distribution, with [mise](https://mise.jdx.dev) | `mise use -g github:scrambletools/prev` |
| Windows 10 and 11 | the `.msi` installer: open it; it installs for you alone, with no administrator prompt |
| Windows 10 and 11, with winget | `winget install ScrambleTools.prev` |
| Windows, portable | the `-windows.zip`: unpack it anywhere and run `prev.exe` |
| macOS 13 or later | `prev-*-arm64.dmg` for Apple Silicon or `prev-*-x86_64.dmg` for Intel: open it and drag prev to Applications |
| macOS, with [Homebrew](https://brew.sh) | `brew install --cask scrambletools/tap/prev` |

Each file is named for the machine it runs on: `x86_64` (`amd64` in
Debian's names, `x64` on Windows), `aarch64` (`arm64` in Debian's and
Windows' names) or, on Linux, `riscv64`, which has no AppImage or Flatpak. The commands above are for x86_64.

To build it on Arch yourself:

```sh
mkdir prev && cd prev
curl -LO https://github.com/scrambletools/prev/releases/latest/download/PKGBUILD
curl -LO https://github.com/scrambletools/prev/releases/latest/download/prev.install
makepkg -si
```

This builds prev from the release's source, which takes a few minutes.

The packages suggest wl-clipboard, libheif and curl, which prev uses
when they are installed (see [Building](#building)); the Flatpak has them
built in. prev is not on Flathub, but its Flatpak takes the Freedesktop
runtime from there and offers to add the Flathub remote when it is
missing. The Flatpak keeps its settings and data under
`~/.var/app/run.prev.Prev`.

### What differs between packages

Every package has every feature. Some depend on where prev runs:

- **Wayland or X11:** drag and drop, pasting images and copying an area
  as an image need Wayland. Under X11, text still copies and pastes.
- **HEIC and AVIF** need libheif with its decoders: on Debian and Ubuntu
  the `libheif-plugin-*` packages, on Fedora `libheif-freeworld` from RPM
  Fusion (Fedora's own libheif leaves out HEIC).
- **Printing on Linux** goes through the desktop's print dialog, an XDG
  desktop portal such as xdg-desktop-portal-gtk, and CUPS; the packages
  suggest both without installing them. A printer the dialog only found
  on the network can stop at "Getting printer information" until it is
  added as a printer: in the desktop's printer settings, at
  localhost:631, or, for one that prints driverless, with
  `sudo lpadmin -p NAME -E -v URI -m everywhere`, where `driverless`
  lists its URI. When a print does not go through, prev says what is
  missing.
- **Flatpak:** prev reaches the home folder; files elsewhere (other
  drives, `/tmp`) open through the file dialog, but dropping them from
  the file manager does not work. Its settings, signatures and versions
  are its own, apart from a non-Flatpak install's.
- **AppImage:** not wired into the desktop by itself, so there is no
  launcher entry or "Open With" unless a tool such as AppImageLauncher
  adds one. It needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12,
  Fedora 36 and later), as do the .deb and .rpm.
- **mise:** installs the release's plain binary and puts only `prev` on
  your PATH, so there is no launcher entry, icon or "Open With"; start
  it from a terminal. It updates with `mise up`; mise waits a day after
  a release before offering it. Like the tarball, it does not install
  wl-clipboard, libheif or curl.
- **Homebrew:** installs the same disk image's prev into Applications.
  `brew upgrade` brings each release within a day, when the tap's
  daily check moves to it.
- **Windows:**
  - Installed from the MSI, prev is in the Start menu and under "Open
    with". To make it the default app for a file type, choose it in
    Settings, Apps, Default apps: Windows lets only you choose.
  - Settings are in `%APPDATA%\prev\prev.toml`, with signatures, version
    history and bookmarks beside it.
  - HEIC and AVIF work out of the box, as libheif comes with prev.
  - Colors follow the accent color set in Settings, Personalization,
    Colors.
- **macOS:**
  - From 2.3.0, prev is signed with Scramble Tools' Developer ID and
    notarized by Apple, so it opens without a warning; 2.2.3 and
    earlier are blocked the first time: open it once, then choose Open
    Anyway in System Settings, Privacy & Security.
  - Settings are in `~/Library/Application Support/prev/prev.toml`, with
    signatures, version history and bookmarks beside it.
  - Shortcuts use ⌘ where Linux and Windows use Ctrl, and the menus are
    in the menu bar.
  - File > Open Recent and the menu of prev's Dock icon list the files
    opened last, the Dock's also while prev isn't running.
  - Command, as well as Shift, moves pages dragged out, as in Finder.
  - HEIC, AVIF and camera RAW are read by macOS itself. RAW files open
    from [the cameras Apple supports](https://support.apple.com/127493),
    and newer macOS versions add cameras. On macOS 15, Fujifilm's
    compressed RAW files do not open. The first photo from a newer
    camera may not open until macOS has downloaded support for it, which
    takes a few minutes and an internet connection.
  - Printing uses the system print panel, with pages drawn as prev shows
    them.
- **Holding Shift or Ctrl** during a drop from another app is seen only
  under compositors that move keyboard focus with the pointer, such as
  Hyprland.

Some Hyprland setups make every window slightly see-through, which dims
photos and pages. `scripts/install.sh` adds a Hyprland rule keeping prev
opaque; with a package, add it to `~/.config/hypr/hyprland.lua`:

```lua
o.window("^run\\.prev(\\.Prev)?$", { tag = "-default-opacity", opacity = "1 1" })
```

## Using the assistant

Open Settings, Assistant, and pick a provider:

- **Ollama** (or another server on your computer, such as LM Studio or
  llama.cpp's): prev finds the running server and lists its models, with
  whether each can use tools, which the assistant needs, and see
  pictures. Add one, and choose how much it reads at once (more takes
  more memory). Use another address reaches a server on another
  computer.
- **Anthropic, OpenAI or Google Gemini**: make an API key on the
  provider's site (Get an API key opens the page) and paste it; prev
  lists the provider's chat models, the recommended one first. The key
  is kept once for all that provider's models. A new OpenAI or Anthropic
  account needs some credit bought before its key works; prev says so.

The models and their keys are shared with the other Scramble Tools apps,
such as [plaa](https://github.com/scrambletools/plaa): set up in one,
they are there in the others, and a change in one reaches the others
while they run. They are kept in `~/.config/scramble/assistant.toml`
(`%APPDATA%\scramble\` on Windows, `~/Library/Application Support/scramble/`
on macOS), the keys in the system's keychain; each app chooses which
model it uses.

Adding a model sends it one short message first, and adds it once it
answers. Then the robot head on the toolbar opens the panel. The model
gets only what it asks for through the tools, never the whole file up
front; with a cloud model, that goes to the provider. Thinking models
show their reasoning as they work, folded away once they answer. When a
chat grows longer than a local model can read at once, its earlier part
is summarized so the chat can go on, and the panel says so.

## Using prev with AI agents

Add prev to an agent as an MCP server that runs `prev --mcp`. For Claude
Code:

```sh
claude mcp add prev -- prev --mcp
```

Where `prev` is not on the path, give its whole path:
`/Applications/prev.app/Contents/MacOS/prev` on macOS,
`%LOCALAPPDATA%\Programs\prev\prev.exe` on Windows, or
`flatpak run run.prev.Prev` for the Flatpak. MCP clients
for local models take the same command, often as
`{ "mcpServers": { "prev": { "command": "prev", "args": ["--mcp"] } } }`.

An agent sees each tab as a window of its own, and is told which share
one; showing something in a tab brings it to the front.

The first time an agent connects, prev asks whether to let it in. Settings
turns outside control off, lists the agents allowed, and has a switch for
each kind of tool (reading, the view, markup, edits, signing, redacting,
exporting and printing) that makes prev ask before an agent's call runs;
signing, redacting and printing ask at first. Printing goes to a printer
without the dialog, except in Flatpak, where the dialog shows. What the agent reads goes to its model. The
[guide](https://prev.run/guide.html#ai-agents) has more.

### Assistant and agents at a glance

| | Supported |
|---|---|
| Cloud models | Anthropic, OpenAI, Google Gemini, with your own key; suggests Claude Sonnet 5.5, GPT-5.6, Gemini 3.8 Flash |
| Local models | Ollama (`localhost:11434`), LM Studio (`:1234`), llama.cpp (`:8080`), vLLM (`:8000`), or any address |
| A model needs | Tool calling; pictures are optional |
| MCP server | `prev --mcp` over standard input and output; no network port |
| Tools (44) | 11 to read, 11 for the view, 7 for markup, 12 to edit, and one each to sign, redact and export |

Every tool by name is in the [specifications](https://prev.run/specs.html#ai).

## Building

prev builds with Rust 1.95 or newer. On Linux it needs these build
dependencies:

```sh
# Arch
sudo pacman -S gcc pkgconf fontconfig freetype2 libxkbcommon wayland
# Debian and Ubuntu
sudo apt install g++ curl pkg-config libfontconfig1-dev libfreetype-dev libxkbcommon-dev libwayland-dev
```

Then fetch PDFium, build and run:

```sh
scripts/fetch-pdfium.sh
cargo run --release -- document.pdf
```

`scripts/fetch-pdfium.sh` downloads the pinned PDFium library that
[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) builds
from Google's source into the folder `pdfium`. prev started with
`cargo run`, or by the tests, finds it there. A copy of the program
elsewhere looks for it beside itself, in `../lib/prev` on Linux and in
the app's `Frameworks` on macOS; `scripts/install.sh` and the packages
put it there. Tesseract, which recognizes text in scans, is compiled
from source as part of the build.

On Windows, install the Visual Studio C++ build tools, then run the
same commands in Git Bash.
For HEIC and AVIF, put `heif.dll` beside `prev.exe`; vcpkg builds it from
`packaging/windows/vcpkg` (see the README there). `packaging/windows/build.ps1`
makes the MSI and zip with WiX.

On macOS, install the Xcode Command Line Tools (`xcode-select
--install`), then run the same commands. `packaging/macos/bundle.sh`
makes `prev.app` (and with `--dmg` the disk image).

On Linux, prev runs without these, but uses them when they are
installed:

- **wl-clipboard** (`wl-copy`, `wl-paste`): pasting images, and copying
  an area as an image. Text copies and pastes without it.
- **libheif**: opening HEIC and AVIF images.
- **curl**: fetching a picture dropped from a browser that gives only
  its web address; without it the address arrives as text.

To install prev for your user, with a desktop entry so it shows up in the
launcher and "Open With":

```sh
./scripts/install.sh
```

On Linux, this puts the binary in `~/.local/bin` and the desktop entry, icons and
man page under `~/.local/share`, and on Hyprland setups that make windows see-through adds the opacity
rule above (set `PREV_NO_HYPRLAND=1` to skip it). Settings are in
`~/.config/prev.toml`, which also says where signatures, version history
and bookmarks are kept. Recent files are listed in
`~/.local/state/prev/recent.toml`. Builds made with plain `cargo build` or
`cargo run` are development builds: they keep their own settings
(`~/.config/prev-dev.toml`) and data under `prev-dev`, show "(dev)" in
window titles, and run alongside the installed copy without handing files
to it. Packages are built with `PREV_PRODUCTION=1`; see
[docs/RELEASING.md](docs/RELEASING.md).

## Keyboard shortcuts

On macOS, use ⌘ in place of Ctrl, and ⌥ in place of Alt; the menu bar
lists each shortcut too.

| Action | Shortcut |
|---|---|
| Open | Ctrl+O |
| New tab | Ctrl+T |
| Next, previous tab | Ctrl+Tab, Ctrl+Shift+Tab, or Ctrl+PageDown, Ctrl+PageUp |
| Split View, go to its other side | Ctrl+\, F6 |
| Find, next, previous | Ctrl+F, Ctrl+G, Ctrl+Shift+G |
| Zoom in, out, actual size, fit | Ctrl+=, Ctrl+-, Ctrl+0, Ctrl+9 |
| Go to page | Ctrl+Alt+G |
| Back, forward through the places you jumped from | Alt+Left, Alt+Right (⌘[ and ⌘] on macOS) |
| Bookmark page | Ctrl+D |
| Sidebar: hide, thumbnails, contents, highlights and notes, bookmarks, search results | Ctrl+Alt+1, 2, 3, 4, 5, 6 |
| Show markup toolbar (PDFs and images) | Ctrl+Shift+A |
| Delete the selected annotation or pages | Delete |
| Paste an image or text from the clipboard | Ctrl+V |
| Copy, paste pages (after clicking a thumbnail) | Ctrl+C, Ctrl+V |
| Select all pages (after clicking a thumbnail) | Ctrl+A |
| Slideshow | Ctrl+Shift+F |
| Full screen | F11 |
| Rotate left, right | Ctrl+L, Ctrl+R |
| Crop to selection | Ctrl+K |
| Undo, redo | Ctrl+Z, Ctrl+Shift+Z |
| Adjust Color (images), Inspector | Ctrl+Shift+C, Ctrl+I |
| Bold, italic, while typing in a text box | Ctrl+B, Ctrl+I |
| Export | Ctrl+Shift+S |
| Print | Ctrl+P |
| Settings | Ctrl+, |

### Changing shortcuts

Shortcuts can be changed in the `[keys]` table of the settings file:
`~/.config/prev.toml`, `%APPDATA%\prev\prev.toml` on Windows, or
`~/Library/Application Support/prev/prev.toml` on macOS. There is no
place for them in the Settings dialog. Each entry
names an action and gives it one shortcut, a list of them, or an empty
list for none; the action's default shortcuts no longer apply, and a
shortcut given to one action is taken from any other. Entries in a
`linux`, `windows` or `macos` table apply only on that system and win
over the shared ones. Restart prev after editing the file.

```toml
[keys]
export = "Ctrl+E"
find-next = ["Ctrl+G", "F3"]
crop = []

[keys.macos]
export = "Cmd+Shift+E"
```

A shortcut is modifiers and a key joined by `+`. `Ctrl` and `Cmd` both
mean the command key (⌘ on macOS, where Control is left to the system),
`Alt` and `Option` are the same key, and `Shift`. The key is a single
character or one of `Esc`, `Enter`, `Tab`, `Space`, `Backspace`,
`Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`,
`Left`, `Right` and `F1` to `F12`. The actions are:
open, new-tab, next-tab, previous-tab, move-tab-to-window,
merge-windows, split-view, other-side, link-scrolling, close-window,
quit, settings, print, full-screen, slideshow, copy, paste, select-all,
find, find-next, find-previous, zoom-in, zoom-out, actual-size,
zoom-to-fit, hide-sidebar, thumbnails, contents, notes, bookmarks,
search-results, markup, bookmark, go-to-page, rotate-left, rotate-right,
crop, undo, redo, adjust-color, inspector, export, next-page,
previous-page, first-page, last-page, back, forward.

Menus on macOS and the hints prev shows name the shortcuts in effect.
Entries prev cannot read are listed in the Settings dialog, and the rest
still apply. Escape always closes and cancels.

## Translations

prev's interface is in 38 languages: Arabic, Bengali, Catalan, Chinese
(Simplified and Traditional), Czech, Danish, Dutch, English (US and UK),
Finnish, French, German, Greek, Hebrew, Hindi, Hungarian, Indonesian,
Italian, Japanese, Korean, Malay, Norwegian (Bokmål), Persian, Polish,
Portuguese (Brazil and Portugal), Romanian, Russian, Spanish, Swahili,
Swedish, Tamil, Thai, Turkish, Ukrainian, Urdu and Vietnamese, laid out
right to left for Arabic, Hebrew, Persian and Urdu. It follows the
system's language, or the one chosen under Language in Settings. The
translations other than English are first drafts open to further review;
corrections are welcome.

| | | |
|:-:|:-:|:-:|
| ![prev in English](docs/screenshots/languages/en.png) English | ![prev in Simplified Chinese](docs/screenshots/languages/zh-CN.png) Chinese | ![prev in Japanese](docs/screenshots/languages/ja.png) Japanese |
| ![prev in Arabic, laid out right to left](docs/screenshots/languages/ar.png) Arabic | ![prev in Hebrew, laid out right to left](docs/screenshots/languages/he.png) Hebrew | ![prev in Russian](docs/screenshots/languages/ru.png) Russian |

All of prev's text is in `i18n/<language>/prev.ftl`, one file per
language; see [docs/TRANSLATING.md](docs/TRANSLATING.md) to add one.

## License

prev is free software under the [GNU General Public License, version 3 or
later](LICENSE). You can use it for anything, including at work, and you can
change it and share it under the same license.

If the GPL does not suit you, for example because you want to build prev
into a closed source product, Scramble Tools LLC also offers a
[commercial license](COMMERCIAL.md). Write to
[legal@scramble.tools](mailto:legal@scramble.tools).

Version 2.6.0 and earlier were released under the GNU Affero General
Public License, version 3 or later, and stay under it.

Contributions are accepted under the [Contributor License
Agreement](CLA.md). See [CONTRIBUTING.md](CONTRIBUTING.md).

prev is built from components with licenses of their own, listed in
[docs/THIRD-PARTY.md](docs/THIRD-PARTY.md). Camera RAW decoding on Linux and
Windows is [rawler](https://github.com/dnglab/dnglab), under the LGPL 2.1.

The bundled fonts keep their own licenses: Roboto Flex and Dancing Script
under the SIL Open Font License 1.1 ([Roboto Flex](crates/prev/assets/fonts/OFL.txt),
[Dancing Script](crates/prev/assets/fonts/OFL-DancingScript.txt)) and Material
Symbols under the [Apache License 2.0](crates/prev/assets/fonts/LICENSE-MaterialSymbols.txt).
Roboto Flex and Material Symbols come with
[scramble-ui](https://github.com/scrambletools/scramble-ui), which builds
them; `scripts/build-fonts.py` rebuilds Dancing Script from its pinned
upstream source.
