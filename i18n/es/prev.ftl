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
language-name = Español

## Common

common-cancel = Cancelar
common-close = Cerrar
common-save = Guardar

## Settings

settings-title = Ajustes
settings-appearance = Apariencia
settings-colors = Colores
settings-windows = Ventanas
settings-open-in-tabs = Abrir archivos en pestañas
settings-open-in-tabs-note = En la ventana que estás usando, en lugar de ventanas propias. { $shortcut } abre una pestaña nueva en ambos casos.
settings-default-app = App predeterminada
settings-default-app-label = Abrir archivos con prev
settings-default-app-note = Haz que prev sea la app que abre PDF, imágenes, dibujos SVG y archivos Markdown.
settings-default-app-note-windows = Windows solo permite elegir las apps predeterminadas en su propia Configuración. Esto abre allí la página de prev.
settings-default-app-note-macos = macOS te pide confirmar cada tipo: PDF, PNG, JPEG, HEIC, GIF, TIFF, WebP y AVIF.
settings-default-app-status = { $set } de { $total } tipos de archivo se abren con prev.
settings-default-app-button = Establecer como predeterminada
settings-default-app-button-windows = Abrir Configuración
settings-default-app-no-entry = La entrada de escritorio de prev no está instalada, así que el sistema no puede abrir archivos con ella. Instala prev desde un paquete o con scripts/install.sh.
settings-default-app-no-bundle = Abre prev desde prev.app para establecerla como predeterminada.
settings-default-app-failed = No se pudo establecer prev como predeterminada: { $error }
settings-storage = Almacenamiento
settings-version = prev { $version } ({ $build })
settings-version-development = prev { $version } (versión de desarrollo, { $build })

## Markup toolbar

markup-tool-select = Seleccionar
markup-tool-area = Selección rectangular
markup-tool-sketch = Boceto
markup-tool-draw = Dibujar
markup-tool-eraser = Borrador
markup-eraser-circle = Borrador circular
markup-eraser-small = Pequeño
markup-eraser-medium = Mediano
markup-eraser-large = Grande
markup-eraser-extra-large = Extragrande
markup-eraser-stroke = Borrador de trazos
markup-tool-shapes = Formas
markup-tool-text-box = Cuadro de texto
# The button that opens the menu of highlight, underline and strikethrough.
markup-tool-highlight = Resaltar
markup-tool-note = Nota
# Opens the menu of saved signatures (a verb).
markup-tool-sign = Firmar
# A verb: the tool that marks areas to black out.
markup-tool-redact = Censurar
# A short button next to the Redact tool; its tooltip is markup-apply-redactions.
markup-apply = Aplicar
markup-apply-redactions = Aplicar censuras
markup-line-style = Estilo de línea
markup-line-color = Color de línea
markup-fill-color = Color de relleno
markup-text-style = Estilo de texto
markup-text-bold = Negrita
markup-text-italic = Cursiva
markup-text-box-color = Color del cuadro
markup-delete = Eliminar
markup-undo = Deshacer
markup-redo = Rehacer

## Markup menus

markup-shape-rectangle = Rectángulo
markup-shape-rounded-rectangle = Rectángulo redondeado
markup-shape-oval = Óvalo
markup-shape-line = Línea
markup-shape-arrow = Flecha
markup-shape-star = Estrella
markup-shape-polygon = Polígono
markup-shape-speech-bubble = Bocadillo
# A shape that magnifies the part of the page under it.
markup-shape-loupe = Lupa
# A shape that darkens the page around it.
markup-shape-mask = Máscara
# Ways to mark text; also shown in the notes sidebar for marks without text.
markup-style-highlight = Resaltado
markup-style-underline = Subrayado
markup-style-strikethrough = Tachado
markup-style-squiggly = Ondulado
# Menu section headings.
markup-menu-color = Color
markup-menu-font = Tipo de letra
markup-menu-size = Tamaño
markup-menu-alignment = Alineación
# A line thickness; $width is a number of points (1/72 inch).
markup-line-width = { $width } pt
markup-dashed = Discontinua

## Notes

# The heading of a note being edited, when it has no author, and the
# notes sidebar's name for an empty note.
markup-kind-note = Nota
markup-kind-text-box = Cuadro de texto
markup-kind-stamp = Sello
markup-kind-redaction = Censura
markup-kind-shape = Forma
# Tooltips on a note being edited.
markup-note-delete = Eliminar nota
markup-note-done = Listo
markup-note-placeholder = Escribe una nota
markup-notes-empty = No hay resaltados ni notas
markup-notes-empty-hint = Aquí aparecen los resaltados, las notas y los cuadros de texto.
# Above each entry in the notes sidebar; $page is the page's label, such as 3 or iv.
markup-notes-page = Página { $page }

## Markup errors

# $error is one of the lowercase reasons below, or a technical message.
markup-change-failed = No se ha podido cambiar el documento: { $error }
markup-copy-area-failed = No se ha podido copiar el área: { $error }
# Reasons placed in the messages above and in drag-area-failed.
markup-document-closed = el documento se ha cerrado
markup-render-area-failed = no se ha podido representar el área
markup-copy-stopped = la copia se ha detenido

## Signatures

signature-menu-empty = Aún no hay firmas.
signature-delete = Eliminar firma
signature-create = Crear firma…
signature-dialog-title = Crear firma
# Tabs of the Create Signature dialog: ways to make a signature.
signature-tab-draw = Dibujar
signature-tab-type = Escribir
signature-tab-image = Imagen
signature-draw-hint = Firma sobre la línea con el ratón, el lápiz o el trackpad.
# The placeholder of the field where a signature is typed, and its preview.
signature-your-name = Tu nombre
signature-image-hint = Elige una foto o un escaneo de tu firma sobre papel blanco.
signature-choose-image = Elegir imagen…
# Placeholder of the field naming the signature in the library.
signature-description = Descripción, como Nombre completo o Iniciales
# Clears the drawing, typed name or image.
signature-clear = Borrar
# The color the signature is drawn or typed in.
signature-ink = Tinta
# The pen's width, for drawing.
signature-thickness = Grosor
signature-sign-first = Firma primero y luego guarda.
# The name a signature gets when the user gives none; $number counts up from 1.
signature-default-name = Firma { $number }
# $error is one of the lowercase reasons below, or a technical message.
signature-change-failed = No se han podido cambiar las firmas: { $error }
# Reasons shown in the dialog or placed in signature-change-failed. HOME is
# the name of a setting and stays as it is.
signature-no-data-folder = no hay carpeta de datos: HOME no está definido
signature-removing-stopped = la eliminación se ha detenido
signature-saving-stopped = el guardado se ha detenido
signature-reading-stopped = la lectura se ha detenido
signature-not-an-image = ese archivo no es una imagen que prev pueda leer
signature-no-frames = la imagen no tiene fotogramas
signature-not-found = no se ha encontrado ninguna firma en la imagen

## Dragging

drag-pages-need-document = Las páginas se pueden soltar en un documento.
drag-image-unsupported = prev no puede abrir esta imagen.
# $error is a lowercase reason or a technical message.
drag-area-failed = No se ha podido arrastrar el área: { $error }
drag-pages-failed = No se han podido arrastrar las páginas: { $error }
drag-start-failed = No se ha podido empezar a arrastrar.
# File names for pages dragged out to a file manager; ".pdf" is added
# after them. $name is the document's file name without its extension;
# $page, $first and $last are page labels, such as 3 or iv.
drag-file-pages = Páginas
drag-file-one-page = { $name } (página { $page })
drag-file-page-range = { $name } (páginas { $first }–{ $last })
# File name, before ".png", for an image annotation dragged to an image
# window's sidebar and saved in Downloads.
drag-file-image = Imagen
# Asked when PDF files are dropped on a document's page. $name is a
# file name; $count is 2 or more.
drop-pdf-title = ¿Añadir a este documento?
drop-pdf-body = ¿Añadir “{ $name }” al final de este documento o abrirlo en su propia ventana?
drop-pdfs-body = { $count ->
    [one] ¿Añadir este PDF al final de este documento o abrirlo en su propia ventana?
   *[other] ¿Añadir estos { $count } PDF al final de este documento o abrirlos en sus propias ventanas?
}
drop-pdf-add = Añadir al final
drop-pdf-open = Abrir por separado

## PDF window

pdf-opening = Abriendo…
pdf-open-failed = prev no puede abrir este documento
pdf-no-pages = El documento no tiene páginas.
# Shown after "Could not save:" and similar when the window closed first.
pdf-document-closed = el documento se ha cerrado
pdf-keep-original-failed = no se ha podido conservar la versión original: { $error }
pdf-save-failed = No se ha podido guardar: { $error }
pdf-nothing-to-paste = No hay nada que pegar.
# Shown after an error prefix when pasting was interrupted.
pdf-pasting-stopped = el pegado se ha detenido
pdf-file-dialog-failed = No se ha podido mostrar el diálogo de archivos: { $error }
pdf-bookmarks-no-home = No se pueden guardar los marcadores: HOME no está definido
pdf-bookmarks-save-failed = No se han podido guardar los marcadores: { $error }
# Title of a bookmark on a page outside any table of contents entry;
# $page is the page's label, usually its number.
pdf-bookmark-page = Página { $page }

# Password prompt. $name is the file name.
pdf-password-protected = “{ $name }” está protegido con contraseña
pdf-password = Contraseña
pdf-password-wrong = Contraseña incorrecta. Vuelve a intentarlo.
# Button that opens a locked document.
pdf-unlock = Desbloquear

# Toolbar tooltips and labels.
pdf-sidebar = Barra lateral
# After the page number box: "3 of 12". $count is the number of pages.
pdf-page-of = de { $count }
pdf-zoom-out = Reducir
pdf-zoom-in = Ampliar
# The zoom level, such as 150%.
pdf-zoom-percent = { $percent }%
pdf-fit-page = Ajustar a la página
pdf-fit-width = Ajustar al ancho
pdf-actual-size = Tamaño real
pdf-view-continuous = Desplazamiento continuo
pdf-view-single-page = Una página
pdf-view-two-pages = Dos páginas
pdf-undo = Deshacer
pdf-redo = Rehacer
pdf-rotate-left = Girar a la izquierda
pdf-rotate-right = Girar a la derecha
pdf-inspector = Inspector
pdf-markup = Marcación
pdf-page-colors = Colores de la página
pdf-page-colors-original = Originales
pdf-page-colors-paper = Papel
pdf-page-colors-dark = Oscuros
# Tooltip of the button that opens the export dialog.
pdf-export = Exportar
pdf-settings = Ajustes

# Search field.
pdf-search = Buscar
pdf-search-not-found = No se ha encontrado
pdf-searching = Buscando…
# The match shown, of all matches found.
pdf-search-match = { $current } de { $total }
# The same while the search goes on, so more matches may come.
pdf-search-match-more = { $current } de { $total }+

# Inspector: section headings.
pdf-inspector-file = Archivo
pdf-inspector-document = Documento
pdf-inspector-pages = Páginas
# Inspector: fact labels and values.
pdf-inspector-title = Título
pdf-inspector-author = Autor
pdf-inspector-subject = Asunto
pdf-inspector-keywords = Palabras clave
pdf-inspector-created = Creado
pdf-inspector-modified = Modificado
pdf-inspector-application = Aplicación
pdf-inspector-producer = Productor de PDF
pdf-inspector-version = Versión
pdf-inspector-security = Seguridad
pdf-inspector-not-encrypted = Sin cifrar
# $method is the encryption method, such as AES-256.
pdf-inspector-encrypted = Cifrado ({ $method })
pdf-inspector-page-count = { $count ->
    [one] { $count } página
   *[other] { $count } páginas
}
pdf-inspector-page-size = Tamaño de página
# The current page's size in millimetres and inches.
pdf-inspector-page-size-value = { $width_mm } × { $height_mm } mm ({ $width_in } × { $height_in } in)
pdf-loading = Cargando…

# Sidebar tabs and lists.
pdf-tab-pages = Páginas
pdf-tab-contents = Contenido
pdf-tab-notes = Resaltados y notas
pdf-tab-bookmarks = Marcadores
pdf-tab-search = Resultados de la búsqueda
pdf-search-results-hint = Busque en el documento para ver aquí todas las coincidencias.
pdf-no-outline = Sin tabla de contenido
pdf-no-outline-detail = Este documento no tiene índice.
pdf-no-bookmarks = Sin marcadores
# $keys is the shortcut as the platform writes it, such as Ctrl+D.
pdf-no-bookmarks-detail = Pulsa { $keys } para añadir un marcador a una página.
pdf-no-bookmarks-detail-unbound = Las páginas con marcador aparecen aquí.
pdf-remove-bookmark = Eliminar marcador

## Page editing

# Tooltip of the Pages menu button.
pages-menu = Páginas
pages-insert-blank = Insertar página en blanco
pages-insert-file = Insertar desde archivo…
pages-copy = { $count ->
    [one] Copiar página
   *[other] Copiar páginas
}
# $count is the number of pages copied earlier.
pages-paste = { $count ->
    [one] Pegar página
   *[other] Pegar { $count } páginas
}
pages-crop = Recortar a la selección
pages-select-all = Seleccionar todas las páginas
pages-delete = { $count ->
    [one] Eliminar página
   *[other] Eliminar páginas
}
pages-apply-redactions = Aplicar censuras…
pages-no-copied = No hay páginas copiadas que pegar.
pages-copied = { $count ->
    [one] Se ha copiado { $count } página.
   *[other] Se han copiado { $count } páginas.
}
pages-copy-failed = No se han podido copiar las páginas: { $error }
# Shown after an error prefix when reading files was interrupted.
pages-reading-stopped = la lectura se ha detenido
# Shown after a file name when an image dropped among the pages could
# not be read.
pages-image-unreadable = no es una imagen que prev pueda leer
pages-read-failed = No se ha podido leer el archivo: { $error }
pages-at-least-one = Un documento necesita al menos una página.
pages-crop-needs-area = Primero elige un área con la herramienta de selección rectangular.
pages-change-failed = No se han podido cambiar las páginas: { $error }
pages-no-redactions = No había censuras que aplicar.
pages-redactions-applied = { $count ->
    [one] Se ha aplicado { $count } censura.
   *[other] Se han aplicado { $count } censuras.
}
pages-forget-versions-failed = No se han podido eliminar las versiones anteriores: { $error }
pages-redact-title = ¿Aplicar las censuras?
pages-redact-body = { $count ->
    [one] El texto, las imágenes y los dibujos bajo la marca se eliminan del documento para siempre, y la marca se convierte en un recuadro negro. Esta acción no se puede deshacer, y se eliminan las versiones anteriores de este archivo que prev conserva.
   *[other] El texto, las imágenes y los dibujos bajo las { $count } marcas se eliminan del documento para siempre, y las marcas se convierten en recuadros negros. Esta acción no se puede deshacer, y se eliminan las versiones anteriores de este archivo que prev conserva.
}
# Button that applies redactions.
pages-redact-apply = Aplicar

## PDF export

# Heading of the export dialog and title of its file dialog.
pages-export-title = Exportar
pages-export-format = Formato
pages-export-reduce = Reducir el tamaño del archivo (imágenes a 150 ppp)
pages-export-flatten = Acoplar anotaciones y campos de formulario
pages-export-flatten-detail = Las marcas y los campos rellenados pasan a formar parte de las páginas y ya no se pueden editar. Las marcas de censura aún no aplicadas se omiten.
pages-export-encrypt = Cifrar con contraseña
pages-export-password = Contraseña
pages-export-verify-password = Verificar contraseña
pages-export-resolution = Resolución
pages-export-dpi = { $dpi } ppp
pages-export-quality = Calidad
# JPEG quality choices.
pages-export-quality-low = Baja
pages-export-quality-medium = Media
pages-export-quality-high = Alta
pages-export-quality-best = Máxima
pages-export-one-file = Todas las páginas van en un solo archivo.
pages-export-file-per-page = Cada página se guarda en su propio archivo, numerado a partir del nombre que elijas.
pages-export-selected-only = { $count ->
    [one] Solo la página seleccionada
   *[other] Solo las { $count } páginas seleccionadas
}
# Button that opens the file dialog to choose where to export.
pages-export-choose = Exportar…
pages-export-no-password = Introduce una contraseña.
pages-export-password-mismatch = Las contraseñas no coinciden.
# Suggested file name for a whole document exported as PDF; the
# extension is added after it.
pages-export-file-name = { $name } (exportado)
# Suggested file name when the document's own name is unknown.
pages-export-untitled = documento
pages-export-same-file = Exporta a un archivo nuevo; este documento se guarda solo.
pages-export-exporting = Exportando “{ $name }”…
pages-export-done = Se ha exportado “{ $name }”.
pages-export-done-images = Se han exportado { $count } imágenes.
pages-export-failed = No se ha podido exportar: { $error }
# Shown after "Could not export:" when exporting was interrupted.
pages-export-stopped = la exportación se ha detenido

## Start window

# Under the app name in a window with no file open.
app-start-hint = Abre o suelta un archivo PDF, de imagen, SVG o Markdown.
app-start-open = Abrir…
tab-new = Nueva pestaña
tab-close = Cerrar pestaña
tab-next = Pestaña siguiente
tab-previous = Pestaña anterior
# Takes the tab out of the window and gives it a window of its own.
tab-to-window = Mover pestaña a una ventana nueva
tab-merge-windows = Fusionar todas las ventanas
# The tooltip of the button for the menu beside the tabs.
tab-menu = Opciones de pestañas
# Two documents beside each other in a window.
split-view = Vista dividida
# The two documents of a split window scroll together.
split-link-scrolling = Vincular desplazamiento
# Goes to the document on the other side of a split window.
split-other-side = Ir al otro lado
app-recent = Archivos recientes
app-recent-clear = Borrar
# A window title in a development build; $title is the usual title.
app-title-dev = { $title } (desarrollo)
# $kind is one of the app-kind- names below.
app-viewer-missing = { $kind }: este visor aún no está hecho.
app-cannot-open = prev no puede abrir este tipo de archivo.
app-cannot-read = prev no puede leer este archivo: { $error }
app-kind-pdf = Documento PDF
# $format is an image format's name, such as Png or Jpeg.
app-kind-image = Imagen { $format }
app-kind-svg = Dibujo SVG
app-kind-markdown = Documento Markdown
app-kind-text = Archivo de texto
app-file-dialog-failed = No se ha podido mostrar el diálogo de archivos: { $error }

## Actions

# Names of actions, shown beside their keyboard shortcuts.
action-open = Abrir
action-settings = Ajustes

## Toolbar

app-toolbar-keep-shown = Mantener visible la barra de herramientas
app-toolbar-auto-hide = Ocultar la barra de herramientas cuando el puntero salga
# The button that shows the toolbar's hidden tools.
app-toolbar-more = Más

## File facts

# Labels in a file's inspector.
app-fact-name = Nombre
app-fact-folder = Carpeta
app-fact-size = Tamaño
app-fact-modified = Modificado
# File sizes; $size is a number such as 1.5 or 73.
app-size-bytes = { $count } bytes
app-size-kb = { $size } KB
app-size-mb = { $size } MB
app-size-gb = { $size } GB
app-size-tb = { $size } TB

## Links and clipboard

app-link-invalid = Enlace no válido { $uri }: { $error }
app-link-open-failed = No se ha podido abrir { $uri }: { $error }
# Shown after a message such as "Could not paste"; wl-clipboard is a program's name.
app-paste-needs-wl-clipboard = instala wl-clipboard para pegar imágenes
app-copy-needs-wl-clipboard = instala wl-clipboard para copiar imágenes
app-copy-no-pixels = el área no tiene píxeles
# wl-copy is a program's name.
app-copy-no-input = wl-copy no tiene entrada
app-copy-failed = wl-copy ha fallado
app-clipboard-open-failed = No se ha podido abrir el portapapeles: { $error }
app-copy-image-failed = No se ha podido copiar la imagen: { $error }

## Printing

print-failed = No se ha podido imprimir: { $error }
print-stopped = La impresión se ha detenido
print-unavailable = La impresión aún no está disponible en este sistema.
print-no-window = No se ha podido imprimir: no hay ninguna ventana sobre la que mostrar el diálogo de impresión
print-dialog-failed = No se ha podido mostrar el diálogo de impresión: { $error }
# Shown after "Could not print:".
print-job-not-started = la impresora no ha iniciado el trabajo
# Shown after "Could not print:".
print-printer-stopped = la impresora se ha detenido
print-no-dialog = Para imprimir hace falta el diálogo de impresión del escritorio, que viene con un portal de escritorio XDG como xdg-desktop-portal-gtk.
print-no-cups = Solo funciona imprimir en un archivo: las impresoras necesitan CUPS, que no está instalado.
print-cups-stopped = Solo funciona imprimir en un archivo mientras CUPS, el servicio de impresión, no esté en marcha.
print-no-printer = No hay ninguna impresora configurada, así que solo funciona imprimir en un archivo. Añade una en la configuración de impresoras o en localhost:631.
print-not-set-up = Se encontró { $printer } en la red, pero no está configurada, así que es posible que el diálogo de impresión no llegue a ella. Añádela en la configuración de impresoras o en localhost:631.

## File dialogs

dialog-open = Abrir
dialog-filter-all = Todos los archivos compatibles
dialog-filter-pdf = Documentos PDF
dialog-filter-images = Imágenes
dialog-filter-svg = Dibujos SVG
dialog-filter-markdown = Markdown
dialog-filter-text = Archivos de texto
dialog-choose-signatures = Elige la carpeta de firmas
dialog-choose-versions = Elige la carpeta del historial de versiones
dialog-choose-bookmarks = Elige el archivo de marcadores
dialog-choose-picture = Elige una imagen

## Command line

# The text of prev --help. Keep the option names (-h, --help, -V,
# --version) and "prev [FILE]..." as they are; reflow the rest freely.
usage-help =
    Uso: prev [FILE]...
         prev --mcp

    Ver y editar archivos PDF e imágenes. Los archivos se abren en ventanas
    de prev en ejecución, que se inicia si hace falta.

    Opciones:
      -h, --help     Mostrar esta ayuda
      -V, --version  Mostrar la versión
          --mcp      Servir MCP por stdin y stdout, para que agentes de IA controlen
                     prev en ejecución

## Settings, continued

settings-language = Idioma
# The first entry of the language list; $language is the language that
# following the system gives, named in itself, such as English.
settings-language-system = Predeterminado del sistema: { $language }
# The language typed into text fields, which can differ from the
# interface's.
settings-input-language = Idioma de entrada
settings-input-language-system = Seguir la distribución del teclado
settings-input-language-note = Define el lado por el que empieza un campo de texto vacío. El texto que escribas mantiene su propia dirección.
# The section for editing text files and Markdown's source.
settings-remember = Recordar archivos y posiciones
settings-remember-note = La ventana de inicio muestra los archivos recientes y un PDF se abre donde lo dejaste. Al desactivarlo se olvidan todos.
# The section for scanned PDFs: pages that are pictures of paper.
settings-scans = Escaneos
settings-recognize = Reconocer texto en escaneos
settings-recognize-note = Encuentra las palabras de los PDF escaneados para que puedas buscarlas, seleccionarlas, copiarlas y resaltarlas. Se hace en este ordenador y tus archivos quedan como están.
# $languages names one or two languages, such as "עברית, English"; $size is
# a file size such as "5.1 MB".
settings-recognize-download = Al activarlo se descarga { $languages }: { $size }.
# How much of a language is downloaded, such as "1.2 MB of 4.1 MB".
settings-recognize-progress = { $done } de { $size }
settings-recognize-waiting = { $size }, a la espera de descargarse
# Shown when every language was removed.
settings-recognize-none = Añade un idioma en el que reconocer texto.
settings-recognize-add = Añadir un idioma…
settings-recognize-remove = Eliminar { $language }
settings-recognize-retry = Reintentar
# $detail is what the network or the system says, such as "timeout".
settings-recognize-failed = No se pudo descargar: { $detail }
settings-recognize-unsaved = No se pudo guardar: { $detail }
settings-recognize-mismatch = El archivo descargado no es el que prev espera, así que se eliminó.
settings-text-editor = Editor de texto
# The first entry of the editor's font list.
settings-editor-font-system = Tipo de letra de ancho fijo del sistema
# Vim is the name of a text editor; "motions" are its keys for moving
# and editing, which this turns on. Keep "Vim" as it is.
settings-vim = Movimientos de Vim
settings-vim-note = Edita con los modos y las órdenes de Vim: Esc para el modo normal, i para escribir, :w para guardar.
settings-update-held = La actualización espera a que se exporten las marcas o se cierre su ventana.

settings-appearance-system = Sistema
settings-appearance-light = Claro
settings-appearance-dark = Oscuro
settings-fonts = Tipos de letra
settings-document-font = Markdown
settings-document-font-note = El texto de los documentos Markdown.
settings-document-font-default = Predeterminado
settings-raw-font = Texto sin formato
settings-raw-font-note = Bloques de código, código en línea, archivos de texto y el código fuente de los archivos Markdown. Solo se muestran los tipos de letra de ancho fijo.
settings-system-accent = Usar el color de acento del sistema
# $theme is the Omarchy theme's name.
settings-omarchy-note = Los colores se crean a partir del color de acento de “{ $theme }”.
settings-system-accent-note = Los colores se crean a partir del color de acento del sistema.
settings-system-accent-none = El sistema no tiene color de acento, así que prev usa el elegido abajo.
settings-accent-chosen-note = Los colores se crean a partir del color elegido abajo.
settings-auto-hide = Ocultar la barra de herramientas cuando el puntero salga
settings-auto-hide-note = La barra de herramientas flota sobre el documento y se oculta deslizándose mientras el puntero está fuera de la ventana.
settings-animations = Animaciones
settings-animations-note = Barras y paneles que se deslizan, diálogos que crecen y botones con rebote.
settings-animations-reduced = Desactivadas mientras el sistema pida reducir el movimiento.
settings-corner-radius = Radio de las esquinas
settings-corner-radius-note = Para los diálogos y la barra de herramientas flotante.
# $radius is a whole number of pixels.
settings-corner-radius-value = { $radius } px
settings-overlay = Transparencia de la superposición
settings-overlay-note = Cuánto se ve la página a través de la barra de herramientas flotante.
settings-overlay-value = { $percent }%
settings-storage-signatures = Carpeta de firmas
settings-storage-versions = Carpeta del historial de versiones
settings-storage-bookmarks = Archivo de marcadores
settings-storage-apply = Aplicar
settings-storage-choose = Elegir…
# $file is where the settings file is.
settings-storage-note = Los archivos ya guardados en una ubicación anterior se quedan allí; muévelos para seguir usándolos. Los ajustes de prev se guardan en { $file }.
settings-save-failed = No se han podido guardar los ajustes: { $error }
settings-no-location = No hay ubicación para los ajustes: HOME no está definido
settings-full-path = Usa una ruta completa, como ~/Documents/prev.
settings-path-is-folder = { $path } es una carpeta, no un archivo.
settings-folder-missing = No existe la carpeta { $path }. Créala primero o elige otra.
settings-path-is-file = { $path } es un archivo, no una carpeta.
settings-cannot-write = prev no puede escribir en { $path }: { $error }.

## Export dialog

# Title of the export dialog, and of the save dialog it opens.
export-title = Exportar
# Section headings in the export dialog.
export-format = Formato
export-quality = Calidad
export-size = Tamaño
# Button that goes on to choose where to save the export.
export-choose = Exportar…
export-menu-export = Exportar…
export-menu-print = Imprimir…
# Format choice; the format name stays as it is.
export-format-webp = WebP (sin pérdida)
# Stands in for a format name in a sentence when the format is unknown.
export-format-unknown = imagen
# JPEG quality choices.
export-quality-low = Baja
export-quality-medium = Media
export-quality-high = Alta
export-quality-best = Máxima
# Size choices: the picture at its own size, or scaled up.
export-size-actual = Tamaño real
# $scale is how many times larger, such as 2.
export-size-scale = { $scale }×
# Under the size choices: the exported picture's size.
export-size-pixels = { $width } × { $height } píxeles
# $error is the system's reason.
export-dialog-failed = No se ha podido mostrar el diálogo de guardado: { $error }
# $path is where the file was saved.
export-done = Se ha exportado { $path }
export-failed = No se ha podido exportar: { $error }
# Shown if exporting ends unexpectedly.
export-stopped = la exportación se ha detenido

## Image window

# Shown when the user tries to edit (crop, rotate, adjust) an image that has markup.
image-marked-no-edit = Las imágenes con marcas no se pueden editar. Exporta para conservar las marcas, o elimínalas y cierra la barra de marcación.

# Shown if a background task ends unexpectedly.
image-loading-stopped = la carga se ha detenido
image-reverting-stopped = la restauración se ha detenido
image-rendering-stopped = la representación se ha detenido
image-saving-stopped = el guardado se ha detenido
image-markup-stopped = la marcación se ha detenido
image-no-version-store = No hay dónde guardar versiones
image-revert-failed = No se ha podido restaurar: { $error }
image-read-failed = No se ha podido leer { $path }: { $error }
image-keep-original-failed = No se ha podido conservar la versión original: { $error }
image-save-failed = No se ha podido guardar { $path }: { $error }
image-markup-start-failed = No se ha podido iniciar la marcación: { $error }
image-cannot-edit = Las animaciones y los dibujos SVG no se pueden editar.
image-cannot-mark-up = Las animaciones y los dibujos SVG no se pueden marcar.
image-mark-up-wait = Espera a que termine la edición y luego marca.
image-crop-needs-selection = Primero arrastra una selección (herramienta Seleccionar) y luego recorta.
image-size-needed = Introduce un ancho y un alto en píxeles.
# $name is a file name.
image-cannot-save-format = Los cambios en “{ $name }” no se pueden guardar en su formato. Usa Exportar ({ $keys }).
image-cannot-save-format-unbound = Los cambios en “{ $name }” no se pueden guardar en su formato. Usa Exportar.
image-cannot-export-animation = Las animaciones aún no se pueden exportar.
image-drop-pages = Las páginas se pueden soltar en un documento.
image-drag-failed = No se ha podido empezar a arrastrar.
image-picture-save-failed = No se ha podido guardar la imagen en tu carpeta Descargas.
image-open-failed = prev no puede abrir esta imagen
image-opening = Abriendo…
# Asked when an export's file name has another format's extension.
image-name-mismatch-title = El nombre no coincide con el formato
# $name is the file name, $format a format name such as PNG, $extension
# the name's extension without the dot.
image-name-mismatch = “{ $name }” se guardará como archivo { $format }, pero su nombre termina en .{ $extension }. Es posible que otras apps no lo abran.
image-name-mismatch-no-extension = “{ $name }” se guardará como archivo { $format }, pero su nombre no tiene extensión. Es posible que otras apps no lo abran.
image-choose-again = Elegir de nuevo
image-save-as-is = Guardar así
# Toolbar details, shown one after another: the image's size in pixels,
# the frame of an animation, the image's place among the window's, and
# whether it has unsaved edits.
image-dimensions = { $width } × { $height }
image-frame-position = fotograma { $current } de { $total }
image-position = { $current } de { $total }
image-edited = editada
# Toolbar tooltips.
image-sidebar = Barra lateral
image-zoom-out = Reducir
image-zoom-in = Ampliar
image-zoom = { $percent }%
image-fit = Ajustar a la ventana
image-actual-size = Tamaño real
image-undo = Deshacer
image-redo = Rehacer
image-rotate-left = Girar a la izquierda
image-rotate-right = Girar a la derecha
image-flip-horizontal = Voltear horizontalmente
image-flip-vertical = Voltear verticalmente
image-select = Selección rectangular
image-crop = Recortar a la selección
image-adjust-size-tool = Ajustar tamaño
image-adjust-color-tool = Ajustar color
# Tooltip and panel title.
image-inspector = Inspector
image-markup = Marcación
image-export = Exportar
image-settings = Ajustes
# Panel titles.
image-adjust-color = Ajustar color
image-adjust-size = Ajustar tamaño
# Adjust Color sliders.
image-exposure = Exposición
image-contrast = Contraste
image-saturation = Saturación
image-temperature = Temperatura
image-tint = Tinte
image-sepia = Sepia
image-sharpness = Nitidez
image-levels = Niveles
image-black-point = Punto negro
image-midtones = Medios tonos
image-white-point = Punto blanco
image-reset-all = Restablecer todo
# Adjust Size panel.
image-current-size = Tamaño actual: { $width } × { $height } píxeles
image-width = Ancho
image-height = Alto
image-scale-proportionally = Escalar proporcionalmente
# Button that applies the new size.
image-resize = Redimensionar
# Inspector panel.
image-inspector-loading = Cargando…
image-file = Archivo
image-format = Formato
image-dimensions-label = Dimensiones
image-pixels = { $width } × { $height } píxeles
image-no-camera = No hay información de la cámara.
image-location = Ubicación
image-remove-location = Eliminar información de ubicación
image-no-location = No hay información de ubicación.
image-keywords-description = Palabras clave y descripción
image-keywords-hint = Palabras clave, separadas por comas
image-description = Descripción
image-keywords-unsupported = Las palabras clave se pueden guardar en archivos JPEG, PNG y WebP.
# Heading over the earlier versions of the file.
image-revert-to = Volver a
image-no-versions = No hay versiones anteriores.
image-revert = Restaurar
# A version's file size; $size is a number such as 512 or 1.5.
image-size-kb = { $size } KB
image-size-mb = { $size } MB
# Asked when closing a window whose markup was not exported. $count is
# how many images have such markup.
image-close-title = ¿Cerrar sin exportar las marcas?
image-close-body = { $count ->
    [one] Las marcas de una imagen solo duran mientras su ventana está abierta. Exporta la imagen para conservarlas: las marcas se dibujan en la copia que guardes.
   *[other] Las marcas de las imágenes solo duran mientras su ventana está abierta. Exporta cada imagen para conservarlas: las marcas se dibujan en la copia que guardes.
}
image-close-anyway = Cerrar de todos modos

## Markdown

# Shown if reading the file ends unexpectedly.
markdown-reading-stopped = la lectura se ha detenido
markdown-read-failed = prev no puede leer este archivo
markdown-draw-failed = No se ha podido dibujar el documento
# Under the export's size choices.
markdown-export-size = El documento completo, { $width } × { $height } píxeles
# Search results.
markdown-not-found = No se ha encontrado
markdown-match = { $current } de { $total }
# Placeholder of the search field.
markdown-search = Buscar
# Toolbar tooltips.
markdown-smaller-text = Texto más pequeño
markdown-larger-text = Texto más grande
markdown-zoom = { $percent }%
markdown-actual-size = Tamaño real
markdown-limit-width = Limitar el ancho del texto
# Shows the Markdown's text beside the document, to edit it.
markdown-edit-source = Editar código fuente
# The bar over text selected in the document: inline code, and text with its styles taken off.
markdown-format-code = Código
markdown-format-plain = Texto sin formato
# The selection's link, its address and taking it off; then what the selected paragraphs become.
markdown-format-link = Enlace
markdown-format-link-address = Dirección del enlace
markdown-format-unlink = Quitar enlace
markdown-format-body = Texto normal
markdown-format-heading = Encabezado { $level }
markdown-format-bullets = Lista con viñetas
markdown-format-numbers = Lista numerada
markdown-format-tasks = Lista de tareas
markdown-format-quote = Cita
markdown-format-code-block = Bloque de código
markdown-format-rule = Línea horizontal
markdown-link-go = Ir
markdown-table-insert = Insertar tabla
markdown-table-row = Fila
markdown-table-row-above = Insertar fila encima
markdown-table-row-below = Insertar fila debajo
markdown-table-row-delete = Eliminar fila
markdown-table-column = Columna
markdown-table-column-left = Insertar columna a la izquierda
markdown-table-column-right = Insertar columna a la derecha
markdown-table-column-delete = Eliminar columna
markdown-table-align-left = Alinear a la izquierda
markdown-table-align-center = Centrar
markdown-table-align-right = Alinear a la derecha
markdown-table-delete = Eliminar tabla
markdown-image-insert = Insertar imagen
markdown-image-description = Descripción
markdown-image-edit = Editar imagen
markdown-image-replace = Elegir otra imagen
markdown-image-delete = Eliminar imagen
# Tooltip and panel title.
markdown-inspector = Inspector
markdown-export = Exportar
markdown-settings = Ajustes
# Inspector headings and labels.
markdown-file = Archivo
markdown-document = Documento
markdown-words = Palabras
markdown-lines = Líneas
markdown-pictures = Imágenes
markdown-pictures-allow = Mostrar imágenes…

## Text editor
# Text files open in the editor, and Markdown's source can be edited.
# Edits are saved a moment after the typing stops.

# The inspector heading over a text file's counts.
editor-text = Texto
# Where the cursor is, under the editor: line and column numbers.
editor-position = Lín. { $line }, col. { $column }
# Vim's modes, shown under the editor as vim shows them.
editor-vim-normal = NORMAL
editor-vim-insert = INSERTAR
editor-vim-visual = VISUAL
editor-vim-visual-line = LÍNEA VISUAL
# $command is what was typed after a colon.
editor-vim-unknown = No es una orden del editor: { $command }
editor-vim-not-found = No se ha encontrado: { $text }
editor-too-large = Este archivo es demasiado grande para abrirlo como texto.
editor-changed-elsewhere = Otra app ha cambiado este archivo. Al guardar, tus cambios reemplazan el texto del archivo; el texto anterior se conserva en “Volver a”.
editor-save-failed = No se ha podido guardar el archivo: { $error }
editor-keep-failed = No se ha podido conservar la versión anterior del archivo: { $error }
# Shown if saving ends unexpectedly.
editor-saving-stopped = El guardado se ha detenido
editor-revert-to = Volver a
editor-no-versions-kept = Todavía no hay versiones anteriores. El archivo tal como estaba se conserva al guardar el primer cambio.
editor-revert = Restaurar
editor-no-versions = No hay dónde guardar versiones
editor-revert-failed = No se ha podido restaurar: { $error }
# Shown if reverting ends unexpectedly.
editor-reverting-stopped = La restauración se ha detenido

## Image details
# The camera's data in the image inspector: group headings, field names
# and the values prev words itself.

image-meta-camera = Cámara
image-meta-exposure = Exposición
image-meta-image = Imagen
image-meta-make = Marca
image-meta-model = Modelo
image-meta-lens = Objetivo
image-meta-exposure-time = Tiempo de exposición
# The lens aperture, written like f/2.8.
image-meta-f-number = Número f
image-meta-iso = ISO
image-meta-focal-length = Distancia focal
image-meta-exposure-bias = Compensación de exposición
image-meta-flash = Flash
image-meta-date-taken = Fecha de captura
image-meta-orientation = Orientación
image-meta-color-space = Espacio de color
image-meta-software = Software
image-meta-artist = Artista
image-meta-copyright = Derechos de autor
# $value is a number or fraction of seconds, such as 1/200.
image-meta-seconds = { $value } s
image-meta-millimeters = { $value } mm
image-meta-ev = { $value } EV
# How the camera was held; $value is the EXIF orientation, 1 to 8.
image-meta-orientation-value = { $value ->
    [1] Normal
    [2] Reflejada horizontalmente
    [3] Girada 180°
    [4] Reflejada verticalmente
    [5] Reflejada horizontalmente, girada 90° en sentido antihorario
    [6] Girada 90° en sentido horario
    [7] Reflejada horizontalmente, girada 90° en sentido horario
    [8] Girada 90° en sentido antihorario
   *[other] Desconocida ({ $value })
}
# $fired is yes or no; $mode is on (forced), off, auto or unknown;
# $redeye is yes when red-eye reduction was used.
image-meta-flash-value = { $fired ->
    [yes] Se disparó
   *[no] No se disparó
}{ $mode ->
    [on] , forzado
    [off] , desactivado
    [auto] , automático
   *[unknown] {""}
}{ $redeye ->
    [yes] , reducción de ojos rojos
   *[no] {""}
}
# $space names the color space; $code is its EXIF number, for other ones.
image-meta-color-space-value = { $space ->
    [srgb] sRGB
    [adobe] Adobe RGB
    [uncalibrated] Sin calibrar
   *[other] Otro ({ $code })
}

## Errors
# Reasons from prev's PDF, image and settings code. They are shown inside
# other messages, after a colon, such as "Could not save: { $error }", so
# they start in lower case. $detail is the underlying error, as PDFium or
# the system gives it, often in English.

error-pdf-open = no se puede abrir el documento: { $detail }
error-pdf-page-out-of-range = la página { $page } no existe
error-pdf-password-protected = el documento está protegido con contraseña; ábrelo y copia sus páginas en su lugar
error-pdf-no-pages = no hay páginas que extraer
error-pdf-crop-outside = el área de recorte está fuera de la página
error-pdf-closed = documento cerrado
error-pdf-saved-unreadable = el documento guardado ya no se abre
error-image-read = no se puede leer el archivo: { $detail }
error-image-invalid = la imagen está dañada o no es válida: { $detail }
# $library is a program name, such as libheif.
error-image-missing-library = para abrir este formato hace falta { $library }, que no está instalado
# $format is an image format name, such as HEIC.
error-image-unsupported = las imágenes { $format } aún no son compatibles
error-image-encode = no se puede codificar la imagen: { $detail }
error-exif-malformed = los datos EXIF están mal formados
error-settings-read = no se pueden leer los ajustes: { $detail }
error-settings-invalid = ajustes no válidos: { $detail }
error-remove-location = no se ha podido eliminar la ubicación: { $error }
error-location-unsupported = la información de ubicación se puede eliminar de archivos JPEG, PNG, WebP y TIFF
error-xmp-unsupported = las palabras clave y las descripciones solo se pueden guardar en archivos JPEG, PNG y WebP

## Formats
# Image format names are the same in every language; this one has a word.

format-camera-raw = RAW de cámara

## The macOS menu bar, named as in macOS's own apps.
menu-about = Acerca de prev
menu-privacy = Política de privacidad
menu-settings = Ajustes…
menu-services = Servicios
menu-hide = Ocultar prev
menu-hide-others = Ocultar otros
menu-show-all = Mostrar todo
menu-quit = Salir de prev
menu-file = Archivo
menu-open = Abrir…
menu-open-recent = Abrir recientes
menu-clear-recent = Vaciar menú
menu-close = Cerrar ventana
menu-export = Exportar…
menu-print = Imprimir…
menu-edit = Edición
menu-undo = Deshacer
menu-redo = Rehacer
menu-cut = Cortar
menu-copy = Copiar
menu-paste = Pegar
menu-select-all = Seleccionar todo
menu-find = Buscar
menu-find-next = Buscar siguiente
menu-find-previous = Buscar anterior
menu-view = Visualización
menu-hide-sidebar = Ocultar barra lateral
menu-thumbnails = Miniaturas
menu-contents = Tabla de contenido
menu-notes = Resaltados y notas
menu-bookmarks = Marcadores
menu-search-results = Resultados de la búsqueda
menu-zoom-in = Ampliar
menu-zoom-out = Reducir
menu-actual-size = Tamaño real
menu-zoom-to-fit = Ajustar a la ventana
menu-inspector = Mostrar inspector
menu-slideshow = Pase de diapositivas
menu-full-screen = Entrar en pantalla completa
menu-exit-full-screen = Salir de pantalla completa
menu-go = Ir
menu-next-page = Página siguiente
menu-previous-page = Página anterior
menu-go-to-page = Ir a la página…
menu-back = Atrás
menu-forward = Adelante
menu-bookmark = Añadir marcador
menu-tools = Herramientas
menu-markup = Mostrar barra de herramientas de marcación
menu-rotate-left = Girar a la izquierda
menu-rotate-right = Girar a la derecha
menu-crop = Recortar
menu-adjust-color = Ajustar color…
menu-window = Ventana
menu-minimize = Minimizar
menu-zoom = Zoom
menu-bring-all-to-front = Traer todo al frente

## Outside control

settings-outside-control = Control externo
# Settings tabs; Appearance and Storage use settings-appearance and
# settings-storage.
settings-tab-general = General
settings-tab-agents = Agentes
settings-allow-outside-control = Permitir el control externo
settings-allow-outside-control-note = Los agentes de IA como Claude Code pueden leer y cambiar tus archivos en prev mediante prev --mcp. prev pregunta antes de cada agente nuevo.
# $agents is a list of agent names, such as claude-code.
settings-allowed-agents = Permitidos: { $agents }
settings-forget-agents = Olvidar
# $agent is the agent's name, such as Claude Code.
agent-prompt-title = ¿Permitir que { $agent } controle prev?
agent-prompt-body = { $agent } pide usar el control externo de prev para leer tus archivos abiertos y cambiarlos. Puedes desactivar el control externo en Ajustes.
agent-prompt-allow = Permitir
agent-prompt-deny = No permitir
settings-ask-before-note = Preguntar antes de que un agente:
settings-ask-reading = Lea un archivo
settings-ask-viewing = Cambie la visualización o una ventana
settings-ask-marking-up = Añada marcas a un archivo
settings-ask-editing = Edite un archivo
settings-ask-signing = Firme un archivo
settings-ask-redacting = Aplique censuras
settings-ask-exporting = Exporte un archivo
settings-ask-printing = Imprima un archivo
# The prompt before an agent's tool runs; $agent is the agent's name,
# such as Claude Code.
agent-ask-read = ¿Permitir que { $agent } lea este archivo?
agent-ask-view = ¿Permitir que { $agent } cambie la visualización?
agent-ask-markup = ¿Permitir que { $agent } añada marcas a este archivo?
agent-ask-edit = ¿Permitir que { $agent } edite este archivo?
agent-ask-sign = ¿Permitir que { $agent } firme este archivo?
agent-ask-redact = ¿Permitir que { $agent } aplique censuras?
agent-ask-export = ¿Permitir que { $agent } exporte este archivo?
agent-ask-print = ¿Permitir que { $agent } imprima este archivo?
# $tool is the name of what the agent asks to do, such as Highlight text.
agent-ask-body = { $agent } pide usar “{ $tool }”. En Ajustes eliges sobre qué pregunta prev.
agent-ask-final = Esto no se puede deshacer.

## The assistant

settings-tab-assistant = Asistente
settings-assistant-note = Los modelos con los que puede hablar el panel del asistente. Las claves se guardan en el llavero del sistema.
settings-assistant-none = Aún no hay modelos. Añade uno abajo: un modelo local, como los de Ollama, se queda en este equipo; un modelo en la nube necesita una clave de API de su proveedor.
settings-assistant-in-use = En uso
settings-assistant-use = Usar
settings-assistant-remove = Eliminar
settings-assistant-add = Añadir un modelo
# The menu entry for a server that speaks OpenAI's API.
settings-assistant-compatible = Servidor compatible con OpenAI
# $example is a model name, such as claude-sonnet-5-5.
settings-assistant-model = Modelo, como { $example }
settings-assistant-key = Clave de API
# $example is an address, such as http://localhost:11434.
settings-assistant-address = Dirección, como { $example }
# The menu of how much a local model reads at once.
settings-assistant-context = Contexto
# $thousands is the size in thousands of tokens, such as 32.
settings-assistant-context-size = { $thousands }K tokens
settings-assistant-context-note = Más contexto permite al asistente leer una parte mayor de un archivo en un chat, pero el modelo ocupa más memoria y puede responder más despacio.
settings-assistant-add-button = Añadir
settings-assistant-use-key = Continuar
# $provider is a cloud provider, such as Anthropic.
settings-assistant-key-where = Crea una clave en el sitio web de { $provider } y pégala aquí.
settings-assistant-get-key = Obtener una clave de API
settings-assistant-key-kept = Tu clave de { $provider } se guarda en el llavero del sistema.
settings-assistant-change-key = Cambiar clave
settings-assistant-agree = Permitir el envío a { $provider }
settings-assistant-agree-note = Tus mensajes y lo que el asistente lee de tus documentos se envían a { $provider }, que los trata según sus propias condiciones.
settings-assistant-key-refused = { $provider } ha rechazado esta clave. Comprueba que se copió entera y desde la cuenta correcta.
# $provider is a local server, such as Ollama; $address is where it answered.
settings-assistant-found-at = { $provider } se está ejecutando en { $address }.
settings-assistant-no-server = prev no ha encontrado { $provider } en ejecución en este equipo. Inícialo o indica su dirección abajo.
settings-assistant-get-server = Obtener { $provider }
settings-assistant-look-again = Buscar de nuevo
# Shows the address field, to use a server on another computer.
settings-assistant-other-address = Usar otra dirección
settings-assistant-looking = Buscando modelos…
settings-assistant-found-none = { $provider } aún no tiene modelos. Descarga uno con él y vuelve a buscar.
settings-assistant-recommended = Recomendado
settings-assistant-uses-tools = Usa herramientas
settings-assistant-sees = Ve imágenes
settings-assistant-no-tools = No puede usar herramientas, que el asistente necesita
settings-assistant-added-tag = Añadido
settings-assistant-trying = Probando…
# Opens the provider's page that fixes the problem shown, such as billing.
settings-assistant-fix-it = Abrir la página
# $model is the model's name.
settings-assistant-added = { $model } ha respondido y se ha añadido.
settings-assistant-key-needed = Este modelo necesita una clave de API.
# $error is what the keychain said.
settings-assistant-key-failed = No se pudo guardar la clave en el llavero: { $error }
assistant-title = Asistente
assistant-new-chat = Nuevo chat
assistant-ask = Pregunta sobre este archivo
assistant-send = Enviar
assistant-stop = Detener
assistant-thinking = Pensando…
# Folded away above a reply: what the model thought before it.
assistant-thoughts = Razonamiento
assistant-running = Ejecutando…
assistant-stopped = Detenido.
assistant-compacting = Resumiendo la parte anterior del chat
assistant-compacted = El chat se estaba haciendo demasiado largo para que { $model } lo lea de una vez, así que se resumió su parte anterior. Puede que el asistente vuelva a leer algunas páginas.
assistant-shortened = El chat era demasiado largo para que { $model } lo lea de una vez, así que se omitieron resultados anteriores de las herramientas. Puede que el asistente vuelva a leer algunas páginas.
assistant-no-model = Primero añade un modelo en Ajustes.
assistant-add-model = El asistente necesita un modelo: un modelo en la nube con su clave de API, o un modelo local.
assistant-open-settings = Añadir un modelo
# $model is the model's name, such as claude-sonnet-5.
assistant-switched = Ahora hablas con { $model }.
assistant-add-another = Añadir un modelo…
# A heading in the model menu for models on this computer; $provider is
# the server, such as Ollama.
assistant-group-local = { $provider } en este equipo
# A heading for models on another computer; $host is its address, such
# as 192.168.4.61.
assistant-group-remote = { $provider } en { $host }
# Why the assistant's model did not answer. $model is the model's name,
# such as qwen3.8; $provider is who serves it, such as Anthropic or Ollama.
assistant-problem-context = La conversación ya no cabe en lo que { $model } puede leer de una vez. Empieza un nuevo chat o elige un modelo que pueda leer más.
assistant-problem-key = { $provider } ha rechazado la clave de API. Revísala en Ajustes.
assistant-problem-rate = { $provider } pide ir más despacio. Vuelve a intentarlo en un momento.
# $message is the provider's own words, untranslated, such as which limit
# was reached and when to try again.
assistant-problem-rate-said = { $provider } pide ir más despacio: { $message }
assistant-problem-credit = { $provider } indica que la cuenta no tiene crédito. Una cuenta nueva necesita comprar crédito en el sitio web de { $provider } antes de que su clave funcione; después vuelve a intentarlo.
assistant-problem-model = { $provider } no tiene ningún modelo llamado { $model }. Comprueba su nombre en Ajustes.
assistant-problem-unavailable = { $provider } está ocupado o tiene problemas. Vuelve a intentarlo en un momento.
assistant-problem-unreachable = prev no ha podido conectar con { $provider }. Comprueba tu conexión o que el servidor esté en ejecución.
assistant-problem-refused = { $model } ha declinado responder.
# $message is what the provider said, untranslated.
assistant-problem-other = { $model } no ha respondido: { $message }
