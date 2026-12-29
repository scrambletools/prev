# prev's interface text in Urdu (اردو), translated from i18n/en/prev.ftl.
#
# A first draft, open to further review. Keys, section headings and `{ $name }` values
# stay as in English; only the text after `=` is translated.
#
# Terms used throughout: markup = مارک اپ, note = نوٹ, highlight = نمایاں کاری
# (verb نمایاں کریں), annotation = تشریح, redact/redaction = پوشیدہ کریں/پوشیدگی,
# inspector = انسپکٹر, zoom in/out = زوم ان/زوم آؤٹ, bookmark = بک مارک,
# page = صفحہ (plural صفحات), export = برآمد کریں, revert = بحال کریں,
# undo/redo = کالعدم کریں/دوبارہ کریں. Buttons and menu items use the polite
# imperative (محفوظ کریں، منسوخ کریں); labels use nouns.

## Language

language-name = اردو

## Common

common-cancel = منسوخ کریں
common-close = بند کریں
common-save = محفوظ کریں

## Settings

settings-title = ترتیبات
settings-appearance = ظاہری شکل
settings-colors = رنگ
settings-windows = ونڈوز
settings-open-in-tabs = فائلیں ٹیب میں کھولیں
settings-open-in-tabs-note = الگ ونڈوز کے بجائے اسی ونڈو میں جو آپ استعمال کر رہے ہیں۔ { $shortcut } دونوں صورتوں میں نیا ٹیب کھولتا ہے۔
settings-default-app = ڈیفالٹ ایپ
settings-default-app-label = فائلیں prev سے کھولیں
settings-default-app-note = prev کو وہ ایپ بنائیں جو PDF، تصاویر، SVG ڈرائنگز اور Markdown فائلیں کھولتی ہے۔
settings-default-app-note-windows = Windows ڈیفالٹ ایپس صرف اپنی ترتیبات میں منتخب کرنے دیتا ہے۔ یہ بٹن وہاں prev کا صفحہ کھولتا ہے۔
settings-default-app-note-macos = macOS ہر قسم کی الگ تصدیق مانگتا ہے: PDF، PNG، JPEG، HEIC، GIF، TIFF، WebP اور AVIF۔
settings-default-app-status = { $total } میں سے { $set } اقسام کی فائلیں prev سے کھلتی ہیں۔
settings-default-app-button = ڈیفالٹ بنائیں
settings-default-app-button-windows = ترتیبات کھولیں
settings-default-app-no-entry = prev کا ڈیسک ٹاپ اندراج انسٹال نہیں ہے، اس لیے سسٹم اس سے فائلیں نہیں کھول سکتا۔ prev کو کسی پیکیج سے یا scripts/install.sh سے انسٹال کریں۔
settings-default-app-no-bundle = prev کو ڈیفالٹ بنانے کے لیے اسے prev.app سے کھولیں۔
settings-default-app-failed = prev کو ڈیفالٹ نہیں بنایا جا سکا: { $error }
settings-storage = اسٹوریج
settings-version = prev { $version } ({ $build })
settings-version-development = prev { $version } (ڈیولپمنٹ بلڈ، { $build })

## Markup toolbar

markup-tool-select = منتخب کریں
markup-tool-area = مستطیل انتخاب
markup-tool-sketch = خاکہ
markup-tool-draw = ڈرا کریں
markup-tool-eraser = ربڑ
markup-eraser-circle = گول ربڑ
markup-eraser-small = چھوٹا
markup-eraser-medium = درمیانہ
markup-eraser-large = بڑا
markup-eraser-extra-large = بہت بڑا
markup-eraser-stroke = لکیر مٹانے والا ربڑ
markup-tool-shapes = اشکال
markup-tool-text-box = ٹیکسٹ باکس
markup-tool-highlight = نمایاں کریں
markup-tool-note = نوٹ
markup-tool-sign = دستخط کریں
markup-tool-redact = پوشیدہ کریں
markup-apply = لاگو کریں
markup-apply-redactions = پوشیدگیاں لاگو کریں
markup-line-style = لکیر کا انداز
markup-line-color = لکیر کا رنگ
markup-fill-color = بھرائی کا رنگ
markup-text-style = متن کا انداز
markup-text-bold = جلی
markup-text-italic = ترچھا
markup-text-box-color = خانے کا رنگ
markup-delete = حذف کریں
markup-undo = کالعدم کریں
markup-redo = دوبارہ کریں

## Markup menus

markup-shape-rectangle = مستطیل
markup-shape-rounded-rectangle = گول کونوں والا مستطیل
markup-shape-oval = بیضوی
markup-shape-line = لکیر
markup-shape-arrow = تیر
markup-shape-star = ستارہ
markup-shape-polygon = کثیر الاضلاع
markup-shape-speech-bubble = گفتگو کا غبارہ
markup-shape-loupe = عدسہ
markup-shape-mask = ماسک
markup-style-highlight = نمایاں کاری
markup-style-underline = زیر خط
markup-style-strikethrough = قلم زد
markup-style-squiggly = لہردار لکیر
markup-menu-color = رنگ
markup-menu-font = فونٹ
markup-menu-size = سائز
markup-menu-alignment = صف بندی
markup-line-width = { $width } پوائنٹ
markup-dashed = ڈیش دار

## Notes

markup-kind-note = نوٹ
markup-kind-text-box = ٹیکسٹ باکس
markup-kind-stamp = مہر
markup-kind-redaction = پوشیدگی
markup-kind-shape = شکل
markup-note-delete = نوٹ حذف کریں
markup-note-done = ہو گیا
markup-note-placeholder = نوٹ لکھیں
markup-notes-empty = کوئی نمایاں کاری یا نوٹ نہیں
markup-notes-empty-hint = نمایاں کاریاں، نوٹس اور ٹیکسٹ باکسز یہاں ظاہر ہوتے ہیں۔
markup-notes-page = صفحہ { $page }

## Markup errors

markup-change-failed = دستاویز تبدیل نہیں کی جا سکی: { $error }
markup-copy-area-failed = حصہ کاپی نہیں کیا جا سکا: { $error }
markup-document-closed = دستاویز بند ہو گئی
markup-render-area-failed = حصہ رینڈر نہیں کیا جا سکا
markup-copy-stopped = کاپی کرنا رک گیا

## Signatures

signature-menu-empty = ابھی کوئی دستخط نہیں۔
signature-delete = دستخط حذف کریں
signature-create = دستخط بنائیں…
signature-dialog-title = دستخط بنائیں
signature-tab-draw = ڈرا کریں
signature-tab-type = ٹائپ کریں
signature-tab-image = تصویر
signature-draw-hint = لکیر پر اپنے ماؤس، قلم یا ٹچ پیڈ سے دستخط کریں۔
signature-your-name = آپ کا نام
signature-image-hint = سفید کاغذ پر اپنے دستخط کی تصویر یا اسکین منتخب کریں۔
signature-choose-image = تصویر منتخب کریں…
signature-description = تفصیل، جیسے پورا نام یا نام کے ابتدائی حروف
signature-clear = صاف کریں
signature-ink = روشنائی
signature-thickness = موٹائی
signature-sign-first = پہلے دستخط کریں، پھر محفوظ کریں۔
signature-default-name = دستخط { $number }
signature-change-failed = دستخط تبدیل نہیں کیے جا سکے: { $error }
signature-no-data-folder = کوئی ڈیٹا فولڈر نہیں: HOME سیٹ نہیں ہے
signature-removing-stopped = ہٹانا رک گیا
signature-saving-stopped = محفوظ کرنا رک گیا
signature-reading-stopped = پڑھنا رک گیا
signature-not-an-image = یہ فائل ایسی تصویر نہیں جسے prev پڑھ سکے
signature-no-frames = تصویر میں کوئی فریم نہیں
signature-not-found = تصویر میں کوئی دستخط نہیں ملا

## Dragging

drag-pages-need-document = صفحات کسی دستاویز پر ڈراپ کیے جا سکتے ہیں۔
drag-image-unsupported = prev یہ تصویر نہیں کھول سکتا۔
drag-area-failed = حصہ ڈریگ نہیں کیا جا سکا: { $error }
drag-pages-failed = صفحات ڈریگ نہیں کیے جا سکے: { $error }
drag-start-failed = ڈریگ کرنا شروع نہیں ہو سکا۔
drag-file-pages = صفحات
drag-file-one-page = { $name } (صفحہ { $page })
drag-file-page-range = { $name } (صفحات { $first }–{ $last })
drag-file-image = تصویر
drop-pdf-title = اس دستاویز میں شامل کریں؟
drop-pdf-body = “{ $name }” کو اس دستاویز کے آخر میں شامل کریں، یا اسے الگ ونڈو میں کھولیں؟
drop-pdfs-body = { $count ->
    [one] اس PDF فائل کو اس دستاویز کے آخر میں شامل کریں، یا اسے الگ ونڈو میں کھولیں؟
   *[other] ان { $count } PDF فائلوں کو اس دستاویز کے آخر میں شامل کریں، یا انہیں الگ الگ ونڈوز میں کھولیں؟
}
drop-pdf-add = آخر میں شامل کریں
drop-pdf-open = الگ سے کھولیں

## PDF window

pdf-opening = کھل رہا ہے…
pdf-open-failed = prev یہ دستاویز نہیں کھول سکتا
pdf-no-pages = دستاویز میں کوئی صفحہ نہیں ہے۔
pdf-document-closed = دستاویز بند ہو گئی
pdf-keep-original-failed = اصل ورژن نہیں رکھا جا سکا: { $error }
pdf-save-failed = محفوظ نہیں کیا جا سکا: { $error }
pdf-nothing-to-paste = چسپاں کرنے کے لیے کچھ نہیں ہے۔
pdf-pasting-stopped = چسپاں کرنا رک گیا
pdf-file-dialog-failed = فائل ڈائیلاگ نہیں دکھایا جا سکا: { $error }
pdf-bookmarks-no-home = بک مارکس محفوظ نہیں کیے جا سکتے: HOME سیٹ نہیں ہے
pdf-bookmarks-save-failed = بک مارکس محفوظ نہیں کیے جا سکے: { $error }
pdf-bookmark-page = صفحہ { $page }

pdf-password-protected = “{ $name }” پاس ورڈ سے محفوظ ہے
pdf-password = پاس ورڈ
pdf-password-wrong = غلط پاس ورڈ۔ دوبارہ کوشش کریں۔
pdf-unlock = غیر مقفل کریں

pdf-sidebar = سائڈ بار
pdf-page-of = / { $count }
pdf-zoom-out = زوم آؤٹ
pdf-zoom-in = زوم ان
pdf-zoom-percent = { $percent }%
pdf-fit-page = صفحہ فٹ کریں
pdf-fit-width = چوڑائی فٹ کریں
pdf-actual-size = اصل سائز
pdf-view-continuous = مسلسل اسکرول
pdf-view-single-page = واحد صفحہ
pdf-view-two-pages = دو صفحات
pdf-undo = کالعدم کریں
pdf-redo = دوبارہ کریں
pdf-rotate-left = بائیں گھمائیں
pdf-rotate-right = دائیں گھمائیں
pdf-inspector = انسپکٹر
pdf-markup = مارک اپ
pdf-page-colors = صفحے کے رنگ
pdf-page-colors-original = اصل
pdf-page-colors-paper = کاغذ
pdf-page-colors-dark = گہرا
pdf-export = برآمد کریں
pdf-settings = ترتیبات

pdf-search = تلاش کریں
pdf-search-not-found = نہیں ملا
pdf-searching = تلاش جاری ہے…
pdf-search-match = { $total } میں سے { $current }
pdf-search-match-more = { $total }+ میں سے { $current }

pdf-inspector-file = فائل
pdf-inspector-document = دستاویز
pdf-inspector-pages = صفحات
pdf-inspector-title = عنوان
pdf-inspector-author = مصنف
pdf-inspector-subject = موضوع
pdf-inspector-keywords = کلیدی الفاظ
pdf-inspector-created = تخلیق کی تاریخ
pdf-inspector-modified = ترمیم کی تاریخ
pdf-inspector-application = ایپلیکیشن
pdf-inspector-producer = PDF پروڈیوسر
pdf-inspector-version = ورژن
pdf-inspector-security = سیکیورٹی
pdf-inspector-not-encrypted = خفیہ کردہ نہیں
pdf-inspector-encrypted = خفیہ کردہ ({ $method })
pdf-inspector-page-count = { $count ->
    [one] { $count } صفحہ
   *[other] { $count } صفحات
}
pdf-inspector-page-size = صفحے کا سائز
pdf-inspector-page-size-value = { $width_mm } × { $height_mm } ملی میٹر ({ $width_in } × { $height_in } انچ)
pdf-loading = لوڈ ہو رہا ہے…

pdf-tab-pages = صفحات
pdf-tab-contents = فہرست مضامین
pdf-tab-notes = نمایاں کاریاں اور نوٹس
pdf-tab-bookmarks = بک مارکس
pdf-tab-search = تلاش کے نتائج
pdf-search-results-hint = تمام نتائج یہاں دیکھنے کے لیے دستاویز میں تلاش کریں۔
pdf-no-outline = کوئی فہرست مضامین نہیں
pdf-no-outline-detail = اس دستاویز میں کوئی آؤٹ لائن نہیں ہے۔
pdf-no-bookmarks = کوئی بک مارک نہیں
pdf-no-bookmarks-detail = کسی صفحے کو بک مارک کرنے کے لیے { $keys } دبائیں۔
pdf-no-bookmarks-detail-unbound = بک مارک کیے گئے صفحات یہاں دکھائی دیتے ہیں۔
pdf-remove-bookmark = بک مارک ہٹائیں

## Page editing

pages-menu = صفحات
pages-insert-blank = خالی صفحہ داخل کریں
pages-insert-file = فائل سے داخل کریں…
pages-copy = { $count ->
    [one] صفحہ کاپی کریں
   *[other] صفحات کاپی کریں
}
pages-paste = { $count ->
    [one] صفحہ چسپاں کریں
   *[other] { $count } صفحات چسپاں کریں
}
pages-crop = انتخاب تک تراشیں
pages-select-all = تمام صفحات منتخب کریں
pages-delete = { $count ->
    [one] صفحہ حذف کریں
   *[other] صفحات حذف کریں
}
pages-apply-redactions = پوشیدگیاں لاگو کریں…
pages-no-copied = چسپاں کرنے کے لیے کوئی کاپی شدہ صفحات نہیں ہیں۔
pages-copied = { $count ->
    [one] { $count } صفحہ کاپی ہو گیا۔
   *[other] { $count } صفحات کاپی ہو گئے۔
}
pages-copy-failed = صفحات کاپی نہیں کیے جا سکے: { $error }
pages-reading-stopped = پڑھنا رک گیا
pages-image-unreadable = ایسی تصویر نہیں جسے prev پڑھ سکے
pages-read-failed = فائل پڑھی نہیں جا سکی: { $error }
pages-at-least-one = دستاویز میں کم از کم ایک صفحہ ہونا ضروری ہے۔
pages-crop-needs-area = پہلے مستطیل انتخاب کے ٹول سے کوئی حصہ منتخب کریں۔
pages-change-failed = صفحات تبدیل نہیں کیے جا سکے: { $error }
pages-no-redactions = لاگو کرنے کے لیے کوئی پوشیدگی نہیں تھی۔
pages-redactions-applied = { $count ->
    [one] { $count } پوشیدگی لاگو ہو گئی۔
   *[other] { $count } پوشیدگیاں لاگو ہو گئیں۔
}
pages-forget-versions-failed = پچھلے ورژن حذف نہیں کیے جا سکے: { $error }
pages-redact-title = پوشیدگیاں لاگو کریں؟
pages-redact-body = { $count ->
    [one] نشان کے نیچے موجود متن، تصاویر اور ڈرائنگز دستاویز سے ہمیشہ کے لیے ہٹا دی جاتی ہیں، اور نشان سیاہ خانہ بن جاتا ہے۔ اسے کالعدم نہیں کیا جا سکتا، اور اس فائل کے وہ پچھلے ورژن حذف ہو جاتے ہیں جو prev رکھتا ہے۔
   *[other] { $count } نشانات کے نیچے موجود متن، تصاویر اور ڈرائنگز دستاویز سے ہمیشہ کے لیے ہٹا دی جاتی ہیں، اور نشانات سیاہ خانے بن جاتے ہیں۔ اسے کالعدم نہیں کیا جا سکتا، اور اس فائل کے وہ پچھلے ورژن حذف ہو جاتے ہیں جو prev رکھتا ہے۔
}
pages-redact-apply = لاگو کریں

## PDF export

pages-export-title = برآمد کریں
pages-export-format = فارمیٹ
pages-export-reduce = فائل کا سائز کم کریں (تصاویر 150 dpi پر)
pages-export-flatten = تشریحات اور فارم فیلڈز کو صفحات میں ضم کریں
pages-export-flatten-detail = مارک اپ اور پُر کیے گئے فیلڈز صفحات کا حصہ بن جاتے ہیں اور ان میں مزید ترمیم نہیں کی جا سکتی۔ پوشیدگی کے جو نشانات ابھی لاگو نہیں ہوئے وہ شامل نہیں کیے جاتے۔
pages-export-encrypt = پاس ورڈ سے خفیہ کریں
pages-export-password = پاس ورڈ
pages-export-verify-password = پاس ورڈ کی تصدیق کریں
pages-export-resolution = ریزولوشن
pages-export-dpi = { $dpi } dpi
pages-export-quality = معیار
pages-export-quality-low = کم
pages-export-quality-medium = درمیانہ
pages-export-quality-high = اعلیٰ
pages-export-quality-best = بہترین
pages-export-one-file = تمام صفحات ایک ہی فائل میں جاتے ہیں۔
pages-export-file-per-page = ہر صفحہ الگ فائل کے طور پر محفوظ ہوتا ہے، جس کا نام آپ کے منتخب کردہ نام کے بعد نمبر لگا کر رکھا جاتا ہے۔
pages-export-selected-only = { $count ->
    [one] صرف منتخب صفحہ
   *[other] صرف { $count } منتخب صفحات
}
pages-export-choose = برآمد کریں…
pages-export-no-password = پاس ورڈ درج کریں۔
pages-export-password-mismatch = پاس ورڈ مماثل نہیں ہیں۔
pages-export-file-name = { $name } (برآمد شدہ)
pages-export-untitled = دستاویز
pages-export-same-file = نئی فائل میں برآمد کریں؛ یہ دستاویز خود بخود محفوظ ہوتی ہے۔
pages-export-exporting = “{ $name }” برآمد کیا جا رہا ہے…
pages-export-done = “{ $name }” برآمد ہو گیا۔
pages-export-done-images = { $count ->
    [one] { $count } تصویر برآمد ہو گئی۔
   *[other] { $count } تصاویر برآمد ہو گئیں۔
}
pages-export-failed = برآمد نہیں کیا جا سکا: { $error }
pages-export-stopped = برآمد کرنا رک گیا

## Start window

app-start-hint = کوئی PDF، تصویر، SVG یا Markdown فائل کھولیں یا یہاں ڈراپ کریں۔
app-start-open = کھولیں…
tab-new = نیا ٹیب
tab-close = ٹیب بند کریں
tab-next = اگلا ٹیب
tab-previous = پچھلا ٹیب
tab-to-window = ٹیب نئی ونڈو میں لے جائیں
tab-merge-windows = تمام ونڈوز یکجا کریں
tab-menu = ٹیب کے اختیارات
split-view = منقسم منظر
split-link-scrolling = اسکرول جوڑیں
split-other-side = دوسری طرف جائیں
app-recent = حالیہ فائلیں
app-recent-clear = صاف کریں
app-title-dev = { $title } (ڈیولپمنٹ)
app-viewer-missing = { $kind }: یہ ویوئر ابھی تیار نہیں ہوا۔
app-cannot-open = prev اس قسم کی فائل نہیں کھول سکتا۔
app-cannot-read = prev یہ فائل نہیں پڑھ سکتا: { $error }
app-kind-pdf = PDF دستاویز
app-kind-image = { $format } تصویر
app-kind-svg = SVG ڈرائنگ
app-kind-markdown = Markdown دستاویز
app-kind-text = ٹیکسٹ فائل
app-file-dialog-failed = فائل ڈائیلاگ نہیں دکھایا جا سکا: { $error }

## Actions

action-open = کھولیں
action-settings = ترتیبات

## Toolbar

app-toolbar-keep-shown = ٹول بار دکھاتے رہیں
app-toolbar-auto-hide = پوائنٹر ہٹنے پر ٹول بار چھپائیں
app-toolbar-more = مزید

## File facts

app-fact-name = نام
app-fact-folder = فولڈر
app-fact-size = سائز
app-fact-modified = ترمیم کی تاریخ
app-size-bytes = { $count } بائٹس
app-size-kb = { $size } KB
app-size-mb = { $size } MB
app-size-gb = { $size } GB
app-size-tb = { $size } TB

## Links and clipboard

app-link-invalid = غلط لنک { $uri }: { $error }
app-link-open-failed = { $uri } نہیں کھولا جا سکا: { $error }
app-paste-needs-wl-clipboard = تصاویر چسپاں کرنے کے لیے wl-clipboard انسٹال کریں
app-copy-needs-wl-clipboard = تصاویر کاپی کرنے کے لیے wl-clipboard انسٹال کریں
app-copy-no-pixels = اس حصے میں کوئی پکسل نہیں
app-copy-no-input = wl-copy کو کوئی ان پٹ نہیں ملا
app-copy-failed = wl-copy ناکام ہو گیا
app-clipboard-open-failed = کلپ بورڈ نہیں کھولا جا سکا: { $error }
app-copy-image-failed = تصویر کاپی نہیں کی جا سکی: { $error }

## Printing

print-failed = پرنٹ نہیں کیا جا سکا: { $error }
print-stopped = پرنٹنگ رک گئی
print-unavailable = اس سسٹم پر ابھی پرنٹنگ دستیاب نہیں ہے۔
print-no-window = پرنٹ نہیں کیا جا سکا: پرنٹ ڈائیلاگ دکھانے کے لیے کوئی ونڈو نہیں
print-dialog-failed = پرنٹ ڈائیلاگ نہیں دکھایا جا سکا: { $error }
print-job-not-started = پرنٹر نے کام شروع نہیں کیا
print-printer-stopped = پرنٹر رک گیا
print-no-dialog = پرنٹ کرنے کے لیے ڈیسک ٹاپ کا پرنٹ ڈائیلاگ درکار ہے، جو xdg-desktop-portal-gtk جیسے XDG ڈیسک ٹاپ پورٹل کے ساتھ آتا ہے۔
print-no-cups = صرف فائل میں پرنٹ کرنا کام کرتا ہے: پرنٹرز کو CUPS درکار ہے، جو انسٹال نہیں ہے۔
print-cups-stopped = جب تک پرنٹنگ سروس CUPS نہیں چل رہی، صرف فائل میں پرنٹ کرنا کام کرتا ہے۔
print-no-printer = کوئی پرنٹر سیٹ اپ نہیں ہے، اس لیے صرف فائل میں پرنٹ کرنا کام کرتا ہے۔ پرنٹر کی سیٹنگز میں یا localhost:631 پر ایک شامل کریں۔
print-not-set-up = { $printer } نیٹ ورک پر ملا لیکن سیٹ اپ نہیں ہے، اس لیے ممکن ہے پرنٹ ڈائیلاگ اس تک نہ پہنچ سکے۔ اسے پرنٹر کی سیٹنگز میں یا localhost:631 پر شامل کریں۔

## File dialogs

dialog-open = کھولیں
dialog-filter-all = تمام معاون فائلیں
dialog-filter-pdf = PDF دستاویزات
dialog-filter-images = تصاویر
dialog-filter-svg = SVG ڈرائنگز
dialog-filter-markdown = Markdown
dialog-filter-text = ٹیکسٹ فائلیں
dialog-choose-signatures = دستخطوں کا فولڈر منتخب کریں
dialog-choose-versions = ورژن ہسٹری کا فولڈر منتخب کریں
dialog-choose-bookmarks = بک مارکس کی فائل منتخب کریں
dialog-choose-picture = ایک تصویر منتخب کریں

## Command line

usage-help =
    استعمال: prev [FILE]...
             prev --mcp

    PDF اور تصاویر دیکھیں اور ان میں ترمیم کریں۔ فائلیں چلتے ہوئے prev کی
    ونڈوز میں کھلتی ہیں، جو ضرورت ہو تو شروع ہو جاتا ہے۔

    اختیارات:
      -h, --help     یہ مدد دکھائیں
      -V, --version  ورژن دکھائیں
          --mcp      stdin اور stdout پر MCP فراہم کریں، تاکہ AI ایجنٹ چلتے ہوئے
                     prev کو کنٹرول کر سکیں

## Settings, continued

settings-language = زبان
settings-language-system = سسٹم ڈیفالٹ: { $language }
settings-input-language = ان پٹ زبان
settings-input-language-system = کی بورڈ لے آؤٹ کے مطابق
settings-input-language-note = طے کرتا ہے کہ خالی ٹیکسٹ فیلڈ کس طرف سے شروع ہو۔ آپ جو متن ٹائپ کرتے ہیں وہ اپنی سمت برقرار رکھتا ہے۔
settings-remember = فائلیں اور جگہیں یاد رکھیں
settings-remember-note = ابتدائی ونڈو حالیہ فائلیں دکھاتی ہے اور PDF وہیں کھلتی ہے جہاں آپ نے چھوڑی تھی۔ اسے بند کرنے سے سب بھلا دی جاتی ہیں۔
# The section for scanned PDFs: pages that are pictures of paper.
settings-scans = اسکین
settings-recognize = اسکین میں متن پہچانیں
settings-recognize-note = اسکین شدہ PDF میں الفاظ ڈھونڈتا ہے تاکہ آپ انہیں تلاش، منتخب، کاپی اور نمایاں کر سکیں۔ یہ اسی کمپیوٹر پر ہوتا ہے اور آپ کی فائلیں ویسی ہی رہتی ہیں۔
# $languages names one or two languages, such as "עברית, English"; $size is
# a file size such as "5.1 MB".
settings-recognize-download = اسے آن کرنے سے { $languages } ڈاؤن لوڈ ہوگی: { $size }۔
# How much of a language is downloaded, such as "1.2 MB of 4.1 MB".
settings-recognize-progress = { $size } میں سے { $done }
settings-recognize-waiting = { $size }، ڈاؤن لوڈ کا انتظار ہے
# Shown when every language was removed.
settings-recognize-none = متن پہچاننے کے لیے کوئی زبان شامل کریں۔
settings-recognize-add = زبان شامل کریں…
settings-recognize-remove = { $language } ہٹائیں
settings-recognize-retry = دوبارہ کوشش کریں
# $detail is what the network or the system says, such as "timeout".
settings-recognize-failed = ڈاؤن لوڈ نہیں ہو سکا: { $detail }
settings-recognize-unsaved = محفوظ نہیں ہو سکا: { $detail }
settings-recognize-mismatch = ڈاؤن لوڈ کی گئی فائل وہ نہیں جس کی prev کو توقع ہے، اس لیے اسے حذف کر دیا گیا۔
settings-text-editor = ٹیکسٹ ایڈیٹر
settings-editor-font-system = سسٹم کا یکساں چوڑائی والا فونٹ
settings-vim = Vim موشنز
settings-vim-note = vim کے موڈز اور کمانڈز سے ترمیم کریں: Esc سے نارمل موڈ، i سے ٹائپ کریں، ‎:w سے محفوظ کریں۔
settings-update-held = اپ ڈیٹ اس وقت تک رکے گی جب تک مارک اپ برآمد نہ ہو یا اس کی ونڈو بند نہ ہو۔

settings-appearance-system = سسٹم
settings-appearance-light = روشن
settings-appearance-dark = تاریک
settings-fonts = فونٹ
settings-document-font = Markdown
settings-document-font-note = Markdown دستاویزات کا متن۔
settings-document-font-default = طے شدہ
settings-raw-font = خام متن
settings-raw-font-note = کوڈ بلاک، سطر کے اندر کوڈ، ٹیکسٹ فائلیں اور Markdown کا سورس۔ صرف یکساں چوڑائی والے فونٹ دکھائے جاتے ہیں۔
settings-system-accent = سسٹم کا ایکسنٹ رنگ استعمال کریں
settings-omarchy-note = رنگ “{ $theme }” کے ایکسنٹ رنگ سے بنائے جاتے ہیں۔
settings-system-accent-note = رنگ سسٹم کے ایکسنٹ رنگ سے بنائے جاتے ہیں۔
settings-system-accent-none = سسٹم میں کوئی ایکسنٹ رنگ نہیں ہے، اس لیے prev نیچے منتخب کیا گیا رنگ استعمال کرتا ہے۔
settings-accent-chosen-note = رنگ نیچے منتخب کیے گئے رنگ سے بنائے جاتے ہیں۔
settings-auto-hide = پوائنٹر ہٹنے پر ٹول بار چھپائیں
settings-auto-hide-note = ٹول بار دستاویز کے اوپر تیرتا ہے اور جب پوائنٹر ونڈو سے باہر ہو تو کھسک کر ہٹ جاتا ہے۔
settings-animations = اینیمیشنز
settings-animations-note = کھسکتی بارز اور پینلز، پھیلتے ڈائیلاگز اور لچکدار بٹن۔
settings-animations-reduced = جب سسٹم کم حرکت کا تقاضا کرے تو بند رہتی ہیں۔
settings-corner-radius = کونوں کی گولائی
settings-corner-radius-note = ڈائیلاگز اور تیرتے ٹول بار کے لیے۔
settings-corner-radius-value = { $radius } پکسل
settings-overlay = اوورلے کی شفافیت
settings-overlay-note = تیرتے ٹول بار میں سے صفحہ کتنا نظر آئے۔
settings-overlay-value = { $percent }%
settings-storage-signatures = دستخطوں کا فولڈر
settings-storage-versions = ورژن ہسٹری کا فولڈر
settings-storage-bookmarks = بک مارکس کی فائل
settings-storage-apply = لاگو کریں
settings-storage-choose = منتخب کریں…
settings-storage-note = پرانی جگہ پر پہلے سے رکھی گئی فائلیں وہیں رہتی ہیں؛ انہیں استعمال کرتے رہنے کے لیے نئی جگہ منتقل کریں۔ prev ایپ کی ترتیبات { $file } میں محفوظ ہوتی ہیں۔
settings-save-failed = ترتیبات محفوظ نہیں کی جا سکیں: { $error }
settings-no-location = ترتیبات کا کوئی مقام نہیں: HOME سیٹ نہیں ہے
settings-full-path = پورا پاتھ استعمال کریں، جیسے ~/Documents/prev۔
settings-path-is-folder = { $path } فولڈر ہے، فائل نہیں۔
settings-folder-missing = { $path } نام کا کوئی فولڈر نہیں ہے۔ پہلے اسے بنائیں، یا کوئی فولڈر منتخب کریں۔
settings-path-is-file = { $path } فائل ہے، فولڈر نہیں۔
settings-cannot-write = prev { $path } میں نہیں لکھ سکتا: { $error }۔

## Export dialog

export-title = برآمد کریں
export-format = فارمیٹ
export-quality = معیار
export-size = سائز
export-choose = برآمد کریں…
export-menu-export = برآمد کریں…
export-menu-print = پرنٹ کریں…
export-format-webp = WebP (بغیر نقصان)
export-format-unknown = تصویر
export-quality-low = کم
export-quality-medium = درمیانہ
export-quality-high = اعلیٰ
export-quality-best = بہترین
export-size-actual = اصل سائز
export-size-scale = { $scale }×
export-size-pixels = { $width } × { $height } پکسلز
export-dialog-failed = محفوظ کرنے کا ڈائیلاگ نہیں دکھایا جا سکا: { $error }
export-done = { $path } برآمد ہو گیا
export-failed = برآمد نہیں کیا جا سکا: { $error }
export-stopped = برآمد کرنا رک گیا

## Image window

image-marked-no-edit = مارک اپ والی تصاویر میں ترمیم نہیں کی جا سکتی۔ مارک اپ رکھنے کے لیے برآمد کریں، یا اسے حذف کر کے مارک اپ بار بند کریں۔

image-loading-stopped = لوڈ ہونا رک گیا
image-reverting-stopped = بحال کرنا رک گیا
image-rendering-stopped = رینڈر کرنا رک گیا
image-saving-stopped = محفوظ کرنا رک گیا
image-markup-stopped = مارک اپ رک گیا
image-no-version-store = ورژن رکھنے کی کوئی جگہ نہیں
image-revert-failed = بحال نہیں کیا جا سکا: { $error }
image-read-failed = { $path } پڑھا نہیں جا سکا: { $error }
image-keep-original-failed = اصل ورژن نہیں رکھا جا سکا: { $error }
image-save-failed = { $path } محفوظ نہیں کیا جا سکا: { $error }
image-markup-start-failed = مارک اپ شروع نہیں ہو سکا: { $error }
image-cannot-edit = اینیمیشنز اور SVG ڈرائنگز میں ترمیم نہیں کی جا سکتی۔
image-cannot-mark-up = اینیمیشنز اور SVG ڈرائنگز پر مارک اپ نہیں کیا جا سکتا۔
image-mark-up-wait = ترمیم مکمل ہونے کا انتظار کریں، پھر مارک اپ کریں۔
image-crop-needs-selection = پہلے ڈریگ کر کے انتخاب کریں (انتخاب کا ٹول)، پھر تراشیں۔
image-size-needed = چوڑائی اور اونچائی پکسلز میں درج کریں۔
image-cannot-save-format = “{ $name }” میں تبدیلیاں اس کے فارمیٹ میں محفوظ نہیں کی جا سکتیں۔ برآمد ({ $keys }) استعمال کریں۔
image-cannot-save-format-unbound = “{ $name }” میں تبدیلیاں اس کے فارمیٹ میں محفوظ نہیں کی جا سکتیں۔ برآمد استعمال کریں۔
image-cannot-export-animation = اینیمیشنز ابھی برآمد نہیں کی جا سکتیں۔
image-drop-pages = صفحات کسی دستاویز پر ڈراپ کیے جا سکتے ہیں۔
image-drag-failed = ڈریگ کرنا شروع نہیں ہو سکا۔
image-picture-save-failed = تصویر آپ کے ڈاؤن لوڈز فولڈر میں محفوظ نہیں کی جا سکی۔
image-open-failed = prev یہ تصویر نہیں کھول سکتا
image-opening = کھل رہا ہے…
image-name-mismatch-title = نام فارمیٹ سے مماثل نہیں ہے
image-name-mismatch = “{ $name }” بطور { $format } فائل محفوظ ہو گی، لیکن اس کا نام .{ $extension } پر ختم ہوتا ہے۔ ہو سکتا ہے دوسری ایپس اسے نہ کھول سکیں۔
image-name-mismatch-no-extension = “{ $name }” بطور { $format } فائل محفوظ ہو گی، لیکن اس کے نام میں کوئی ایکسٹینشن نہیں ہے۔ ہو سکتا ہے دوسری ایپس اسے نہ کھول سکیں۔
image-choose-again = دوبارہ منتخب کریں
image-save-as-is = جوں کا توں محفوظ کریں
image-dimensions = { $width } × { $height }
image-frame-position = فریم { $current } از { $total }
image-position = { $total } میں سے { $current }
image-edited = ترمیم شدہ
image-sidebar = سائڈ بار
image-zoom-out = زوم آؤٹ
image-zoom-in = زوم ان
image-zoom = { $percent }%
image-fit = ونڈو میں فٹ کریں
image-actual-size = اصل سائز
image-undo = کالعدم کریں
image-redo = دوبارہ کریں
image-rotate-left = بائیں گھمائیں
image-rotate-right = دائیں گھمائیں
image-flip-horizontal = افقی پلٹیں
image-flip-vertical = عمودی پلٹیں
image-select = مستطیل انتخاب
image-crop = انتخاب تک تراشیں
image-adjust-size-tool = سائز ایڈجسٹ کریں
image-adjust-color-tool = رنگ ایڈجسٹ کریں
image-inspector = انسپکٹر
image-markup = مارک اپ
image-export = برآمد کریں
image-settings = ترتیبات
image-adjust-color = رنگ ایڈجسٹ کریں
image-adjust-size = سائز ایڈجسٹ کریں
image-exposure = ایکسپوژر
image-contrast = کنٹراسٹ
image-saturation = سیچوریشن
image-temperature = درجۂ حرارت
image-tint = رنگت
image-sepia = سیپیا
image-sharpness = شارپنیس
image-levels = لیولز
image-black-point = سیاہ نقطہ
image-midtones = درمیانی ٹونز
image-white-point = سفید نقطہ
image-reset-all = سب ری سیٹ کریں
image-current-size = موجودہ سائز: { $width } × { $height } پکسلز
image-width = چوڑائی
image-height = اونچائی
image-scale-proportionally = تناسب کے ساتھ اسکیل کریں
image-resize = سائز تبدیل کریں
image-inspector-loading = لوڈ ہو رہا ہے…
image-file = فائل
image-format = فارمیٹ
image-dimensions-label = ابعاد
image-pixels = { $width } × { $height } پکسلز
image-no-camera = کیمرے کی کوئی معلومات نہیں۔
image-location = مقام
image-remove-location = مقام کی معلومات ہٹائیں
image-no-location = مقام کی کوئی معلومات نہیں۔
image-keywords-description = کلیدی الفاظ اور تفصیل
image-keywords-hint = کلیدی الفاظ، کوما سے الگ کیے ہوئے
image-description = تفصیل
image-keywords-unsupported = کلیدی الفاظ JPEG، PNG اور WebP فائلوں میں محفوظ کیے جا سکتے ہیں۔
image-revert-to = کسی ورژن پر بحال کریں
image-no-versions = کوئی پچھلا ورژن نہیں۔
image-revert = بحال کریں
image-size-kb = { $size } KB
image-size-mb = { $size } MB
image-close-title = مارک اپ برآمد کیے بغیر بند کریں؟
image-close-body = { $count ->
    [one] تصویر پر مارک اپ صرف اس وقت تک رہتا ہے جب تک اس کی ونڈو کھلی ہو۔ اسے رکھنے کے لیے تصویر برآمد کریں: مارک اپ اس کاپی میں شامل ہو جاتا ہے جو آپ محفوظ کرتے ہیں۔
   *[other] تصاویر پر مارک اپ صرف اس وقت تک رہتا ہے جب تک ان کی ونڈو کھلی ہو۔ اسے رکھنے کے لیے ہر تصویر برآمد کریں: مارک اپ اس کاپی میں شامل ہو جاتا ہے جو آپ محفوظ کرتے ہیں۔
}
image-close-anyway = پھر بھی بند کریں

## Markdown

markdown-reading-stopped = پڑھنا رک گیا
markdown-read-failed = prev یہ فائل نہیں پڑھ سکتا
markdown-draw-failed = دستاویز رینڈر نہیں کی جا سکی
markdown-export-size = پوری دستاویز، { $width } × { $height } پکسلز
markdown-not-found = نہیں ملا
markdown-match = { $total } میں سے { $current }
markdown-search = تلاش کریں
markdown-smaller-text = چھوٹا متن
markdown-larger-text = بڑا متن
markdown-zoom = { $percent }%
markdown-actual-size = اصل سائز
markdown-limit-width = متن کی چوڑائی محدود کریں
markdown-edit-source = سورس میں ترمیم کریں
# The bar over text selected in the document: inline code, and text with its styles taken off.
markdown-format-code = کوڈ
markdown-format-plain = سادہ متن
# The selection's link, its address and taking it off; then what the selected paragraphs become.
markdown-format-link = لنک
markdown-format-link-address = لنک کا پتا
markdown-format-unlink = لنک ہٹائیں
markdown-format-body = عام متن
markdown-format-heading = سرخی { $level }
markdown-format-bullets = نکاتی فہرست
markdown-format-numbers = نمبر وار فہرست
markdown-format-tasks = کاموں کی فہرست
markdown-format-quote = اقتباس
markdown-format-code-block = کوڈ بلاک
markdown-format-rule = افقی لکیر
markdown-link-go = جائیں
markdown-table-insert = جدول داخل کریں
markdown-table-row = قطار
markdown-table-row-above = اوپر قطار داخل کریں
markdown-table-row-below = نیچے قطار داخل کریں
markdown-table-row-delete = قطار حذف کریں
markdown-table-column = کالم
markdown-table-column-left = بائیں کالم داخل کریں
markdown-table-column-right = دائیں کالم داخل کریں
markdown-table-column-delete = کالم حذف کریں
markdown-table-align-left = بائیں سیدھ
markdown-table-align-center = درمیان میں سیدھ
markdown-table-align-right = دائیں سیدھ
markdown-table-delete = جدول حذف کریں
markdown-image-insert = تصویر شامل کریں
markdown-image-description = تفصیل
markdown-image-edit = تصویر میں ترمیم کریں
markdown-image-replace = دوسری تصویر منتخب کریں
markdown-image-delete = تصویر حذف کریں
markdown-inspector = انسپکٹر
markdown-export = برآمد کریں
markdown-settings = ترتیبات
markdown-file = فائل
markdown-document = دستاویز
markdown-words = الفاظ
markdown-lines = سطریں
markdown-pictures = تصاویر
markdown-pictures-allow = تصاویر دکھائیں…

## Text editor

editor-text = متن
editor-position = سطر { $line }، کالم { $column }
editor-vim-normal = NORMAL
editor-vim-insert = INSERT
editor-vim-visual = VISUAL
editor-vim-visual-line = VISUAL LINE
editor-vim-unknown = ایڈیٹر کی کمانڈ نہیں: { $command }
editor-vim-not-found = نہیں ملا: { $text }
editor-too-large = یہ فائل بطور متن کھولنے کے لیے بہت بڑی ہے۔
editor-changed-elsewhere = کسی دوسری ایپ نے یہ فائل بدل دی ہے۔ محفوظ ہونے پر آپ کی ترامیم اس کے متن کی جگہ لے لیں گی؛ اس کا پچھلا متن “کسی ورژن پر بحال کریں” میں رکھا جاتا ہے۔
editor-save-failed = فائل محفوظ نہیں کی جا سکی: { $error }
editor-keep-failed = فائل کا پچھلا ورژن نہیں رکھا جا سکا: { $error }
editor-saving-stopped = محفوظ کرنا رک گیا
editor-revert-to = کسی ورژن پر بحال کریں
editor-no-versions-kept = ابھی کوئی پچھلا ورژن نہیں۔ پہلی ترمیم محفوظ ہونے پر فائل اپنی پہلی حالت میں رکھ لی جاتی ہے۔
editor-revert = بحال کریں
editor-no-versions = ورژن رکھنے کی کوئی جگہ نہیں
editor-revert-failed = بحال نہیں کیا جا سکا: { $error }
editor-reverting-stopped = بحال کرنا رک گیا

## Image details

image-meta-camera = کیمرا
image-meta-exposure = ایکسپوژر
image-meta-image = تصویر
image-meta-make = بنانے والا
image-meta-model = ماڈل
image-meta-lens = لینز
image-meta-exposure-time = ایکسپوژر کا وقت
image-meta-f-number = F نمبر
image-meta-iso = ISO
image-meta-focal-length = فوکل لمبائی
image-meta-exposure-bias = ایکسپوژر بائس
image-meta-flash = فلیش
image-meta-date-taken = تصویر لینے کی تاریخ
image-meta-orientation = سمت بندی
image-meta-color-space = کلر اسپیس
image-meta-software = سافٹ ویئر
image-meta-artist = فنکار
image-meta-copyright = کاپی رائٹ
image-meta-seconds = { $value } سیکنڈ
image-meta-millimeters = { $value } ملی میٹر
image-meta-ev = { $value } EV
image-meta-orientation-value = { $value ->
    [1] عام
    [2] افقی طور پر الٹا ہوا
    [3] 180° گھمایا ہوا
    [4] عمودی طور پر الٹا ہوا
    [5] افقی طور پر الٹا ہوا، 90° گھڑی کی مخالف سمت میں گھمایا ہوا
    [6] 90° گھڑی کی سمت میں گھمایا ہوا
    [7] افقی طور پر الٹا ہوا، 90° گھڑی کی سمت میں گھمایا ہوا
    [8] 90° گھڑی کی مخالف سمت میں گھمایا ہوا
   *[other] نامعلوم ({ $value })
}
image-meta-flash-value = { $fired ->
    [yes] چلا
   *[no] نہیں چلا
}{ $mode ->
    [on] ، لازمی آن
    [off] ، آف
    [auto] ، خودکار
   *[unknown] {""}
}{ $redeye ->
    [yes] ، سرخ آنکھ میں کمی
   *[no] {""}
}
image-meta-color-space-value = { $space ->
    [srgb] sRGB
    [adobe] Adobe RGB
    [uncalibrated] غیر کیلیبریٹڈ
   *[other] دیگر ({ $code })
}

## Errors

error-pdf-open = دستاویز نہیں کھل سکتی: { $detail }
error-pdf-page-out-of-range = صفحہ { $page } موجود نہیں ہے
error-pdf-password-protected = دستاویز پاس ورڈ سے محفوظ ہے؛ اس کے بجائے اسے کھولیں اور اس کے صفحات کاپی کریں
error-pdf-no-pages = نکالنے کے لیے کوئی صفحات نہیں
error-pdf-crop-outside = تراشنے کا حصہ صفحے سے باہر ہے
error-pdf-closed = دستاویز بند ہو گئی
error-pdf-saved-unreadable = محفوظ کی گئی دستاویز اب نہیں کھلتی
error-image-read = فائل نہیں پڑھی جا سکتی: { $detail }
error-image-invalid = تصویر خراب یا غلط ہے: { $detail }
error-image-missing-library = اس فارمیٹ کو کھولنے کے لیے { $library } درکار ہے، جو انسٹال نہیں ہے
error-image-unsupported = { $format } تصاویر ابھی معاون نہیں ہیں
error-image-encode = تصویر انکوڈ نہیں کی جا سکتی: { $detail }
error-exif-malformed = EXIF ڈیٹا خراب ہے
error-settings-read = ترتیبات نہیں پڑھی جا سکتیں: { $detail }
error-settings-invalid = غلط ترتیبات: { $detail }
error-remove-location = مقام نہیں ہٹایا جا سکا: { $error }
error-location-unsupported = مقام کی معلومات JPEG، PNG، WebP اور TIFF فائلوں سے ہٹائی جا سکتی ہیں
error-xmp-unsupported = کلیدی الفاظ اور تفصیلات صرف JPEG، PNG اور WebP فائلوں میں محفوظ کی جا سکتی ہیں

## Formats

format-camera-raw = کیمرا RAW

## The macOS menu bar, named as in macOS's own apps.
menu-about = prev کے بارے میں
menu-privacy = رازداری کی پالیسی
menu-settings = ترتیبات…
menu-services = خدمات
menu-hide = prev چھپائیں
menu-hide-others = دیگر چھپائیں
menu-show-all = سب دکھائیں
menu-quit = prev بند کریں
menu-file = فائل
menu-open = کھولیں…
menu-open-recent = حالیہ کھولیں
menu-clear-recent = مینو صاف کریں
menu-close = ونڈو بند کریں
menu-export = برآمد کریں…
menu-print = پرنٹ کریں…
menu-edit = ترمیم
menu-undo = کالعدم کریں
menu-redo = دوبارہ کریں
menu-cut = کاٹیں
menu-copy = کاپی کریں
menu-paste = چسپاں کریں
menu-select-all = سب منتخب کریں
menu-find = تلاش کریں
menu-find-next = اگلا تلاش کریں
menu-find-previous = پچھلا تلاش کریں
menu-view = منظر
menu-hide-sidebar = سائڈ بار چھپائیں
menu-thumbnails = تھمب نیلز
menu-contents = فہرست مضامین
menu-notes = نمایاں کاریاں اور نوٹس
menu-bookmarks = بک مارکس
menu-search-results = تلاش کے نتائج
menu-zoom-in = زوم ان
menu-zoom-out = زوم آؤٹ
menu-actual-size = اصل سائز
menu-zoom-to-fit = فٹ کرنے کے لیے زوم کریں
menu-inspector = انسپکٹر دکھائیں
menu-slideshow = سلائیڈ شو
menu-full-screen = پوری اسکرین پر جائیں
menu-exit-full-screen = پوری اسکرین سے باہر نکلیں
menu-go = جائیں
menu-next-page = اگلا صفحہ
menu-previous-page = پچھلا صفحہ
menu-go-to-page = صفحے پر جائیں…
menu-back = پیچھے
menu-forward = آگے
menu-bookmark = بک مارک شامل کریں
menu-tools = ٹولز
menu-markup = مارک اپ ٹول بار دکھائیں
menu-rotate-left = بائیں گھمائیں
menu-rotate-right = دائیں گھمائیں
menu-crop = تراشیں
menu-adjust-color = رنگ ایڈجسٹ کریں…
menu-window = ونڈو
menu-minimize = چھوٹا کریں
menu-zoom = زوم
menu-bring-all-to-front = سب کو سامنے لائیں

## Outside control

settings-outside-control = بیرونی کنٹرول
# Settings tabs; Appearance and Storage use settings-appearance and
# settings-storage.
settings-tab-general = عمومی
settings-tab-agents = ایجنٹ
settings-allow-outside-control = بیرونی کنٹرول کی اجازت دیں
settings-allow-outside-control-note = Claude Code جیسے AI ایجنٹ prev --mcp کے ذریعے prev میں آپ کی فائلیں پڑھ اور بدل سکتے ہیں۔ ہر نئے ایجنٹ سے پہلے prev پوچھتا ہے۔
# $agents is a list of agent names, such as claude-code.
settings-allowed-agents = اجازت یافتہ: { $agents }
settings-forget-agents = بھول جائیں
# $agent is the agent's name, such as Claude Code.
agent-prompt-title = کیا { $agent } کو prev کنٹرول کرنے کی اجازت دیں؟
agent-prompt-body = { $agent } آپ کی کھلی فائلیں پڑھنے اور بدلنے کے لیے prev کا بیرونی کنٹرول استعمال کرنا چاہتا ہے۔ آپ بیرونی کنٹرول کو ترتیبات میں بند کر سکتے ہیں۔
agent-prompt-allow = اجازت دیں
agent-prompt-deny = اجازت نہ دیں
settings-ask-before-note = ایجنٹ کے یہ کام کرنے سے پہلے پوچھیں:
settings-ask-reading = فائل پڑھنا
settings-ask-viewing = منظر یا ونڈو بدلنا
settings-ask-marking-up = فائل پر مارک اپ کرنا
settings-ask-editing = فائل میں ترمیم کرنا
settings-ask-signing = فائل پر دستخط کرنا
settings-ask-redacting = پوشیدگیاں لاگو کرنا
settings-ask-exporting = فائل برآمد کرنا
settings-ask-printing = فائل پرنٹ کرنا
# The prompt before an agent's tool runs; $agent is the agent's name,
# such as Claude Code.
agent-ask-read = کیا { $agent } کو یہ فائل پڑھنے دیں؟
agent-ask-view = کیا { $agent } کو منظر بدلنے دیں؟
agent-ask-markup = کیا { $agent } کو اس فائل پر مارک اپ کرنے دیں؟
agent-ask-edit = کیا { $agent } کو اس فائل میں ترمیم کرنے دیں؟
agent-ask-sign = کیا { $agent } کو اس فائل پر دستخط کرنے دیں؟
agent-ask-redact = کیا { $agent } کو پوشیدگیاں لاگو کرنے دیں؟
agent-ask-export = کیا { $agent } کو یہ فائل برآمد کرنے دیں؟
agent-ask-print = کیا { $agent } کو یہ فائل پرنٹ کرنے دیں؟
# $tool is the name of what the agent asks to do, such as Highlight text.
agent-ask-body = { $agent } “{ $tool }” استعمال کرنا چاہتا ہے۔ prev کن باتوں پر پوچھے، یہ ترتیبات میں منتخب کیا جاتا ہے۔
agent-ask-final = اسے کالعدم نہیں کیا جا سکتا۔

## The assistant
settings-tab-assistant = اسسٹنٹ
settings-assistant-note = وہ ماڈل جن سے اسسٹنٹ پینل بات کر سکتا ہے۔ کلیدیں سسٹم کی کی چین میں رکھی جاتی ہیں۔
settings-assistant-none = ابھی کوئی ماڈل نہیں۔ نیچے ایک شامل کریں: مقامی ماڈل، جیسے Ollama کا، اسی کمپیوٹر پر رہتا ہے؛ کلاؤڈ ماڈل کو اپنے فراہم کنندہ سے API کلید درکار ہوتی ہے۔
settings-assistant-in-use = زیرِ استعمال
settings-assistant-use = استعمال کریں
settings-assistant-remove = ہٹائیں
settings-assistant-add = ماڈل شامل کریں
# The menu entry for a server that speaks OpenAI's API.
settings-assistant-compatible = OpenAI سے مطابقت رکھنے والا سرور
# $example is a model name, such as claude-sonnet-5-5.
settings-assistant-model = ماڈل، جیسے { $example }
settings-assistant-key = API کلید
# $example is an address, such as http://localhost:11434.
settings-assistant-address = پتہ، جیسے { $example }
# The menu of how much a local model reads at once.
settings-assistant-context = سیاق
# $thousands is the size in thousands of tokens, such as 32.
settings-assistant-context-size = { $thousands }K ٹوکن
settings-assistant-context-note = زیادہ رکھنے سے اسسٹنٹ ایک چیٹ میں فائل کا زیادہ حصہ پڑھ سکتا ہے، لیکن ماڈل زیادہ میموری لیتا ہے اور شاید آہستہ جواب دے۔
settings-assistant-add-button = شامل کریں
settings-assistant-use-key = جاری رکھیں
# $provider is a cloud provider, such as Anthropic.
settings-assistant-key-where = { $provider } کی سائٹ پر ایک کلید بنائیں اور اسے یہاں پیسٹ کریں۔
settings-assistant-get-key = API کلید حاصل کریں
settings-assistant-key-kept = آپ کی { $provider } کلید سسٹم کی کی چین میں رکھی گئی ہے۔
settings-assistant-change-key = کلید بدلیں
settings-assistant-agree = { $provider } کو بھیجنے کی اجازت دیں
settings-assistant-agree-note = آپ کے پیغامات اور جو کچھ اسسٹنٹ آپ کی دستاویزات سے پڑھتا ہے، وہ { $provider } کو بھیجا جاتا ہے، جو اسے اپنی شرائط کے مطابق سنبھالتا ہے۔
settings-assistant-key-refused = { $provider } نے یہ کلید قبول نہیں کی۔ دیکھیں کہ یہ پوری اور درست اکاؤنٹ سے کاپی کی گئی ہو۔
# $provider is a local server, such as Ollama; $address is where it answered.
settings-assistant-found-at = { $provider } { $address } پر چل رہا ہے۔
settings-assistant-no-server = prev کو اس کمپیوٹر پر کوئی { $provider } چلتا ہوا نہیں ملا۔ اسے شروع کریں، یا نیچے اس کا پتہ دیں۔
settings-assistant-get-server = { $provider } حاصل کریں
settings-assistant-look-again = دوبارہ تلاش کریں
# Shows the address field, to use a server on another computer.
settings-assistant-other-address = دوسرا پتہ استعمال کریں
settings-assistant-looking = ماڈل تلاش کیے جا رہے ہیں…
settings-assistant-found-none = { $provider } میں ابھی کوئی ماڈل نہیں۔ اس کے ذریعے ایک ڈاؤن لوڈ کریں، پھر دوبارہ تلاش کریں۔
settings-assistant-recommended = تجویز کردہ
settings-assistant-uses-tools = ٹولز استعمال کرتا ہے
settings-assistant-sees = تصویریں دیکھتا ہے
settings-assistant-no-tools = ٹولز استعمال نہیں کر سکتا، جن کی اسسٹنٹ کو ضرورت ہے
settings-assistant-added-tag = شامل
settings-assistant-trying = آزمایا جا رہا ہے…
# Opens the provider's page that fixes the problem shown, such as billing.
settings-assistant-fix-it = صفحہ کھولیں
# $model is the model's name.
settings-assistant-added = { $model } نے جواب دیا اور شامل ہو گیا۔
settings-assistant-key-needed = اس ماڈل کو API کلید درکار ہے۔
# $error is what the keychain said.
settings-assistant-key-failed = کلید کی چین میں نہیں رکھی جا سکی: { $error }
assistant-title = اسسٹنٹ
assistant-new-chat = نئی چیٹ
assistant-ask = اس فائل کے بارے میں پوچھیں
assistant-send = بھیجیں
assistant-stop = روکیں
assistant-thinking = سوچ رہا ہے…
# Folded away above a reply: what the model thought before it.
assistant-thoughts = خیالات
assistant-running = چل رہا ہے…
assistant-stopped = روک دیا گیا۔
assistant-compacting = پچھلی چیٹ کا خلاصہ بنایا جا رہا ہے
assistant-compacted = چیٹ اتنی لمبی ہو رہی تھی کہ { $model } اسے ایک ساتھ نہیں پڑھ سکتا، اس لیے اس کے پہلے حصے کا خلاصہ بنایا گیا۔ معاون کچھ صفحات دوبارہ پڑھ سکتا ہے۔
assistant-shortened = چیٹ اتنی لمبی تھی کہ { $model } اسے ایک ساتھ نہیں پڑھ سکتا، اس لیے پہلے کے ٹول نتائج چھوڑ دیے گئے۔ معاون کچھ صفحات دوبارہ پڑھ سکتا ہے۔
assistant-no-model = پہلے ترتیبات میں ایک ماڈل شامل کریں۔
assistant-add-model = اسسٹنٹ کو ایک ماڈل درکار ہے: اپنی API کلید کے ساتھ کلاؤڈ ماڈل، یا مقامی ماڈل۔
assistant-open-settings = ماڈل شامل کریں
# $model is the model's name, such as claude-sonnet-5.
assistant-switched = اب { $model } سے بات ہو رہی ہے۔
assistant-add-another = ماڈل شامل کریں…
# A heading in the model menu for models on this computer; $provider is
# the server, such as Ollama.
assistant-group-local = اس کمپیوٹر پر { $provider }
# A heading for models on another computer; $host is its address, such
# as 192.168.4.61.
assistant-group-remote = { $host } پر { $provider }
# Why the assistant's model did not answer. $model is the model's name,
# such as qwen3.8; $provider is who serves it, such as Anthropic or Ollama.
assistant-problem-context = گفتگو اب اس سے بڑی ہو گئی ہے جتنا { $model } ایک ساتھ پڑھ سکتا ہے۔ نئی چیٹ شروع کریں، یا ایسا ماڈل چنیں جو زیادہ پڑھ سکے۔
assistant-problem-key = { $provider } نے API کلید قبول نہیں کی۔ اسے ترتیبات میں دیکھیں۔
assistant-problem-rate = { $provider } رفتار کم کرنے کو کہہ رہا ہے۔ ذرا دیر بعد دوبارہ کوشش کریں۔
# $message is the provider's own words, untranslated, such as which limit
# was reached and when to try again.
assistant-problem-rate-said = { $provider } رفتار کم کرنے کو کہہ رہا ہے: { $message }
assistant-problem-credit = { $provider } کے مطابق اکاؤنٹ میں کوئی کریڈٹ نہیں۔ نئے اکاؤنٹ کی کلید کام کرنے سے پہلے { $provider } کی سائٹ پر کچھ کریڈٹ خریدنا ضروری ہے؛ پھر دوبارہ کوشش کریں۔
assistant-problem-model = { $provider } کے پاس { $model } نام کا کوئی ماڈل نہیں۔ ترتیبات میں اس کا نام دیکھیں۔
assistant-problem-unavailable = { $provider } مصروف ہے یا اس میں کوئی مسئلہ ہے۔ ذرا دیر بعد دوبارہ کوشش کریں۔
assistant-problem-unreachable = prev، { $provider } تک نہیں پہنچ سکا۔ اپنا کنکشن دیکھیں، یا یہ کہ سرور چل رہا ہے۔
assistant-problem-refused = { $model } نے جواب دینے سے انکار کر دیا۔
# $message is what the provider said, untranslated.
assistant-problem-other = { $model } نے جواب نہیں دیا: { $message }
