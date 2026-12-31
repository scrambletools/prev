# prev: design and plan

prev is a fast, open source document and image viewer for Linux, Windows
and macOS, similar to macOS Preview. It views and edits PDFs (markup, forms,
signatures, page editing, redaction, export), views and edits images, and
views SVG and Markdown, with an assistant that works in a file with a
model you choose. The [README](../README.md) lists what it does
today and the [guide](https://prev.run/guide.html) shows how; this document covers how it is
built, what it will not do, and what comes next.

## Guiding priorities

1. Open source: prev and every dependency are open source, checked in CI.
2. Performance: instant open, smooth scroll and zoom, low latency input.
3. Small footprint: few dependencies, a lean binary and memory use.

Preview is the reference for features and behaviour, unless something is
not possible on one of the systems prev runs on; the look follows
Material Design 3.

## Decisions

| Area | Decision |
|---|---|
| License | GPL-3.0-or-later, or a commercial license from Scramble Tools; 2.6.0 and earlier AGPL-3.0-or-later |
| Platforms | Linux, Wayland first (Hyprland), X11 supported; Windows 10 and 11; macOS 13 and later, which PDFium's library needs. x86_64 and ARM64 on Linux and Windows, Apple Silicon and Intel on macOS |
| Language | Rust, stable toolchain, edition 2024, minimum Rust 1.95 |
| GUI | iced 0.14: wgpu (Vulkan on Linux, DirectX 12 or Vulkan on Windows, Metal on macOS), tiny-skia on the CPU when no GPU backend starts |
| PDF engine | PDFium draws pages and reads their text, as a library beside prev; prev's own code reads, changes and saves the file. Both behind an engine trait ([ADR 0002](decisions/0002-pdfium.md)) |
| Images | The `image` crate and format decoders; rawler for camera RAW (LGPL-2.1, pure Rust), but on macOS its own Core Image |
| HEIC and AVIF | Open only, through libheif loaded at run time: the system's on Linux, bundled in the Flatpak and on Windows; on macOS through its own Image I/O. Never encoded |
| SVG | resvg |
| Markdown | iced's Markdown widget (pulldown-cmark), syntect highlighting; view, export as a picture, and edit in the document itself or in the source beside it |
| Text editing | scramble-ui's source editor on iced's `text_editor`: fixed width fonts only, Markdown highlighting, undo history and optional Vim motions; every text file opens in it |
| Windows | One window per document, or tabs, when the user makes them or turns them on in Settings; images opened together share one window with a thumbnail sidebar; one running instance |
| Saving | Autosave in place, with the original kept as a version ("Revert To"); Export for copies |
| Design | Material Design 3 Expressive, drawn with scramble-ui's iced styles and widgets |
| Colors | M3 dynamic color from a seed: the system's accent color (the desktop theme's on Linux, through the settings portal; Windows' and macOS's own), prev's blue otherwise or when turned off; light or dark and the accent follow the system as they change. On Windows and macOS, toolbars, panels and dialogs take the system's title bar color |
| Fonts | Roboto Flex (OFL-1.1) and Material Symbols Rounded (Apache-2.0), bundled |
| Assistant and agents | One tool registry for outside agents over MCP (`prev --mcp`, rmcp) and the assistant panel (rig-core, pinned, in `prev-assist`); no bundled model; API keys in the system keychain ([ASSISTANT.md](ASSISTANT.md)) |
| Interface languages | Fluent files in `i18n/`, one per language, 38 languages; the layout mirrors inside panels, dialogs and menus for right to left languages ([TRANSLATING.md](TRANSLATING.md)) |
| Distribution | GitHub releases: .deb, .rpm, AppImage, tarball, Flatpak bundle, PKGBUILD, Windows MSI and zip, MSIX for the Microsoft Store, macOS disk images; not on Flathub |

## Not in scope

Audio and video, math, Mermaid and raw HTML in Markdown, and SVG
scripting and animation.

## Not built yet

Planned or considered, but not in prev today:

- Dragging annotations out of a window or between documents (image
  annotations can go to their own window's sidebar).
- Images dropped on an image window's sidebar going where they are let
  go, not after the others.
- Cryptographic (PAdES) signatures; the save path leaves room for them.
- Writing the text recognized in a scan into an exported copy, and
  recognizing pages scanned sideways or with vertical text.
- Markup on SVG drawings.
- Text inside shapes, shadows, and editing a signature's ink after placing
  it.
- Page thumbnails that scroll by themselves while a drag nears their edge.
- A contact sheet view, a rotated view that leaves the file alone,
  dark-mode page inversion, and Markdown footnotes.
- JPEG 2000 export (the `image` crate cannot encode it).
- On Windows, a picture of what is dragged under the pointer (Windows
  shows its own drag cursor).
- On macOS, copying files in Finder to paste them into prev.
- Further review of the translations other than English.

## Next

- **Omarchy's package repository**: `prev-bin` is in review; after that it
  follows prev's releases by itself. See
  [RELEASING.md](RELEASING.md#winget-and-omarchy).
- **The Microsoft Store**: each release builds its MSIX package, which is
  sent once prev has a listing there. See
  [RELEASING.md](RELEASING.md#microsoft-store).
- **A Homebrew cask**, now that macOS releases are signed and
  notarized. See [RELEASING.md](RELEASING.md#macos-signing).
- The items above, roughly in the order listed.

## Architecture

### Workspace

```
crates/
  prev/          the app: iced windows, tools, dialogs, platform code
  prev-pdf/      engine trait, PDFium and prev's own PDF objects: rendering, text,
                 annotations, forms, page operations, redaction, export
  prev-tesseract/  Tesseract and Leptonica, built from source
  prev-image/    decoding (including RAW and HEIC), editing, metadata, export
  prev-store/    settings, file locations, atomic writes, version history,
                 signatures, bookmarks
  prev-assist/   the assistant's side of models: chats, tool calls,
                 finding models, API keys in the keychain
```

SVG and Markdown are small enough to live in `prev`.

### PDF engine

All PDF access goes through the `Engine` and `Document` traits in
`prev-pdf`. Its one implementation has two halves. PDFium
(`pdfium.rs`, loaded at run time) draws pages and says where their text
is. prev's own object layer (`object/`) reads the file, damaged and
encrypted ones too, makes every change, and saves; PDFium is then given
the pages as they now are, and never writes a file.

- PDFium does one thing at a time in the whole program, so calls take
  turns in the order they came, and a long drawing gives up its turn in
  between. Each open document lives on its own thread, which loads pages
  and applies edits. The interface thread never calls PDFium.
- A pool of render threads asks for each zoom and tile. Visible tiles come first, then
  neighbours; a quick low resolution pass is replaced by the sharp one.
  Tiles live in a 128 MB cache and are drawn as GPU textures; requests
  that scrolling or zooming made stale are cancelled.
- Selections and annotations being edited are drawn by iced over the
  tiles, so they never cause a re-render.

### Text recognition

Off until turned on in Settings. `prev-tesseract` builds Tesseract and
Leptonica from source on every platform, without Tesseract's older
engine, and `prev-pdf` calls its C interface (`tesseract.rs`).

- One thread reads pages for every window, those in view first, then the
  rest of the document from there on. A page being read in the background
  gives way to one that comes into view.
- Only pages without text of their own are read, without their
  annotations, at 300 dpi. The text goes to a slot the page's displays
  share, so search, selection, copying, highlighting and the agents'
  tools find it like any other. Slots follow pages as they move, and are
  dropped when a page turns or is cropped or redactions are applied.
- The text stays in memory while the document is open. It is not written
  to the file, nor kept on disk.
- Languages are Tesseract's `tessdata_fast` files at a pinned commit,
  downloaded from GitHub. prev holds each one's size and SHA-256
  (`recognition/languages.rs`) and refuses a file that differs.
- Tests read `crates/prev-pdf/tests/scans/scans.pdf` with languages from
  `scripts/fetch-tessdata.sh`, in CI on Linux, Windows and macOS.

### Editing and saving

- Every edit is a command with undo and redo. Annotation and page edits
  share one history, undone strictly in order, so the page numbers each
  change holds are right when it is undone. Removed annotations and pages
  stay in the file as objects, so undo puts back the same ones.
- Page edits answer with new document information; the viewer moves every
  cache keyed by page number to the new numbers and drops results still
  on their way from before (an epoch on page-keyed messages).
- Autosave writes in place a moment after edits stop: a temporary file,
  fsync, then an atomic rename; permissions are kept, and on Windows the
  rename is retried briefly while another program holds the file. Before
  the first write the original is kept as a version.
- PDF annotations save incrementally. Files are read into memory,
  so the file on disk stays free for the next save.
- Redaction never saves incrementally: applying removes text, image
  pixels and drawings under each mark, and the next save rewrites the
  whole file with unused objects dropped. Tests check the saved bytes.
- `erase.rs` takes text, image pixels and drawings out of a page's content
  and the forms it draws, with PDFium's fonts to measure letters.
  `redact.rs` does the rest: it removes annotations and form fields under a mark,
  redacts tiling patterns and soft masks, and erases objects no page draws
  any more even if another page's resources name them. Marked content is
  tagged before and compared after, so `/ActualText` and `/Alt` go, in the
  content and the structure tree, only where something was removed.
- The width of a removed letter tells which it was. Text that lost letters
  is therefore placed anew, and `tidy.rs` drops what draws nothing any more,
  such as positions, clips and letter spacing. Tests redact two files that
  differ only in the removed words and compare every byte that is left.
- `fonts.rs` takes letters nothing shows any more out of embedded fonts:
  their outlines, names, widths and Unicode. Each font is drawn before and
  after, and keeps its program when any letter left looks different. Fonts a
  form is typed in, and those read through a CJK or embedded character map,
  keep theirs too.
- Not redacted: bookmarks, document information, attached files, and the
  part of a line or shape under a mark that does not cover all of it. Of a
  drawing with several shapes, such as letters turned into outlines, those
  under a mark go.
- Annotations go through an engine-neutral model; each carries an `/NM`
  id, and prev names its shapes in `/Subj` so they read back as drawn.
  Loupes and masks are stamps with prev's own appearance. Signatures are
  image stamps; they are stored as PNGs with an index of descriptions.
- Pages copied between documents take their annotations and form fields
  along. Page labels stay as the document had them.
- Markup on images reuses the PDF markup: the image becomes a one-page
  PDF (long side 800 points) held in memory, and export draws the
  annotations, rendered alone, over the image's pixels.

### Images

RAW files are developed by rawler to linear light, or on macOS by Core
Image with Apple's settings, then given the
camera's look with a tone curve per channel matched to the JPEG preview
stored in the file (after RawTherapee's auto-matched curve); files
without a preview get a standard curve, or on macOS keep Apple's look. Edits keep EXIF, ICC and XMP in
JPEG, PNG, WebP and TIFF.

### Platform layer

Everything tied to one system sits behind a small module with a Linux,
a Windows and a macOS side; the rest of the app is shared.

| Area | Linux | Windows | macOS |
|---|---|---|---|
| Settings and data | XDG folders (`~/.config/prev.toml`, `~/.local/share/prev`) | `%APPDATA%\prev`, `%LOCALAPPDATA%\prev` | `~/Library/Application Support/prev` |
| Single instance | Unix socket | named pipe | Unix socket, and the files Finder and the Dock send the running app |
| File dialogs | XDG desktop portal | the system dialogs | the system panels |
| Printing | XDG desktop portal | print dialog and GDI | AppKit's print panel, with pages PDFium renders |
| Links, reduced motion | XDG desktop portal | URL handler, system setting | NSWorkspace |
| Menus | in the window | in the window | the menu bar, built in the interface language |
| Keyboard layout, for the input language | XKB layout from winit | the input locale | the input source (TIS) |
| Clipboard images and prev's page marker | `wl-copy`, `wl-paste` | clipboard-win | the general pasteboard |
| Drag and drop | smithay-clipboard with a drag and drop patch, from scramble-ui | OLE drop target, data object and drop source (`dnd_windows.rs`) | AppKit dragging, through a drag hook in scramble-ui's winit ([PATCHES.md](https://github.com/scrambletools/scramble-ui/blob/main/vendor/PATCHES.md), `dnd_macos.rs`) |
| Theme | desktop theme's accent, system light or dark, through the settings portal, watched | accent color (DWM), light or dark, the title bar's color | accent color (NSColor), light or dark, the title bar's color, prev's chrome drawn behind the transparent title bar |
| Assistant's API keys | Secret Service (keyring) | Credential Manager (keyring) | Keychain (keyring) |
| Pictures dropped as web addresses | curl | curl, which Windows includes | curl, which macOS includes |

Drag and drop on every system feeds the same drag events, in the types
Paste reads, so dropping works the same everywhere. Hyprland never says
whether a drop copied or moved, so on Linux Shift decides at both ends.
On macOS, Command moves as well as Shift, as in Finder, and a drag out
offers only a copy unless one is held, since Finder would otherwise move
files dropped on the same disk.

### Interface

Material 3 components come from
[scramble-ui](https://github.com/scrambletools/scramble-ui), shared by
Scramble Tools apps and pinned by commit in the root `Cargo.toml`;
`crates/prev/src/ui` re-exports it beside prev's export dialog. It has
toolbars that move
groups that do not fit into a "More" menu, side sheets, dialogs over a
scrim, snackbars, tabs, M3 sliders and fields, state layers and spring
motion. iced 0.14 cannot draw a layer at partial opacity, so things
spring in but do not fade; and it cannot give a Wayland window a parent,
so dialogs such as Settings open inside the window that asked. The
mouse wheel scrolls smoothly: a wrapper around each window turns wheel
notches into short eased glides.

A window shows one of its tabs, or two in Split View (`app/split.rs`,
which also keeps linked documents as far apart as they were), and each
document, with its assistant and
its questions, belongs to its tab (`app/tabs.rs`), so it can move to
another window as it is. What a hidden tab's widgets remember, such as the
scroll position, is set aside until it shows again (`app/keep.rs`).
Tools and agents name tabs, each of which they see as a window.

## Dependency and license policy

- `cargo-deny` runs in CI with an allowlist of licenses that fit both of
  prev's, the GPL and the commercial one: MIT, Apache-2.0, BSD-2-Clause,
  BSD-3-Clause, ISC, Zlib, Unicode-3.0, BSL-1.0, CC0-1.0, 0BSD and MPL-2.0.
  LGPL crates are allowed one by one, now only rawler. Other people's GPL
  and AGPL code is refused, as it would end the commercial license.
- Contributions from others need the agreement in [CLA.md](../CLA.md).
- A new crate is added only after checking its license and maintenance,
  and whether an existing dependency already does the job.
- RAW support is a cargo feature, so a smaller build is possible.
- prev on macOS has no LGPL or GPL parts of other people's, whose terms do
  not go with the Mac App Store's; CI checks its crates ([ADR 0003](decisions/0003-macos-photos.md)).
- PDFium has stand-ins for the base 14 fonts; other fonts come from the
  system.
- PDFium is a library built by others from Google's source, pinned by
  checksum (`scripts/fetch-pdfium.sh`).
- `docs/THIRD-PARTY.md` lists every bundled component; the Flatpak's crate
  list is checked against `Cargo.lock` in CI.

## Performance

Targets, with the last measurement (Linux, release build, RTX 4080 SUPER,
3840x1080 at 120 Hz). `cargo run --release -p prev-pdf --example
open_bench -- <file>` times opening; `PREV_BENCH=<seconds> prev <file>`
runs a scripted scroll and zoom and prints frame, CPU, memory and tile
statistics.

| Metric | Target | Measured |
|---|---|---|
| Start to window | < 150 ms | ~230 ms; Vulkan setup is ~200 ms of it |
| Open a PDF to its first page drawn | < 100 ms | 20 ms (499 pages), 93 ms (7,025 pages) |
| Scroll and zoom | 60 fps, no dropped frames | 120 fps, no slow frames |
| Idle memory, one 100-page PDF | < 150 MB | 61 MB heap, 179 MB resident with GPU drivers |
| Release binary | < 60 MB, self-contained | 58.3 MB (52.4 MB without RAW); 44.2 MB for 1.6.0, before the MCP server (+2.9 MB) and the assistant (+11.2 MB), stripped x86_64 Linux builds |

On the CPU renderer prev manages about 60 fps scrolling and 30 fps zooming,
at four times the CPU. wgpu's OpenGL backend cannot draw to iced's
Wayland windows. The numbers above are from before the
move to PDFium and need measuring again.

## Testing and CI

- Unit tests in each crate, including tests that run only on Windows.
- Render regression: a PDF corpus (a subset of the pdf.js and PDFium test
  suites, fetched in CI, not committed) rendered and compared against
  stored hashes.
- Round trips: annotations, page edits and form values written by prev are
  read back by lopdf and by Poppler.
- Redaction: text, image pixels, drawings, form values, notes and spoken
  text under a mark must be gone from the saved bytes.
- Every push and pull request: `cargo fmt`, clippy with warnings as
  errors, the tests and the render regression on Linux, the same build,
  lint and tests on Windows (which also builds the MSI and zip) and on
  macOS (which also builds prev.app), there for Intel Macs too,
  cross-compiled and tested under Rosetta,
  `cargo deny`, the minimum Rust version, AppStream and desktop entry
  validation, and the Flatpak crate list check.
- Tags build every package and draft the release ([RELEASING.md](RELEASING.md)):
  x86_64 and ARM64 on GitHub's runners for each, and the macOS disk images on
  Apple Silicon, the Intel one cross-compiled and started under
  Rosetta. Every build runs
  `prev --version` before it is packaged; the ARM64 and Intel
  Mac builds are otherwise untested by hand.
- The interface is tested by hand, on Hyprland, in a Windows 11 virtual
  machine and on a Mac mini.
- A test renders every counted string in every language, and one checks
  that no translation uses a key or variable English lacks.
- The assistant: each provider's streaming format is played back from a
  local server, so CI covers Anthropic, OpenAI, Gemini and compatible
  servers without keys; a scripted MCP session tests the agent server
  end to end.

## Risks

| Risk | Mitigation |
|---|---|
| PDFium draws some pages wrong, or slowly | The cases known are in [ADR 0002](decisions/0002-pdfium.md); keep such files in the regression corpus |
| pdfium-binaries stops, or a build of it is tampered with | The version is pinned and its checksum verified; PDFium can be built from Google's source, and `PREV_PDFIUM` names a folder with another build |
| prev's own object layer damages a file or misreads one | Atomic writes, the original kept as a version, round trips read back by lopdf and Poppler |
| Drag and drop depends on a vendored smithay-clipboard patch | Re-apply it when iced updates smithay-clipboard; offer it upstream |
| Autosave damaging files | Atomic writes, the original kept as a version, a test that checks every cross-reference offset after repeated saves |
| Redaction leaking content | Dedicated tests; whole-file rewrite only |
| rig-core changes quickly between versions | Pinned to one version, and known to `prev-assist` alone, so an update touches one crate; recorded tests catch a provider's format changing |
| A model does the wrong thing in a file | Every change is one step of Undo; for outside agents, signing, applying redactions and other steps Undo cannot take back ask first by default; the assistant does them only when asked |
| Unsigned Windows downloads trigger SmartScreen warnings | Signed with Azure Artifact Signing since 2.2.1 |
| A package needs something a clean system lacks, as 2.2.2's Windows files needed the Visual C++ runtime | Every package installed and started on a clean system before a release is drafted (`install-test.yml`); `check-dlls.py` checks every DLL the Windows files load |
| Gatekeeper blocks the macOS app until it is notarized | Signed with Scramble Tools' Developer ID and notarized by the release workflow |
| Draft translations read awkwardly | Marked as first drafts in the README; corrections welcome |
