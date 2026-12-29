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
language-name = Polski

## Common

common-cancel = Anuluj
common-close = Zamknij
common-save = Zapisz

## Settings

settings-title = Ustawienia
settings-appearance = Wygląd
settings-colors = Kolory
settings-windows = Okna
settings-open-in-tabs = Otwieraj pliki w kartach
settings-open-in-tabs-note = W używanym oknie zamiast w osobnych oknach. { $shortcut } otwiera nową kartę w obu przypadkach.
settings-default-app = Domyślna aplikacja
settings-default-app-label = Otwieraj pliki w prev
settings-default-app-note = Ustaw prev jako aplikację otwierającą pliki PDF, obrazy, rysunki SVG i pliki Markdown.
settings-default-app-note-windows = Windows pozwala wybierać domyślne aplikacje tylko we własnych Ustawieniach. Ten przycisk otwiera tam stronę prev.
settings-default-app-note-macos = macOS prosi o potwierdzenie każdego typu: PDF, PNG, JPEG, HEIC, GIF, TIFF, WebP i AVIF.
settings-default-app-status = Typy plików otwierane w prev: { $set } z { $total }.
settings-default-app-button = Ustaw jako domyślną
settings-default-app-button-windows = Otwórz Ustawienia
settings-default-app-no-entry = Wpis pulpitu prev nie jest zainstalowany, więc system nie może nim otwierać plików. Zainstaluj prev z pakietu lub za pomocą scripts/install.sh.
settings-default-app-no-bundle = Otwórz prev z prev.app, aby ustawić ją jako domyślną.
settings-default-app-failed = Nie można ustawić prev jako domyślnej: { $error }
settings-storage = Przechowywanie
settings-version = prev { $version } ({ $build })
settings-version-development = prev { $version } (wersja deweloperska, { $build })

## Markup toolbar

markup-tool-select = Zaznaczanie
markup-tool-area = Zaznaczenie prostokątne
markup-tool-sketch = Szkic
markup-tool-draw = Rysowanie
markup-tool-eraser = Gumka
markup-eraser-circle = Gumka okrągła
markup-eraser-small = Mała
markup-eraser-medium = Średnia
markup-eraser-large = Duża
markup-eraser-extra-large = Bardzo duża
markup-eraser-stroke = Gumka do pociągnięć
markup-tool-shapes = Kształty
markup-tool-text-box = Pole tekstowe
# The button that opens the menu of highlight, underline and strikethrough.
markup-tool-highlight = Wyróżnianie
markup-tool-note = Notatka
# Opens the menu of saved signatures (a verb).
markup-tool-sign = Podpisz
# A verb: the tool that marks areas to black out.
markup-tool-redact = Zaczernij
# A short button next to the Redact tool; its tooltip is markup-apply-redactions.
markup-apply = Zastosuj
markup-apply-redactions = Zastosuj zaczernienia
markup-line-style = Styl linii
markup-line-color = Kolor linii
markup-fill-color = Kolor wypełnienia
markup-text-style = Styl tekstu
markup-text-bold = Pogrubienie
markup-text-italic = Kursywa
markup-text-box-color = Kolor pola
markup-delete = Usuń
markup-undo = Cofnij
markup-redo = Powtórz

## Markup menus

markup-shape-rectangle = Prostokąt
markup-shape-rounded-rectangle = Zaokrąglony prostokąt
markup-shape-oval = Owal
markup-shape-line = Linia
markup-shape-arrow = Strzałka
markup-shape-star = Gwiazda
markup-shape-polygon = Wielokąt
markup-shape-speech-bubble = Dymek
# A shape that magnifies the part of the page under it.
markup-shape-loupe = Lupa
# A shape that darkens the page around it.
markup-shape-mask = Maska
# Ways to mark text; also shown in the notes sidebar for marks without text.
markup-style-highlight = Wyróżnienie
markup-style-underline = Podkreślenie
markup-style-strikethrough = Przekreślenie
markup-style-squiggly = Falista linia
# Menu section headings.
markup-menu-color = Kolor
markup-menu-font = Czcionka
markup-menu-size = Rozmiar
markup-menu-alignment = Wyrównanie
# A line thickness; $width is a number of points (1/72 inch).
markup-line-width = { $width } pkt
markup-dashed = Przerywana

## Notes

# The heading of a note being edited, when it has no author, and the
# notes sidebar's name for an empty note.
markup-kind-note = Notatka
markup-kind-text-box = Pole tekstowe
markup-kind-stamp = Pieczątka
markup-kind-redaction = Zaczernienie
markup-kind-shape = Kształt
# Tooltips on a note being edited.
markup-note-delete = Usuń notatkę
markup-note-done = Gotowe
markup-note-placeholder = Wpisz notatkę
markup-notes-empty = Brak wyróżnień i notatek
markup-notes-empty-hint = Tutaj pojawią się wyróżnienia, notatki i pola tekstowe.
# Above each entry in the notes sidebar; $page is the page's label, such as 3 or iv.
markup-notes-page = Strona { $page }

## Markup errors

# $error is one of the lowercase reasons below, or a technical message.
markup-change-failed = Nie można zmienić dokumentu: { $error }
markup-copy-area-failed = Nie można skopiować obszaru: { $error }
# Reasons placed in the messages above and in drag-area-failed.
markup-document-closed = dokument został zamknięty
markup-render-area-failed = nie można wyrenderować obszaru
markup-copy-stopped = kopiowanie przerwane

## Signatures

signature-menu-empty = Nie ma jeszcze podpisów.
signature-delete = Usuń podpis
signature-create = Utwórz podpis…
signature-dialog-title = Utwórz podpis
# Tabs of the Create Signature dialog: ways to make a signature.
signature-tab-draw = Narysuj
signature-tab-type = Wpisz
signature-tab-image = Obraz
signature-draw-hint = Podpisz się na linii myszą, piórem lub gładzikiem.
# The placeholder of the field where a signature is typed, and its preview.
signature-your-name = Imię i nazwisko
signature-image-hint = Wybierz zdjęcie lub skan swojego podpisu na białym papierze.
signature-choose-image = Wybierz obraz…
# Placeholder of the field naming the signature in the library.
signature-description = Opis, np. „Imię i nazwisko” lub „Inicjały”
# Clears the drawing, typed name or image.
signature-clear = Wyczyść
# The color the signature is drawn or typed in.
signature-ink = Atrament
# The pen's width, for drawing.
signature-thickness = Grubość
signature-sign-first = Najpierw się podpisz, potem zapisz.
# The name a signature gets when the user gives none; $number counts up from 1.
signature-default-name = Podpis { $number }
# $error is one of the lowercase reasons below, or a technical message.
signature-change-failed = Nie można zmienić podpisów: { $error }
# Reasons shown in the dialog or placed in signature-change-failed. HOME is
# the name of a setting and stays as it is.
signature-no-data-folder = brak folderu danych: nie ustawiono zmiennej HOME
signature-removing-stopped = usuwanie przerwane
signature-saving-stopped = zapisywanie przerwane
signature-reading-stopped = odczyt przerwany
signature-not-an-image = prev nie może odczytać tego pliku jako obrazu
signature-no-frames = obraz nie ma klatek
signature-not-found = nie znaleziono podpisu na obrazie

## Dragging

drag-pages-need-document = Strony można upuścić na dokument.
drag-image-unsupported = prev nie może otworzyć tego obrazu.
# $error is a lowercase reason or a technical message.
drag-area-failed = Nie można przeciągnąć obszaru: { $error }
drag-pages-failed = Nie można przeciągnąć stron: { $error }
drag-start-failed = Nie można rozpocząć przeciągania.
# File names for pages dragged out to a file manager; ".pdf" is added
# after them. $name is the document's file name without its extension;
# $page, $first and $last are page labels, such as 3 or iv.
drag-file-pages = Strony
drag-file-one-page = { $name } (str. { $page })
drag-file-page-range = { $name } (str. { $first }–{ $last })
# File name, before ".png", for an image annotation dragged to an image
# window's sidebar and saved in Downloads.
drag-file-image = Obraz
# Asked when PDF files are dropped on a document's page. $name is a
# file name; $count is 2 or more.
drop-pdf-title = Dodać do tego dokumentu?
drop-pdf-body = Dodać plik „{ $name }” na końcu tego dokumentu czy otworzyć go w osobnym oknie?
drop-pdfs-body = { $count ->
    [one] Dodać { $count } plik PDF na końcu tego dokumentu czy otworzyć go w osobnym oknie?
    [few] Dodać te { $count } pliki PDF na końcu tego dokumentu czy otworzyć je w osobnych oknach?
    [many] Dodać tych { $count } plików PDF na końcu tego dokumentu czy otworzyć je w osobnych oknach?
   *[other] Dodać { $count } pliku PDF na końcu tego dokumentu czy otworzyć je w osobnych oknach?
}
drop-pdf-add = Dodaj na końcu
drop-pdf-open = Otwórz osobno

## PDF window

pdf-opening = Otwieranie…
pdf-open-failed = prev nie może otworzyć tego dokumentu
pdf-no-pages = Dokument nie ma stron.
# Shown after "Could not save:" and similar when the window closed first.
pdf-document-closed = dokument został zamknięty
pdf-keep-original-failed = nie można zachować oryginalnej wersji: { $error }
pdf-save-failed = Nie można zapisać: { $error }
pdf-nothing-to-paste = Nie ma nic do wklejenia.
# Shown after an error prefix when pasting was interrupted.
pdf-pasting-stopped = wklejanie przerwane
pdf-file-dialog-failed = Nie można wyświetlić okna wyboru pliku: { $error }
pdf-bookmarks-no-home = Nie można zapisać zakładek: nie ustawiono zmiennej HOME
pdf-bookmarks-save-failed = Nie można zapisać zakładek: { $error }
# Title of a bookmark on a page outside any table of contents entry;
# $page is the page's label, usually its number.
pdf-bookmark-page = Strona { $page }

# Password prompt. $name is the file name.
pdf-password-protected = Plik „{ $name }” jest chroniony hasłem
pdf-password = Hasło
pdf-password-wrong = Nieprawidłowe hasło. Spróbuj ponownie.
# Button that opens a locked document.
pdf-unlock = Odblokuj

# Toolbar tooltips and labels.
pdf-sidebar = Pasek boczny
# After the page number box: "3 of 12". $count is the number of pages.
pdf-page-of = z { $count }
pdf-zoom-out = Pomniejsz
pdf-zoom-in = Powiększ
# The zoom level, such as 150%.
pdf-zoom-percent = { $percent }%
pdf-fit-page = Dopasuj stronę
pdf-fit-width = Dopasuj szerokość
pdf-actual-size = Rzeczywisty rozmiar
pdf-view-continuous = Przewijanie ciągłe
pdf-view-single-page = Jedna strona
pdf-view-two-pages = Dwie strony
pdf-undo = Cofnij
pdf-redo = Powtórz
pdf-rotate-left = Obróć w lewo
pdf-rotate-right = Obróć w prawo
pdf-inspector = Inspektor
pdf-markup = Oznaczenia
pdf-page-colors = Kolory strony
pdf-page-colors-original = Oryginalne
pdf-page-colors-paper = Papier
pdf-page-colors-dark = Ciemne
# Tooltip of the button that opens the export dialog.
pdf-export = Eksportuj
pdf-settings = Ustawienia

# Search field.
pdf-search = Szukaj
pdf-search-not-found = Nie znaleziono
pdf-searching = Wyszukiwanie…
# The match shown, of all matches found.
pdf-search-match = { $current } z { $total }
# The same while the search goes on, so more matches may come.
pdf-search-match-more = { $current } z { $total }+

# Inspector: section headings.
pdf-inspector-file = Plik
pdf-inspector-document = Dokument
pdf-inspector-pages = Strony
# Inspector: fact labels and values.
pdf-inspector-title = Tytuł
pdf-inspector-author = Autor
pdf-inspector-subject = Temat
pdf-inspector-keywords = Słowa kluczowe
pdf-inspector-created = Utworzono
pdf-inspector-modified = Zmodyfikowano
pdf-inspector-application = Aplikacja
pdf-inspector-producer = Producent PDF
pdf-inspector-version = Wersja
pdf-inspector-security = Zabezpieczenia
pdf-inspector-not-encrypted = Niezaszyfrowany
# $method is the encryption method, such as AES-256.
pdf-inspector-encrypted = Zaszyfrowany ({ $method })
pdf-inspector-page-count = { $count ->
    [one] { $count } strona
    [few] { $count } strony
    [many] { $count } stron
   *[other] { $count } strony
}
pdf-inspector-page-size = Rozmiar strony
# The current page's size in millimetres and inches.
pdf-inspector-page-size-value = { $width_mm } × { $height_mm } mm ({ $width_in } × { $height_in } cala)
pdf-loading = Wczytywanie…

# Sidebar tabs and lists.
pdf-tab-pages = Strony
pdf-tab-contents = Spis treści
pdf-tab-notes = Wyróżnienia i notatki
pdf-tab-bookmarks = Zakładki
pdf-tab-search = Wyniki wyszukiwania
pdf-search-results-hint = Przeszukaj dokument, aby zobaczyć tutaj wszystkie wyniki.
pdf-no-outline = Brak spisu treści
pdf-no-outline-detail = Ten dokument nie ma spisu treści.
pdf-no-bookmarks = Brak zakładek
# $keys is the shortcut as the platform writes it, such as Ctrl+D.
pdf-no-bookmarks-detail = Naciśnij { $keys }, aby dodać zakładkę do strony.
pdf-no-bookmarks-detail-unbound = Tutaj pojawiają się strony z zakładkami.
pdf-remove-bookmark = Usuń zakładkę

## Page editing

# Tooltip of the Pages menu button.
pages-menu = Strony
pages-insert-blank = Wstaw pustą stronę
pages-insert-file = Wstaw z pliku…
pages-copy = { $count ->
    [one] Kopiuj stronę
    [few] Kopiuj strony
    [many] Kopiuj strony
   *[other] Kopiuj strony
}
# $count is the number of pages copied earlier.
pages-paste = { $count ->
    [one] Wklej stronę
    [few] Wklej { $count } strony
    [many] Wklej { $count } stron
   *[other] Wklej { $count } strony
}
pages-crop = Przytnij do zaznaczenia
pages-select-all = Zaznacz wszystkie strony
pages-delete = { $count ->
    [one] Usuń stronę
    [few] Usuń strony
    [many] Usuń strony
   *[other] Usuń strony
}
pages-apply-redactions = Zastosuj zaczernienia…
pages-no-copied = Nie ma skopiowanych stron do wklejenia.
pages-copied = { $count ->
    [one] Skopiowano { $count } stronę.
    [few] Skopiowano { $count } strony.
    [many] Skopiowano { $count } stron.
   *[other] Skopiowano { $count } strony.
}
pages-copy-failed = Nie można skopiować stron: { $error }
# Shown after an error prefix when reading files was interrupted.
pages-reading-stopped = odczyt przerwany
# Shown after a file name when an image dropped among the pages could
# not be read.
pages-image-unreadable = prev nie może odczytać tego pliku jako obrazu
pages-read-failed = Nie można odczytać pliku: { $error }
pages-at-least-one = Dokument musi mieć co najmniej jedną stronę.
pages-crop-needs-area = Najpierw wybierz obszar narzędziem zaznaczenia prostokątnego.
pages-change-failed = Nie można zmienić stron: { $error }
pages-no-redactions = Nie było zaczernień do zastosowania.
pages-redactions-applied = { $count ->
    [one] Zastosowano { $count } zaczernienie.
    [few] Zastosowano { $count } zaczernienia.
    [many] Zastosowano { $count } zaczernień.
   *[other] Zastosowano { $count } zaczernienia.
}
pages-forget-versions-failed = Nie można usunąć wcześniejszych wersji: { $error }
pages-redact-title = Zastosować zaczernienia?
pages-redact-body = { $count ->
    [one] Tekst, obrazy i rysunki pod oznaczeniem zostaną trwale usunięte z dokumentu, a oznaczenie stanie się czarnym prostokątem. Tej operacji nie można cofnąć. Zostaną też usunięte wcześniejsze wersje tego pliku przechowywane przez prev.
    [few] Tekst, obrazy i rysunki pod { $count } oznaczeniami zostaną trwale usunięte z dokumentu, a oznaczenia staną się czarnymi prostokątami. Tej operacji nie można cofnąć. Zostaną też usunięte wcześniejsze wersje tego pliku przechowywane przez prev.
    [many] Tekst, obrazy i rysunki pod { $count } oznaczeniami zostaną trwale usunięte z dokumentu, a oznaczenia staną się czarnymi prostokątami. Tej operacji nie można cofnąć. Zostaną też usunięte wcześniejsze wersje tego pliku przechowywane przez prev.
   *[other] Tekst, obrazy i rysunki pod { $count } oznaczeniami zostaną trwale usunięte z dokumentu, a oznaczenia staną się czarnymi prostokątami. Tej operacji nie można cofnąć. Zostaną też usunięte wcześniejsze wersje tego pliku przechowywane przez prev.
}
# Button that applies redactions.
pages-redact-apply = Zastosuj

## PDF export

# Heading of the export dialog and title of its file dialog.
pages-export-title = Eksportuj
pages-export-format = Format
pages-export-reduce = Zmniejsz rozmiar pliku (obrazy w 150 dpi)
pages-export-flatten = Spłaszcz adnotacje i pola formularzy
pages-export-flatten-detail = Oznaczenia i wypełnione pola staną się częścią stron i nie będzie można ich już edytować. Niezastosowane jeszcze zaczernienia zostaną pominięte.
pages-export-encrypt = Zaszyfruj hasłem
pages-export-password = Hasło
pages-export-verify-password = Potwierdź hasło
pages-export-resolution = Rozdzielczość
pages-export-dpi = { $dpi } dpi
pages-export-quality = Jakość
# JPEG quality choices.
pages-export-quality-low = Niska
pages-export-quality-medium = Średnia
pages-export-quality-high = Wysoka
pages-export-quality-best = Najlepsza
pages-export-one-file = Wszystkie strony trafią do jednego pliku.
pages-export-file-per-page = Każda strona zostanie zapisana jako osobny plik, numerowany po wybranej nazwie.
pages-export-selected-only = { $count ->
    [one] Tylko zaznaczona strona
    [few] Tylko { $count } zaznaczone strony
    [many] Tylko { $count } zaznaczonych stron
   *[other] Tylko { $count } zaznaczonej strony
}
# Button that opens the file dialog to choose where to export.
pages-export-choose = Eksportuj…
pages-export-no-password = Wprowadź hasło.
pages-export-password-mismatch = Hasła nie są zgodne.
# Suggested file name for a whole document exported as PDF; the
# extension is added after it.
pages-export-file-name = { $name } (eksport)
# Suggested file name when the document's own name is unknown.
pages-export-untitled = dokument
pages-export-same-file = Eksportuj do nowego pliku; ten dokument zapisuje się sam.
pages-export-exporting = Eksportowanie „{ $name }”…
pages-export-done = Wyeksportowano „{ $name }”.
pages-export-done-images = Wyeksportowane obrazy: { $count }.
pages-export-failed = Nie można wyeksportować: { $error }
# Shown after "Could not export:" when exporting was interrupted.
pages-export-stopped = eksportowanie przerwane

## Start window

# Under the app name in a window with no file open.
app-start-hint = Otwórz lub upuść tutaj dokument PDF, obraz, rysunek SVG albo plik Markdown.
app-start-open = Otwórz…
tab-new = Nowa karta
tab-close = Zamknij kartę
tab-next = Następna karta
tab-previous = Poprzednia karta
# Takes the tab out of the window and gives it a window of its own.
tab-to-window = Przenieś kartę do nowego okna
tab-merge-windows = Połącz wszystkie okna
# The tooltip of the button for the menu beside the tabs.
tab-menu = Opcje kart
# Two documents beside each other in a window.
split-view = Widok podzielony
# The two documents of a split window scroll together.
split-link-scrolling = Połącz przewijanie
# Goes to the document on the other side of a split window.
split-other-side = Przejdź na drugą stronę
app-recent = Ostatnie pliki
app-recent-clear = Wyczyść
# A window title in a development build; $title is the usual title.
app-title-dev = { $title } (wersja deweloperska)
# $kind is one of the app-kind- names below.
app-viewer-missing = { $kind }: ta przeglądarka nie jest jeszcze gotowa.
app-cannot-open = prev nie może otwierać plików tego rodzaju.
app-cannot-read = prev nie może odczytać tego pliku: { $error }
app-kind-pdf = Dokument PDF
# $format is an image format's name, such as Png or Jpeg.
app-kind-image = Obraz { $format }
app-kind-svg = Rysunek SVG
app-kind-markdown = Dokument Markdown
app-kind-text = Plik tekstowy
app-file-dialog-failed = Nie można wyświetlić okna wyboru pliku: { $error }

## Actions

# Names of actions, shown beside their keyboard shortcuts.
action-open = Otwórz
action-settings = Ustawienia

## Toolbar

app-toolbar-keep-shown = Zawsze pokazuj pasek narzędzi
app-toolbar-auto-hide = Ukrywaj pasek narzędzi, gdy wskaźnik opuści okno
# The button that shows the toolbar's hidden tools.
app-toolbar-more = Więcej

## File facts

# Labels in a file's inspector.
app-fact-name = Nazwa
app-fact-folder = Folder
app-fact-size = Rozmiar
app-fact-modified = Zmodyfikowano
# File sizes; $size is a number such as 1.5 or 73.
app-size-bytes = { $count ->
    [one] { $count } bajt
    [few] { $count } bajty
    [many] { $count } bajtów
   *[other] { $count } bajta
}
app-size-kb = { $size } KB
app-size-mb = { $size } MB
app-size-gb = { $size } GB
app-size-tb = { $size } TB

## Links and clipboard

app-link-invalid = Nieprawidłowy link { $uri }: { $error }
app-link-open-failed = Nie można otworzyć { $uri }: { $error }
# Shown after a message such as "Could not paste"; wl-clipboard is a program's name.
app-paste-needs-wl-clipboard = zainstaluj wl-clipboard, aby wklejać obrazy
app-copy-needs-wl-clipboard = zainstaluj wl-clipboard, aby kopiować obrazy
app-copy-no-pixels = obszar nie zawiera pikseli
# wl-copy is a program's name.
app-copy-no-input = wl-copy nie otrzymał danych
app-copy-failed = błąd wl-copy
app-clipboard-open-failed = Nie można otworzyć schowka: { $error }
app-copy-image-failed = Nie można skopiować obrazu: { $error }

## Printing

print-failed = Nie można wydrukować: { $error }
print-stopped = Drukowanie przerwane
print-unavailable = Drukowanie nie jest jeszcze dostępne w tym systemie.
print-no-window = Nie można wydrukować: brak okna, nad którym można pokazać okno drukowania
print-dialog-failed = Nie można wyświetlić okna drukowania: { $error }
# Shown after "Could not print:".
print-job-not-started = drukarka nie rozpoczęła zadania
# Shown after "Could not print:".
print-printer-stopped = drukarka się zatrzymała
print-no-dialog = Drukowanie wymaga okna drukowania pulpitu, które dostarcza portal pulpitu XDG, taki jak xdg-desktop-portal-gtk.
print-no-cups = Działa tylko drukowanie do pliku: drukarki wymagają CUPS, który nie jest zainstalowany.
print-cups-stopped = Dopóki usługa drukowania CUPS nie działa, działa tylko drukowanie do pliku.
print-no-printer = Nie skonfigurowano żadnej drukarki, więc działa tylko drukowanie do pliku. Dodaj drukarkę w ustawieniach drukarek lub pod adresem localhost:631.
print-not-set-up = Drukarkę { $printer } znaleziono w sieci, ale nie jest skonfigurowana, więc okno drukowania może do niej nie dotrzeć. Dodaj ją w ustawieniach drukarek lub pod adresem localhost:631.

## File dialogs

dialog-open = Otwórz
dialog-filter-all = Wszystkie obsługiwane pliki
dialog-filter-pdf = Dokumenty PDF
dialog-filter-images = Obrazy
dialog-filter-svg = Rysunki SVG
dialog-filter-markdown = Markdown
dialog-filter-text = Pliki tekstowe
dialog-choose-signatures = Wybierz folder podpisów
dialog-choose-versions = Wybierz folder historii wersji
dialog-choose-bookmarks = Wybierz plik zakładek
dialog-choose-picture = Wybierz obraz

## Command line

# The text of prev --help. Keep the option names (-h, --help, -V,
# --version) and "prev [FILE]..." as they are; reflow the rest freely.
usage-help =
    Użycie: prev [FILE]...
            prev --mcp

    Przeglądanie i edycja plików PDF i obrazów. Pliki otwierają się w oknach
    działającej aplikacji prev, która w razie potrzeby się uruchomi.

    Opcje:
      -h, --help     Pokaż tę pomoc
      -V, --version  Pokaż wersję
          --mcp      Udostępnia MCP przez stdin i stdout, aby agenci AI mogli
                     sterować działającą aplikacją prev

## Settings, continued

settings-language = Język
# The first entry of the language list; $language is the language that
# following the system gives, named in itself, such as English.
settings-language-system = Zgodnie z systemem: { $language }
# The language typed into text fields, which can differ from the
# interface's.
settings-input-language = Język wprowadzania
settings-input-language-system = Zgodnie z układem klawiatury
settings-input-language-note = Określa, po której stronie zaczyna się puste pole tekstowe. Wpisany tekst zachowuje własny kierunek.
# The section for editing text files and Markdown's source.
settings-remember = Pamiętaj pliki i miejsca
settings-remember-note = Okno startowe pokazuje ostatnie pliki, a PDF otwiera się tam, gdzie skończono. Wyłączenie usuwa wszystkie te dane.
# The section for scanned PDFs: pages that are pictures of paper.
settings-scans = Skany
settings-recognize = Rozpoznawaj tekst w skanach
settings-recognize-note = Znajduje słowa w zeskanowanych plikach PDF, aby można je było wyszukiwać, zaznaczać, kopiować i wyróżniać. Odbywa się to na tym komputerze, a pliki pozostają bez zmian.
# $languages names one or two languages, such as "עברית, English"; $size is
# a file size such as "5.1 MB".
settings-recognize-download = Włączenie pobiera { $languages }: { $size }.
# How much of a language is downloaded, such as "1.2 MB of 4.1 MB".
settings-recognize-progress = { $done } z { $size }
settings-recognize-waiting = { $size }, oczekuje na pobranie
# Shown when every language was removed.
settings-recognize-none = Dodaj język, w którym ma być rozpoznawany tekst.
settings-recognize-add = Dodaj język…
settings-recognize-remove = Usuń: { $language }
settings-recognize-retry = Spróbuj ponownie
# $detail is what the network or the system says, such as "timeout".
settings-recognize-failed = Nie udało się pobrać: { $detail }
settings-recognize-unsaved = Nie udało się zapisać: { $detail }
settings-recognize-mismatch = Pobrany plik nie jest tym, którego oczekuje prev, więc został usunięty.
settings-text-editor = Edytor tekstu
# The first entry of the editor's font list.
settings-editor-font-system = Systemowa czcionka o stałej szerokości
# Vim is the name of a text editor; "motions" are its keys for moving
# and editing, which this turns on. Keep "Vim" as it is.
settings-vim = Ruchy Vim
settings-vim-note = Edycja trybami i poleceniami edytora vim: Esc przełącza w tryb normalny, i pozwala pisać, :w zapisuje.
settings-update-held = Aktualizacja poczeka, aż oznaczenia zostaną wyeksportowane lub ich okno zostanie zamknięte.

settings-appearance-system = Systemowy
settings-appearance-light = Jasny
settings-appearance-dark = Ciemny
settings-fonts = Czcionki
settings-document-font = Markdown
settings-document-font-note = Tekst dokumentów Markdown.
settings-document-font-default = Domyślna
settings-raw-font = Surowy tekst
settings-raw-font-note = Bloki kodu, kod w tekście, pliki tekstowe i źródło Markdown. Na liście są tylko czcionki o stałej szerokości.
settings-system-accent = Użyj koloru akcentu systemu
# $theme is the Omarchy theme's name.
settings-omarchy-note = Kolory są tworzone na podstawie akcentu motywu „{ $theme }”.
settings-system-accent-note = Kolory są tworzone na podstawie koloru akcentu systemu.
settings-system-accent-none = System nie ma koloru akcentu, więc prev używa koloru wybranego poniżej.
settings-accent-chosen-note = Kolory są tworzone na podstawie koloru wybranego poniżej.
settings-auto-hide = Ukrywaj pasek narzędzi, gdy wskaźnik opuści okno
settings-auto-hide-note = Pasek narzędzi unosi się nad dokumentem i chowa się, gdy wskaźnik jest poza oknem.
settings-animations = Animacje
settings-animations-note = Wysuwane paski i panele, rozwijane okna dialogowe i sprężyste przyciski.
settings-animations-reduced = Wyłączone, gdy system prosi o ograniczenie ruchu.
settings-corner-radius = Promień narożników
settings-corner-radius-note = Dla okien dialogowych i pływającego paska narzędzi.
# $radius is a whole number of pixels.
settings-corner-radius-value = { $radius } px
settings-overlay = Przezroczystość paska
settings-overlay-note = Na ile strona prześwituje przez pływający pasek narzędzi.
settings-overlay-value = { $percent }%
settings-storage-signatures = Folder podpisów
settings-storage-versions = Folder historii wersji
settings-storage-bookmarks = Plik zakładek
settings-storage-apply = Zastosuj
settings-storage-choose = Wybierz…
# $file is where the settings file is.
settings-storage-note = Pliki przechowywane już w starym miejscu zostają tam; przenieś je, aby nadal z nich korzystać. Ustawienia prev są zapisywane w { $file }.
settings-save-failed = Nie można zapisać ustawień: { $error }
settings-no-location = Brak miejsca na ustawienia: nie ustawiono zmiennej HOME
settings-full-path = Użyj pełnej ścieżki, np. ~/Documents/prev.
settings-path-is-folder = { $path } to folder, a nie plik.
settings-folder-missing = Folder { $path } nie istnieje. Najpierw go utwórz albo wybierz inny.
settings-path-is-file = { $path } to plik, a nie folder.
settings-cannot-write = prev nie może zapisywać w { $path }: { $error }.

## Export dialog

# Title of the export dialog, and of the save dialog it opens.
export-title = Eksportuj
# Section headings in the export dialog.
export-format = Format
export-quality = Jakość
export-size = Rozmiar
# Button that goes on to choose where to save the export.
export-choose = Eksportuj…
export-menu-export = Eksportuj…
export-menu-print = Drukuj…
# Format choice; the format name stays as it is.
export-format-webp = WebP (bezstratny)
# Stands in for a format name in a sentence when the format is unknown.
export-format-unknown = obraz
# JPEG quality choices.
export-quality-low = Niska
export-quality-medium = Średnia
export-quality-high = Wysoka
export-quality-best = Najlepsza
# Size choices: the picture at its own size, or scaled up.
export-size-actual = Rzeczywisty rozmiar
# $scale is how many times larger, such as 2.
export-size-scale = { $scale }×
# Under the size choices: the exported picture's size.
export-size-pixels = { $width } × { $height } px
# $error is the system's reason.
export-dialog-failed = Nie można wyświetlić okna zapisywania: { $error }
# $path is where the file was saved.
export-done = Wyeksportowano { $path }
export-failed = Nie można wyeksportować: { $error }
# Shown if exporting ends unexpectedly.
export-stopped = eksportowanie przerwane

## Image window

# Shown when the user tries to edit (crop, rotate, adjust) an image that has markup.
image-marked-no-edit = Obrazów z oznaczeniami nie można edytować. Wyeksportuj obraz, aby zachować oznaczenia, albo usuń je i zamknij pasek oznaczeń.

# Shown if a background task ends unexpectedly.
image-loading-stopped = wczytywanie przerwane
image-reverting-stopped = przywracanie przerwane
image-rendering-stopped = renderowanie przerwane
image-saving-stopped = zapisywanie przerwane
image-markup-stopped = oznaczanie przerwane
image-no-version-store = Brak miejsca na wersje
image-revert-failed = Nie można przywrócić: { $error }
image-read-failed = Nie można odczytać { $path }: { $error }
image-keep-original-failed = Nie można zachować oryginalnej wersji: { $error }
image-save-failed = Nie można zapisać { $path }: { $error }
image-markup-start-failed = Nie można rozpocząć oznaczania: { $error }
image-cannot-edit = Animacji i rysunków SVG nie można edytować.
image-cannot-mark-up = Na animacjach i rysunkach SVG nie można dodawać oznaczeń.
image-mark-up-wait = Poczekaj na zakończenie edycji, a potem dodaj oznaczenia.
image-crop-needs-selection = Najpierw przeciągnij zaznaczenie (narzędzie Zaznaczanie), a potem przytnij.
image-size-needed = Wprowadź szerokość i wysokość w pikselach.
# $name is a file name.
image-cannot-save-format = Zmian w pliku „{ $name }” nie można zapisać w jego formacie. Użyj eksportu ({ $keys }).
image-cannot-save-format-unbound = Zmian w pliku „{ $name }” nie można zapisać w jego formacie. Użyj eksportu.
image-cannot-export-animation = Animacji nie można jeszcze eksportować.
image-drop-pages = Strony można upuścić na dokument.
image-drag-failed = Nie można rozpocząć przeciągania.
image-picture-save-failed = Nie można zapisać obrazu w folderze Pobrane.
image-open-failed = prev nie może otworzyć tego obrazu
image-opening = Otwieranie…
# Asked when an export's file name has another format's extension.
image-name-mismatch-title = Nazwa nie pasuje do formatu
# $name is the file name, $format a format name such as PNG, $extension
# the name's extension without the dot.
image-name-mismatch = Plik „{ $name }” zostanie zapisany w formacie { $format }, ale jego nazwa kończy się na .{ $extension }. Inne aplikacje mogą go nie otworzyć.
image-name-mismatch-no-extension = Plik „{ $name }” zostanie zapisany w formacie { $format }, ale jego nazwa nie ma rozszerzenia. Inne aplikacje mogą go nie otworzyć.
image-choose-again = Wybierz ponownie
image-save-as-is = Zapisz bez zmian
# Toolbar details, shown one after another: the image's size in pixels,
# the frame of an animation, the image's place among the window's, and
# whether it has unsaved edits.
image-dimensions = { $width } × { $height }
image-frame-position = klatka { $current } z { $total }
image-position = { $current } z { $total }
image-edited = zmieniony
# Toolbar tooltips.
image-sidebar = Pasek boczny
image-zoom-out = Pomniejsz
image-zoom-in = Powiększ
image-zoom = { $percent }%
image-fit = Dopasuj do okna
image-actual-size = Rzeczywisty rozmiar
image-undo = Cofnij
image-redo = Powtórz
image-rotate-left = Obróć w lewo
image-rotate-right = Obróć w prawo
image-flip-horizontal = Odbij w poziomie
image-flip-vertical = Odbij w pionie
image-select = Zaznaczenie prostokątne
image-crop = Przytnij do zaznaczenia
image-adjust-size-tool = Dopasuj rozmiar
image-adjust-color-tool = Dopasuj kolor
# Tooltip and panel title.
image-inspector = Inspektor
image-markup = Oznaczenia
image-export = Eksportuj
image-settings = Ustawienia
# Panel titles.
image-adjust-color = Dopasuj kolor
image-adjust-size = Dopasuj rozmiar
# Adjust Color sliders.
image-exposure = Ekspozycja
image-contrast = Kontrast
image-saturation = Nasycenie
image-temperature = Temperatura
image-tint = Odcień
image-sepia = Sepia
image-sharpness = Ostrość
image-levels = Poziomy
image-black-point = Punkt czerni
image-midtones = Półtony
image-white-point = Punkt bieli
image-reset-all = Resetuj wszystko
# Adjust Size panel.
image-current-size = Obecny rozmiar: { $width } × { $height } px
image-width = Szerokość
image-height = Wysokość
image-scale-proportionally = Skaluj proporcjonalnie
# Button that applies the new size.
image-resize = Zmień rozmiar
# Inspector panel.
image-inspector-loading = Wczytywanie…
image-file = Plik
image-format = Format
image-dimensions-label = Wymiary
image-pixels = { $width } × { $height } px
image-no-camera = Brak informacji o aparacie.
image-location = Lokalizacja
image-remove-location = Usuń dane lokalizacji
image-no-location = Brak informacji o lokalizacji.
image-keywords-description = Słowa kluczowe i opis
image-keywords-hint = Słowa kluczowe oddzielone przecinkami
image-description = Opis
image-keywords-unsupported = Słowa kluczowe można zapisać w plikach JPEG, PNG i WebP.
# Heading over the earlier versions of the file.
image-revert-to = Przywróć do
image-no-versions = Brak wcześniejszych wersji.
image-revert = Przywróć
# A version's file size; $size is a number such as 512 or 1.5.
image-size-kb = { $size } KB
image-size-mb = { $size } MB
# Asked when closing a window whose markup was not exported. $count is
# how many images have such markup.
image-close-title = Zamknąć bez eksportowania oznaczeń?
image-close-body = { $count ->
    [one] Oznaczenia na obrazie istnieją tylko do zamknięcia jego okna. Aby je zachować, wyeksportuj obraz: oznaczenia zostaną naniesione na zapisaną kopię.
    [few] Oznaczenia na obrazach istnieją tylko do zamknięcia ich okien. Aby je zachować, wyeksportuj każdy obraz: oznaczenia zostaną naniesione na zapisaną kopię.
    [many] Oznaczenia na obrazach istnieją tylko do zamknięcia ich okien. Aby je zachować, wyeksportuj każdy obraz: oznaczenia zostaną naniesione na zapisaną kopię.
   *[other] Oznaczenia na obrazach istnieją tylko do zamknięcia ich okien. Aby je zachować, wyeksportuj każdy obraz: oznaczenia zostaną naniesione na zapisaną kopię.
}
image-close-anyway = Zamknij mimo to

## Markdown

# Shown if reading the file ends unexpectedly.
markdown-reading-stopped = odczyt przerwany
markdown-read-failed = prev nie może odczytać tego pliku
markdown-draw-failed = Nie można narysować dokumentu
# Under the export's size choices.
markdown-export-size = Cały dokument, { $width } × { $height } px
# Search results.
markdown-not-found = Nie znaleziono
markdown-match = { $current } z { $total }
# Placeholder of the search field.
markdown-search = Szukaj
# Toolbar tooltips.
markdown-smaller-text = Mniejszy tekst
markdown-larger-text = Większy tekst
markdown-zoom = { $percent }%
markdown-actual-size = Rzeczywisty rozmiar
markdown-limit-width = Ogranicz szerokość tekstu
# Shows the Markdown's text beside the document, to edit it.
markdown-edit-source = Edytuj źródło
# The bar over text selected in the document: inline code, and text with its styles taken off.
markdown-format-code = Kod
markdown-format-plain = Zwykły tekst
# The selection's link, its address and taking it off; then what the selected paragraphs become.
markdown-format-link = Link
markdown-format-link-address = Adres linku
markdown-format-unlink = Usuń link
markdown-format-body = Tekst główny
markdown-format-heading = Nagłówek { $level }
markdown-format-bullets = Lista punktowana
markdown-format-numbers = Lista numerowana
markdown-format-tasks = Lista zadań
markdown-format-quote = Cytat
markdown-format-code-block = Blok kodu
markdown-format-rule = Linia pozioma
markdown-link-go = Przejdź
markdown-table-insert = Wstaw tabelę
markdown-table-row = Wiersz
markdown-table-row-above = Wstaw wiersz powyżej
markdown-table-row-below = Wstaw wiersz poniżej
markdown-table-row-delete = Usuń wiersz
markdown-table-column = Kolumna
markdown-table-column-left = Wstaw kolumnę z lewej
markdown-table-column-right = Wstaw kolumnę z prawej
markdown-table-column-delete = Usuń kolumnę
markdown-table-align-left = Wyrównaj do lewej
markdown-table-align-center = Wyśrodkuj
markdown-table-align-right = Wyrównaj do prawej
markdown-table-delete = Usuń tabelę
markdown-image-insert = Wstaw obraz
markdown-image-description = Opis
markdown-image-edit = Edytuj obraz
markdown-image-replace = Wybierz inny obraz
markdown-image-delete = Usuń obraz
# Tooltip and panel title.
markdown-inspector = Inspektor
markdown-export = Eksportuj
markdown-settings = Ustawienia
# Inspector headings and labels.
markdown-file = Plik
markdown-document = Dokument
markdown-words = Słowa
markdown-lines = Wiersze
markdown-pictures = Obrazy
markdown-pictures-allow = Pokaż obrazy…

## Text editor
# Text files open in the editor, and Markdown's source can be edited.
# Edits are saved a moment after the typing stops.

# The inspector heading over a text file's counts.
editor-text = Tekst
# Where the cursor is, under the editor: line and column numbers.
editor-position = Wrsz { $line }, kol { $column }
# Vim's modes, shown under the editor as vim shows them.
editor-vim-normal = NORMALNY
editor-vim-insert = WPROWADZANIE
editor-vim-visual = WIZUALNY
editor-vim-visual-line = WIZUALNY LINIOWY
# $command is what was typed after a colon.
editor-vim-unknown = To nie jest polecenie edytora: { $command }
editor-vim-not-found = Nie znaleziono: { $text }
editor-too-large = Ten plik jest za duży, aby otworzyć go jako tekst.
editor-changed-elsewhere = Inna aplikacja zmieniła ten plik. Przy zapisie Twoje zmiany zastąpią jego tekst; dotychczasowy tekst zostanie zachowany w „Przywróć do”.
editor-save-failed = Nie można zapisać pliku: { $error }
editor-keep-failed = Nie można zachować wcześniejszej wersji pliku: { $error }
# Shown if saving ends unexpectedly.
editor-saving-stopped = Zapisywanie przerwane
editor-revert-to = Przywróć do
editor-no-versions-kept = Brak jeszcze wcześniejszych wersji. Plik w dotychczasowej postaci zostanie zachowany, gdy zapisana zostanie pierwsza zmiana.
editor-revert = Przywróć
editor-no-versions = Brak miejsca na wersje
editor-revert-failed = Nie można przywrócić: { $error }
# Shown if reverting ends unexpectedly.
editor-reverting-stopped = Przywracanie przerwane

## Image details
# The camera's data in the image inspector: group headings, field names
# and the values prev words itself.

image-meta-camera = Aparat
image-meta-exposure = Ekspozycja
image-meta-image = Obraz
image-meta-make = Producent
image-meta-model = Model
image-meta-lens = Obiektyw
image-meta-exposure-time = Czas naświetlania
# The lens aperture, written like f/2.8.
image-meta-f-number = Przysłona
image-meta-iso = ISO
image-meta-focal-length = Ogniskowa
image-meta-exposure-bias = Korekta ekspozycji
image-meta-flash = Lampa błyskowa
image-meta-date-taken = Data wykonania
image-meta-orientation = Orientacja
image-meta-color-space = Przestrzeń kolorów
image-meta-software = Oprogramowanie
image-meta-artist = Autor
image-meta-copyright = Prawa autorskie
# $value is a number or fraction of seconds, such as 1/200.
image-meta-seconds = { $value } s
image-meta-millimeters = { $value } mm
image-meta-ev = { $value } EV
# How the camera was held; $value is the EXIF orientation, 1 to 8.
image-meta-orientation-value = { $value ->
    [1] Normalna
    [2] Odbicie w poziomie
    [3] Obrót o 180°
    [4] Odbicie w pionie
    [5] Odbicie w poziomie, obrót o 90° w lewo
    [6] Obrót o 90° w prawo
    [7] Odbicie w poziomie, obrót o 90° w prawo
    [8] Obrót o 90° w lewo
   *[other] Nieznana ({ $value })
}
# $fired is yes or no; $mode is on (forced), off, auto or unknown;
# $redeye is yes when red-eye reduction was used.
image-meta-flash-value = { $fired ->
    [yes] Lampa zadziałała
   *[no] Lampa nie zadziałała
}{ $mode ->
    [on] , wymuszona
    [off] , wyłączona
    [auto] , automatyczna
   *[unknown] {""}
}{ $redeye ->
    [yes] , redukcja czerwonych oczu
   *[no] {""}
}
# $space names the color space; $code is its EXIF number, for other ones.
image-meta-color-space-value = { $space ->
    [srgb] sRGB
    [adobe] Adobe RGB
    [uncalibrated] Nieskalibrowana
   *[other] Inna ({ $code })
}

## Errors
# Reasons from prev's PDF, image and settings code. They are shown inside
# other messages, after a colon, such as "Could not save: { $error }", so
# they start in lower case. $detail is the underlying error, as PDFium or
# the system gives it, often in English.

error-pdf-open = nie można otworzyć dokumentu: { $detail }
error-pdf-page-out-of-range = strona { $page } nie istnieje
error-pdf-password-protected = dokument jest chroniony hasłem; otwórz go i skopiuj z niego strony
error-pdf-no-pages = brak stron do wyodrębnienia
error-pdf-crop-outside = obszar przycinania jest poza stroną
error-pdf-closed = dokument zamknięty
error-pdf-saved-unreadable = zapisany dokument już się nie otwiera
error-image-read = nie można odczytać pliku: { $detail }
error-image-invalid = obraz jest uszkodzony lub nieprawidłowy: { $detail }
# $library is a program name, such as libheif.
error-image-missing-library = otwarcie tego formatu wymaga biblioteki { $library }, która nie jest zainstalowana
# $format is an image format name, such as HEIC.
error-image-unsupported = obrazy { $format } nie są jeszcze obsługiwane
error-image-encode = nie można zakodować obrazu: { $detail }
error-exif-malformed = dane EXIF są uszkodzone
error-settings-read = nie można odczytać ustawień: { $detail }
error-settings-invalid = nieprawidłowe ustawienia: { $detail }
error-remove-location = nie można usunąć lokalizacji: { $error }
error-location-unsupported = dane lokalizacji można usunąć z plików JPEG, PNG, WebP i TIFF
error-xmp-unsupported = słowa kluczowe i opisy można zapisać tylko w plikach JPEG, PNG i WebP

## Formats
# Image format names are the same in every language; this one has a word.

format-camera-raw = RAW z aparatu

## The macOS menu bar, named as in macOS's own apps.
menu-about = prev — informacje
menu-privacy = Polityka prywatności
menu-settings = Ustawienia…
menu-services = Usługi
menu-hide = Ukryj prev
menu-hide-others = Ukryj pozostałe
menu-show-all = Pokaż wszystko
menu-quit = Zakończ prev
menu-file = Plik
menu-open = Otwórz…
menu-open-recent = Otwórz ostatnie
menu-clear-recent = Wyczyść menu
menu-close = Zamknij okno
menu-export = Eksportuj…
menu-print = Drukuj…
menu-edit = Edycja
menu-undo = Cofnij
menu-redo = Powtórz
menu-cut = Wytnij
menu-copy = Kopiuj
menu-paste = Wklej
menu-select-all = Zaznacz wszystko
menu-find = Znajdź
menu-find-next = Znajdź następny
menu-find-previous = Znajdź poprzedni
menu-view = Widok
menu-hide-sidebar = Ukryj pasek boczny
menu-thumbnails = Miniaturki
menu-contents = Spis treści
menu-notes = Wyróżnienia i notatki
menu-bookmarks = Zakładki
menu-search-results = Wyniki wyszukiwania
menu-zoom-in = Powiększ
menu-zoom-out = Pomniejsz
menu-actual-size = Rzeczywisty rozmiar
menu-zoom-to-fit = Dopasuj do okna
menu-inspector = Pokaż inspektora
menu-slideshow = Pokaz slajdów
menu-full-screen = Włącz tryb pełnoekranowy
menu-exit-full-screen = Wyłącz tryb pełnoekranowy
menu-go = Idź
menu-next-page = Następna strona
menu-previous-page = Poprzednia strona
menu-go-to-page = Idź do strony…
menu-back = Wstecz
menu-forward = Dalej
menu-bookmark = Dodaj zakładkę
menu-tools = Narzędzia
menu-markup = Pokaż pasek narzędzi oznaczeń
menu-rotate-left = Obróć w lewo
menu-rotate-right = Obróć w prawo
menu-crop = Przytnij
menu-adjust-color = Dopasuj kolor…
menu-window = Okno
menu-minimize = Minimalizuj
menu-zoom = Zmień rozmiar
menu-bring-all-to-front = Przenieś wszystko na wierzch

## Outside control

settings-outside-control = Sterowanie zewnętrzne
# Settings tabs; Appearance and Storage use settings-appearance and
# settings-storage.
settings-tab-general = Ogólne
settings-tab-agents = Agenci
settings-allow-outside-control = Zezwalaj na sterowanie zewnętrzne
settings-allow-outside-control-note = Agenci AI, tacy jak Claude Code, mogą przez prev --mcp odczytywać i zmieniać Twoje pliki w prev. prev pyta przed każdym nowym agentem.
# $agents is a list of agent names, such as claude-code.
settings-allowed-agents = Dozwolone: { $agents }
settings-forget-agents = Zapomnij
# $agent is the agent's name, such as Claude Code.
agent-prompt-title = Zezwolić agentowi { $agent } na sterowanie prev?
agent-prompt-body = { $agent } prosi o użycie sterowania zewnętrznego prev, aby odczytywać i zmieniać Twoje otwarte pliki. Sterowanie zewnętrzne możesz wyłączyć w Ustawieniach.
agent-prompt-allow = Zezwól
agent-prompt-deny = Nie zezwalaj
settings-ask-before-note = Pytaj, zanim agent:
settings-ask-reading = Odczyta plik
settings-ask-viewing = Zmieni widok lub okno
settings-ask-marking-up = Doda oznaczenia do pliku
settings-ask-editing = Edytuje plik
settings-ask-signing = Podpisze plik
settings-ask-redacting = Zastosuje zaczernienia
settings-ask-exporting = Wyeksportuje plik
settings-ask-printing = Wydrukuje plik
# The prompt before an agent's tool runs; $agent is the agent's name,
# such as Claude Code.
agent-ask-read = Zezwolić agentowi { $agent } na odczytanie tego pliku?
agent-ask-view = Zezwolić agentowi { $agent } na zmianę widoku?
agent-ask-markup = Zezwolić agentowi { $agent } na dodanie oznaczeń do tego pliku?
agent-ask-edit = Zezwolić agentowi { $agent } na edycję tego pliku?
agent-ask-sign = Zezwolić agentowi { $agent } na podpisanie tego pliku?
agent-ask-redact = Zezwolić agentowi { $agent } na zastosowanie zaczernień?
agent-ask-export = Zezwolić agentowi { $agent } na eksport tego pliku?
agent-ask-print = Zezwolić agentowi { $agent } na wydruk tego pliku?
# $tool is the name of what the agent asks to do, such as Highlight text.
agent-ask-body = { $agent } prosi o użycie narzędzia „{ $tool }”. W Ustawieniach wybierzesz, o co pyta prev.
agent-ask-final = Tego nie można cofnąć.

## The assistant
settings-tab-assistant = Asystent
settings-assistant-note = Modele, z którymi może rozmawiać panel asystenta. Klucze są przechowywane w systemowym pęku kluczy.
settings-assistant-none = Nie ma jeszcze modeli. Dodaj model poniżej: model lokalny, na przykład w Ollama, pozostaje na tym komputerze; model w chmurze wymaga klucza API od swojego dostawcy.
settings-assistant-in-use = W użyciu
settings-assistant-use = Użyj
settings-assistant-remove = Usuń
settings-assistant-add = Dodaj model
# The menu entry for a server that speaks OpenAI's API.
settings-assistant-compatible = Serwer zgodny z OpenAI
# $example is a model name, such as claude-sonnet-5-5.
settings-assistant-model = Model, np. { $example }
settings-assistant-key = Klucz API
# $example is an address, such as http://localhost:11434.
settings-assistant-address = Adres, np. { $example }
# The menu of how much a local model reads at once.
settings-assistant-context = Kontekst
# $thousands is the size in thousands of tokens, such as 32.
settings-assistant-context-size = { $thousands } tys. tokenów
settings-assistant-context-note = Większy kontekst pozwala asystentowi przeczytać w jednym czacie większą część pliku, ale model zajmuje więcej pamięci i może odpowiadać wolniej.
settings-assistant-add-button = Dodaj
settings-assistant-use-key = Dalej
# $provider is a cloud provider, such as Anthropic.
settings-assistant-key-where = Utwórz klucz na stronie dostawcy { $provider } i wklej go tutaj.
settings-assistant-get-key = Uzyskaj klucz API
settings-assistant-key-kept = Twój klucz dostawcy { $provider } jest przechowywany w systemowym pęku kluczy.
settings-assistant-change-key = Zmień klucz
settings-assistant-agree = Zezwól na wysyłanie do usługi { $provider }
settings-assistant-agree-note = Twoje wiadomości i to, co asystent przeczyta z twoich dokumentów, trafiają do usługi { $provider }, która przetwarza je na własnych warunkach.
settings-assistant-key-refused = Dostawca { $provider } odrzucił ten klucz. Sprawdź, czy został skopiowany w całości i z właściwego konta.
# $provider is a local server, such as Ollama; $address is where it answered.
settings-assistant-found-at = Serwer { $provider } działa pod adresem { $address }.
settings-assistant-no-server = Na tym komputerze nie znaleziono działającego serwera { $provider }. Uruchom go albo podaj jego adres poniżej.
settings-assistant-get-server = Pobierz { $provider }
settings-assistant-look-again = Szukaj ponownie
# Shows the address field, to use a server on another computer.
settings-assistant-other-address = Użyj innego adresu
settings-assistant-looking = Wyszukiwanie modeli…
settings-assistant-found-none = Serwer { $provider } nie ma jeszcze modeli. Pobierz w nim jakiś model, a potem wyszukaj ponownie.
settings-assistant-recommended = Zalecany
settings-assistant-uses-tools = Używa narzędzi
settings-assistant-sees = Rozpoznaje obrazy
settings-assistant-no-tools = Nie umie używać narzędzi, których potrzebuje asystent
settings-assistant-added-tag = Dodany
settings-assistant-trying = Sprawdzanie…
# Opens the provider's page that fixes the problem shown, such as billing.
settings-assistant-fix-it = Otwórz stronę
# $model is the model's name.
settings-assistant-added = Model { $model } odpowiedział i został dodany.
settings-assistant-key-needed = Ten model wymaga klucza API.
# $error is what the keychain said.
settings-assistant-key-failed = Nie udało się zapisać klucza w pęku kluczy: { $error }
assistant-title = Asystent
assistant-new-chat = Nowy czat
assistant-ask = Zapytaj o ten plik
assistant-send = Wyślij
assistant-stop = Zatrzymaj
assistant-thinking = Myślenie…
# Folded away above a reply: what the model thought before it.
assistant-thoughts = Przemyślenia
assistant-running = Wykonywanie…
assistant-stopped = Zatrzymano.
assistant-compacting = Podsumowywanie wcześniejszej części czatu
assistant-compacted = Czat robił się za długi, by { $model } mógł go przeczytać naraz, więc jego wcześniejsza część została podsumowana. Asystent może ponownie przeczytać niektóre strony.
assistant-shortened = Czat był za długi, by { $model } mógł go przeczytać naraz, więc pominięto wcześniejsze wyniki narzędzi. Asystent może ponownie przeczytać niektóre strony.
assistant-no-model = Najpierw dodaj model w Ustawieniach.
assistant-add-model = Asystent potrzebuje modelu: modelu w chmurze z kluczem API albo modelu lokalnego.
assistant-open-settings = Dodaj model
# $model is the model's name, such as claude-sonnet-5.
assistant-switched = Teraz rozmawiasz z modelem { $model }.
assistant-add-another = Dodaj model…
# A heading in the model menu for models on this computer; $provider is
# the server, such as Ollama.
assistant-group-local = { $provider } na tym komputerze
# A heading for models on another computer; $host is its address, such
# as 192.168.4.61.
assistant-group-remote = { $provider } pod adresem { $host }
# Why the assistant's model did not answer. $model is the model's name,
# such as qwen3.8; $provider is who serves it, such as Anthropic or Ollama.
assistant-problem-context = Rozmowa nie mieści się już w tym, co model { $model } może przeczytać naraz. Zacznij nowy czat albo wybierz model, który przeczyta więcej.
assistant-problem-key = Dostawca { $provider } odrzucił klucz API. Sprawdź go w Ustawieniach.
assistant-problem-rate = Dostawca { $provider } prosi o zwolnienie tempa. Spróbuj ponownie za chwilę.
# $message is the provider's own words, untranslated, such as which limit
# was reached and when to try again.
assistant-problem-rate-said = Dostawca { $provider } prosi o zwolnienie tempa: { $message }
assistant-problem-credit = Dostawca { $provider } informuje, że na koncie nie ma środków. Na nowym koncie trzeba najpierw doładować środki na stronie dostawcy { $provider }, zanim klucz zacznie działać; potem spróbuj ponownie.
assistant-problem-model = Dostawca { $provider } nie ma modelu o nazwie { $model }. Sprawdź jego nazwę w Ustawieniach.
assistant-problem-unavailable = Dostawca { $provider } jest przeciążony lub ma problemy. Spróbuj ponownie za chwilę.
assistant-problem-unreachable = prev nie może połączyć się z dostawcą { $provider }. Sprawdź połączenie lub to, czy serwer działa.
assistant-problem-refused = Model { $model } odmówił odpowiedzi.
# $message is what the provider said, untranslated.
assistant-problem-other = Model { $model } nie odpowiedział: { $message }
