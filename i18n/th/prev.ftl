# prev's interface text in Thai (ไทย), translated from i18n/en/prev.ftl.
#
# A first draft, open to further review. Keys, section headings and `{ $name }` values
# stay as in English; only the text after `=` is translated.
#
# Terms used throughout: markup = มาร์กอัป, note = โน้ต, highlight = ไฮไลท์,
# annotation = คำอธิบายประกอบ, redact/redaction = ปกปิดข้อมูล/การปกปิดข้อมูล,
# inspector = ตัวตรวจสอบ, zoom in/out = ซูมเข้า/ซูมออก, bookmark = บุ๊กมาร์ก,
# page = หน้า, export = ส่งออก, revert = ย้อนกลับ, undo/redo = เลิกทำ/ทำซ้ำ.
# Buttons and menu items use the plain verb (บันทึก, ยกเลิก, ปิด), as Windows
# and macOS do in Thai.

## Language

language-name = ไทย

## Common

common-cancel = ยกเลิก
common-close = ปิด
common-save = บันทึก

## Settings

settings-title = การตั้งค่า
settings-appearance = ลักษณะที่ปรากฏ
settings-colors = สี
settings-windows = หน้าต่าง
settings-open-in-tabs = เปิดไฟล์ในแท็บ
settings-open-in-tabs-note = ในหน้าต่างที่คุณใช้อยู่ แทนที่จะเปิดหน้าต่างแยก { $shortcut } เปิดแท็บใหม่ได้ทั้งสองกรณี
settings-default-app = แอปเริ่มต้น
settings-default-app-label = เปิดไฟล์ด้วย prev
settings-default-app-note = ให้ prev เป็นแอปที่เปิดไฟล์ PDF รูปภาพ ภาพวาด SVG และไฟล์ Markdown
settings-default-app-note-windows = Windows ให้เลือกแอปเริ่มต้นได้เฉพาะในการตั้งค่าของ Windows เอง ปุ่มนี้จะเปิดหน้าของ prev ในนั้น
settings-default-app-note-macos = macOS จะขอให้คุณยืนยันทีละประเภท: PDF, PNG, JPEG, HEIC, GIF, TIFF, WebP และ AVIF
settings-default-app-status = { $set } จาก { $total } ประเภทไฟล์เปิดด้วย prev
settings-default-app-button = ตั้งเป็นค่าเริ่มต้น
settings-default-app-button-windows = เปิดการตั้งค่า
settings-default-app-no-entry = ไม่ได้ติดตั้งรายการเดสก์ท็อปของ prev ระบบจึงเปิดไฟล์ด้วย prev ไม่ได้ ติดตั้ง prev จากแพ็กเกจหรือด้วย scripts/install.sh
settings-default-app-no-bundle = เปิด prev จาก prev.app เพื่อตั้งเป็นค่าเริ่มต้น
settings-default-app-failed = ไม่สามารถตั้ง prev เป็นค่าเริ่มต้นได้: { $error }
settings-storage = ที่จัดเก็บ
settings-version = prev { $version } ({ $build })
settings-version-development = prev { $version } (บิลด์สำหรับการพัฒนา, { $build })

## Markup toolbar

markup-tool-select = เลือก
markup-tool-area = การเลือกแบบสี่เหลี่ยม
markup-tool-sketch = ร่างภาพ
markup-tool-draw = วาด
markup-tool-eraser = ยางลบ
markup-eraser-circle = ยางลบวงกลม
markup-eraser-small = เล็ก
markup-eraser-medium = กลาง
markup-eraser-large = ใหญ่
markup-eraser-extra-large = ใหญ่พิเศษ
markup-eraser-stroke = ยางลบทั้งเส้น
markup-tool-shapes = รูปทรง
markup-tool-text-box = กล่องข้อความ
markup-tool-highlight = ไฮไลท์
markup-tool-note = โน้ต
markup-tool-sign = ลงชื่อ
markup-tool-redact = ปกปิดข้อมูล
markup-apply = นำไปใช้
markup-apply-redactions = ใช้การปกปิดข้อมูล
markup-line-style = ลักษณะเส้น
markup-line-color = สีเส้น
markup-fill-color = สีเติม
markup-text-style = ลักษณะข้อความ
markup-text-bold = ตัวหนา
markup-text-italic = ตัวเอียง
markup-text-box-color = สีของกล่อง
markup-delete = ลบ
markup-undo = เลิกทำ
markup-redo = ทำซ้ำ

## Markup menus

markup-shape-rectangle = สี่เหลี่ยมผืนผ้า
markup-shape-rounded-rectangle = สี่เหลี่ยมมุมมน
markup-shape-oval = วงรี
markup-shape-line = เส้น
markup-shape-arrow = ลูกศร
markup-shape-star = ดาว
markup-shape-polygon = รูปหลายเหลี่ยม
markup-shape-speech-bubble = บอลลูนคำพูด
markup-shape-loupe = แว่นขยาย
markup-shape-mask = มาสก์
markup-style-highlight = ไฮไลท์
markup-style-underline = ขีดเส้นใต้
markup-style-strikethrough = ขีดทับ
markup-style-squiggly = เส้นหยัก
markup-menu-color = สี
markup-menu-font = แบบอักษร
markup-menu-size = ขนาด
markup-menu-alignment = การจัดแนว
markup-line-width = { $width } pt
markup-dashed = เส้นประ

## Notes

markup-kind-note = โน้ต
markup-kind-text-box = กล่องข้อความ
markup-kind-stamp = ตราประทับ
markup-kind-redaction = การปกปิดข้อมูล
markup-kind-shape = รูปทรง
markup-note-delete = ลบโน้ต
markup-note-done = เสร็จสิ้น
markup-note-placeholder = พิมพ์โน้ต
markup-notes-empty = ไม่มีไฮไลท์หรือโน้ต
markup-notes-empty-hint = ไฮไลท์ โน้ต และกล่องข้อความจะแสดงที่นี่
markup-notes-page = หน้า { $page }

## Markup errors

markup-change-failed = ไม่สามารถเปลี่ยนแปลงเอกสารได้: { $error }
markup-copy-area-failed = ไม่สามารถคัดลอกพื้นที่ได้: { $error }
markup-document-closed = เอกสารถูกปิดแล้ว
markup-render-area-failed = ไม่สามารถแสดงผลพื้นที่ได้
markup-copy-stopped = การคัดลอกหยุดลง

## Signatures

signature-menu-empty = ยังไม่มีลายเซ็น
signature-delete = ลบลายเซ็น
signature-create = สร้างลายเซ็น…
signature-dialog-title = สร้างลายเซ็น
signature-tab-draw = วาด
signature-tab-type = พิมพ์
signature-tab-image = รูปภาพ
signature-draw-hint = เซ็นชื่อบนเส้นด้วยเมาส์ ปากกา หรือทัชแพด
signature-your-name = ชื่อของคุณ
signature-image-hint = เลือกรูปถ่ายหรือภาพสแกนลายเซ็นของคุณบนกระดาษสีขาว
signature-choose-image = เลือกรูปภาพ…
signature-description = คำอธิบาย เช่น ชื่อเต็มหรือชื่อย่อ
signature-clear = ล้าง
signature-ink = หมึก
signature-thickness = ความหนา
signature-sign-first = เซ็นชื่อก่อน แล้วจึงบันทึก
signature-default-name = ลายเซ็น { $number }
signature-change-failed = ไม่สามารถเปลี่ยนแปลงลายเซ็นได้: { $error }
signature-no-data-folder = ไม่มีโฟลเดอร์ข้อมูล: ไม่ได้ตั้งค่า HOME
signature-removing-stopped = การลบหยุดลง
signature-saving-stopped = การบันทึกหยุดลง
signature-reading-stopped = การอ่านหยุดลง
signature-not-an-image = ไฟล์นั้นไม่ใช่รูปภาพที่ prev อ่านได้
signature-no-frames = รูปภาพไม่มีเฟรม
signature-not-found = ไม่พบลายเซ็นในรูปภาพ

## Dragging

drag-pages-need-document = วางหน้าได้บนเอกสารเท่านั้น
drag-image-unsupported = prev เปิดรูปภาพนี้ไม่ได้
drag-area-failed = ไม่สามารถลากพื้นที่ได้: { $error }
drag-pages-failed = ไม่สามารถลากหน้าได้: { $error }
drag-start-failed = ไม่สามารถเริ่มลากได้
drag-file-pages = หน้า
drag-file-one-page = { $name } (หน้า { $page })
drag-file-page-range = { $name } (หน้า { $first }–{ $last })
drag-file-image = รูปภาพ
drop-pdf-title = เพิ่มลงในเอกสารนี้หรือไม่
drop-pdf-body = จะเพิ่ม “{ $name }” ต่อท้ายเอกสารนี้ หรือเปิดในหน้าต่างแยก
drop-pdfs-body = จะเพิ่ม PDF { $count } ไฟล์นี้ต่อท้ายเอกสารนี้ หรือเปิดแต่ละไฟล์ในหน้าต่างแยก
drop-pdf-add = เพิ่มต่อท้าย
drop-pdf-open = เปิดแยก

## PDF window

pdf-opening = กำลังเปิด…
pdf-open-failed = prev เปิดเอกสารนี้ไม่ได้
pdf-no-pages = เอกสารไม่มีหน้า
pdf-document-closed = เอกสารถูกปิดแล้ว
pdf-keep-original-failed = ไม่สามารถเก็บเวอร์ชันต้นฉบับไว้ได้: { $error }
pdf-save-failed = ไม่สามารถบันทึกได้: { $error }
pdf-nothing-to-paste = ไม่มีอะไรให้วาง
pdf-pasting-stopped = การวางหยุดลง
pdf-file-dialog-failed = ไม่สามารถแสดงกล่องโต้ตอบไฟล์ได้: { $error }
pdf-bookmarks-no-home = บันทึกบุ๊กมาร์กไม่ได้: ไม่ได้ตั้งค่า HOME
pdf-bookmarks-save-failed = ไม่สามารถบันทึกบุ๊กมาร์กได้: { $error }
pdf-bookmark-page = หน้า { $page }

pdf-password-protected = “{ $name }” ได้รับการป้องกันด้วยรหัสผ่าน
pdf-password = รหัสผ่าน
pdf-password-wrong = รหัสผ่านไม่ถูกต้อง ลองอีกครั้ง
pdf-unlock = ปลดล็อก

pdf-sidebar = แถบด้านข้าง
pdf-page-of = จาก { $count }
pdf-zoom-out = ซูมออก
pdf-zoom-in = ซูมเข้า
pdf-zoom-percent = { $percent }%
pdf-fit-page = พอดีหน้า
pdf-fit-width = พอดีความกว้าง
pdf-actual-size = ขนาดจริง
pdf-view-continuous = เลื่อนต่อเนื่อง
pdf-view-single-page = หน้าเดียว
pdf-view-two-pages = สองหน้า
pdf-undo = เลิกทำ
pdf-redo = ทำซ้ำ
pdf-rotate-left = หมุนซ้าย
pdf-rotate-right = หมุนขวา
pdf-inspector = ตัวตรวจสอบ
pdf-markup = มาร์กอัป
pdf-page-colors = สีของหน้า
pdf-page-colors-original = ต้นฉบับ
pdf-page-colors-paper = กระดาษ
pdf-page-colors-dark = มืด
pdf-export = ส่งออก
pdf-settings = การตั้งค่า

pdf-search = ค้นหา
pdf-search-not-found = ไม่พบ
pdf-searching = กำลังค้นหา…
pdf-search-match = { $current } จาก { $total }
pdf-search-match-more = { $current } จาก { $total }+

pdf-inspector-file = ไฟล์
pdf-inspector-document = เอกสาร
pdf-inspector-pages = หน้า
pdf-inspector-title = ชื่อเรื่อง
pdf-inspector-author = ผู้เขียน
pdf-inspector-subject = หัวเรื่อง
pdf-inspector-keywords = คำสำคัญ
pdf-inspector-created = สร้างเมื่อ
pdf-inspector-modified = แก้ไขเมื่อ
pdf-inspector-application = แอปพลิเคชัน
pdf-inspector-producer = ตัวสร้าง PDF
pdf-inspector-version = เวอร์ชัน
pdf-inspector-security = ความปลอดภัย
pdf-inspector-not-encrypted = ไม่ได้เข้ารหัส
pdf-inspector-encrypted = เข้ารหัสแล้ว ({ $method })
pdf-inspector-page-count = { $count ->
   *[other] { $count } หน้า
}
pdf-inspector-page-size = ขนาดหน้า
pdf-inspector-page-size-value = { $width_mm } × { $height_mm } มม. ({ $width_in } × { $height_in } นิ้ว)
pdf-loading = กำลังโหลด…

pdf-tab-pages = หน้า
pdf-tab-contents = สารบัญ
pdf-tab-notes = ไฮไลท์และโน้ต
pdf-tab-bookmarks = บุ๊กมาร์ก
pdf-tab-search = ผลการค้นหา
pdf-search-results-hint = ค้นหาในเอกสารเพื่อดูผลลัพธ์ทั้งหมดที่นี่
pdf-no-outline = ไม่มีสารบัญ
pdf-no-outline-detail = เอกสารนี้ไม่มีโครงร่าง
pdf-no-bookmarks = ไม่มีบุ๊กมาร์ก
pdf-no-bookmarks-detail = กด { $keys } เพื่อบุ๊กมาร์กหน้า
pdf-no-bookmarks-detail-unbound = หน้าที่บุ๊กมาร์กไว้จะแสดงที่นี่
pdf-remove-bookmark = เอาบุ๊กมาร์กออก

## Page editing

pages-menu = หน้า
pages-insert-blank = แทรกหน้าว่าง
pages-insert-file = แทรกจากไฟล์…
pages-copy = { $count ->
   *[other] คัดลอกหน้า
}
pages-paste = { $count ->
   *[other] วาง { $count } หน้า
}
pages-crop = ครอบตัดตามส่วนที่เลือก
pages-select-all = เลือกทุกหน้า
pages-delete = { $count ->
   *[other] ลบหน้า
}
pages-apply-redactions = ใช้การปกปิดข้อมูล…
pages-no-copied = ไม่มีหน้าที่คัดลอกไว้ให้วาง
pages-copied = { $count ->
   *[other] คัดลอก { $count } หน้าแล้ว
}
pages-copy-failed = ไม่สามารถคัดลอกหน้าได้: { $error }
pages-reading-stopped = การอ่านหยุดลง
pages-image-unreadable = ไม่ใช่รูปภาพที่ prev อ่านได้
pages-read-failed = ไม่สามารถอ่านไฟล์ได้: { $error }
pages-at-least-one = เอกสารต้องมีอย่างน้อยหนึ่งหน้า
pages-crop-needs-area = เลือกพื้นที่ด้วยเครื่องมือการเลือกแบบสี่เหลี่ยมก่อน
pages-change-failed = ไม่สามารถเปลี่ยนแปลงหน้าได้: { $error }
pages-no-redactions = ไม่มีการปกปิดข้อมูลให้นำไปใช้
pages-redactions-applied = { $count ->
   *[other] ใช้การปกปิดข้อมูล { $count } รายการแล้ว
}
pages-forget-versions-failed = ไม่สามารถลบเวอร์ชันก่อนหน้าได้: { $error }
pages-redact-title = ใช้การปกปิดข้อมูลหรือไม่
pages-redact-body = { $count ->
   *[other] ข้อความ รูปภาพ และภาพวาดใต้เครื่องหมาย { $count } จุดจะถูกลบออกจากเอกสารอย่างถาวร และเครื่องหมายจะกลายเป็นกล่องสีดำ การดำเนินการนี้เลิกทำไม่ได้ และเวอร์ชันก่อนหน้าของไฟล์นี้ที่ prev เก็บไว้จะถูกลบ
}
pages-redact-apply = นำไปใช้

## PDF export

pages-export-title = ส่งออก
pages-export-format = รูปแบบ
pages-export-reduce = ลดขนาดไฟล์ (รูปภาพที่ 150 dpi)
pages-export-flatten = รวมคำอธิบายประกอบและช่องฟอร์มเข้ากับหน้า
pages-export-flatten-detail = มาร์กอัปและช่องที่กรอกแล้วจะกลายเป็นส่วนหนึ่งของหน้าและแก้ไขไม่ได้อีก เครื่องหมายปกปิดข้อมูลที่ยังไม่ได้นำไปใช้จะไม่ถูกรวมไว้
pages-export-encrypt = เข้ารหัสด้วยรหัสผ่าน
pages-export-password = รหัสผ่าน
pages-export-verify-password = ยืนยันรหัสผ่าน
pages-export-resolution = ความละเอียด
pages-export-dpi = { $dpi } dpi
pages-export-quality = คุณภาพ
pages-export-quality-low = ต่ำ
pages-export-quality-medium = ปานกลาง
pages-export-quality-high = สูง
pages-export-quality-best = ดีที่สุด
pages-export-one-file = ทุกหน้าจะอยู่ในไฟล์เดียว
pages-export-file-per-page = แต่ละหน้าจะบันทึกเป็นไฟล์แยก โดยใส่หมายเลขต่อท้ายชื่อที่คุณเลือก
pages-export-selected-only = { $count ->
   *[other] เฉพาะหน้าที่เลือก { $count } หน้า
}
pages-export-choose = ส่งออก…
pages-export-no-password = ใส่รหัสผ่าน
pages-export-password-mismatch = รหัสผ่านไม่ตรงกัน
pages-export-file-name = { $name } (ส่งออกแล้ว)
pages-export-untitled = เอกสาร
pages-export-same-file = ส่งออกเป็นไฟล์ใหม่ เอกสารนี้บันทึกโดยอัตโนมัติอยู่แล้ว
pages-export-exporting = กำลังส่งออก “{ $name }”…
pages-export-done = ส่งออก “{ $name }” แล้ว
pages-export-done-images = ส่งออกรูปภาพ { $count } รูปแล้ว
pages-export-failed = ไม่สามารถส่งออกได้: { $error }
pages-export-stopped = การส่งออกหยุดลง

## Start window

app-start-hint = เปิดหรือวางไฟล์ PDF รูปภาพ SVG หรือ Markdown
app-start-open = เปิด…
tab-new = แท็บใหม่
tab-close = ปิดแท็บ
tab-next = แท็บถัดไป
tab-previous = แท็บก่อนหน้า
tab-to-window = ย้ายแท็บไปยังหน้าต่างใหม่
tab-merge-windows = รวมหน้าต่างทั้งหมด
tab-menu = ตัวเลือกแท็บ
split-view = มุมมองแบบแยก
split-link-scrolling = เชื่อมการเลื่อน
split-other-side = ไปอีกฝั่ง
app-recent = ไฟล์ล่าสุด
app-recent-clear = ล้าง
app-title-dev = { $title } (รุ่นพัฒนา)
app-viewer-missing = { $kind }: ยังไม่มีตัวแสดงผลนี้
app-cannot-open = prev เปิดไฟล์ประเภทนี้ไม่ได้
app-cannot-read = prev อ่านไฟล์นี้ไม่ได้: { $error }
app-kind-pdf = เอกสาร PDF
app-kind-image = รูปภาพ { $format }
app-kind-svg = ภาพวาด SVG
app-kind-markdown = เอกสาร Markdown
app-kind-text = ไฟล์ข้อความ
app-file-dialog-failed = ไม่สามารถแสดงกล่องโต้ตอบไฟล์ได้: { $error }

## Actions

action-open = เปิด
action-settings = การตั้งค่า

## Toolbar

app-toolbar-keep-shown = แสดงแถบเครื่องมือไว้เสมอ
app-toolbar-auto-hide = ซ่อนแถบเครื่องมือเมื่อตัวชี้ออกไป
app-toolbar-more = เพิ่มเติม

## File facts

app-fact-name = ชื่อ
app-fact-folder = โฟลเดอร์
app-fact-size = ขนาด
app-fact-modified = แก้ไขเมื่อ
app-size-bytes = { $count } ไบต์
app-size-kb = { $size } KB
app-size-mb = { $size } MB
app-size-gb = { $size } GB
app-size-tb = { $size } TB

## Links and clipboard

app-link-invalid = ลิงก์ไม่ถูกต้อง { $uri }: { $error }
app-link-open-failed = ไม่สามารถเปิด { $uri } ได้: { $error }
app-paste-needs-wl-clipboard = ติดตั้ง wl-clipboard เพื่อวางรูปภาพ
app-copy-needs-wl-clipboard = ติดตั้ง wl-clipboard เพื่อคัดลอกรูปภาพ
app-copy-no-pixels = พื้นที่นี้ไม่มีพิกเซล
app-copy-no-input = wl-copy ไม่ได้รับข้อมูล
app-copy-failed = wl-copy ล้มเหลว
app-clipboard-open-failed = ไม่สามารถเปิดคลิปบอร์ดได้: { $error }
app-copy-image-failed = ไม่สามารถคัดลอกรูปภาพได้: { $error }

## Printing

print-failed = ไม่สามารถพิมพ์ได้: { $error }
print-stopped = การพิมพ์หยุดลง
print-unavailable = ยังพิมพ์บนระบบนี้ไม่ได้
print-no-window = ไม่สามารถพิมพ์ได้: ไม่มีหน้าต่างสำหรับแสดงกล่องโต้ตอบการพิมพ์
print-dialog-failed = ไม่สามารถแสดงกล่องโต้ตอบการพิมพ์ได้: { $error }
print-job-not-started = เครื่องพิมพ์ไม่ได้เริ่มงานพิมพ์
print-printer-stopped = เครื่องพิมพ์หยุดทำงาน
print-no-dialog = การพิมพ์ต้องใช้หน้าต่างพิมพ์ของเดสก์ท็อป ซึ่งมาพร้อมกับพอร์ทัลเดสก์ท็อป XDG เช่น xdg-desktop-portal-gtk
print-no-cups = พิมพ์ได้เฉพาะลงไฟล์ เพราะเครื่องพิมพ์ต้องใช้ CUPS ซึ่งยังไม่ได้ติดตั้ง
print-cups-stopped = พิมพ์ได้เฉพาะลงไฟล์ ตราบใดที่ CUPS ซึ่งเป็นบริการการพิมพ์ยังไม่ทำงาน
print-no-printer = ยังไม่ได้ตั้งค่าเครื่องพิมพ์ใด จึงพิมพ์ได้เฉพาะลงไฟล์ เพิ่มเครื่องพิมพ์ได้ในการตั้งค่าเครื่องพิมพ์หรือที่ localhost:631
print-not-set-up = พบ { $printer } บนเครือข่าย แต่ยังไม่ได้ตั้งค่า หน้าต่างพิมพ์จึงอาจเข้าถึงไม่ได้ เพิ่มได้ในการตั้งค่าเครื่องพิมพ์หรือที่ localhost:631

## File dialogs

dialog-open = เปิด
dialog-filter-all = ไฟล์ที่รองรับทั้งหมด
dialog-filter-pdf = เอกสาร PDF
dialog-filter-images = รูปภาพ
dialog-filter-svg = ภาพวาด SVG
dialog-filter-markdown = Markdown
dialog-filter-text = ไฟล์ข้อความ
dialog-choose-signatures = เลือกโฟลเดอร์ลายเซ็น
dialog-choose-versions = เลือกโฟลเดอร์ประวัติเวอร์ชัน
dialog-choose-bookmarks = เลือกไฟล์บุ๊กมาร์ก
dialog-choose-picture = เลือกรูปภาพ

## Command line

usage-help =
    วิธีใช้: prev [FILE]...
          prev --mcp

    ดูและแก้ไข PDF และรูปภาพ ไฟล์จะเปิดในหน้าต่างของ prev ที่กำลังทำงานอยู่
    ซึ่งจะเริ่มทำงานเองหากจำเป็น

    ตัวเลือก:
      -h, --help     แสดงวิธีใช้นี้
      -V, --version  แสดงเวอร์ชัน
          --mcp      ให้บริการ MCP ผ่าน stdin และ stdout เพื่อให้เอเจนต์ AI
                     ควบคุม prev ที่กำลังทำงานอยู่

## Settings, continued

settings-language = ภาษา
settings-language-system = ค่าเริ่มต้นของระบบ: { $language }
settings-input-language = ภาษาสำหรับป้อนข้อความ
settings-input-language-system = ตามรูปแบบแป้นพิมพ์
settings-input-language-note = กำหนดว่าช่องข้อความว่างจะเริ่มจากด้านใด ข้อความที่คุณพิมพ์จะคงทิศทางของตัวเองไว้
settings-remember = จดจำไฟล์และตำแหน่ง
settings-remember-note = หน้าต่างเริ่มต้นแสดงไฟล์ล่าสุด และ PDF จะเปิดตรงที่คุณค้างไว้ หากปิดตัวเลือกนี้ ข้อมูลทั้งหมดจะถูกลืม
# The section for scanned PDFs: pages that are pictures of paper.
settings-scans = เอกสารสแกน
settings-recognize = จดจำข้อความในเอกสารสแกน
settings-recognize-note = ค้นหาคำใน PDF ที่สแกนไว้ เพื่อให้คุณค้นหา เลือก คัดลอก และไฮไลต์ได้ ทั้งหมดทำบนคอมพิวเตอร์เครื่องนี้ และไฟล์ของคุณยังคงเดิม
# $languages names one or two languages, such as "עברית, English"; $size is
# a file size such as "5.1 MB".
settings-recognize-download = การเปิดตัวเลือกนี้จะดาวน์โหลด { $languages }: { $size }
# How much of a language is downloaded, such as "1.2 MB of 4.1 MB".
settings-recognize-progress = { $done } จาก { $size }
settings-recognize-waiting = { $size } กำลังรอดาวน์โหลด
# Shown when every language was removed.
settings-recognize-none = เพิ่มภาษาที่ต้องการจดจำข้อความ
settings-recognize-add = เพิ่มภาษา…
settings-recognize-remove = ลบ { $language }
settings-recognize-retry = ลองอีกครั้ง
# $detail is what the network or the system says, such as "timeout".
settings-recognize-failed = ดาวน์โหลดไม่ได้: { $detail }
settings-recognize-unsaved = บันทึกไม่ได้: { $detail }
settings-recognize-mismatch = ไฟล์ที่ดาวน์โหลดไม่ใช่ไฟล์ที่ prev คาดไว้ จึงถูกลบแล้ว
settings-text-editor = ตัวแก้ไขข้อความ
settings-editor-font-system = แบบอักษรความกว้างคงที่ของระบบ
settings-vim = Vim โมชัน
settings-vim-note = แก้ไขด้วยโหมดและคำสั่งของ vim: Esc เพื่อเข้าโหมดปกติ, i เพื่อพิมพ์, :w เพื่อบันทึก
settings-update-held = การอัปเดตจะรอจนกว่าจะส่งออกมาร์กอัปหรือปิดหน้าต่างของมาร์กอัป

settings-appearance-system = ระบบ
settings-appearance-light = สว่าง
settings-appearance-dark = มืด
settings-fonts = แบบอักษร
settings-document-font = Markdown
settings-document-font-note = ข้อความของเอกสาร Markdown
settings-document-font-default = ค่าเริ่มต้น
settings-raw-font = ข้อความดิบ
settings-raw-font-note = บล็อกโค้ด โค้ดในบรรทัด ไฟล์ข้อความ และซอร์สของ Markdown แสดงเฉพาะแบบอักษรที่มีความกว้างคงที่
settings-system-accent = ใช้สีเน้นของระบบ
settings-omarchy-note = สีสร้างจากสีเน้นของ “{ $theme }”
settings-system-accent-note = สีสร้างจากสีเน้นของระบบ
settings-system-accent-none = ระบบไม่มีสีเน้น prev จึงใช้สีที่เลือกไว้ด้านล่าง
settings-accent-chosen-note = สีสร้างจากสีที่เลือกไว้ด้านล่าง
settings-auto-hide = ซ่อนแถบเครื่องมือเมื่อตัวชี้ออกไป
settings-auto-hide-note = แถบเครื่องมือจะลอยอยู่เหนือเอกสารและเลื่อนหายไปเมื่อตัวชี้อยู่นอกหน้าต่าง
settings-animations = ภาพเคลื่อนไหว
settings-animations-note = แถบและแผงที่เลื่อนเข้าออก กล่องโต้ตอบที่ขยายขึ้น และปุ่มที่เด้งได้
settings-animations-reduced = ปิดอยู่ขณะที่ระบบขอให้ลดการเคลื่อนไหว
settings-corner-radius = รัศมีมุม
settings-corner-radius-note = สำหรับกล่องโต้ตอบและแถบเครื่องมือแบบลอย
settings-corner-radius-value = { $radius } px
settings-overlay = ความโปร่งใสของโอเวอร์เลย์
settings-overlay-note = หน้าเอกสารจะมองเห็นผ่านแถบเครื่องมือแบบลอยได้มากเพียงใด
settings-overlay-value = { $percent }%
settings-storage-signatures = โฟลเดอร์ลายเซ็น
settings-storage-versions = โฟลเดอร์ประวัติเวอร์ชัน
settings-storage-bookmarks = ไฟล์บุ๊กมาร์ก
settings-storage-apply = นำไปใช้
settings-storage-choose = เลือก…
settings-storage-note = ไฟล์ที่เก็บไว้ในตำแหน่งเดิมจะยังอยู่ที่นั่น ย้ายไฟล์เหล่านั้นมาหากต้องการใช้ต่อ การตั้งค่าแอป prev บันทึกไว้ใน { $file }
settings-save-failed = ไม่สามารถบันทึกการตั้งค่าได้: { $error }
settings-no-location = ไม่มีตำแหน่งสำหรับการตั้งค่า: ไม่ได้ตั้งค่า HOME
settings-full-path = ใช้พาธแบบเต็ม เช่น ~/Documents/prev
settings-path-is-folder = { $path } เป็นโฟลเดอร์ ไม่ใช่ไฟล์
settings-folder-missing = ไม่มีโฟลเดอร์ { $path } สร้างโฟลเดอร์นี้ก่อน หรือเลือกโฟลเดอร์อื่น
settings-path-is-file = { $path } เป็นไฟล์ ไม่ใช่โฟลเดอร์
settings-cannot-write = prev เขียนลงใน { $path } ไม่ได้: { $error }

## Export dialog

export-title = ส่งออก
export-format = รูปแบบ
export-quality = คุณภาพ
export-size = ขนาด
export-choose = ส่งออก…
export-menu-export = ส่งออก…
export-menu-print = พิมพ์…
export-format-webp = WebP (ไม่สูญเสียคุณภาพ)
export-format-unknown = รูปภาพ
export-quality-low = ต่ำ
export-quality-medium = ปานกลาง
export-quality-high = สูง
export-quality-best = ดีที่สุด
export-size-actual = ขนาดจริง
export-size-scale = { $scale }×
export-size-pixels = { $width } × { $height } พิกเซล
export-dialog-failed = ไม่สามารถแสดงกล่องโต้ตอบการบันทึกได้: { $error }
export-done = ส่งออก { $path } แล้ว
export-failed = ไม่สามารถส่งออกได้: { $error }
export-stopped = การส่งออกหยุดลง

## Image window

image-marked-no-edit = รูปภาพที่มีมาร์กอัปแก้ไขไม่ได้ ส่งออกเพื่อเก็บมาร์กอัปไว้ หรือลบมาร์กอัปแล้วปิดแถบมาร์กอัป

image-loading-stopped = การโหลดหยุดลง
image-reverting-stopped = การย้อนกลับหยุดลง
image-rendering-stopped = การแสดงผลหยุดลง
image-saving-stopped = การบันทึกหยุดลง
image-markup-stopped = มาร์กอัปหยุดทำงาน
image-no-version-store = ไม่มีที่สำหรับเก็บเวอร์ชัน
image-revert-failed = ไม่สามารถย้อนกลับได้: { $error }
image-read-failed = ไม่สามารถอ่าน { $path } ได้: { $error }
image-keep-original-failed = ไม่สามารถเก็บเวอร์ชันต้นฉบับไว้ได้: { $error }
image-save-failed = ไม่สามารถบันทึก { $path } ได้: { $error }
image-markup-start-failed = ไม่สามารถเริ่มมาร์กอัปได้: { $error }
image-cannot-edit = ภาพเคลื่อนไหวและภาพวาด SVG แก้ไขไม่ได้
image-cannot-mark-up = ภาพเคลื่อนไหวและภาพวาด SVG ใส่มาร์กอัปไม่ได้
image-mark-up-wait = รอให้การแก้ไขเสร็จก่อน แล้วจึงใส่มาร์กอัป
image-crop-needs-selection = ลากเพื่อเลือกก่อน (เครื่องมือเลือก) แล้วจึงครอบตัด
image-size-needed = ใส่ความกว้างและความสูงเป็นพิกเซล
image-cannot-save-format = บันทึกการเปลี่ยนแปลงของ “{ $name }” ในรูปแบบของไฟล์นี้ไม่ได้ ใช้การส่งออก ({ $keys })
image-cannot-save-format-unbound = บันทึกการเปลี่ยนแปลงของ “{ $name }” ในรูปแบบของไฟล์นี้ไม่ได้ ใช้การส่งออก
image-cannot-export-animation = ยังส่งออกภาพเคลื่อนไหวไม่ได้
image-drop-pages = วางหน้าได้บนเอกสารเท่านั้น
image-drag-failed = ไม่สามารถเริ่มลากได้
image-picture-save-failed = ไม่สามารถบันทึกรูปภาพในโฟลเดอร์ดาวน์โหลดได้
image-open-failed = prev เปิดรูปภาพนี้ไม่ได้
image-opening = กำลังเปิด…
image-name-mismatch-title = ชื่อไม่ตรงกับรูปแบบ
image-name-mismatch = “{ $name }” จะถูกบันทึกเป็นไฟล์ { $format } แต่ชื่อลงท้ายด้วย .{ $extension } แอปอื่นอาจเปิดไฟล์นี้ไม่ได้
image-name-mismatch-no-extension = “{ $name }” จะถูกบันทึกเป็นไฟล์ { $format } แต่ชื่อไม่มีนามสกุล แอปอื่นอาจเปิดไฟล์นี้ไม่ได้
image-choose-again = เลือกอีกครั้ง
image-save-as-is = บันทึกตามเดิม
image-dimensions = { $width } × { $height }
image-frame-position = เฟรม { $current } จาก { $total }
image-position = { $current } จาก { $total }
image-edited = แก้ไขแล้ว
image-sidebar = แถบด้านข้าง
image-zoom-out = ซูมออก
image-zoom-in = ซูมเข้า
image-zoom = { $percent }%
image-fit = พอดีหน้าต่าง
image-actual-size = ขนาดจริง
image-undo = เลิกทำ
image-redo = ทำซ้ำ
image-rotate-left = หมุนซ้าย
image-rotate-right = หมุนขวา
image-flip-horizontal = พลิกแนวนอน
image-flip-vertical = พลิกแนวตั้ง
image-select = การเลือกแบบสี่เหลี่ยม
image-crop = ครอบตัดตามส่วนที่เลือก
image-adjust-size-tool = ปรับขนาด
image-adjust-color-tool = ปรับสี
image-inspector = ตัวตรวจสอบ
image-markup = มาร์กอัป
image-export = ส่งออก
image-settings = การตั้งค่า
image-adjust-color = ปรับสี
image-adjust-size = ปรับขนาด
image-exposure = การรับแสง
image-contrast = คอนทราสต์
image-saturation = ความอิ่มตัวของสี
image-temperature = อุณหภูมิสี
image-tint = โทนสี
image-sepia = ซีเปีย
image-sharpness = ความคมชัด
image-levels = ระดับ
image-black-point = จุดดำ
image-midtones = โทนกลาง
image-white-point = จุดขาว
image-reset-all = รีเซ็ตทั้งหมด
image-current-size = ขนาดปัจจุบัน: { $width } × { $height } พิกเซล
image-width = ความกว้าง
image-height = ความสูง
image-scale-proportionally = ปรับขนาดตามสัดส่วน
image-resize = เปลี่ยนขนาด
image-inspector-loading = กำลังโหลด…
image-file = ไฟล์
image-format = รูปแบบ
image-dimensions-label = ขนาดภาพ
image-pixels = { $width } × { $height } พิกเซล
image-no-camera = ไม่มีข้อมูลกล้อง
image-location = ตำแหน่งที่ตั้ง
image-remove-location = ลบข้อมูลตำแหน่งที่ตั้ง
image-no-location = ไม่มีข้อมูลตำแหน่งที่ตั้ง
image-keywords-description = คำสำคัญและคำอธิบาย
image-keywords-hint = คำสำคัญ คั่นด้วยจุลภาค
image-description = คำอธิบาย
image-keywords-unsupported = บันทึกคำสำคัญได้ในไฟล์ JPEG, PNG และ WebP
image-revert-to = ย้อนกลับเป็น
image-no-versions = ไม่มีเวอร์ชันก่อนหน้า
image-revert = ย้อนกลับ
image-size-kb = { $size } KB
image-size-mb = { $size } MB
image-close-title = ปิดโดยไม่ส่งออกมาร์กอัปหรือไม่
image-close-body = { $count ->
   *[other] มาร์กอัปบนรูปภาพจะอยู่เฉพาะขณะที่หน้าต่างของรูปภาพเปิดอยู่ ส่งออกรูปภาพเพื่อเก็บมาร์กอัปไว้ มาร์กอัปจะถูกวาดลงในสำเนาที่คุณบันทึก
}
image-close-anyway = ปิดเลย

## Markdown

markdown-reading-stopped = การอ่านหยุดลง
markdown-read-failed = prev อ่านไฟล์นี้ไม่ได้
markdown-draw-failed = ไม่สามารถวาดเอกสารได้
markdown-export-size = ทั้งเอกสาร { $width } × { $height } พิกเซล
markdown-not-found = ไม่พบ
markdown-match = { $current } จาก { $total }
markdown-search = ค้นหา
markdown-smaller-text = ข้อความเล็กลง
markdown-larger-text = ข้อความใหญ่ขึ้น
markdown-zoom = { $percent }%
markdown-actual-size = ขนาดจริง
markdown-limit-width = จำกัดความกว้างของข้อความ
markdown-edit-source = แก้ไขซอร์ส
# The bar over text selected in the document: inline code, and text with its styles taken off.
markdown-format-code = โค้ด
markdown-format-plain = ข้อความธรรมดา
# The selection's link, its address and taking it off; then what the selected paragraphs become.
markdown-format-link = ลิงก์
markdown-format-link-address = ที่อยู่ลิงก์
markdown-format-unlink = เอาลิงก์ออก
markdown-format-body = ข้อความเนื้อหา
markdown-format-heading = หัวเรื่อง { $level }
markdown-format-bullets = รายการสัญลักษณ์แสดงหัวข้อย่อย
markdown-format-numbers = รายการลำดับเลข
markdown-format-tasks = รายการงาน
markdown-format-quote = คำพูดอ้างอิง
markdown-format-code-block = บล็อกโค้ด
markdown-format-rule = เส้นแนวนอน
markdown-link-go = ไป
markdown-table-insert = แทรกตาราง
markdown-table-row = แถว
markdown-table-row-above = แทรกแถวด้านบน
markdown-table-row-below = แทรกแถวด้านล่าง
markdown-table-row-delete = ลบแถว
markdown-table-column = คอลัมน์
markdown-table-column-left = แทรกคอลัมน์ทางซ้าย
markdown-table-column-right = แทรกคอลัมน์ทางขวา
markdown-table-column-delete = ลบคอลัมน์
markdown-table-align-left = จัดชิดซ้าย
markdown-table-align-center = จัดกึ่งกลาง
markdown-table-align-right = จัดชิดขวา
markdown-table-delete = ลบตาราง
markdown-image-insert = แทรกรูปภาพ
markdown-image-description = คำอธิบาย
markdown-image-edit = แก้ไขรูปภาพ
markdown-image-replace = เลือกรูปภาพอื่น
markdown-image-delete = ลบรูปภาพ
markdown-inspector = ตัวตรวจสอบ
markdown-export = ส่งออก
markdown-settings = การตั้งค่า
markdown-file = ไฟล์
markdown-document = เอกสาร
markdown-words = คำ
markdown-lines = บรรทัด
markdown-pictures = รูปภาพ
markdown-pictures-allow = แสดงรูปภาพ…

## Text editor

editor-text = ข้อความ
editor-position = บ. { $line } ค. { $column }
editor-vim-normal = NORMAL
editor-vim-insert = INSERT
editor-vim-visual = VISUAL
editor-vim-visual-line = VISUAL LINE
editor-vim-unknown = ไม่ใช่คำสั่งของตัวแก้ไข: { $command }
editor-vim-not-found = ไม่พบ: { $text }
editor-too-large = ไฟล์นี้ใหญ่เกินกว่าจะเปิดเป็นข้อความได้
editor-changed-elsewhere = แอปอื่นเปลี่ยนแปลงไฟล์นี้ เมื่อบันทึก การแก้ไขของคุณจะแทนที่ข้อความของไฟล์ ส่วนข้อความเดิมจะเก็บไว้ใน “ย้อนกลับเป็น”
editor-save-failed = ไม่สามารถบันทึกไฟล์ได้: { $error }
editor-keep-failed = ไม่สามารถเก็บเวอร์ชันก่อนหน้าของไฟล์ไว้ได้: { $error }
editor-saving-stopped = การบันทึกหยุดลง
editor-revert-to = ย้อนกลับเป็น
editor-no-versions-kept = ยังไม่มีเวอร์ชันก่อนหน้า ไฟล์ตามที่เป็นอยู่เดิมจะถูกเก็บไว้เมื่อบันทึกการแก้ไขครั้งแรก
editor-revert = ย้อนกลับ
editor-no-versions = ไม่มีที่สำหรับเก็บเวอร์ชัน
editor-revert-failed = ไม่สามารถย้อนกลับได้: { $error }
editor-reverting-stopped = การย้อนกลับหยุดลง

## Image details

image-meta-camera = กล้อง
image-meta-exposure = การรับแสง
image-meta-image = รูปภาพ
image-meta-make = ผู้ผลิต
image-meta-model = รุ่น
image-meta-lens = เลนส์
image-meta-exposure-time = เวลารับแสง
image-meta-f-number = ค่า F
image-meta-iso = ISO
image-meta-focal-length = ทางยาวโฟกัส
image-meta-exposure-bias = การชดเชยแสง
image-meta-flash = แฟลช
image-meta-date-taken = วันที่ถ่าย
image-meta-orientation = การวางแนว
image-meta-color-space = ปริภูมิสี
image-meta-software = ซอฟต์แวร์
image-meta-artist = ศิลปิน
image-meta-copyright = ลิขสิทธิ์
image-meta-seconds = { $value } วินาที
image-meta-millimeters = { $value } มม.
image-meta-ev = { $value } EV
image-meta-orientation-value = { $value ->
    [1] ปกติ
    [2] กลับด้านแนวนอน
    [3] หมุน 180°
    [4] กลับด้านแนวตั้ง
    [5] กลับด้านแนวนอน หมุนทวนเข็มนาฬิกา 90°
    [6] หมุนตามเข็มนาฬิกา 90°
    [7] กลับด้านแนวนอน หมุนตามเข็มนาฬิกา 90°
    [8] หมุนทวนเข็มนาฬิกา 90°
   *[other] ไม่ทราบ ({ $value })
}
image-meta-flash-value = { $fired ->
    [yes] แฟลชทำงาน
   *[no] แฟลชไม่ทำงาน
}{ $mode ->
    [on] , บังคับเปิด
    [off] , ปิด
    [auto] , อัตโนมัติ
   *[unknown] {""}
}{ $redeye ->
    [yes] , ลดตาแดง
   *[no] {""}
}
image-meta-color-space-value = { $space ->
    [srgb] sRGB
    [adobe] Adobe RGB
    [uncalibrated] ไม่ได้ปรับเทียบ
   *[other] อื่นๆ ({ $code })
}

## Errors

error-pdf-open = เปิดเอกสารไม่ได้: { $detail }
error-pdf-page-out-of-range = ไม่มีหน้า { $page }
error-pdf-password-protected = เอกสารได้รับการป้องกันด้วยรหัสผ่าน ให้เปิดเอกสารแล้วคัดลอกหน้าแทน
error-pdf-no-pages = ไม่มีหน้าให้แยกออก
error-pdf-crop-outside = พื้นที่ครอบตัดอยู่นอกหน้า
error-pdf-closed = เอกสารถูกปิดแล้ว
error-pdf-saved-unreadable = เอกสารที่บันทึกไว้เปิดไม่ได้อีกต่อไป
error-image-read = อ่านไฟล์ไม่ได้: { $detail }
error-image-invalid = รูปภาพเสียหายหรือไม่ถูกต้อง: { $detail }
error-image-missing-library = การเปิดรูปแบบนี้ต้องใช้ { $library } ซึ่งยังไม่ได้ติดตั้ง
error-image-unsupported = ยังไม่รองรับรูปภาพ { $format }
error-image-encode = เข้ารหัสรูปภาพไม่ได้: { $detail }
error-exif-malformed = ข้อมูล EXIF มีรูปแบบไม่ถูกต้อง
error-settings-read = อ่านการตั้งค่าไม่ได้: { $detail }
error-settings-invalid = การตั้งค่าไม่ถูกต้อง: { $detail }
error-remove-location = ลบตำแหน่งที่ตั้งไม่ได้: { $error }
error-location-unsupported = ลบข้อมูลตำแหน่งที่ตั้งได้จากไฟล์ JPEG, PNG, WebP และ TIFF
error-xmp-unsupported = บันทึกคำสำคัญและคำอธิบายได้เฉพาะในไฟล์ JPEG, PNG และ WebP

## Formats

format-camera-raw = RAW จากกล้อง

## The macOS menu bar, named as in macOS's own apps.
menu-about = เกี่ยวกับ prev
menu-privacy = นโยบายความเป็นส่วนตัว
menu-settings = การตั้งค่า…
menu-services = บริการ
menu-hide = ซ่อน prev
menu-hide-others = ซ่อนแอปอื่น
menu-show-all = แสดงทั้งหมด
menu-quit = ออกจาก prev
menu-file = ไฟล์
menu-open = เปิด…
menu-open-recent = เปิดล่าสุด
menu-clear-recent = ล้างเมนู
menu-close = ปิดหน้าต่าง
menu-export = ส่งออก…
menu-print = พิมพ์…
menu-edit = แก้ไข
menu-undo = เลิกทำ
menu-redo = ทำซ้ำ
menu-cut = ตัด
menu-copy = คัดลอก
menu-paste = วาง
menu-select-all = เลือกทั้งหมด
menu-find = ค้นหา
menu-find-next = ค้นหาถัดไป
menu-find-previous = ค้นหาก่อนหน้า
menu-view = มุมมอง
menu-hide-sidebar = ซ่อนแถบด้านข้าง
menu-thumbnails = ภาพย่อ
menu-contents = สารบัญ
menu-notes = ไฮไลท์และโน้ต
menu-bookmarks = บุ๊กมาร์ก
menu-search-results = ผลการค้นหา
menu-zoom-in = ซูมเข้า
menu-zoom-out = ซูมออก
menu-actual-size = ขนาดจริง
menu-zoom-to-fit = ซูมให้พอดี
menu-inspector = แสดงตัวตรวจสอบ
menu-slideshow = สไลด์โชว์
menu-full-screen = เข้าสู่โหมดเต็มหน้าจอ
menu-exit-full-screen = ออกจากโหมดเต็มหน้าจอ
menu-go = ไป
menu-next-page = หน้าถัดไป
menu-previous-page = หน้าก่อนหน้า
menu-go-to-page = ไปที่หน้า…
menu-back = ย้อนกลับ
menu-forward = ไปข้างหน้า
menu-bookmark = เพิ่มบุ๊กมาร์ก
menu-tools = เครื่องมือ
menu-markup = แสดงแถบเครื่องมือมาร์กอัป
menu-rotate-left = หมุนซ้าย
menu-rotate-right = หมุนขวา
menu-crop = ครอบตัด
menu-adjust-color = ปรับสี…
menu-window = หน้าต่าง
menu-minimize = ย่อ
menu-zoom = ซูม
menu-bring-all-to-front = นำทั้งหมดมาไว้ด้านหน้า

## Outside control

settings-outside-control = การควบคุมจากภายนอก
# Settings tabs; Appearance and Storage use settings-appearance and
# settings-storage.
settings-tab-general = ทั่วไป
settings-tab-agents = เอเจนต์
settings-allow-outside-control = อนุญาตการควบคุมจากภายนอก
settings-allow-outside-control-note = เอเจนต์ AI เช่น Claude Code สามารถอ่านและแก้ไขไฟล์ของคุณใน prev ได้ผ่าน prev --mcp โดย prev จะถามก่อนทุกครั้งที่มีเอเจนต์ใหม่
# $agents is a list of agent names, such as claude-code.
settings-allowed-agents = อนุญาตแล้ว: { $agents }
settings-forget-agents = ลืม
# $agent is the agent's name, such as Claude Code.
agent-prompt-title = อนุญาตให้ { $agent } ควบคุม prev หรือไม่
agent-prompt-body = { $agent } ขอใช้การควบคุมจากภายนอกของ prev เพื่ออ่านและแก้ไขไฟล์ที่คุณเปิดอยู่ คุณปิดการควบคุมจากภายนอกได้ในการตั้งค่า
agent-prompt-allow = อนุญาต
agent-prompt-deny = ไม่อนุญาต
settings-ask-before-note = ถามก่อนเมื่อเอเจนต์จะ:
settings-ask-reading = อ่านไฟล์
settings-ask-viewing = เปลี่ยนมุมมองหรือหน้าต่าง
settings-ask-marking-up = ใส่มาร์กอัปในไฟล์
settings-ask-editing = แก้ไขไฟล์
settings-ask-signing = ลงชื่อในไฟล์
settings-ask-redacting = ใช้การปกปิดข้อมูล
settings-ask-exporting = ส่งออกไฟล์
settings-ask-printing = พิมพ์ไฟล์
# The prompt before an agent's tool runs; $agent is the agent's name,
# such as Claude Code.
agent-ask-read = อนุญาตให้ { $agent } อ่านไฟล์นี้หรือไม่
agent-ask-view = อนุญาตให้ { $agent } เปลี่ยนมุมมองหรือไม่
agent-ask-markup = อนุญาตให้ { $agent } ใส่มาร์กอัปในไฟล์นี้หรือไม่
agent-ask-edit = อนุญาตให้ { $agent } แก้ไขไฟล์นี้หรือไม่
agent-ask-sign = อนุญาตให้ { $agent } ลงชื่อในไฟล์นี้หรือไม่
agent-ask-redact = อนุญาตให้ { $agent } ใช้การปกปิดข้อมูลหรือไม่
agent-ask-export = อนุญาตให้ { $agent } ส่งออกไฟล์นี้หรือไม่
agent-ask-print = อนุญาตให้ { $agent } พิมพ์ไฟล์นี้หรือไม่
# $tool is the name of what the agent asks to do, such as Highlight text.
agent-ask-body = { $agent } ขอใช้ “{ $tool }” คุณเลือกได้ในการตั้งค่าว่าจะให้ prev ถามเรื่องใดบ้าง
agent-ask-final = เลิกทำสิ่งนี้ไม่ได้

## The assistant
settings-tab-assistant = ผู้ช่วย
settings-assistant-note = โมเดลที่แผงผู้ช่วยใช้งานได้ คีย์จะเก็บไว้ในพวงกุญแจของระบบ
settings-assistant-none = ยังไม่มีโมเดล เพิ่มได้ด้านล่าง โมเดลภายในเครื่อง เช่น โมเดลของ Ollama จะทำงานอยู่บนคอมพิวเตอร์เครื่องนี้เท่านั้น ส่วนโมเดลบนคลาวด์ต้องใช้คีย์ API จากผู้ให้บริการ
settings-assistant-in-use = กำลังใช้
settings-assistant-use = ใช้
settings-assistant-remove = เอาออก
settings-assistant-add = เพิ่มโมเดล
# The menu entry for a server that speaks OpenAI's API.
settings-assistant-compatible = เซิร์ฟเวอร์ที่เข้ากันได้กับ OpenAI
# $example is a model name, such as claude-sonnet-5-5.
settings-assistant-model = โมเดล เช่น { $example }
settings-assistant-key = คีย์ API
# $example is an address, such as http://localhost:11434.
settings-assistant-address = ที่อยู่ เช่น { $example }
# The menu of how much a local model reads at once.
settings-assistant-context = บริบท
# $thousands is the size in thousands of tokens, such as 32.
settings-assistant-context-size = { $thousands }K โทเค็น
settings-assistant-context-note = ค่าที่มากขึ้นทำให้ผู้ช่วยอ่านไฟล์ได้มากขึ้นในการแชทครั้งเดียว แต่โมเดลจะใช้หน่วยความจำมากขึ้นและอาจตอบช้าลง
settings-assistant-add-button = เพิ่ม
settings-assistant-use-key = ดำเนินการต่อ
# $provider is a cloud provider, such as Anthropic.
settings-assistant-key-where = สร้างคีย์บนเว็บไซต์ของ { $provider } แล้ววางที่นี่
settings-assistant-get-key = รับคีย์ API
settings-assistant-key-kept = คีย์ { $provider } ของคุณเก็บไว้ในพวงกุญแจของระบบ
settings-assistant-change-key = เปลี่ยนคีย์
settings-assistant-agree = อนุญาตให้ส่งไปยัง { $provider }
settings-assistant-agree-note = ข้อความของคุณและสิ่งที่ผู้ช่วยอ่านจากเอกสารของคุณจะถูกส่งไปยัง { $provider } ซึ่งจัดการข้อมูลตามข้อกำหนดของตนเอง
settings-assistant-key-refused = { $provider } ปฏิเสธคีย์นี้ ตรวจสอบว่าคัดลอกคีย์มาครบถ้วนและมาจากบัญชีที่ถูกต้อง
# $provider is a local server, such as Ollama; $address is where it answered.
settings-assistant-found-at = { $provider } กำลังทำงานอยู่ที่ { $address }
settings-assistant-no-server = prev ไม่พบ { $provider } ที่ทำงานอยู่บนคอมพิวเตอร์เครื่องนี้ เริ่ม { $provider } หรือใส่ที่อยู่ด้านล่าง
settings-assistant-get-server = รับ { $provider }
settings-assistant-look-again = ค้นหาอีกครั้ง
# Shows the address field, to use a server on another computer.
settings-assistant-other-address = ใช้ที่อยู่อื่น
settings-assistant-looking = กำลังค้นหาโมเดล…
settings-assistant-found-none = { $provider } ยังไม่มีโมเดล ดาวน์โหลดโมเดลด้วย { $provider } แล้วค้นหาอีกครั้ง
settings-assistant-recommended = แนะนำ
settings-assistant-uses-tools = ใช้เครื่องมือได้
settings-assistant-sees = ดูรูปภาพได้
settings-assistant-no-tools = ใช้เครื่องมือไม่ได้ ซึ่งผู้ช่วยจำเป็นต้องใช้
settings-assistant-added-tag = เพิ่มแล้ว
settings-assistant-trying = กำลังลอง…
# Opens the provider's page that fixes the problem shown, such as billing.
settings-assistant-fix-it = เปิดหน้าเว็บ
# $model is the model's name.
settings-assistant-added = { $model } ตอบกลับแล้วและถูกเพิ่มแล้ว
settings-assistant-key-needed = โมเดลนี้ต้องใช้คีย์ API
# $error is what the keychain said.
settings-assistant-key-failed = ไม่สามารถเก็บคีย์ไว้ในพวงกุญแจได้: { $error }
assistant-title = ผู้ช่วย
assistant-new-chat = แชทใหม่
assistant-ask = ถามเกี่ยวกับไฟล์นี้
assistant-send = ส่ง
assistant-stop = หยุด
assistant-thinking = กำลังคิด…
# Folded away above a reply: what the model thought before it.
assistant-thoughts = ความคิด
assistant-running = กำลังทำงาน…
assistant-stopped = หยุดแล้ว
assistant-compacting = กำลังสรุปแชทก่อนหน้า
assistant-compacted = แชทเริ่มยาวเกินกว่าที่ { $model } จะอ่านได้ในครั้งเดียว จึงสรุปส่วนก่อนหน้าไว้ ผู้ช่วยอาจอ่านบางหน้าซ้ำ
assistant-shortened = แชทยาวเกินกว่าที่ { $model } จะอ่านได้ในครั้งเดียว จึงตัดผลลัพธ์ของเครื่องมือก่อนหน้าออก ผู้ช่วยอาจอ่านบางหน้าซ้ำ
assistant-no-model = เพิ่มโมเดลในการตั้งค่าก่อน
assistant-add-model = ผู้ช่วยต้องใช้โมเดล ได้แก่ โมเดลบนคลาวด์พร้อมคีย์ API หรือโมเดลภายในเครื่อง
assistant-open-settings = เพิ่มโมเดล
# $model is the model's name, such as claude-sonnet-5.
assistant-switched = กำลังคุยกับ { $model }
assistant-add-another = เพิ่มโมเดล…
# A heading in the model menu for models on this computer; $provider is
# the server, such as Ollama.
assistant-group-local = { $provider } บนคอมพิวเตอร์เครื่องนี้
# A heading for models on another computer; $host is its address, such
# as 192.168.4.61.
assistant-group-remote = { $provider } ที่ { $host }
# Why the assistant's model did not answer. $model is the model's name,
# such as qwen3.8; $provider is who serves it, such as Anthropic or Ollama.
assistant-problem-context = บทสนทนายาวเกินกว่าที่ { $model } จะอ่านได้ในครั้งเดียว เริ่มแชทใหม่ หรือเลือกโมเดลที่อ่านได้มากกว่า
assistant-problem-key = { $provider } ปฏิเสธคีย์ API ตรวจสอบคีย์ในการตั้งค่า
assistant-problem-rate = { $provider } ขอให้ส่งคำขอช้าลง ลองอีกครั้งในอีกสักครู่
# $message is the provider's own words, untranslated, such as which limit
# was reached and when to try again.
assistant-problem-rate-said = { $provider } ขอให้ส่งคำขอช้าลง: { $message }
assistant-problem-credit = { $provider } แจ้งว่าบัญชีไม่มีเครดิต บัญชีใหม่ต้องซื้อเครดิตบนเว็บไซต์ของ { $provider } ก่อนจึงจะใช้คีย์ได้ จากนั้นลองอีกครั้ง
assistant-problem-model = { $provider } ไม่มีโมเดลชื่อ { $model } ตรวจสอบชื่อในการตั้งค่า
assistant-problem-unavailable = { $provider } ไม่ว่างหรือมีปัญหา ลองอีกครั้งในอีกสักครู่
assistant-problem-unreachable = prev เชื่อมต่อกับ { $provider } ไม่ได้ ตรวจสอบการเชื่อมต่อ หรือตรวจสอบว่าเซิร์ฟเวอร์กำลังทำงานอยู่
assistant-problem-refused = { $model } ปฏิเสธที่จะตอบ
# $message is what the provider said, untranslated.
assistant-problem-other = { $model } ไม่ได้ตอบ: { $message }
