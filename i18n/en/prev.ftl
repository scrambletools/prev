# prev's interface text in English, the source for every other language.
#
# Each line is `key = text`. Keys stay the same in every language; only the
# text after `=` is translated. `{ $name }` is a value prev fills in, such
# as a page number or a file name; keep it, and move it where the
# language needs it. Plural and other variants use Fluent's selectors:
# https://projectfluent.org/fluent/guide/selectors.html
#
# Sections follow the parts of the interface. Keys shared by several
# parts are under "Common".

## Language

# This language's name in itself, as the Settings language list shows it,
# such as English, Deutsch or עברית.
language-name = English (US)

## Common

common-cancel = Cancel
common-close = Close
common-save = Save

## Settings

settings-title = Settings
settings-appearance = Appearance
settings-colors = Colors
settings-windows = Windows
settings-open-in-tabs = Open files in tabs
# $shortcut opens a new tab, such as Ctrl+T.
settings-open-in-tabs-note = In the window you are using, instead of windows of their own. { $shortcut } opens a new tab either way.
# The button that makes prev the system's default app. It changes the
# system's setting, not prev's.
settings-default-app = Default app
settings-default-app-label = Open files with prev
settings-default-app-note = Make prev the app that opens PDFs, images, SVG drawings and Markdown files.
settings-default-app-note-windows = Windows lets you choose default apps only in its own Settings. This opens prev's page there.
settings-default-app-note-macos = macOS asks you to confirm each type: PDF, PNG, JPEG, HEIC, GIF, TIFF, WebP and AVIF.
# $set of the $total file types the button covers open with prev.
settings-default-app-status = { $set } of { $total } file types open with prev.
settings-default-app-button = Make Default
settings-default-app-button-windows = Open Settings
settings-default-app-no-entry = prev's desktop entry is not installed, so the system cannot open files with it. Install prev from a package or with scripts/install.sh.
settings-default-app-no-bundle = Open prev from prev.app to make it the default.
settings-default-app-failed = Could not make prev the default: { $error }
settings-storage = Storage
# The version at the foot of Settings.
settings-version = prev { $version } ({ $build })
settings-version-development = prev { $version } (dev build, { $build })

## Markup toolbar

markup-tool-select = Select
markup-tool-area = Rectangular selection
markup-tool-sketch = Sketch
markup-tool-draw = Draw
markup-tool-eraser = Eraser
# In the eraser's menu: erases the ink under a circle that follows the
# pointer, and erases each pen stroke it touches as a whole.
markup-eraser-circle = Circle Eraser
markup-eraser-stroke = Stroke Eraser
markup-tool-shapes = Shapes
markup-tool-text-box = Text box
# The button that opens the menu of highlight, underline and strikethrough.
markup-tool-highlight = Highlight
markup-tool-note = Note
# Opens the menu of saved signatures (a verb).
markup-tool-sign = Sign
# A verb: the tool that marks areas to black out.
markup-tool-redact = Redact
# A short button next to the Redact tool; its tooltip is markup-apply-redactions.
markup-apply = Apply
markup-apply-redactions = Apply redactions
markup-line-style = Line style
markup-line-color = Line color
markup-fill-color = Fill color
markup-text-style = Text style
markup-text-bold = Bold
markup-text-italic = Italic
markup-text-box-color = Box color
markup-delete = Delete
markup-undo = Undo
markup-redo = Redo

## Markup menus

markup-shape-rectangle = Rectangle
markup-shape-rounded-rectangle = Rounded Rectangle
markup-shape-oval = Oval
markup-shape-line = Line
markup-shape-arrow = Arrow
markup-shape-star = Star
markup-shape-polygon = Polygon
markup-shape-speech-bubble = Speech Bubble
# A shape that magnifies the part of the page under it.
markup-shape-loupe = Loupe
# A shape that darkens the page around it.
markup-shape-mask = Mask
# Ways to mark text; also shown in the notes sidebar for marks without text.
markup-style-highlight = Highlight
markup-style-underline = Underline
markup-style-strikethrough = Strikethrough
markup-style-squiggly = Squiggly
# Menu section headings.
markup-menu-color = Color
markup-menu-font = Font
markup-menu-size = Size
markup-menu-alignment = Alignment
# A line thickness; $width is a number of points (1/72 inch).
markup-line-width = { $width } pt
markup-dashed = Dashed

## Notes

# The heading of a note being edited, when it has no author, and the
# notes sidebar's name for an empty note.
markup-kind-note = Note
markup-kind-text-box = Text box
markup-kind-stamp = Stamp
markup-kind-redaction = Redaction
markup-kind-shape = Shape
# Tooltips on a note being edited.
markup-note-delete = Delete note
markup-note-done = Done
markup-note-placeholder = Type a note
markup-notes-empty = No highlights or notes
markup-notes-empty-hint = Highlights, notes and text boxes appear here.
# Above each entry in the notes sidebar; $page is the page's label, such as 3 or iv.
markup-notes-page = Page { $page }

## Markup errors

# $error is one of the lowercase reasons below, or a technical message.
markup-change-failed = Could not change the document: { $error }
markup-copy-area-failed = Could not copy the area: { $error }
# Reasons placed in the messages above and in drag-area-failed.
markup-document-closed = the document closed
markup-render-area-failed = could not render the area
markup-copy-stopped = copying stopped

## Signatures

signature-menu-empty = No signatures yet.
signature-delete = Delete signature
signature-create = Create Signature…
signature-dialog-title = Create Signature
# Tabs of the Create Signature dialog: ways to make a signature.
signature-tab-draw = Draw
signature-tab-type = Type
signature-tab-image = Image
signature-draw-hint = Sign with your mouse, pen or touchpad on the line.
# The placeholder of the field where a signature is typed, and its preview.
signature-your-name = Your name
signature-image-hint = Choose a photo or scan of your signature on white paper.
signature-choose-image = Choose Image…
# Placeholder of the field naming the signature in the library.
signature-description = Description, such as Full name or Initials
# Clears the drawing, typed name or image.
signature-clear = Clear
# The color the signature is drawn or typed in.
signature-ink = Ink
# The pen's width, for drawing.
signature-thickness = Thickness
signature-sign-first = Sign first, then save.
# The name a signature gets when the user gives none; $number counts up from 1.
signature-default-name = Signature { $number }
# $error is one of the lowercase reasons below, or a technical message.
signature-change-failed = Could not change signatures: { $error }
# Reasons shown in the dialog or placed in signature-change-failed. HOME is
# the name of a setting and stays as it is.
signature-no-data-folder = no data folder: HOME is not set
signature-removing-stopped = removing stopped
signature-saving-stopped = saving stopped
signature-reading-stopped = reading stopped
signature-not-an-image = that file is not an image prev can read
signature-no-frames = the image has no frames
signature-not-found = no signature found in the image

## Dragging

drag-pages-need-document = Pages can be dropped on a document.
drag-image-unsupported = prev can't open this image.
# $error is a lowercase reason or a technical message.
drag-area-failed = Could not drag the area: { $error }
drag-pages-failed = Could not drag the pages: { $error }
drag-start-failed = Could not start dragging.
# File names for pages dragged out to a file manager; ".pdf" is added
# after them. $name is the document's file name without its extension;
# $page, $first and $last are page labels, such as 3 or iv.
drag-file-pages = Pages
drag-file-one-page = { $name } (page { $page })
drag-file-page-range = { $name } (pages { $first }–{ $last })
# File name, before ".png", for an image annotation dragged to an image
# window's sidebar and saved in Downloads.
drag-file-image = Image
# Asked when PDF files are dropped on a document's page. $name is a
# file name; $count is 2 or more.
drop-pdf-title = Add to This Document?
drop-pdf-body = Add “{ $name }” to the end of this document, or open it in its own window?
drop-pdfs-body = Add these { $count } PDFs to the end of this document, or open them in their own windows?
drop-pdf-add = Add to End
drop-pdf-open = Open Separately

## PDF window

pdf-opening = Opening…
pdf-open-failed = prev can't open this document
pdf-no-pages = The document has no pages.
# Shown after "Could not save:" and similar when the window closed first.
pdf-document-closed = the document closed
pdf-keep-original-failed = could not keep the original version: { $error }
pdf-save-failed = Could not save: { $error }
pdf-nothing-to-paste = There is nothing to paste.
# Shown after an error prefix when pasting was interrupted.
pdf-pasting-stopped = pasting stopped
pdf-file-dialog-failed = Could not show the file dialog: { $error }
pdf-bookmarks-no-home = Bookmarks cannot be saved: HOME is not set
pdf-bookmarks-save-failed = Could not save bookmarks: { $error }
# Title of a bookmark on a page outside any table of contents entry;
# $page is the page's label, usually its number.
pdf-bookmark-page = Page { $page }

# Password prompt. $name is the file name.
pdf-password-protected = “{ $name }” is password protected
pdf-password = Password
pdf-password-wrong = Incorrect password. Try again.
# Button that opens a locked document.
pdf-unlock = Unlock

# Toolbar tooltips and labels.
pdf-sidebar = Sidebar
# After the page number box: "3 of 12". $count is the number of pages.
pdf-page-of = of { $count }
pdf-zoom-out = Zoom out
pdf-zoom-in = Zoom in
# The zoom level, such as 150%.
pdf-zoom-percent = { $percent }%
pdf-fit-page = Fit page
pdf-fit-width = Fit width
pdf-actual-size = Actual size
pdf-view-continuous = Continuous scroll
pdf-view-single-page = Single page
pdf-view-two-pages = Two pages
# The colors PDF pages are shown in: their own, dark on warm paper, or
# light on dark.
pdf-page-color = Page color
pdf-page-color-original = Original
pdf-page-color-paper = Paper
pdf-page-color-dark = Dark
pdf-undo = Undo
pdf-redo = Redo
pdf-rotate-left = Rotate left
pdf-rotate-right = Rotate right
pdf-inspector = Inspector
pdf-markup = Markup
# Tooltip of the button whose menu exports or prints the document.
pdf-export = Export
pdf-settings = Settings

# Search field.
pdf-search = Search
pdf-search-not-found = Not found
pdf-searching = Searching…
# The match shown, of all matches found.
pdf-search-match = { $current } of { $total }
# The same while the search goes on, so more matches may come.
pdf-search-match-more = { $current } of { $total }+

# Inspector: section headings.
pdf-inspector-file = File
pdf-inspector-document = Document
pdf-inspector-pages = Pages
# Inspector: fact labels and values.
pdf-inspector-title = Title
pdf-inspector-author = Author
pdf-inspector-subject = Subject
pdf-inspector-keywords = Keywords
pdf-inspector-created = Created
pdf-inspector-modified = Modified
pdf-inspector-application = Application
pdf-inspector-producer = PDF producer
pdf-inspector-version = Version
pdf-inspector-security = Security
pdf-inspector-not-encrypted = Not encrypted
# $method is the encryption method, such as AES-256.
pdf-inspector-encrypted = Encrypted ({ $method })
pdf-inspector-page-count = { $count ->
    [one] { $count } page
   *[other] { $count } pages
}
pdf-inspector-page-size = Page size
# The current page's size in millimetres and inches.
pdf-inspector-page-size-value = { $width_mm } × { $height_mm } mm ({ $width_in } × { $height_in } in)
pdf-loading = Loading…

# Sidebar tabs and lists.
pdf-tab-pages = Pages
pdf-tab-contents = Contents
pdf-tab-notes = Highlights and notes
pdf-tab-bookmarks = Bookmarks
pdf-tab-search = Search results
# Shown there before anything is searched for.
pdf-search-results-hint = Search the document to see every match here.
pdf-no-outline = No table of contents
pdf-no-outline-detail = This document has no outline.
pdf-no-bookmarks = No bookmarks
# $keys is the shortcut as the platform writes it, such as Ctrl+D.
pdf-no-bookmarks-detail = Press { $keys } to bookmark a page.
# When no shortcut is set for bookmarking.
pdf-no-bookmarks-detail-unbound = Bookmarked pages show here.
pdf-remove-bookmark = Remove bookmark

## Page editing

# Tooltip of the Pages menu button.
pages-menu = Pages
pages-insert-blank = Insert Blank Page
pages-insert-file = Insert from File…
pages-copy = { $count ->
    [one] Copy Page
   *[other] Copy Pages
}
# $count is the number of pages copied earlier.
pages-paste = { $count ->
    [one] Paste Page
   *[other] Paste { $count } Pages
}
pages-crop = Crop to Selection
pages-select-all = Select All Pages
pages-delete = { $count ->
    [one] Delete Page
   *[other] Delete Pages
}
pages-apply-redactions = Apply Redactions…
pages-no-copied = There are no copied pages to paste.
pages-copied = { $count ->
    [one] Copied { $count } page.
   *[other] Copied { $count } pages.
}
pages-copy-failed = Could not copy the pages: { $error }
# Shown after an error prefix when reading files was interrupted.
pages-reading-stopped = reading stopped
# Shown after a file name when an image dropped among the pages could
# not be read.
pages-image-unreadable = not an image prev can read
pages-read-failed = Could not read the file: { $error }
pages-at-least-one = A document needs at least one page.
pages-crop-needs-area = Choose an area with the rectangular selection tool first.
pages-change-failed = Could not change the pages: { $error }
pages-no-redactions = There were no redactions to apply.
pages-redactions-applied = { $count ->
    [one] Applied { $count } redaction.
   *[other] Applied { $count } redactions.
}
pages-forget-versions-failed = Could not delete earlier versions: { $error }
pages-redact-title = Apply redactions?
pages-redact-body = { $count ->
    [one] Text, images and drawings under the mark are removed from the document for good, and the marks become black boxes. This can't be undone, and the earlier versions of this file that prev keeps are deleted.
   *[other] Text, images and drawings under the { $count } marks are removed from the document for good, and the marks become black boxes. This can't be undone, and the earlier versions of this file that prev keeps are deleted.
}
# Button that applies redactions.
pages-redact-apply = Apply

## PDF export

# Heading of the export dialog and title of its file dialog.
pages-export-title = Export
pages-export-format = Format
pages-export-reduce = Reduce file size (images at 150 dpi)
pages-export-flatten = Flatten annotations and form fields
pages-export-flatten-detail = Markup and filled-in fields become part of the pages and can no longer be edited. Redaction marks not yet applied are left out.
pages-export-encrypt = Encrypt with a password
pages-export-password = Password
pages-export-verify-password = Verify password
pages-export-resolution = Resolution
pages-export-dpi = { $dpi } dpi
pages-export-quality = Quality
# JPEG quality choices.
pages-export-quality-low = Low
pages-export-quality-medium = Medium
pages-export-quality-high = High
pages-export-quality-best = Best
pages-export-one-file = All pages go into one file.
pages-export-file-per-page = Each page is saved as its own file, numbered after the name you choose.
pages-export-selected-only = { $count ->
    [one] Only the selected page
   *[other] Only the { $count } selected pages
}
# Button that opens the file dialog to choose where to export.
pages-export-choose = Export…
pages-export-no-password = Enter a password.
pages-export-password-mismatch = The passwords don't match.
# Suggested file name for a whole document exported as PDF; the
# extension is added after it.
pages-export-file-name = { $name } (exported)
# Suggested file name when the document's own name is unknown.
pages-export-untitled = document
pages-export-same-file = Export to a new file; this document saves itself.
pages-export-exporting = Exporting “{ $name }”…
pages-export-done = Exported “{ $name }”.
pages-export-done-images = Exported { $count } images.
pages-export-failed = Could not export: { $error }
# Shown after "Could not export:" when exporting was interrupted.
pages-export-stopped = exporting stopped

## Start window

# Under the app name in a window with no file open.
app-start-hint = Open or drop a PDF, image, SVG or Markdown file.
app-start-open = Open…
# Tabs: several documents in one window, as in a web browser.
tab-new = New Tab
tab-close = Close Tab
tab-next = Next Tab
tab-previous = Previous Tab
# Takes the tab out of the window and gives it a window of its own.
tab-to-window = Move Tab to New Window
tab-merge-windows = Merge All Windows
# The tooltip of the button for the menu beside the tabs.
tab-menu = Tab options
# Two documents beside each other in a window.
split-view = Split View
# The two documents of a split window scroll together.
split-link-scrolling = Link Scrolling
# Goes to the document on the other side of a split window.
split-other-side = Go to Other Side
app-recent = Recent files
app-recent-clear = Clear
# A window title in a development build; $title is the usual title.
app-title-dev = { $title } (dev)
# $kind is one of the app-kind- names below.
app-viewer-missing = { $kind }: this viewer is not built yet.
app-cannot-open = prev can't open this kind of file.
app-cannot-read = prev can't read this file: { $error }
app-kind-pdf = PDF document
# $format is an image format's name, such as Png or Jpeg.
app-kind-image = { $format } image
app-kind-svg = SVG drawing
app-kind-markdown = Markdown document
app-kind-text = Text file
app-file-dialog-failed = Could not show the file dialog: { $error }

## Actions

# Names of actions, shown beside their keyboard shortcuts.
action-open = Open
action-settings = Settings

## Toolbar

app-toolbar-keep-shown = Keep the toolbar shown
app-toolbar-auto-hide = Hide the toolbar when the pointer leaves
# The button that shows the toolbar's hidden tools.
app-toolbar-more = More

## File facts

# Labels in a file's inspector.
app-fact-name = Name
app-fact-folder = Folder
app-fact-size = Size
app-fact-modified = Modified
# File sizes; $size is a number such as 1.5 or 73.
app-size-bytes = { $count } bytes
app-size-kb = { $size } KB
app-size-mb = { $size } MB
app-size-gb = { $size } GB
app-size-tb = { $size } TB

## Links and clipboard

app-link-invalid = Invalid link { $uri }: { $error }
app-link-open-failed = Could not open { $uri }: { $error }
# Shown after a message such as "Could not paste"; wl-clipboard is a program's name.
app-paste-needs-wl-clipboard = install wl-clipboard to paste images
app-copy-needs-wl-clipboard = install wl-clipboard to copy images
app-copy-no-pixels = the area has no pixels
# wl-copy is a program's name.
app-copy-no-input = wl-copy has no input
app-copy-failed = wl-copy failed
app-clipboard-open-failed = Could not open the clipboard: { $error }
app-copy-image-failed = Could not copy the image: { $error }

## Printing

print-failed = Could not print: { $error }
print-stopped = Printing stopped
print-unavailable = Printing is not available on this system yet.
print-no-window = Could not print: no window to show the print dialog over
print-dialog-failed = Could not show the print dialog: { $error }
# Shown after "Could not print:".
print-job-not-started = the printer did not start the job
# Shown after "Could not print:".
print-printer-stopped = the printer stopped
# On Linux, when no desktop portal has a print dialog; the package name
# stays as it is.
print-no-dialog = Printing needs the desktop's print dialog, which comes with an XDG desktop portal such as xdg-desktop-portal-gtk.
# On Linux, after a print that didn't go through: what keeps printers from
# being used. CUPS is the name of the printing service, and localhost:631
# the address of its web page; both stay as they are.
print-no-cups = Only printing to a file works: printers need CUPS, which isn't installed.
print-cups-stopped = Only printing to a file works while CUPS, the printing service, isn't running.
print-no-printer = No printer is set up, so only printing to a file works. Add one in your printer settings, or at localhost:631.
# { $printer } is the printer's name on the network.
print-not-set-up = { $printer } was found on the network but isn't set up, so the print dialog may not reach it. Add it in your printer settings, or at localhost:631.

## File dialogs

dialog-open = Open
dialog-filter-all = All supported files
dialog-filter-pdf = PDF documents
dialog-filter-images = Images
dialog-filter-svg = SVG drawings
dialog-filter-markdown = Markdown
dialog-filter-text = Text files
dialog-choose-signatures = Choose the signatures folder
dialog-choose-versions = Choose the version history folder
dialog-choose-bookmarks = Choose the bookmarks file
dialog-choose-picture = Choose an image

## Command line

# The text of prev --help. Keep the option names (-h, --help, -V,
# --version) and "prev [FILE]..." as they are; reflow the rest freely.
usage-help =
    Usage: prev [FILE]...
           prev --mcp

    View and edit PDFs and images. Files open in windows of the running prev,
    which starts if needed.

    Options:
      -h, --help     Show this help
      -V, --version  Show the version
          --mcp      Serve MCP on stdin and stdout, for AI agents to control
                     the running prev

## Settings, continued

settings-language = Language
# The first entry of the language list; $language is the language that
# following the system gives, named in itself, such as English.
settings-language-system = System default: { $language }
# The language typed into text fields, which can differ from the
# interface's.
settings-input-language = Input language
settings-input-language-system = Follow the keyboard layout
settings-input-language-note = Sets the side an empty text field starts on. Text you type keeps its own direction.
# The section for editing text files and Markdown's source.
settings-remember = Remember files and places
settings-remember-note = The start window lists recent files, and a PDF opens where you left it. Turning this off forgets them all.
# The section for scanned PDFs: pages that are pictures of paper.
settings-scans = Scans
settings-recognize = Recognize text in scans
settings-recognize-note = Finds the words in scanned PDFs, so you can search, select, copy and highlight them. It happens on this computer, and your files stay as they are.
# $languages names one or two languages, such as "עברית, English"; $size is
# a file size such as "5.1 MB".
settings-recognize-download = Turning this on downloads { $languages }: { $size }.
# How much of a language is downloaded, such as "1.2 MB of 4.1 MB".
settings-recognize-progress = { $done } of { $size }
settings-recognize-waiting = { $size }, waiting to download
# Shown when every language was removed.
settings-recognize-none = Add a language to recognize text in.
settings-recognize-add = Add a language…
settings-recognize-remove = Remove { $language }
settings-recognize-retry = Try again
# $detail is what the network or the system says, such as "timeout".
settings-recognize-failed = Could not download it: { $detail }
settings-recognize-unsaved = Could not save it: { $detail }
settings-recognize-mismatch = The downloaded file is not the one prev expects, so it was deleted.
settings-text-editor = Text editor
# The first entry of the editor's font list.
settings-editor-font-system = System fixed width font
# Vim is the name of a text editor; "motions" are its keys for moving
# and editing, which this turns on. Keep "Vim" as it is.
settings-vim = Vim motions
settings-vim-note = Edit with vim's modes and commands: Esc for normal mode, i to type, :w to save.
settings-update-held = Updating waits until the markup is exported or its window is closed.

settings-appearance-system = System
settings-appearance-light = Light
settings-appearance-dark = Dark
settings-fonts = Fonts
settings-document-font = Markdown
settings-document-font-note = The text of Markdown documents.
settings-document-font-default = Default
settings-raw-font = Raw text
settings-raw-font-note = Code blocks, inline code, text files and Markdown's source. Only fixed width fonts are listed.
settings-system-accent = Use the system accent color
# $theme is the Omarchy theme's name.
settings-omarchy-note = Colors are built from the accent of “{ $theme }”.
settings-system-accent-note = Colors are built from the system's accent color.
settings-system-accent-none = The system has no accent color, so prev uses the one chosen below.
settings-accent-chosen-note = Colors are built from the color chosen below.
settings-auto-hide = Hide the toolbar when the pointer leaves
settings-auto-hide-note = The toolbar floats over the document and slides away while the pointer is outside the window.
settings-animations = Animations
settings-animations-note = Sliding bars and panels, growing dialogs and springy buttons.
settings-animations-reduced = Off while the system asks for reduced motion.
settings-corner-radius = Corner radius
settings-corner-radius-note = For dialogs and the floating toolbar.
# $radius is a whole number of pixels.
settings-corner-radius-value = { $radius } px
settings-overlay = Overlay transparency
settings-overlay-note = How much of the page shows through the floating toolbar.
settings-overlay-value = { $percent }%
settings-storage-signatures = Signatures folder
settings-storage-versions = Version history folder
settings-storage-bookmarks = Bookmarks file
settings-storage-apply = Apply
settings-storage-choose = Choose…
# $file is where the settings file is.
settings-storage-note = Files already kept at an old place stay there; move them over to keep using them. prev app settings are saved in { $file }.
settings-save-failed = Could not save settings: { $error }
settings-no-location = No settings location: HOME is not set
settings-full-path = Use a full path, such as ~/Documents/prev.
settings-path-is-folder = { $path } is a folder, not a file.
settings-folder-missing = There is no folder { $path }. Create it first, or choose one.
settings-path-is-file = { $path } is a file, not a folder.
settings-cannot-write = prev can't write in { $path }: { $error }.

## Export dialog

# Title of the export dialog, and of the save dialog it opens.
export-title = Export
# Section headings in the export dialog.
export-format = Format
export-quality = Quality
export-size = Size
# Button that goes on to choose where to save the export.
export-choose = Export…
# The export button's menu in every window: the export dialog, and
# the system's print dialog.
export-menu-export = Export…
export-menu-print = Print…
# Format choice; the format name stays as it is.
export-format-webp = WebP (lossless)
# Stands in for a format name in a sentence when the format is unknown.
export-format-unknown = image
# JPEG quality choices.
export-quality-low = Low
export-quality-medium = Medium
export-quality-high = High
export-quality-best = Best
# Size choices: the picture at its own size, or scaled up.
export-size-actual = Actual size
# $scale is how many times larger, such as 2.
export-size-scale = { $scale }×
# Under the size choices: the exported picture's size.
export-size-pixels = { $width } × { $height } pixels
# $error is the system's reason.
export-dialog-failed = Could not show the save dialog: { $error }
# $path is where the file was saved.
export-done = Exported { $path }
export-failed = Could not export: { $error }
# Shown if exporting ends unexpectedly.
export-stopped = exporting stopped

## Image window

# Shown when the user tries to edit (crop, rotate, adjust) an image that has markup.
image-marked-no-edit = Images with markup can't be edited. Export to keep the markup, or delete it and close the markup bar.

# Shown if a background task ends unexpectedly.
image-loading-stopped = loading stopped
image-reverting-stopped = reverting stopped
image-rendering-stopped = rendering stopped
image-saving-stopped = saving stopped
image-markup-stopped = the markup stopped
image-no-version-store = No place to keep versions
image-revert-failed = Could not revert: { $error }
image-read-failed = Could not read { $path }: { $error }
image-keep-original-failed = Could not keep the original version: { $error }
image-save-failed = Could not save { $path }: { $error }
image-markup-start-failed = Could not start the markup: { $error }
image-cannot-edit = Animations and SVG drawings can't be edited.
image-cannot-mark-up = Animations and SVG drawings can't be marked up.
image-mark-up-wait = Wait for the edit to finish, then mark up.
image-crop-needs-selection = Drag a selection first (Select tool), then crop.
image-size-needed = Enter a width and height in pixels.
# $name is a file name.
image-cannot-save-format = Changes to “{ $name }” can't be saved in its format. Use Export ({ $keys }).
# When no shortcut is set for Export.
image-cannot-save-format-unbound = Changes to “{ $name }” can't be saved in its format. Use Export.
image-cannot-export-animation = Animations can't be exported yet.
image-drop-pages = Pages can be dropped on a document.
image-drag-failed = Could not start dragging.
image-picture-save-failed = Could not save the picture in your Downloads folder.
image-open-failed = prev can't open this image
image-opening = Opening…
# Asked when an export's file name has another format's extension.
image-name-mismatch-title = The name doesn't match the format
# $name is the file name, $format a format name such as PNG, $extension
# the name's extension without the dot.
image-name-mismatch = “{ $name }” will be saved as a { $format } file, but its name ends in .{ $extension }. Other apps may not open it.
image-name-mismatch-no-extension = “{ $name }” will be saved as a { $format } file, but its name has no extension. Other apps may not open it.
image-choose-again = Choose Again
image-save-as-is = Save as Is
# Toolbar details, shown one after another: the image's size in pixels,
# the frame of an animation, the image's place among the window's, and
# whether it has unsaved edits.
image-dimensions = { $width } × { $height }
image-frame-position = frame { $current } of { $total }
image-position = { $current } of { $total }
image-edited = edited
# Toolbar tooltips.
image-sidebar = Sidebar
image-zoom-out = Zoom out
image-zoom-in = Zoom in
image-zoom = { $percent }%
image-fit = Fit to window
image-actual-size = Actual size
image-undo = Undo
image-redo = Redo
image-rotate-left = Rotate left
image-rotate-right = Rotate right
image-flip-horizontal = Flip horizontal
image-flip-vertical = Flip vertical
image-select = Rectangular selection
image-crop = Crop to selection
image-adjust-size-tool = Adjust size
image-adjust-color-tool = Adjust color
# Tooltip and panel title.
image-inspector = Inspector
image-markup = Markup
# Tooltip of the button whose menu exports or prints the image.
image-export = Export
image-settings = Settings
# Panel titles.
image-adjust-color = Adjust Color
image-adjust-size = Adjust Size
# Adjust Color sliders.
image-exposure = Exposure
image-contrast = Contrast
image-saturation = Saturation
image-temperature = Temperature
image-tint = Tint
image-sepia = Sepia
image-sharpness = Sharpness
image-levels = Levels
image-black-point = Black point
image-midtones = Midtones
image-white-point = White point
image-reset-all = Reset All
# Adjust Size panel.
image-current-size = Current size: { $width } × { $height } pixels
image-width = Width
image-height = Height
image-scale-proportionally = Scale proportionally
# Button that applies the new size.
image-resize = Resize
# Inspector panel.
image-inspector-loading = Loading…
image-file = File
image-format = Format
image-dimensions-label = Dimensions
image-pixels = { $width } × { $height } pixels
image-no-camera = No camera information.
image-location = Location
image-remove-location = Remove Location Info
image-no-location = No location information.
image-keywords-description = Keywords and Description
image-keywords-hint = Keywords, separated by commas
image-description = Description
image-keywords-unsupported = Keywords can be saved in JPEG, PNG and WebP files.
# Heading over the earlier versions of the file.
image-revert-to = Revert To
image-no-versions = No earlier versions.
image-revert = Revert
# A version's file size; $size is a number such as 512 or 1.5.
image-size-kb = { $size } KB
image-size-mb = { $size } MB
# Asked when closing a window whose markup was not exported. $count is
# how many images have such markup.
image-close-title = Close without exporting the markup?
image-close-body = { $count ->
    [one] Markup on an image lasts only while its window is open. Export the image to keep it: the markup is drawn into the copy you save.
   *[other] Markup on images lasts only while their window is open. Export each image to keep it: the markup is drawn into the copy you save.
}
image-close-anyway = Close Anyway

## Markdown

# Shown if reading the file ends unexpectedly.
markdown-reading-stopped = reading stopped
markdown-read-failed = prev can't read this file
markdown-draw-failed = Could not draw the document
# Under the export's size choices.
markdown-export-size = The whole document, { $width } × { $height } pixels
# Search results.
markdown-not-found = Not found
markdown-match = { $current } of { $total }
# Placeholder of the search field.
markdown-search = Search
# Toolbar tooltips.
markdown-smaller-text = Smaller text
markdown-larger-text = Larger text
markdown-zoom = { $percent }%
markdown-actual-size = Actual size
markdown-limit-width = Limit text width
# Shows the Markdown's text beside the document, to edit it.
markdown-edit-source = Edit source
# The bar over text selected in the document: inline code, and text with its styles taken off.
markdown-format-code = Code
markdown-format-plain = Plain text
# The selection's link, its address and taking it off; then what the selected paragraphs become.
markdown-format-link = Link
markdown-format-link-address = Link address
markdown-format-unlink = Remove link
markdown-format-body = Body text
markdown-format-heading = Heading { $level }
markdown-format-bullets = Bulleted list
markdown-format-numbers = Numbered list
markdown-format-tasks = Task list
markdown-format-quote = Quote
markdown-format-code-block = Code block
markdown-format-rule = Horizontal line
markdown-link-go = Go
markdown-table-insert = Insert table
markdown-table-row = Row
markdown-table-row-above = Insert row above
markdown-table-row-below = Insert row below
markdown-table-row-delete = Delete row
markdown-table-column = Column
markdown-table-column-left = Insert column left
markdown-table-column-right = Insert column right
markdown-table-column-delete = Delete column
markdown-table-align-left = Align left
markdown-table-align-center = Align center
markdown-table-align-right = Align right
markdown-table-delete = Delete table
markdown-image-insert = Insert image
markdown-image-description = Description
markdown-image-edit = Edit image
markdown-image-replace = Choose another image
markdown-image-delete = Delete image
# Tooltip and panel title.
markdown-inspector = Inspector
# Tooltip of the button whose menu exports or prints the document.
markdown-export = Export
markdown-settings = Settings
# Inspector headings and labels.
markdown-file = File
markdown-document = Document
markdown-words = Words
markdown-lines = Lines
markdown-pictures = Pictures
markdown-pictures-allow = Show pictures…

## Text editor
# Text files open in the editor, and Markdown's source can be edited.
# Edits are saved a moment after the typing stops.

# The inspector heading over a text file's counts.
editor-text = Text
# Where the cursor is, under the editor: line and column numbers.
editor-position = Ln { $line }, Col { $column }
# Vim's modes, shown under the editor as vim shows them.
editor-vim-normal = NORMAL
editor-vim-insert = INSERT
editor-vim-visual = VISUAL
editor-vim-visual-line = VISUAL LINE
# $command is what was typed after a colon.
editor-vim-unknown = Not an editor command: { $command }
editor-vim-not-found = Not found: { $text }
editor-too-large = This file is too large to open as text.
editor-changed-elsewhere = Another app changed this file. Your edits replace its text when saved; the text it had is kept in Revert To.
editor-save-failed = Could not save the file: { $error }
editor-keep-failed = Could not keep the file's earlier version: { $error }
# Shown if saving ends unexpectedly.
editor-saving-stopped = Saving stopped
editor-revert-to = Revert To
editor-no-versions-kept = No earlier versions yet. The file as it was is kept when the first edit is saved.
editor-revert = Revert
editor-no-versions = No place to keep versions
editor-revert-failed = Could not revert: { $error }
# Shown if reverting ends unexpectedly.
editor-reverting-stopped = Reverting stopped

## Image details
# The camera's data in the image inspector: group headings, field names
# and the values prev words itself.

image-meta-camera = Camera
image-meta-exposure = Exposure
image-meta-image = Image
image-meta-make = Make
image-meta-model = Model
image-meta-lens = Lens
image-meta-exposure-time = Exposure time
# The lens aperture, written like f/2.8.
image-meta-f-number = F-number
image-meta-iso = ISO
image-meta-focal-length = Focal length
image-meta-exposure-bias = Exposure bias
image-meta-flash = Flash
image-meta-date-taken = Date taken
image-meta-orientation = Orientation
image-meta-color-space = Color space
image-meta-software = Software
image-meta-artist = Artist
image-meta-copyright = Copyright
# $value is a number or fraction of seconds, such as 1/200.
image-meta-seconds = { $value } s
image-meta-millimeters = { $value } mm
image-meta-ev = { $value } EV
# How the camera was held; $value is the EXIF orientation, 1 to 8.
image-meta-orientation-value = { $value ->
    [1] Normal
    [2] Mirrored horizontally
    [3] Rotated 180°
    [4] Mirrored vertically
    [5] Mirrored horizontally, rotated 90° counterclockwise
    [6] Rotated 90° clockwise
    [7] Mirrored horizontally, rotated 90° clockwise
    [8] Rotated 90° counterclockwise
   *[other] Unknown ({ $value })
}
# $fired is yes or no; $mode is on (forced), off, auto or unknown;
# $redeye is yes when red-eye reduction was used.
image-meta-flash-value = { $fired ->
    [yes] Fired
   *[no] Did not fire
}{ $mode ->
    [on] , forced on
    [off] , off
    [auto] , auto
   *[unknown] {""}
}{ $redeye ->
    [yes] , red-eye reduction
   *[no] {""}
}
# $space names the color space; $code is its EXIF number, for other ones.
image-meta-color-space-value = { $space ->
    [srgb] sRGB
    [adobe] Adobe RGB
    [uncalibrated] Uncalibrated
   *[other] Other ({ $code })
}

## Errors
# Reasons from prev's PDF, image and settings code. They are shown inside
# other messages, after a colon, such as "Could not save: { $error }", so
# they start in lower case. $detail is the underlying error, as PDFium or
# the system gives it, often in English.

error-pdf-open = cannot open document: { $detail }
error-pdf-page-out-of-range = page { $page } does not exist
error-pdf-password-protected = the document is password protected; open it and copy its pages instead
error-pdf-no-pages = no pages to extract
error-pdf-crop-outside = the crop area is outside the page
error-pdf-closed = document closed
error-pdf-saved-unreadable = the saved document no longer opens
error-image-read = cannot read the file: { $detail }
error-image-invalid = the image is damaged or invalid: { $detail }
# $library is a program name, such as libheif.
error-image-missing-library = opening this format needs { $library }, which is not installed
# $format is an image format name, such as HEIC.
error-image-unsupported = { $format } images are not supported yet
error-image-encode = cannot encode the image: { $detail }
error-exif-malformed = the EXIF data is malformed
error-settings-read = cannot read settings: { $detail }
error-settings-invalid = invalid settings: { $detail }
error-remove-location = could not remove the location: { $error }
error-location-unsupported = location info can be removed from JPEG, PNG, WebP and TIFF files
error-xmp-unsupported = keywords and descriptions can only be saved in JPEG, PNG and WebP files

## Formats
# Image format names are the same in every language; this one has a word.

format-camera-raw = Camera RAW

## The macOS menu bar, named as in macOS's own apps.
menu-about = About prev
menu-privacy = Privacy Policy
menu-settings = Settings…
menu-services = Services
menu-hide = Hide prev
menu-hide-others = Hide Others
menu-show-all = Show All
menu-quit = Quit prev
menu-file = File
menu-open = Open…
menu-open-recent = Open Recent
menu-clear-recent = Clear Menu
menu-close = Close Window
menu-export = Export…
menu-print = Print…
menu-edit = Edit
menu-undo = Undo
menu-redo = Redo
menu-cut = Cut
menu-copy = Copy
menu-paste = Paste
menu-select-all = Select All
menu-find = Find
menu-find-next = Find Next
menu-find-previous = Find Previous
menu-view = View
menu-hide-sidebar = Hide Sidebar
menu-thumbnails = Thumbnails
menu-contents = Table of Contents
menu-notes = Highlights and Notes
menu-bookmarks = Bookmarks
menu-search-results = Search Results
menu-zoom-in = Zoom In
menu-zoom-out = Zoom Out
menu-actual-size = Actual Size
menu-zoom-to-fit = Zoom to Fit
menu-inspector = Show Inspector
menu-slideshow = Slideshow
menu-full-screen = Enter Full Screen
menu-exit-full-screen = Exit Full Screen
menu-go = Go
menu-next-page = Next Page
menu-previous-page = Previous Page
menu-go-to-page = Go to Page…
menu-back = Back
menu-forward = Forward
menu-bookmark = Add Bookmark
menu-tools = Tools
menu-markup = Show Markup Toolbar
menu-rotate-left = Rotate Left
menu-rotate-right = Rotate Right
menu-crop = Crop
menu-adjust-color = Adjust Color…
menu-window = Window
menu-minimize = Minimize
menu-zoom = Zoom
menu-bring-all-to-front = Bring All to Front

## Outside control

settings-outside-control = Outside control
# Settings tabs; Appearance and Storage use settings-appearance and
# settings-storage.
settings-tab-general = General
settings-tab-agents = Agents
settings-tab-assistant = Assistant
settings-assistant-note = The models the assistant panel can talk to. Keys are kept in the system's keychain.
settings-assistant-none = No models yet. Add one below: a local model, such as Ollama's, stays on this computer; a cloud model needs an API key from its provider.
settings-assistant-in-use = In use
settings-assistant-use = Use
settings-assistant-remove = Remove
settings-assistant-add = Add a model
# The menu entry for a server that speaks OpenAI's API.
settings-assistant-compatible = OpenAI-compatible server
# $example is a model name, such as claude-sonnet-5-5.
settings-assistant-model = Model, such as { $example }
settings-assistant-key = API key
# $example is an address, such as http://localhost:11434.
settings-assistant-address = Address, such as { $example }
# The menu of how much a local model reads at once.
settings-assistant-context = Context
# $thousands is the size in thousands of tokens, such as 32.
settings-assistant-context-size = { $thousands }K tokens
settings-assistant-context-note = More lets the assistant read more of a file in one chat, but the model takes more memory and may answer more slowly.
settings-assistant-add-button = Add
settings-assistant-use-key = Continue
# $provider is a cloud provider, such as Anthropic.
settings-assistant-key-where = Make a key on { $provider }'s site and paste it here.
settings-assistant-get-key = Get an API key
settings-assistant-key-kept = Your { $provider } key is kept in the system's keychain.
settings-assistant-change-key = Change key
settings-assistant-agree = Allow sending to { $provider }
settings-assistant-agree-note = Your messages and what the assistant reads of your documents go to { $provider }, which handles them under its own terms.
settings-assistant-key-refused = { $provider } turned down this key. Check that it was copied whole, from the right account.
# $provider is a local server, such as Ollama; $address is where it answered.
settings-assistant-found-at = { $provider } is running at { $address }.
settings-assistant-no-server = prev found no { $provider } running on this computer. Start it, or give its address below.
settings-assistant-get-server = Get { $provider }
settings-assistant-look-again = Look again
# Shows the address field, to use a server on another computer.
settings-assistant-other-address = Use another address
settings-assistant-looking = Looking for models…
settings-assistant-found-none = { $provider } has no models yet. Download one with it, then look again.
settings-assistant-recommended = Recommended
settings-assistant-uses-tools = Uses tools
settings-assistant-sees = Sees pictures
settings-assistant-no-tools = Can't use tools, which the assistant needs
settings-assistant-added-tag = Added
settings-assistant-trying = Trying…
# Opens the provider's page that fixes the problem shown, such as billing.
settings-assistant-fix-it = Open the page
# $model is the model's name.
settings-assistant-added = { $model } answered and is added.
settings-assistant-key-needed = This model needs an API key.
# $error is what the keychain said.
settings-assistant-key-failed = The key could not be kept in the keychain: { $error }
settings-allow-outside-control = Allow outside control
settings-allow-outside-control-note = AI agents such as Claude Code can read and change your files in prev, through prev --mcp. prev asks before each new agent.
# $agents is a list of agent names, such as claude-code.
settings-allowed-agents = Allowed: { $agents }
settings-forget-agents = Forget
# $agent is the agent's name, such as Claude Code.
agent-prompt-title = Allow { $agent } to control prev?
agent-prompt-body = { $agent } asks to use prev's outside control, to read your open files and change them. You can turn outside control off in Settings.
agent-prompt-allow = Allow
agent-prompt-deny = Don't allow
settings-ask-before-note = Ask before an agent:
settings-ask-reading = Reads a file
settings-ask-viewing = Changes the view or a window
settings-ask-marking-up = Marks up a file
settings-ask-editing = Edits a file
settings-ask-signing = Signs a file
settings-ask-redacting = Applies redactions
settings-ask-exporting = Exports a file
settings-ask-printing = Prints a file
# The prompt before an agent's tool runs; $agent is the agent's name,
# such as Claude Code.
agent-ask-read = Let { $agent } read this file?
agent-ask-view = Let { $agent } change the view?
agent-ask-markup = Let { $agent } mark up this file?
agent-ask-edit = Let { $agent } edit this file?
agent-ask-sign = Let { $agent } sign this file?
agent-ask-redact = Let { $agent } apply redactions?
agent-ask-export = Let { $agent } export this file?
agent-ask-print = Let { $agent } print this file?
# $tool is the name of what the agent asks to do, such as Highlight text.
agent-ask-body = { $agent } asks to use “{ $tool }”. Settings chooses what prev asks about.
agent-ask-final = Undo cannot take this back.

## The assistant panel

assistant-title = Assistant
assistant-new-chat = New chat
assistant-ask = Ask about this file
assistant-send = Send
assistant-stop = Stop
assistant-thinking = Thinking…
# Folded away above a reply: what the model thought before it.
assistant-thoughts = Thoughts
assistant-running = Running…
assistant-stopped = Stopped.
assistant-compacting = Summarizing the earlier chat
# $model is the model's name, as in assistant-problem-context.
assistant-compacted = The chat was getting too long for { $model } to read at once, so its earlier part was summarized. The assistant may read some pages again.
assistant-shortened = The chat was too long for { $model } to read at once, so earlier tool results were left out. The assistant may read some pages again.
assistant-no-model = Add a model in Settings first.
assistant-add-model = The assistant needs a model: a cloud model with its API key, or a local model.
assistant-open-settings = Add a model
# $model is the model's name, such as claude-sonnet-5.
assistant-switched = Now talking to { $model }.
assistant-add-another = Add a model…
# A heading in the model menu for models on this computer; $provider is
# the server, such as Ollama.
assistant-group-local = { $provider } on this computer
# A heading for models on another computer; $host is its address, such
# as 192.168.4.61.
assistant-group-remote = { $provider } at { $host }
# Why the assistant's model did not answer. $model is the model's name,
# such as qwen3.8; $provider is who serves it, such as Anthropic or Ollama.
assistant-problem-context = The conversation no longer fits in what { $model } can read at once. Start a new chat, or choose a model that can read more.
assistant-problem-key = { $provider } turned down the API key. Check it in Settings.
assistant-problem-rate = { $provider } asks to slow down. Try again in a moment.
# $message is the provider's own words, untranslated, such as which limit
# was reached and when to try again.
assistant-problem-rate-said = { $provider } asks to slow down: { $message }
assistant-problem-credit = { $provider } says the account has no credit. A new account needs some bought on { $provider }'s site before its key works; then try again.
assistant-problem-model = { $provider } has no model named { $model }. Check its name in Settings.
assistant-problem-unavailable = { $provider } is busy or having trouble. Try again in a moment.
assistant-problem-unreachable = prev could not reach { $provider }. Check your connection, or that the server is running.
assistant-problem-refused = { $model } declined to answer.
# $message is what the provider said, untranslated.
assistant-problem-other = { $model } did not answer: { $message }
