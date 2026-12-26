# Synthetic media privacy gate

**Offline research, not a general redaction tool.** This Rust harness creates
one artificial image and one four-second artificial video with known
coordinate and metadata controls. It invokes only local ImageMagick,
FFmpeg and FFprobe commands. It never accepts a user photo or recording.
No actual identity, key, wallet, network or payment is used.

## Prerequisites (manual setup, then offline)

- [Official Rust installer](https://rustup.rs/) and the pinned Rust 1.100.1
  toolchain. Prepare locked packages once with `cargo +1.100.1 fetch --locked`;
  later compilation and execution use `--offline`.
- [ImageMagick 7](https://imagemagick.org/script/download.php): `magick` must
  be on PATH, with PNG/JPEG and the DejaVu Sans font available. Install
  [DejaVu Fonts](https://dejavu-fonts.github.io/) if the font is absent.
- [FFmpeg and FFprobe](https://ffmpeg.org/download.html) on PATH, with the
  FFV1, PCM, SubRip and libx264rgb encoders and a compatible Matroska/MP4
  muxer. Check the build rather than assuming any distribution includes
  these.
- Linux x86_64 with ImageMagick 7.1.1-43 and FFmpeg 7.1.6 was tested.
  Windows 11 with ImageMagick 7.1.2-38 and FFmpeg 9.1 passed the corrected
  caption gate on 26 December; the initial version stopped safely.
  macOS remains **NOT TESTED**. Windows users may use the
  documented official installers or WSL2 after explicitly preparing it.
  No automatic installs, no charges, no Docker or downloads while running.

From the repo root, after preparation, the following commands work in Bash
and use the same Rust arguments in Windows CMD (replace the fresh directory
with a suitable local Windows path):

```text
cargo +1.100.1 fmt --check --manifest-path experiments/satsisquorum-media-redaction/Cargo.toml
cargo +1.100.1 test --locked --offline --manifest-path experiments/satsisquorum-media-redaction/Cargo.toml
cargo +1.100.1 clippy --locked --offline --all-targets --manifest-path experiments/satsisquorum-media-redaction/Cargo.toml -- -D warnings
cargo +1.100.1 run --locked --offline --manifest-path experiments/satsisquorum-media-redaction/Cargo.toml -- --synthetic-only results-media-new
```

The output path must not exist; keep any preceding experiment unchanged.
The run retains its source and derivative files locally and prints/writes
`report.json`. A failing command does not write a PASS report. The output
contains only generated fiction, but this example is not permission to
commit actual evidence; retain real personal media outside public history.

The two ordinary unit tests do not require the external tools. The
caption check now explicitly decodes all 48 frames; builds supporting
`-analyze_frames` use it and older builds use `-show_frames`. Both require
an explicit zero caption count and allow only the known x264 auxiliary
frame data in this fixed fixture. Missing, malformed, incomplete, or
unrecognized evidence fails closed. See [FFprobe documentation](https://ffmpeg.org/ffprobe.html).
An encoder SEI category is not proof of harmless data in arbitrary media. The external
synthetic media suite is optional and intentionally separate from the
existing eight-crate offline runner. Do not silently include potential
media dependencies in its prerequisite chain.

[What was validated and how to redact privately](../../docs/satsisquorum-n02-redaction.md) ·
[Exact recorded Linux result](../../docs/evidence/satsisquorum-n02-redaction-linux.json).

[Cross-platform caption compatibility receipt](../../docs/evidence/n02a-caption-compatibility-2026-12-26.json).
