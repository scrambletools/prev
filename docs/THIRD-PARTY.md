# Third-party components

prev is licensed under the MIT License (see LICENSE). It is built from
the components below, each under its own license. This file is generated
by `scripts/third-party.py`.

## Bundled libraries and fonts

| Component | License | Use |
|---|---|---|
| [PDFium](https://pdfium.googlesource.com/pdfium/) | BSD-3-Clause AND Apache-2.0 | draws and reads PDF pages; a library beside prev, built from Google's source by pdfium-binaries, or on RISC-V by pypdfium2, with the licenses of what is built into it in PDFIUM-LICENSES.txt |
| [Tesseract](https://github.com/tesseract-ocr/tesseract) | Apache-2.0 | text recognition in scans, built from its source |
| [Leptonica](http://www.leptonica.org) | BSD-2-Clause | pictures for Tesseract, built from its source |
| [tessdata_fast](https://github.com/tesseract-ocr/tessdata_fast) | Apache-2.0 | the languages Tesseract reads; those of prev's interface come with the Mac App Store's prev, elsewhere they are downloaded when text recognition is turned on |
| [libheif](https://github.com/strukturag/libheif) | LGPL-3.0-or-later | HEIC and AVIF decoding; bundled on Windows and in the Flatpak, the system's elsewhere on Linux; not used on macOS |
| [libde265](https://github.com/strukturag/libde265) | LGPL-3.0-or-later | HEVC decoder for libheif; bundled on Windows and in the Flatpak |
| [libaom](https://aomedia.googlesource.com/aom) | BSD-2-Clause | AV1 decoder for libheif; bundled on Windows |
| [Microsoft Visual C++ runtime](https://learn.microsoft.com/cpp/windows/redistributing-visual-cpp-files) | Microsoft Visual Studio license, distributable code | MSVCP140.dll and VCRUNTIME140 DLLs that prev.exe and libheif load, bundled on Windows as Microsoft signs them |
| [wl-clipboard](https://github.com/bugaevc/wl-clipboard) | GPL-3.0-or-later | clipboard images on Wayland, run as a separate program; bundled in the Flatpak |
| [Roboto Flex](https://github.com/googlefonts/roboto-flex) | OFL-1.1 | interface font |
| [Dancing Script](https://github.com/googlefonts/DancingScript) | OFL-1.1 | font for typed signatures |
| [Material Symbols Rounded](https://github.com/google/material-design-icons) | Apache-2.0 | icons |
| [smithay-clipboard](https://github.com/Smithay/smithay-clipboard) | MIT | vendored with a drag and drop patch, see vendor/PATCHES.md |
| [scramble-ui](https://github.com/scrambletools/scramble-ui) | MIT OR Apache-2.0 | the Material Design 3 interface shared by Scramble Tools apps |
| [iced_graphics, iced_widget](https://github.com/iced-rs/iced) | MIT | with right to left text input patches, from scramble-ui's vendor/ |
| [iced_wgpu](https://github.com/iced-rs/iced) | MIT | with a fallback to drawing on the CPU when the GPU's window surface cannot be set up, textures as large as the GPU allows, and mailbox presenting on Wayland, from scramble-ui's vendor/ |
| [winit](https://github.com/rust-windowing/winit) | Apache-2.0 | vendored with patches for the keyboard layout in use, the files macOS opens, drag and drop, cursors, the standard arrow where a hand is asked for, and sizes a window takes at once on Wayland, see vendor/PATCHES.md |
| [zbus](https://github.com/z-galaxy/zbus) | MIT | vendored with the fix of RUSTSEC-2026-0724, see vendor/PATCHES.md |

## Rust crates (725)

Grouped by license, as each crate declares it. Not every crate is in
every system's build: rawler, under the LGPL, is not in the macOS one.

### MIT OR Apache-2.0

aes 0.9.3, ahash 0.8.12, allocator-api2 0.2.21, android-activity 0.6.1, android_system_properties 0.1.6, apple-native-keyring-store 1.0.2, arc-swap 1.9.2, arrayvec 0.7.8, as-raw-xcb-connection 1.0.1, ash 0.38.0+1.3.281, async-broadcast 0.7.2, async-recursion 1.1.1, async-trait 0.1.92, backtrace 0.3.76, base64 0.22.1, base64 0.23.1, basic-toml 0.1.10, bitflags 2.13.2, block-buffer 0.10.4, block-buffer 0.12.1, block-padding 0.4.2, bumpalo 3.20.3, cbc 0.2.1, cc 1.5.1, cfg-if 1.0.5, chacha20 0.10.2, chrono 0.4.45, cipher 0.5.2, cmake 0.1.58, core-foundation 0.10.1, core-foundation 0.9.4, core-foundation-sys 0.8.7, core-graphics 0.23.2, core-graphics-types 0.1.3, core-graphics-types 0.2.0, cosmic-text 0.15.0, cpubits 0.1.1, cpufeatures 0.2.17, cpufeatures 0.3.1, crc32fast 1.5.2, crossbeam-channel 0.5.17, crossbeam-deque 0.8.8, crossbeam-epoch 0.9.21, crossbeam-utils 0.8.23, crypto-common 0.1.7, crypto-common 0.2.2, dary_heap 0.3.9, data-url 0.3.2, deranged 0.5.8, digest 0.10.7, digest 0.11.3, displaydoc 0.2.7, document-features 0.2.12, dyn-clone 1.0.20, either 1.18.0, enumflags2 0.7.12, enumflags2_derive 0.7.12, enumn 0.1.14, errno 0.3.14, euclid 0.22.14, fdeflate 0.3.7, find-msvc-tools 0.1.14, flate2 1.1.10, font-types 0.10.1, font-types 0.11.3, font-types 0.12.5, form_urlencoded 1.2.3, futures 0.3.34, futures-channel 0.3.34, futures-core 0.3.34, futures-executor 0.3.34, futures-io 0.3.34, futures-macro 0.3.34, futures-sink 0.3.34, futures-task 0.3.34, futures-util 0.3.34, getopts 0.2.24, getrandom 0.2.17, getrandom 0.3.4, getrandom 0.4.3, gif 0.14.2, gimli 0.32.3, glam 0.25.0, glob 0.3.4, gloo-timers 0.4.0, gpu-alloc 0.6.2, gpu-alloc-types 0.3.1, gpu-allocator 0.27.0, gpu-descriptor 0.3.2, gpu-descriptor-types 0.2.0, half 2.7.1, hashbrown 0.15.5, hashbrown 0.16.1, hashbrown 0.17.1, hermit-abi 0.5.3, hex 0.4.3, hkdf 0.13.0, hmac 0.13.0, http 1.5.0, httparse 1.10.1, hybrid-array 0.4.15, iana-time-zone 0.1.65, iana-time-zone-haiku 0.1.2, idna 1.1.0, image 0.25.10, image-webp 0.2.4, img-parts 0.4.0, inout 0.2.2, ipnet 2.12.2, itertools 0.14.0, itoa 1.0.18, jni 0.22.4, jni-macros 0.22.4, jni-sys 0.3.1, jni-sys 0.4.1, jni-sys-macros 0.4.1, jobserver 0.1.35, js-sys 0.3.106, jxl-bitstream 1.1.0, jxl-coding 1.0.1, jxl-color 0.11.0, jxl-frame 0.13.3, jxl-grid 0.6.2, jxl-image 0.13.0, jxl-jbr 0.2.1, jxl-modular 0.11.3, jxl-oxide 0.12.6, jxl-oxide-common 1.0.0, jxl-render 0.12.4, jxl-threadpool 1.0.0, jxl-vardct 0.11.1, keyboard-types 0.8.3, keyring 4.2.0, keyring-core 1.0.0, kurbo 0.10.4, lazy_static 1.5.0, libc 0.2.189, litrs 1.0.0, lock_api 0.4.14, log 0.4.34, lyon 1.0.19, lyon_algorithms 1.0.21, lyon_geom 1.0.19, lyon_path 1.0.19, lyon_tessellation 1.0.22, material-colors 0.4.2, md-5 0.11.0, memmap2 0.9.11, metal 0.32.0, mime 0.3.17, multiversion 0.8.0, multiversion-macros 0.8.0, naga 27.0.3, ndk 0.9.0, ndk-context 0.1.1, ndk-sys 0.6.0+11769913, num 0.4.3, num-bigint 0.4.8, num-complex 0.4.6, num-conv 0.2.2, num-integer 0.1.47, num-iter 0.1.46, num-rational 0.4.2, num-traits 0.2.19, once_cell 1.21.4, openssl-probe 0.2.1, ordered-stream 0.2.0, parking_lot 0.12.5, parking_lot_core 0.9.12, paste 1.0.15, pastey 0.2.3, percent-encoding 2.3.2, pin-utils 0.1.0, piper 0.2.5, pkg-config 0.3.34, png 0.17.16, png 0.18.0, polycool 0.4.0, powerfmt 0.2.0, ppv-lite86 0.2.21, presser 0.3.1, proc-macro-crate 3.5.0, proc-macro-error-attr3 3.1.1, proc-macro-error3 3.1.1, proc-macro2 1.0.107, profiling 1.0.18, quinn 0.11.12, quinn-proto 0.11.19, quinn-udp 0.5.16, quote 1.0.47, rand 0.10.3, rand 0.9.5, rand_chacha 0.9.0, rand_core 0.10.1, rand_core 0.9.5, rand_pcg 0.10.2, range-alloc 0.1.5, rayon 1.12.0, rayon-core 1.13.0, read-fonts 0.35.0, read-fonts 0.39.2, read-fonts 0.41.0, ref-cast 1.0.27, ref-cast-impl 1.0.27, regex 1.13.1, regex-automata 0.4.18, regex-syntax 0.8.11, renderdoc-sys 1.1.0, reqwest 0.13.5, rle-decode-fast 1.0.3, roxmltree 0.20.0, roxmltree 0.21.1, rustc_version 0.4.1, rustls-pki-types 1.15.1, rustls-platform-verifier 0.7.1, rustls-platform-verifier-android 0.2.0, rustversion 1.0.23, scopeguard 1.2.0, scramble-ui 0.1.0, secret-service 5.2.0, security-framework 3.7.0, security-framework-sys 2.17.0, semver 1.0.28, serde 1.0.230, serde_core 1.0.230, serde_derive 1.0.230, serde_derive_internals 0.30.0, serde_json 1.0.157, serde_repr 0.1.21, serde_spanned 0.6.9, serde_spanned 1.1.1, sha1 0.10.7, sha2 0.10.9, sha2 0.11.0, shlex 2.0.1, signal-hook-registry 1.4.8, simdutf8 0.1.5, siphasher 1.0.4, skrifa 0.37.0, skrifa 0.42.1, skrifa 0.44.0, smallvec 1.16.2, smol_str 0.2.2, socket2 0.6.5, softbuffer 0.4.8, stable_deref_trait 1.2.1, static_assertions 1.1.0, subsetter 0.2.6, syn 2.0.119, syn 3.0.6, sys-locale 0.3.2, system-configuration 0.7.0, system-configuration-sys 0.6.0, target-features 0.1.6, tempfile 3.27.0, thiserror 1.0.69, thiserror 2.0.21, thiserror-impl 1.0.69, thiserror-impl 2.0.21, time 0.3.55, time-core 0.1.9, time-macros 0.2.32, tokio-rustls 0.26.6, toml 0.8.23, toml 1.1.6+spec-1.1.0, toml_datetime 0.6.11, toml_datetime 1.1.1+spec-1.1.0, toml_edit 0.22.27, toml_edit 0.25.15+spec-1.1.0, toml_parser 1.1.3+spec-1.1.0, toml_write 0.1.2, toml_writer 1.1.2+spec-1.1.0, ttf-parser 0.25.1, tungstenite 0.29.0, two-face 0.4.5, typenum 1.20.1, unic-langid 0.9.6, unic-langid-impl 0.9.6, unicase 2.8.1, unicode-bidi 0.3.18, unicode-script 0.5.8, unicode-segmentation 1.13.3, unicode-width 0.2.2, ureq 3.5.2, ureq-proto 0.7.2, url 2.5.9, utf8-zero 0.8.1, wasm-bindgen 0.2.129, wasm-bindgen-futures 0.4.79, wasm-bindgen-macro 0.2.129, wasm-bindgen-macro-support 0.2.129, wasm-bindgen-shared 0.2.129, wasm-streams 0.5.0, web-sys 0.3.106, web-time 1.1.0, weezl 0.1.12, wgpu 27.0.1, wgpu-core 27.0.3, wgpu-core-deps-apple 27.0.0, wgpu-core-deps-emscripten 27.0.0, wgpu-core-deps-windows-linux-android 27.0.0, wgpu-hal 27.0.4, wgpu-types 27.0.1, widestring 1.2.1, windows 0.58.0, windows 0.62.2, windows-collections 0.3.2, windows-core 0.58.0, windows-core 0.62.2, windows-future 0.3.2, windows-implement 0.58.0, windows-implement 0.60.2, windows-interface 0.58.0, windows-interface 0.59.3, windows-link 0.2.1, windows-native-keyring-store 1.1.0, windows-numerics 0.3.1, windows-registry 0.6.1, windows-result 0.2.0, windows-result 0.4.1, windows-strings 0.1.0, windows-strings 0.5.1, windows-sys 0.52.0, windows-sys 0.59.0, windows-sys 0.61.2, windows-targets 0.52.6, windows-threading 0.2.1, windows_aarch64_gnullvm 0.52.6, windows_aarch64_msvc 0.52.6, windows_i686_gnu 0.52.6, windows_i686_gnullvm 0.52.6, windows_i686_msvc 0.52.6, windows_x86_64_gnu 0.52.6, windows_x86_64_gnullvm 0.52.6, windows_x86_64_msvc 0.52.6, write-fonts 0.48.1, x11rb 0.13.2, x11rb-protocol 0.13.2, zbus-secret-service-keyring-store 1.0.1

### MIT

android-build 0.1.4, android-properties 0.2.2, ashpd 0.13.13, async-stream 0.3.6, async-stream-impl 0.3.6, bincode 1.3.3, block 0.1.6, block2 0.5.1, block2 0.6.2, bytes 1.12.1, calloop 0.13.0, calloop 0.14.4, calloop-wayland-source 0.3.0, calloop-wayland-source 0.4.1, cfg_aliases 0.2.2, clipboard_x11 0.4.3, color_quant 1.1.0, combine 4.6.8, core_maths 0.1.1, crunchy 0.2.4, data-encoding 2.11.1, dispatch 0.2.0, dlib 0.5.2, endi 1.1.1, fancy-regex 0.16.2, fax 0.2.7, float-cmp 0.9.0, float_next_after 1.0.0, fontconfig-parser 0.5.8, fontdb 0.23.0, fs_extra 1.3.0, generic-array 0.14.7, h2 0.4.19, harfrust 0.3.2, http-body 1.1.0, http-body-util 0.1.5, hyper 1.11.1, hyper-util 0.1.21, i18n-config 0.4.8, i18n-embed 0.16.0, i18n-embed-fl 0.10.1, i18n-embed-impl 0.8.4, iced 0.14.0, iced_core 0.14.0, iced_debug 0.14.0, iced_futures 0.14.0, iced_graphics 0.14.0, iced_highlighter 0.14.0, iced_program 0.14.0, iced_renderer 0.14.0, iced_runtime 0.14.0, iced_tiny_skia 0.14.1, iced_wgpu 0.14.0, iced_widget 0.14.2, iced_winit 0.14.1, imagesize 0.14.0, libflate 2.3.2, libflate_lz77 2.3.0, libm 0.2.16, libredox 0.1.10, lilt 0.8.2, lru 0.16.4, malloc_buf 0.0.6, memoffset 0.9.1, mime_guess 2.0.5, mio 1.2.3, objc 0.2.7, objc-sys 0.3.5, objc2 0.5.2, objc2 0.6.4, objc2-app-kit 0.2.2, objc2-cloud-kit 0.2.2, objc2-contacts 0.2.2, objc2-core-data 0.2.2, objc2-core-image 0.2.2, objc2-core-location 0.2.2, objc2-encode 4.1.0, objc2-foundation 0.2.2, objc2-foundation 0.3.2, objc2-link-presentation 0.2.2, objc2-metal 0.2.2, objc2-quartz-core 0.2.2, objc2-symbols 0.2.2, objc2-ui-kit 0.2.2, objc2-uniform-type-identifiers 0.2.2, objc2-user-notifications 0.2.2, orbclient 0.3.55, ordered-float 5.4.0, pico-args 0.5.0, plist 1.10.1, pulldown-cmark 0.12.2, pulldown-cmark-escape 0.11.0, pulp 0.22.3, pulp-wasm-simd-flag 0.1.1, quick-xml 0.41.0, quick-xml 0.42.0, raw-cpuid 11.6.0, reborrow 0.5.5, redox_syscall 0.4.1, redox_syscall 0.5.18, rfd 0.15.4, rgb 0.8.53, rig-core 0.43.0, rig-http 0.43.0, rig-reqwest 0.43.0, rig-tungstenite 0.43.0, rust-embed 8.12.0, rust-embed-impl 8.12.0, rust-embed-utils 8.12.0, rustybuzz 0.20.1, schannel 0.1.29, schemars 1.2.2, schemars_derive 1.2.2, sctk-adwaita 0.10.1, simd-adler32 0.3.10, slab 0.4.12, smithay-client-toolkit 0.19.2, smithay-client-toolkit 0.20.0, smithay-clipboard 0.7.3, strict-num 0.1.1, strsim 0.11.1, synstructure 0.14.0, syntect 5.3.0, tiff 0.11.3, tokio 1.54.1, tokio-macros 2.7.2, tokio-tungstenite 0.29.0, tokio-util 0.7.19, tower 0.5.3, tower-http 0.6.11, tower-layer 0.3.3, tower-service 0.3.3, tracing 0.1.44, tracing-attributes 0.1.31, tracing-core 0.1.36, try-lock 0.2.5, uds_windows 1.2.1, want 0.3.1, wasmtimer 0.4.3, wayland-backend 0.3.12, wayland-client 0.31.12, wayland-csd-frame 0.3.0, wayland-cursor 0.31.12, wayland-protocols 0.32.10, wayland-protocols-experimental 20250721.0.1, wayland-protocols-misc 0.3.10, wayland-protocols-plasma 0.3.10, wayland-protocols-wlr 0.3.10, wayland-scanner 0.31.11, wayland-sys 0.31.8, window_clipboard 0.5.1, winnow 0.7.15, winnow 1.0.4, winresource 0.1.31, x11-dl 2.21.0, xcursor 0.3.11, xkbcommon-dl 0.4.2, xml-rs 0.8.29, xmlwriter 0.1.0, zbus 5.19.0, zbus_macros 5.19.0, zbus_names 4.3.4, zcheapstr 1.1.0, zmij 1.0.23, zvariant 5.15.0, zvariant_derive 5.15.0, zvariant_utils 4.2.0

### Apache-2.0 OR MIT

addr2line 0.25.1, async-channel 2.5.0, async-executor 1.14.1, async-io 2.6.0, async-lock 3.4.2, async-process 2.5.0, async-signal 0.2.14, async-task 4.7.1, atomic-waker 1.1.2, autocfg 1.5.1, bit-set 0.8.0, bit-vec 0.8.0, blocking 1.7.0, cmov 0.5.4, concurrent-queue 2.5.0, const-oid 0.10.2, ctor 0.10.1, ctutils 0.4.5, dtor 0.8.1, equivalent 1.0.2, event-listener 5.4.2, event-listener-strategy 0.5.4, fastrand 2.5.0, fearless_simd 1.4.0, find-crate 0.6.3, fluent 0.17.0, fluent-bundle 0.16.0, fluent-langneg 0.13.1, fluent-syntax 0.12.0, futures-lite 2.6.1, hayro-jpeg2000 0.6.0, idna_adapter 1.2.2, indexmap 2.14.2, intl-memoizer 0.5.3, kurbo 0.13.1, linebender_resource_handle 0.1.1, md5 0.8.1, muda 0.20.0, multiversion_no_op 1.0.0, no_std_io2 0.9.4, object 0.37.3, parking 2.2.1, pin-project 1.1.13, pin-project-internal 1.1.13, pin-project-lite 0.2.19, polling 3.11.0, portable-atomic 1.15.0, portable-atomic-util 0.2.8, resvg 0.46.0, rustc-hash 2.1.3, simd_cesu8 1.2.0, simplecss 0.2.2, svgtypes 0.16.1, swash 0.2.10, usvg 0.46.0, utf8_iter 1.0.4, uuid 1.26.1, yazi 0.2.1, zeno 0.3.3, zeroize 1.9.0

### MIT/Apache-2.0

bitflags 1.3.2, bitstream-io 4.10.0, core_detect 1.0.0, downcast-rs 1.2.1, etagere 0.2.15, foreign-types 0.5.0, foreign-types-macros 0.2.3, foreign-types-shared 0.3.1, futures-timer 3.0.4, guillotiere 0.6.2, khronos-egl 6.0.0, linked-hash-map 0.5.6, qoi 0.4.1, quick-error 2.0.1, rangemap 1.8.0, rustc-demangle 0.1.28, scoped-tls 1.0.1, send_wrapper 0.6.0, svg_fmt 0.4.5, toml 0.5.11, type-map 0.5.1, unicode-bidi-mirroring 0.4.0, unicode-ccc 0.4.0, unicode-properties 0.1.4, unicode-vo 0.1.0, version_check 0.9.5, yaml-rust 0.4.5

### Unicode-3.0

icu_collections 2.3.0, icu_locale_core 2.3.0, icu_normalizer 2.3.0, icu_normalizer_data 2.3.0, icu_properties 2.3.0, icu_properties_data 2.3.0, icu_provider 2.3.1, litemap 0.8.3, potential_utf 0.1.6, tinystr 0.8.4, writeable 0.6.4, yoke 0.8.3, yoke-derive 0.8.4, zerofrom 0.1.8, zerofrom-derive 0.1.8, zerotrie 0.2.5, zerovec 0.11.8, zerovec-derive 0.11.6

### Apache-2.0

ab_glyph 0.2.33, ab_glyph_rasterizer 0.1.10, clipboard_macos 0.1.1, clipboard_wayland 0.2.2, codespan-reporting 0.12.0, gethostname 1.1.0, gl_generator 0.14.0, glutin_wgl_sys 0.6.1, khronos_api 3.1.0, mundy 0.2.3, owned_ttf_parser 0.25.3, rmcp 3.11.0, spirv 0.3.0+sdk-1.3.268.0, sync_wrapper 1.0.2, unicode-general-category 1.1.0, unicode-linebreak 0.1.5, winit 0.30.13

### Zlib OR Apache-2.0 OR MIT

bytemuck 1.25.2, bytemuck_derive 1.12.1, dispatch2 0.3.1, objc2-app-kit 0.3.2, objc2-cloud-kit 0.3.2, objc2-core-data 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-core-image 0.3.2, objc2-core-text 0.3.2, objc2-core-video 0.3.2, objc2-image-io 0.3.2, objc2-io-surface 0.3.2, objc2-quartz-core 0.3.2, tinyvec 1.13.3

### MIT OR Apache-2.0 OR Zlib

cryoglyph 0.1.0, cursor-icon 1.2.0, glow 0.16.0, lru-slab 0.1.3, raw-window-handle 0.6.2, tiny-xlib 0.2.5, xkeysym 0.2.1, zune-core 0.5.0, zune-inflate 0.2.54, zune-jpeg 0.5.8

### Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT

linux-raw-sys 0.12.1, linux-raw-sys 0.4.15, rustix 0.38.44, rustix 1.1.5, wasi 0.11.1+wasi-snapshot-preview1, wasip2 1.0.4+wasi-0.2.12, wit-bindgen 0.57.1

### BSD-3-Clause

alloc-no-stdlib 2.0.4, alloc-stdlib 0.2.4, exr 1.74.2, lebe 0.5.3, subtle 2.6.1, tiny-skia 0.11.4, tiny-skia-path 0.11.4

### Unlicense OR MIT

aho-corasick 1.1.5, byteorder 1.5.0, byteorder-lite 0.1.0, memchr 2.8.3, termcolor 1.4.1, winapi-util 0.1.11

### Zlib

adler32 1.2.0, foldhash 0.1.5, foldhash 0.2.0, slotmap 1.1.1, zlib-rs 0.6.8

### ISC

libloading 0.8.9, libloading 0.9.0, rustls-webpki 0.103.16, untrusted 0.9.0

### Apache-2.0 OR ISC OR MIT

hyper-rustls 0.27.10, rustls 0.23.46, rustls-native-certs 0.8.4

### Apache-2.0/MIT

bit_field 0.10.3, intl_pluralrules 7.0.2, rustc-hash 1.1.0

### BSD-2-Clause

arrayref 0.3.9, kamadak-exif 0.6.1, mutate_once 0.1.2

### CDLA-Permissive-2.0

webpki-root-certs 1.0.9, webpki-roots 0.26.11, webpki-roots 1.0.9

### (MIT OR Apache-2.0) AND Unicode-3.0

unicode-ident 1.0.26, unicode-normalization 0.1.26

### 0BSD

doctest-file 1.1.1, recvmsg 1.0.0

### BSD-2-Clause OR Apache-2.0 OR MIT

zerocopy 0.8.59, zerocopy-derive 0.8.59

### BSD-3-Clause OR Apache-2.0

moxcms 0.8.1, pxfm 0.1.30

### BSD-3-Clause OR MIT OR Apache-2.0

num_enum 0.7.6, num_enum_derive 0.7.6

### BSL-1.0

clipboard-win 5.4.1, error-code 3.4.0

### MIT OR Apache-2.0 OR LGPL-2.1-or-later

r-efi 5.3.0, r-efi 6.0.0

### MIT OR Zlib OR Apache-2.0

miniz_oxide 0.8.9, miniz_oxide 0.9.1

### Unlicense/MIT

same-file 1.0.6, walkdir 2.5.0

### (Apache-2.0 OR MIT) AND BSD-3-Clause

encoding_rs 0.8.42

### 0BSD OR Apache-2.0

interprocess 2.4.4

### 0BSD OR MIT OR Apache-2.0

adler2 2.0.1

### Apache-2.0 / MIT

fnv 1.0.7

### Apache-2.0 AND ISC

ring 0.17.14

### Apache-2.0 AND MIT

dpi 0.1.2

### Apache-2.0 OR GPL-2.0-only

self_cell 1.3.0

### BSD-3-Clause/MIT

brotli-decompressor 5.0.3

### CC0-1.0

hexf-parse 0.2.1

### CC0-1.0 OR MIT-0 OR Apache-2.0

dunce 1.0.5

### ISC AND (Apache-2.0 OR ISC)

aws-lc-rs 1.18.1

### ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)

aws-lc-sys 0.45.0

### LGPL-2.1

rawler 0.8.0
