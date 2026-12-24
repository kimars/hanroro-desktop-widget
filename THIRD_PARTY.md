# Third-party components

The application backend and Windows workers are Rust. The original interface uses Qt 6.8.3 (Qt Quick, Widgets, Multimedia and UiTools), dynamically linked under LGPL v3. License texts are included in `licenses/`. Users may replace these Qt shared libraries with compatible modified versions and may debug such modifications. The application does not restrict those rights.

Corresponding Qt 6.8.3 source: https://download.qt.io/archive/qt/6.8/6.8.3/single/qt-everywhere-src-6.8.3.tar.xz

Qt Multimedia's FFmpeg backend uses FFmpeg under LGPL v2.1 or later. Source and licensing: https://ffmpeg.org/legal.html. Qt's exact FFmpeg configuration and source records: https://code.qt.io/cgit/qt/qtmultimedia.git/tree/src/3rdparty/ffmpeg?h=v6.8.3

The qmetaobject-rs bridge is MIT licensed; its pinned source revision is in Cargo.lock. Direct Rust dependencies and versions are listed in Cargo.toml and Cargo.lock. The application source is available at https://github.com/kimars/hanroro-desktop-widget.

NanumSquareRound and Jua font licenses remain in assets/fonts. Existing supplied photographs and artwork remain assets. Artist catalog metadata provenance is recorded in assets/hanroro/catalog.json. Catalog playback uses media files selected by the user; no protected recordings are downloaded or bundled.

No Python runtime, PySide6, egui, WGPU frontend or WebView runtime is packaged.
