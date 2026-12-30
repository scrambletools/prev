# ADR 0003: macOS reads HEIC, AVIF and RAW photos

Date: 2026-12-28. Status: accepted.

## Decision

On macOS, Image I/O decodes HEIC and AVIF and Core Image develops camera
RAW. libheif, libde265 and rawler stay in use on Linux and Windows only.

## Why

The three are under the LGPL, which lets people swap in their own version
of the library. That is hard to square with a signed, sandboxed app from
the Mac App Store. macOS 13, the oldest prev runs on, reads all of these
formats itself.

## Consequences

- RAW opens from the cameras Apple supports, and which those are depends
  on the macOS version. Older and rarer cameras that rawler knows, and
  Apple does not, no longer open on a Mac. Neither do Fujifilm's
  compressed RAW files on macOS 15, whose own tools cannot open them
  either.
- macOS downloads its decoders for newer cameras, such as the Nikon Z6III,
  when an app first opens one of their photos. Until that is done, within a
  few minutes, the photo does not open, in Apple's own tools either.
  The App Sandbox does not stop the download.
- Core Image does not recognize most RAW files from their contents alone,
  so prev tells it the type, from the first bytes or the camera's make. A
  file it has no RAW decoder for is an error; it would otherwise show the
  thumbnail in the file.
- RAW still takes on the look of the camera's own JPEG, but Apple's
  sharpening and noise reduction now come first, so photos differ slightly
  from those on Linux and Windows. Without a preview in the file, Apple's
  own look stays.
- Wide color HEIC photos are converted to sRGB, where libheif left their
  colors as stored and so a little dull.
- prev.app no longer carries libheif, and building it needs no CMake.
- CI fails if a crate under the LGPL or GPL alone gets into the macOS build.
