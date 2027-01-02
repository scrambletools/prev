# Changelog

All notable changes to prev. Versions follow
[Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- Pinch on a Mac's trackpad to zoom a PDF or an image around the pointer.
- File > Open Recent on macOS lists the files opened last, as does the menu
  of prev's Dock icon, even when prev isn't running. Clear Menu empties
  both and the start window's list.
- Two erasers for what is drawn by hand on a PDF or an image. The circle
  eraser, in four sizes, takes away the ink it goes over; the stroke eraser
  takes each whole stroke it touches. Shapes, text and signatures stay, and
  one swipe is one step to undo.
- Page colors, in a PDF's toolbar, show every PDF as it is, on warm paper,
  or light on a dark page. Pictures, highlights and boxes in a strong color
  keep their own colors. Only the screen changes, never the file, a print
  or an export.

- Text files list prev under "Open with", as Markdown files do. Making prev
  the default app leaves plain text files with the app they had.
- Text and Markdown files in older Windows encodings open: UTF-16 with a byte
  order mark, and Windows-1252. Saving keeps the encoding, unless the new
  text needs characters it lacks, which makes the file UTF-8.
- A ready-made Arch package on each release, for x86_64, ARM64 and RISC-V,
  beside the PKGBUILD that builds prev from source.
- The Windows and Linux packages carry the full license texts of the
  libraries prev is built from, as the macOS ones do.

### Changed

- Enter in an empty list item of a Markdown document ends the list.
- prev is licensed under the GNU General Public License, version 3 or
  later. It was the GNU Affero General Public License, version 3 or later,
  which 2.6.0 and earlier stay under. A commercial license is available for
  those who cannot use the GPL.
- Adding a cloud provider's model asks first whether prev may send your
  messages and documents to it.
- Settings shows its tabs as icons, with their names in tooltips.
- About prev on macOS names Scramble Tools LLC.
- Text in a PDF form's boxes starts a little further from the edge, both
  while typing and on the page. Typing in a centered or right-aligned box
  shows the text where it will be.
- PDFs are drawn by PDFium, the engine in Chrome, instead of MuPDF, and
  read and saved by prev itself. Some JBIG2 scans and soft masks that came
  out wrong are now right. Very detailed drawings can take longer to
  appear, and a few rare color effects are drawn less exactly.
- prev needs macOS 13 or later.
- On macOS, HEIC, AVIF and camera RAW are read by macOS itself. RAW files
  open from the cameras Apple supports, which leaves out some that opened
  before, and some compressed Fujifilm files.

### Fixed

- Text in a PDF's text box keeps its size while the box is resized. It
  stretched with the box for a moment at every step.
- Text typed in a PDF's text box looks as it will when finished: in the same
  font, at the same place, over the same fill and border, with lines that
  break where they stay. On phones it was typed in another font, and boxes
  grew as wide as their longest line once the typing ended.
- Text an input method is composing, such as Japanese, shows in its place
  in a PDF's text box, in the box's own font. Underlines show while typing
  too, and a pasted tab is as wide as on the page.
- A centered or right-aligned line of a PDF's text box that wraps after
  several spaces stays in its place while it is typed.
- A PDF's text box no longer flashes white when it opens for typing, or shows
  its old text for a moment when the typing ends.
- A settings file prev can't write, such as one kept read-only, is still
  read. After an update that added a setting, prev could start with its
  defaults instead.
- prev starts on older PCs and RISC-V computers that draw without a graphics
  card. It could close at once there.
- The Linux packages install the X11 libraries prev needs. Without them it
  closed at once on an X11 desktop that lacked one.
- Printing on Linux prints only the pages chosen in the print dialog. It
  printed the whole document. A print to a file also follows the dialog's
  odd or even sheets, reverse order and copies.
- Drawings, shapes and other markup on a PDF print where they are on the
  page. On Linux they could come out small and in a corner.
- Printing or exporting some pages of a PDF leaves its hidden layers hidden.
- A PDF is only written over once the new file has been read back and has
  every page the window shows. Otherwise the old file stays as it was, and
  the changes stay in the window. Exports are checked the same way.
- Saving or exporting an edited photo leaves out the small copies of the
  whole picture that cameras and photo programs keep inside it, in EXIF,
  the camera maker's own data, XMP and Photoshop's data, as they would
  still show what was cropped away or covered. An export without edits
  keeps them.
- Remove Location Info clears the location from a TIFF's XMP too, and from
  every picture in a TIFF with several.
- Dragging a zoomed page or image to look around keeps it under the
  pointer, even when the page is changed or resized meanwhile. The wheel is
  left alone during the drag, a click without moving changes nothing, and
  the drag ends with the mouse button, whichever key is let go first.
- Scrolling with two fingers moves the page as far as the fingers on Retina
  displays and scaled Wayland desktops. It went up to twice as far.
- Files in the system's temporary folder, and those prev writes for
  dragging out, no longer show among the recent files.
- Opening an image that is already open in a window with several shows that
  image, and not only the window.
- Redaction left hidden data in the saved file. These now go too when they
  are under a mark: form fields with their values, notes, the text screen
  readers use, text in repeating patterns and soft masks, and drawings and
  images that another page lists without showing them. A redacted page also
  loses its thumbnail and other programs' private copies of it. A
  highlight or shape only partly under a mark stays, without its note.
  Files redacted with an earlier version may still hold such data: redact
  the original again.
- A redacted file could still tell how long the removed text was, how many
  words or letters it had, or where some of them stood, and its fonts still
  listed letters that only the removed text used. Letters drawn as outlines
  stayed under the box when the mark did not cover the whole drawing they
  were part of. prev now drops all of that, and a black box made from selected text is drawn a little wider
  than the words where nothing is beside it. The gap between the words left
  on either side still shows, as on paper: to hide a short name in the middle
  of a line, redact some of the words around it too.
- A color chosen while typing in a text box did nothing unless text was
  selected, and one chosen from the toolbar was lost when the typing
  ended, as were the font, size and alignment. Now it colors the selected
  text, or the whole box when none is selected.
- Selecting text in a text box with the mouse stopped as soon as the
  pointer left the line, and a drag begun just beside the text closed the
  box.
- Selected text could hardly be seen on a white page in a dark theme, in
  the page as well as in text boxes, notes and form fields.
- The button that gives text back its box's color is dimmed when the text
  has no color of its own.

## [2.6.0] - 2026-12-27

### Added

- Tabs: Ctrl+T opens a new tab, and Ctrl+Tab goes to the next. Drag a tab
  to move it along the strip or out into a window of its own, and drop
  files on the strip to open them there. The menu at the end of the strip
  brings every window into one. Files still open in windows of their own
  unless you turn on "Open files in tabs" in Settings, Appearance, or the
  window already has tabs.
- Split View: Ctrl+\ shows two tabs side by side, and a drag of the line
  between them makes room for one. Two PDFs, or two Markdown documents,
  scroll together, so versions of a document can be compared: PDFs page
  for page, whatever their zoom. The link button beside the tabs lets
  them scroll apart, and links them again where they are. F6 goes to the
  other side.
- Text recognition in scanned PDFs: turn on "Recognize text in scans" in
  Settings, General, and pages without text can be searched, selected,
  copied and highlighted like any other. prev reads them on your
  computer, the pages in view first, and does not change the file. It is
  off until you turn it on, which downloads your interface's language and
  English, 4 to 12 MB together; add any of over 100 languages there.
  Turning it off deletes them.
- Search results in the PDF sidebar: every match by page, with the words
  around it. Click one to go to it. Ctrl+Alt+6 opens the list.
- A PDF opens where you left it, with the same zoom and page layout, and
  the start window lists recent files. "Remember files and places" in
  Settings turns both off and forgets them; Clear in the start window
  empties the list. Files in the temporary folder are not remembered.
- Back and Forward in PDFs: after following a link or jumping to another
  page or search match, Alt+Left returns to where you were and Alt+Right
  goes forward again (⌘[ and ⌘] on macOS). A mouse's back and forward
  buttons do the same, and the toolbar has buttons when there is room.
- Revert To for PDFs: the inspector lists the earlier versions prev kept
  of the file and puts one back. The version it replaces is kept too, so
  you can go back to it.
- Page color in the PDF toolbar: show pages as dark text on warm paper or
  light text on dark pages, in every PDF. Pictures and highlights keep
  their colors. Only the screen changes: files, prints, exports and copies
  stay as they are.
- Two erasers for drawn ink in the markup toolbar, on PDFs and images. The
  circle eraser rubs out the ink under it, splitting strokes, in four
  sizes; the stroke eraser takes away each stroke it touches. A swipe is
  one step of Undo.
- On macOS, pinching on a trackpad zooms PDFs and images about the
  pointer.
- On macOS, File > Open Recent and the Dock icon's menu list the files
  opened lately.

### Changed

- On a Mac with a Retina display, and on Wayland displays scaled above
  100%, two-finger scrolling moves the page as far as the fingers. It
  went twice as far on a display scaled by two. Zooming by scrolling
  with Command, or with Ctrl on a Linux touchpad, is slower there to
  match.
- In the markup bar, Shape style is now Line style and Border color is
  Line color. Its menus show what is chosen with a check mark to the
  left, instead of filling the whole row.

### Fixed

- An answer typed into a PDF form no longer shows in a box on another
  page that shared its appearance, and exporting a PDF no longer joins
  form boxes that look alike into one. A form exported by an earlier
  version may already have joined boxes, so check those before filling
  them in.
- Saving or exporting an edited photo leaves out the small preview of
  the original that cameras store in the file, which still showed what a
  crop had cut away. Photos cropped with an earlier version keep it
  until they are edited and saved again.
- Saving a PDF checks that the new file opens and has all its pages
  before it replaces the old one. The check came after.
- Searching right to left text counts and steps through whole matches.
  Each letter counted as one.
- Searching a PDF for an Arabic word finds it in files whose font draws
  the dots of letters apart, as many made in a browser do, and with or
  without its vowel marks. Most words with dotted letters weren't found.
- Remove Location Info also clears the location from a TIFF's XMP data.
- Dragging a zoomed-in image no longer makes it jump, and a drag moves
  an image or page by the whole distance. The distance to the first
  move was lost.
- Brushing the wheel or touchpad while dragging a page with the command
  key no longer zooms it, and a quick click with the key held no longer
  leaves the page moving with the pointer.
- Opening an image that is already in a window with others shows that
  image.
- On Linux, another program can no longer end prev's connection to the
  desktop's dialogs, settings or keyring by sending it a D-Bus message
  with a header field prev does not know (RUSTSEC-2026-0724).

[AOE-234](https://github.com/AOE-234) wrote the panning, pinch,
scrolling and recent files changes. The form, photo and saving fixes
follow ones they made in [Cove](https://github.com/AOE-234/cove), and
the erasers and page colors are adapted from Cove's. The idea for tabs
and Split View is Cove's too.

## [2.5.0] - 2026-12-14

### Added

- Markdown windows have an Edit source button, which shows the file's
  Markdown beside the document, highlighted, to edit. The document
  follows each keystroke, and the file saves a moment after typing
  stops, with the original kept for Revert To. The line between the
  source and the document can be dragged, as far as the window's width
  allows, and the next window opens with it where it was left.
- Markdown can also be edited in the document itself. Click anywhere in
  a heading, paragraph, list item, quote, table cell or code block and
  type: the marks stay hidden, Enter starts a new paragraph or list
  item, and Shift+Enter a new line. Characters Markdown would read as
  marks are escaped in the file. A selection can run across paragraphs,
  code blocks and tables, and copies, cuts and deletes as one.
- Selecting text brings up a format bar for bold, italic,
  strikethrough, code, plain text and links (Ctrl+B, Ctrl+I and Ctrl+K
  work too), and for what the paragraphs are: body text, a heading, a
  bulleted, numbered or task list, a quote or a code block. On an empty
  line it inserts a horizontal line, a table or an image. A click
  selects a horizontal line or an image, and a selection that takes one
  in deletes it whole.
- Links show in the accent color, underlined. Pointing at one shows a
  Go button that opens it in the default browser, as Ctrl+click does.
  A click on a task list box ticks or unticks it.
- Tables have a border and a tinted header row, with the text centered
  in each cell. The bar of the table being edited adds and deletes rows
  and columns, aligns a column and deletes the table.
- The bar of a selected image changes its description, chooses another
  file, opens the image in a window of its own to edit, or deletes it.
- Text files of any kind open in the same editor, without a preview,
  with find, undo and the cursor's line and column under the text.
- In both editors, the caret, clicks, selections and arrow keys follow
  text that mixes right to left and left to right words as it shows.
- Settings has a Fonts section: one for Markdown documents, from the
  installed fonts that draw text, and one for raw text (code blocks,
  inline code, text files and Markdown's source), from the fixed width
  fonts.
- Settings has a Text editor section with Vim motions: vim's modes,
  counts, operators, text objects, search and `:` commands.
- Settings' General tab has Check for Updates, which asks GitHub for
  prev's latest release only when you click it. Update and Restart
  installs the newer one over a copy from the Windows installer or
  zip, the macOS app, or a Linux AppImage, tarball, .deb or .rpm.
  While a window has markup that hasn't been exported, Update and
  Restart waits. A copy from Homebrew, from an Arch package or from
  the Flatpak shows how to update it instead. Each release carries a
  manifest signed with prev's own key, and prev installs nothing that
  doesn't match it. 2.5.0 is the first prev that can update itself, so
  install it by hand over 2.4.3 or older. Releases after it come
  through Check for Updates.

### Changed

- A Markdown document of short lines starts at the same left edge as a
  long one instead of being centered, so its text stays put while it
  is edited.
- List items and quotes whose text reads right to left have their
  bullet, number, box or bar on the right.

### Fixed

- In a narrow window, toolbar buttons move into the More menu instead
  of shrinking, and the full screen and close buttons always stay.
  Markdown windows have a More menu too.
- Text before an image in the same paragraph shows above the image,
  where it was missing, and the text after it below.

## [2.4.3] - 2026-12-11

### Added

- prev runs on the Raspberry Pi 5 with Raspberry Pi OS, from the ARM64
  .deb, AppImage or tarball, and draws with the Pi's GPU. Each release
  checks that its ARM64 builds load on a kernel with 16 KB pages, which
  the Pi 5 has.
- The window with no document open has a Settings button in its top
  right corner.

### Fixed

- A window more than 2048 pixels across no longer stops prev on a GPU
  whose largest texture is under the usual 8192 pixels, such as the
  Raspberry Pi 5's: prev asks for the texture size the GPU has, where
  it fell back to 2048.
- When the GPU can't set up a window's surface, prev draws on the CPU
  instead of quitting at startup, as it did on Windows on ARM without a
  usable GPU.
- On Wayland, a window being resized shows each new size sooner: prev
  draws as soon as the compositor resizes it, and presents the frame
  without waiting for the next refresh.
- A window prev resizes itself, with the set_window tool or to fit the
  monitor, shows at its new size on Wayland; under labwc on Raspberry
  Pi OS it showed its old frame stretched.
- Resizing a PDF window takes less work: the pages keep their tiles
  while the size changes and render at the new size once it rests.

### Security

- serde_json 1.0.157 and url 2.5.9, past RUSTSEC-2026-0649, -0650,
  -0659 and -0592, and rmcp 3.11, past RUSTSEC-2026-0457, -0461 and
  -0462, though prev uses no part of rmcp those reach.

## [2.4.2] - 2026-11-06

### Added

- The panels on the right, the inspectors, the image adjustments and
  the assistant, resize by their left edge as the sidebar does by its
  right, each between a narrowest and a widest width.

### Fixed

- Zooming a PDF with the scroll wheel keeps the page sharp: the page as
  it was drawn stands in, scaled, until the new zoom renders, where a
  blurry preview showed before.

## [2.4.1] - 2026-11-03

### Added

- A disk image for Intel Macs, `prev-X.Y.Z-x86_64.dmg`, beside the one
  for Apple Silicon, signed and notarized the same way.

### Fixed

- The set_zoom tool's width fit fills an image window's width, marked
  up or not; it fitted the whole image and said it had fitted the width.

## [2.4.0] - 2026-10-26

### Added

- The Export button opens a menu, with Export… and Print…, in every
  window. Print… shows the system's print dialog, as Ctrl+P (⌘P on
  macOS) does.
- Images and Markdown documents print. An image prints as export would
  write it, with its edits and markup; an animation prints the frame
  shown. A Markdown document prints light, on Letter or A4 pages as the
  system's region has it, each page ending between lines, and pictures
  that fit on a page kept whole.
- Agents and the assistant can print: the print tool sends what a window
  shows to a printer without the dialog, some pages or copies if asked,
  and list_printers names the printers and the default one. prev asks
  before it prints, the assistant too, as paper is spent; Settings has a
  switch for it, on at first. In Flatpak, the print dialog shows
  instead.
- On Linux, a print that does not go through says what is missing: the
  desktop's print dialog, CUPS or CUPS running, or a printer set up,
  naming one found on the network that is not; a cancelled print says
  so once a run. Nothing is checked until something is printed. The
  packages suggest CUPS and xdg-desktop-portal-gtk without installing
  them.

### Changed

- The rectangular selection, in documents and images, is framed as a
  selected annotation is, with the same box and handles, and dragging a
  handle resizes it.
- A redaction mark is a see-through dark box, outlined in red as a
  selection is, 1 pixel wide at every zoom; selected, it has the same
  handles as other annotations. Other apps show the dark box too. Marks
  made before keep MuPDF's thicker red line until moved or resized.
- A panel on the right, such as the inspector or the assistant, runs
  the window's whole height, and the toolbars end where it begins.

### Fixed

- Panels and floating toolbars slide in by whole pixels, so their icons
  and labels no longer hop against them as they settle.
- The assistant no longer repeats in its answers what it marks for
  redaction or redacts; it says where it was instead.
- With the Redact tool, a redaction mark, the one just drawn or any
  other, can be moved and resized; a press on one started a new mark.
- Printing on Linux prints once a printer is chosen; it failed with an
  error about a missing orientation, as the print dialog's answer was
  read as needing every setting it may hold.
- Printing a document right after an edit includes the edit; it printed
  the file as last saved, up to a second and a half before.

## [2.3.0] - 2026-10-23

### Added

- Every toolbar starts with an Open button, which shows the file dialog
  as Ctrl+O does.
- On Linux desktops that draw no title bar above a window, such as
  Hyprland, a full screen button sits beside the close button; it shows
  Exit Full Screen while the window is full screen, also when the
  window manager made it so. The window's own buttons end the toolbar,
  after More.

### Changed

- The assistant's models and keys are shared with the other Scramble
  Tools apps, such as plaa, in `~/.config/scramble/assistant.toml`: set
  up in one, they are there in the others, and a change in one reaches
  the others while they run. Models set up before move there as prev
  starts; each app keeps its own choice of model.
- The macOS app and its disk image are signed with Scramble Tools'
  Developer ID and notarized by Apple, so macOS opens them without
  asking for Open Anyway first.
- The assistant's prompt sits in a pill like the toolbar's search bar,
  with Send where the search icon is; Stop takes its place while the
  assistant works.
- prev's app ID is `run.prev`, prev.run reversed, in place of
  `io.github.scrambletools.prev`: the desktop file, icons, AppStream
  metadata, Wayland app ID and Mac bundle ID take it. Where prev was
  the default app on Linux or macOS, it stays so: once the old one is
  gone, prev moves the defaults to the new ID as it starts, and macOS
  asks to confirm each file type. Window rules that match prev's class,
  such as Hyprland's, need the new ID; `scripts/install.sh` adds its
  own.
- The Flatpak is `run.prev.Prev`, as Flatpak IDs take three parts, so
  Flatpak installs it beside the old one rather than over it: remove
  `io.github.scrambletools.prev` after installing it. Settings made in
  the old one stay in `~/.var/app/io.github.scrambletools.prev`.

### Fixed

- Ticking a checkbox on a form whose fields sit in groups, as the IRS's
  do, no longer gives the box's value to every other field in its
  group, text fields too.

## [2.2.3] - 2026-10-17

### Added

- Parts of a text box's text can be bold, italic or in a color of their
  own: while typing in a text box, a bar above it styles the selected
  text, and Ctrl+B and Ctrl+I do too. The styles are saved as PDF rich
  text, which other PDF readers show, and those of other apps' files
  are kept.
- Long chats with the assistant are summarized before they outgrow what
  the model can read at once, where prev knows how much that is, such
  as a local model's; the panel shows the summary being written and
  says what happened, and keeps the whole chat in view.
- On Linux desktops that draw no title bar above a window, such as
  Hyprland, niri and river, the toolbar ends with a button that closes
  the window, and a window with no file open has one in its corner.

### Changed

- The assistant sends the model much less with each request: only the
  tools for the window's file, shorter descriptions of them, and the
  page in view and the selected text with each message, so it asks
  fewer questions first; Anthropic is asked to keep what repeats. In
  tests, common questions took about half the tokens they did.
- Settings opens at once, without growing in.

### Fixed

- prev starts on a Windows without the Visual C++ Redistributable,
  where it closed at once: the installer and the zip carry the runtime
  it needs.
- The text box editor lines up with the text as the page draws it, so
  nothing shifts as typing starts and ends.
- Leaving full screen, or showing or hiding the side panel, lays the
  pages out again for the new width rather than leaving them to one
  side.
- Ctrl and the mouse wheel zoom right after scrolling, rather than
  scrolling on.

## [2.2.2] - 2026-10-10

### Fixed

- The names and descriptions of prev's tools, which the assistant and
  outside agents read and prev shows when an agent asks first, are in
  US English like the rest of the interface, such as Adjust Color.

## [2.2.1] - 2026-10-08

### Changed

- The Windows installer and `prev.exe` are signed by Scramble Tools LLC
  with Microsoft's Artifact Signing, so Windows names the publisher
  rather than warning of an unknown one.

## [2.2.0] - 2026-10-06

### Added

- A button on the Markdown toolbar lets the text fill the window, for
  wide tables and long lines, or keeps it to its reading width, as it
  is at first.

### Changed

- The markup bar's menus, the Pages menu, a form field's choices and
  the assistant's model menu have a new look: headings over groups,
  round color swatches, size and alignment buttons in the text style
  menu, and saved signatures shown as pictures.
- Drop-downs in Settings and the assistant's model button are plain
  until pointed at; their menus are as wide as their longest choice,
  and a long value ends in an ellipsis.
- The strokes of a drawn signature thin to a point as the pen lifts, as
  a pen gliding off the page, on the pad and in the saved signature.

### Fixed

- Buttons beside a text field, such as the assistant's send button and
  Storage's Choose and Apply, line up with the field's box.
- The install script reports the version it installed rather than an
  old release's name.

## [2.1.0] - 2026-10-03

### Changed

- The assistant no longer asks before signing, applying redactions or
  anything else: it does what you asked it in the chat. The switches in
  Settings that make prev ask first are for outside agents.
- The pointer stays the plain arrow over buttons, links, annotations and
  form fields, and while panning; it changes only to resize, to select
  text and to draw. prev no longer has hand cursors of its own.
- The assistant opens below the toolbar, where the inspector does, and
  takes its place: a window shows one panel on its right at a time, so
  opening the inspector or Adjust Color closes the assistant.
- In the toolbar the assistant button comes before the markup button,
  and undo and redo sit beside Export, keeping their place while the
  markup bar is open, so the toolbar no longer shifts as it opens.
- A selected annotation's box and handles follow its own outline, which
  a thick line straddles, for every kind of shape, ink and redaction
  mark, and a note's box is its icon.

### Fixed

- Dragging an annotation's handles hides it where it was and draws it as
  it will be: lines keep their width, text boxes wrap their text, and
  rounded corners and arrow heads keep their size.
- A loupe shows what is under it while it is moved or resized, and no
  longer magnifies itself.
- Dragging past the view's edge scrolls the page, and dragged
  annotations stay on their page.
- A note can be dragged to move it; a click still opens it.

## [2.0.0] - 2026-10-03

### Added

- The assistant: a chat panel beside the document, opened with the robot
  head on the toolbar, that answers about the file and works in it with
  prev's own tools, finding and pointing at things, marking up, filling
  in, editing, signing, redacting and exporting, asking first where
  Settings says to. Each window has its own chat, replies stream in as
  Markdown, models that think show their reasoning, and the model can be
  changed mid-chat.
- Settings' new Assistant tab adds models: a local model from a running
  Ollama or other OpenAI-compatible server on this computer or another,
  listed with what each can do, or a cloud model from Anthropic, OpenAI
  or Google Gemini with an API key, kept in the system keychain once per
  provider. Adding a model tries it first, and a problem, such as a key
  turned down or an account with no credit, says what to do.
- AI agents such as Claude Code control the prev you are using over MCP
  with `prev --mcp`: reading, showing, marking up, editing, signing,
  redacting and exporting in your own windows. prev asks before letting
  a new agent in, and Settings chooses which kinds of step ask first.
- The pointing hand over buttons and links is drawn as on macOS on Linux
  and Windows too, like the open and closed hands.

### Changed

- Settings is split into tabs: General, Appearance, Assistant, Agents
  and Storage.
- On Windows and macOS, toolbars, side panels, menus and dialogs take
  the system's title bar color, and on macOS prev's toolbar color runs
  up behind the title bar.
- Colors follow a change of the system accent color straight away.
- The table of contents is 15% closer from line to line.
- The program is larger, 58 MB on Linux, as it now carries the agent
  server and the assistant's connections to its models.
- prev needs Rust 1.95 to build.

### Fixed

- Bold text, as in Markdown, is drawn in Roboto Flex; on macOS it fell
  back to a monospaced font.
- On macOS, prev follows a switch between light and dark in System
  Settings.
- On Linux, prev starts in the desktop's light or dark setting even when
  the settings portal is slow to answer.
- With animations off, buttons and menu rows light up under the pointer
  straight away.
- Fit to width no longer shows a horizontal scrollbar, which rounding
  could bring up by a fraction of a pixel.

## [1.6.0] - 2026-10-01

### Added

- Drag and drop on macOS, both ways, as on Linux and Windows: pictures,
  text, files and pages in; text, areas, pages and images out.
- Images dropped on the page thumbnails, or dragged there as image
  annotations, become pages of their own, fitted to the page size.
- A PDF file dropped on a document's page asks whether to add it to the
  end or open it in its own window.
- Ctrl (Control on macOS) while dropping on the page view sends the drop
  to the sidebar: among the pages, or with an image window's images.
- An image annotation dragged onto an image window's sidebar is saved to
  Downloads and joins the window.

### Changed

- Shift no longer takes dropped images as files; Ctrl sends them to the
  sidebar instead. Shift still moves pages, and on macOS Command does
  too.
- An image file dropped on a page goes on it even with the markup bar
  closed.
- Notices go away by themselves after 10 seconds, and their bar takes
  the theme's colors instead of inverted ones.
- The accent color setting follows the system on every platform: the
  desktop theme's accent on Linux, and the accent color set on Windows
  and macOS. The settings file's `omarchy-palette` is now
  `system-accent`, and the old name still works.
- With the system accent off, or where the system has none, a row of
  colors in Settings picks the one prev's colors are built from; grey
  gives a neutral scheme. It is saved as `accent-color`.
- Ctrl+drag (⌘+drag on macOS) pans a zoomed-in document, whatever tool
  is chosen; the pointer turns into an open hand as soon as the key is
  held, and a closed one while dragging, drawn as on macOS on Linux and
  Windows too.
- The version in Settings and `prev --version` names the commit it was
  built from, and the time for development builds.
- New settings default to no animations, a 20 px corner radius and 25%
  overlay transparency; settings already saved keep their values.

### Fixed

- Animated images no longer flicker while they play.
- Closing the file chooser with Escape no longer shows an error.
- Wheel zoom on macOS moves at the same speed as elsewhere instead of
  barely moving with each notch.

## [1.5.0] - 2026-09-30

### Added

- The interface in 17 more languages, 38 in all: Bengali, Catalan,
  Czech, Finnish, Greek, Hungarian, Indonesian, Malay, Norwegian
  (Bokmål), Portuguese (Portugal), Romanian, Swahili, Swedish, Tamil,
  Thai, Urdu and Vietnamese, laid out right to left for Urdu. They are
  first drafts, like the other translations.

## [1.4.0] - 2026-09-30

### Added

- Keyboard shortcuts can be changed in the `[keys]` table of the
  settings file, for every system or for one; menus on macOS and the
  hints prev shows name the shortcuts in effect.
- A Make Default button in Settings makes prev the system's default app
  for the file types it opens, with a dot showing whether none, some or
  all of them open with prev. On macOS it asks for the common types,
  which macOS confirms one by one; on Windows it opens prev's page in
  Default apps.

### Changed

- A selected annotation shows a thin blue box with square handles,
  the same in every theme.
- On Windows, HEIC and AVIF come from one smaller `heif.dll`.
- On macOS, HEIC and AVIF open without Homebrew: prev.app carries a
  decode-only libheif.
- The tour of prev shows each system's differences and has an
  Inspector section, and page reordering is shown as an animation.

## [1.3.0] - 2026-09-29

### Added

- macOS 11 and later on Apple Silicon, as a disk image: a menu bar laid
  out like Preview's, ⌘ shortcuts, files opened from Finder and the
  Dock, the pasteboard, and printing through the system print panel
  with pages drawn as prev shows them. Not yet notarized.
- The interface in 21 languages, following the system's language or the
  one chosen in Settings, laid out right to left for Arabic, Hebrew and
  Persian. The translations other than English are first drafts.
- An input language setting, following the keyboard layout by default,
  which sets the side an empty text field starts on.
- prev's version at the foot of Settings.

### Changed

- Field labels rise as soon as a field is focused.
- The tour of prev moved to the website, prev.run/guide.html.

### Fixed

- Turning the floating toolbar on or off no longer goes back to the
  first page.
- Two pages side by side fit the width without a sideways scrollbar.
- Switching to two pages keeps the page in view.
- Confirmation dialogs no longer shrink to a narrow bar.
- On Wayland, prev no longer quits when a window closes while another
  app offers it a clipboard or drag.

## [1.2.1] - 2026-09-28

### Fixed

- Showing or hiding the markup bar no longer scrolls PDFs and images
  back to the top.
- Opening markup on a zoomed-in image keeps its zoom and the part in
  view, and closing the markup returns the image to where the markup
  showed it.

## [1.2.0] - 2026-09-28

prev is now built for ARM64 on Linux and Windows, and for RISC-V on
Linux.

### Packages

- Linux on ARM64 (aarch64): .deb, .rpm, AppImage, tarball and Flatpak.
- Linux on RISC-V (riscv64): .deb, .rpm and tarball.
- Windows on ARM64: the installer and the portable zip.
- The Flatpak bundles are named for their architecture:
  `prev-x86_64.flatpak` and `prev-aarch64.flatpak`.

## [1.1.0] - 2026-09-28

prev now runs on Windows 10 and 11.

### Windows

- A per-user installer (MSI) with a Start menu entry, "Open with" and
  Default apps for every file type prev opens, and a portable zip.
- Everything the Linux version does: single instance, the clipboard
  (images, copied files and pages), drag and drop both ways, printing
  through the Windows print dialog, and HEIC and AVIF with libheif
  included.
- Settings and data in `%APPDATA%\prev`.

### Markdown

- A toolbar like the other windows': text size, search with every match
  marked and counted, an inspector, and export as a picture.
- Code colored to suit the light or dark look; pictures at their own
  size, shrunk only to fit the page.

### Images and SVG

- Export asks for the format, JPEG quality and, for SVG drawings, the
  size in prev's own dialog, before the save dialog.
- SVG drawings export as pictures at one, two or four times their size.
- Tools that change pixels are greyed out where nothing can be edited.

### Everywhere

- Smooth scrolling with the mouse wheel.
- prev's website: https://prev.run.
- On Linux, the install script puts the desktop entry where launchers
  look.

## [1.0.0] - 2026-09-27

The first release.

### PDFs

- Continuous, single page and two page layouts, zoom and fit, sharp at
  any zoom, with search, a table of contents, page thumbnails, bookmarks,
  links, text selection, a slideshow and printing.
- Markup with Preview's tools: highlight, underline and strikethrough,
  sketch and draw, shapes (including a loupe and a mask), text boxes,
  notes and signatures, with styles, undo and redo, saved as standard
  annotations.
- Forms, a signature library (drawn, typed or from a photo), and
  redaction that removes the content from the file for good.
- Page editing: reorder, rotate, insert, delete, crop, copy and paste
  pages between documents, and merge by dragging thumbnails.
- Export to PDF (reduced, flattened or encrypted) or to images.
- An inspector with the document's information.

### Images

- PNG, JPEG, GIF, WebP, AVIF, HEIC, TIFF, BMP, ICO, TGA, PNM, QOI,
  JPEG 2000, OpenEXR, Radiance HDR and camera RAW, with RAW photos
  developed to look like the camera's own JPEG.
- Rotate, flip, crop, resize and adjust color, saved in place with EXIF,
  color profiles and XMP kept, and earlier versions to revert to.
- Markup with the PDF tools, drawn into the image on export.
- An inspector with camera details, location removal, keywords and a
  description.

### Everywhere

- Copy and paste, and drag and drop both ways with other windows and
  apps: images, text, files and pages.
- SVG drawings and Markdown documents.
- Autosave, a single running instance, and settings in
  `~/.config/prev.toml`.
- Material 3 design, light and dark, with colors from the desktop theme,
  an optional floating toolbar, and reduced motion.

[2.6.0]: https://github.com/scrambletools/prev/releases/tag/v2.6.0
[2.5.0]: https://github.com/scrambletools/prev/releases/tag/v2.5.0
[2.4.3]: https://github.com/scrambletools/prev/releases/tag/v2.4.3
[2.4.2]: https://github.com/scrambletools/prev/releases/tag/v2.4.2
[2.4.1]: https://github.com/scrambletools/prev/releases/tag/v2.4.1
[2.4.0]: https://github.com/scrambletools/prev/releases/tag/v2.4.0
[2.3.0]: https://github.com/scrambletools/prev/releases/tag/v2.3.0
[2.2.3]: https://github.com/scrambletools/prev/releases/tag/v2.2.3
[2.2.2]: https://github.com/scrambletools/prev/releases/tag/v2.2.2
[2.2.1]: https://github.com/scrambletools/prev/releases/tag/v2.2.1
[2.2.0]: https://github.com/scrambletools/prev/releases/tag/v2.2.0
[2.1.0]: https://github.com/scrambletools/prev/releases/tag/v2.1.0
[2.0.0]: https://github.com/scrambletools/prev/releases/tag/v2.0.0
[1.6.0]: https://github.com/scrambletools/prev/releases/tag/v1.6.0
[1.5.0]: https://github.com/scrambletools/prev/releases/tag/v1.5.0
[1.4.0]: https://github.com/scrambletools/prev/releases/tag/v1.4.0
[1.3.0]: https://github.com/scrambletools/prev/releases/tag/v1.3.0
[1.2.1]: https://github.com/scrambletools/prev/releases/tag/v1.2.1
[1.2.0]: https://github.com/scrambletools/prev/releases/tag/v1.2.0
[1.1.0]: https://github.com/scrambletools/prev/releases/tag/v1.1.0
[1.0.0]: https://github.com/scrambletools/prev/releases/tag/v1.0.0
