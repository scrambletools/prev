# ADR 0002: PDFium instead of MuPDF

Date: 2026-12-28. Status: accepted. Replaces [ADR 0001](0001-pdf-engine.md).

## Decision

PDFium draws pages and reads their text. Everything that reads or changes
the file itself, which MuPDF did too, is prev's own code in `prev-pdf`.
Text recognition uses Tesseract built from its own source, and JPEG 2000
images `hayro-jpeg2000`.

## Why

- MuPDF is AGPL only, unless licensed from Artifex, which stands in
  the way of app stores and of any other license for prev. PDFium is BSD-3-Clause and
  Apache-2.0. prev's own license did not change with this;
  it is the GPL-3.0-or-later from 3.0.0 on, or a commercial license.
- prev now runs on Windows and macOS, where PDFium is well tested.
- PDFium cannot redact and hardly edits pages, which counted against it in
  September. MuPDF did not do those completely either: prev already
  copied annotations and removed hidden data under a redaction itself.

## How

- PDFium comes as a library from
  [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries), pinned
  by checksum (`scripts/fetch-pdfium.sh`), loaded at run time from beside
  prev. Building PDFium ourselves needs Chromium's tools and hours of CI.
- PDFium never saves. Its writer rewrites or drops things in the files it
  saves, and it has no redaction, so changes are made to the PDF's objects
  (`object/`), and PDFium is shown the page as it now is.
- PDFium leaves form fields to a form filler of its own; prev shows it
  copies of those pages in which they are ordinary annotations.

## Consequences

- The minimum macOS is 13, as the library's.
- pdfium-binaries has no library for RISC-V. There prev carries the one
  [pypdfium2](https://github.com/pypdfium2-team/pypdfium2) builds for its
  Python package, pinned by checksum too, which can be a few builds of
  PDFium older or newer than the others.
- On Windows on ARM text recognition uses Tesseract's slower code, as its
  NEON code does not build with MSVC.
- Letters without ink, alone in their piece of text, cannot be selected,
  and text boxes from other programs that lack a drawing are shown
  without their callout line.
- 2.6.0's updater replaces only the program where it stands by itself
  outside a `bin` folder, and does not know that macOS 11 and 12 are left
  behind. The release with PDFium needs a word about both.
- PDFium does one thing at a time per process. Drawing gives way to
  shorter work in between, but several windows share one queue.
- Where files are badly damaged, prev's own reader decides what opens. In
  the pdf.js corpus it opened 3 files MuPDF could not and failed on 2 that
  MuPDF repaired.

## Drawing, compared again

First pages of 1,094 files from the pdf.js corpus: 996 differ by less than
5 % between the engines.

- **PDFium worse:** CalGray's gamma is ignored, knockout groups are drawn
  as ordinary ones, function-based shadings in CMYK get wrong colors, text
  with lines of zero width comes out heavy, and text in CID fonts that are
  not embedded can be missing.
- **PDFium better:** advanced JBIG2 scans, some soft masks, some broken
  files. One JPEG 2000 file crashed MuPDF.
- **Speed:** about even on ordinary pages. A construction plan with very
  many lines took 1.8 s instead of 0.3 s.
