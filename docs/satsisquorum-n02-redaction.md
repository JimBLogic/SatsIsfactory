# N02-A: offline media redaction, not proof of anonymity

**24 December 2026 — verified synthetic fixture only.** This first
sub-gate of N02 examines the media preparation boundary before any private
Nostr transport or actual case settlement. No real personal information,
carrier records, commercial evidence or human participants were used.

## Recommended open-source tools (not all personally tested)

| User and purpose | Candidate | Practical guidance |
|---|---|---|
| Desktop photography (Windows / Linux) | [GIMP](https://www.gimp.org/) | Use a fully opaque rectangle over sensitive text, shipping labels and faces, and flatten to a separate exported PNG/JPEG. Disable metadata saving; review [GIMP's metadata documentation](https://docs.gimp.org/3.2/en/gimp-image-metadata.html). |
| Desktop video (Windows / Linux) | [Kdenlive](https://kdenlive.org/) | [Motion tracking](https://docs.kdenlive.org/en/compositing/masking_and_tracking/tracking.html) assists with moving masks. Prefer an opaque mask for identifiers, review each portion and manually correct missed tracking. Export a separate continuous derivative and remove identifying audio when it is not necessary to the evidence. |
| Mobile photo candidate (Android) | [Image Toolbox](https://github.com/T8RIN/ImageToolbox) | Investigate the FOSS build, its local face masking and EXIF controls; the market build has different components. Test the chosen version offline with fictional files before reliance. |
| Mobile or desktop photo candidate | [Image Scrubber](https://github.com/everestpipkin/image-scrubber) | The project documents browser-local photo redaction and EXIF removal; supports opaque painting. Review the version, resolution limits and actual offline behavior. Not a video tool. |
| Local automation / validation | [ImageMagick](https://imagemagick.org/command-line-options/) and [FFmpeg/FFprobe](https://www.ffmpeg.org/ffmpeg.html) | Explicitly render flattened output, remove unwanted metadata and retain only necessary streams; verify outputs separately. These were the tools actually exercised by the synthetic Rust harness. |

GIMP, Kdenlive, Image Toolbox and Image Scrubber are recommendations based
on their project documentation, **not application test results**. For this
use case I would recommend a plain opaque mark over names, addresses,
tracking/QR codes, document numbers and similar identifiers rather than
blur or coarse pixelation alone. It is not necessary to reconstruct or
infer hidden information: the policy intentionally rejects visible
non-opaque pixels inside a known sensitive region. Never redact data required
to substantiate the agreed delivery condition and then present the result as
complete. If necessary evidence cannot be safely disclosed, refer the case.

## Actual synthetic test visual

Frame 20 of the artificial four-second video. The blue item marker and bottom
sequence marker are intentionally left visible; the white fictional label
moves across the first 48 frames, and the barcode-like reflection appears
on frames 15 through 30. The preview images below are metadata-free
extractions for explanation, not substitutes for the original hashed files.

| Before: planted fictional identifiers | Incomplete mask: rejected | Complete opaque policy: passed |
|---|---|---|
| ![Synthetic address and barcode-like reflection visible](../assets/diagrams/n02-synthetic-preview/before.png) | ![Incomplete masking leaves digits and barcode-like reflection visible](../assets/diagrams/n02-synthetic-preview/incomplete.png) | ![Opaque known regions cover both fictional labels, with item and sequence marker unchanged](../assets/diagrams/n02-synthetic-preview/after.png) |

## Observed Linux results

| Check | Result |
|---|---|
| PNG still with fictional text metadata | PASS: both known regions covered, all other pixels unchanged; metadata canary removed. |
| Separate JPEG with actual EXIF/GPS fields | PASS: fictional artist and 0,0 GPS positive controls detected in original; derivative PNG contains no such fields and preserves pixels outside the masks. |
| PNG container | PASS: exact synthetic output contained only IHDR, IDAT and IEND, with no trailing bytes. |
| Deliberately incomplete mask / mosaic | Both rejected by the opaque region policy. This is not a test of reverse engineering or privacy guarantees of every mosaic implementation. |
| Video 640×360, 12 fps, 4 seconds | **48/48** frames passed exact pixel separation; all unmasked pixels and sequence markers unchanged. |
| Narrow, incorrect mask | Full policy passed **0/48**; **44/48** frames had exposed planted regions. |
| Video streams and tags | Original had four tracks: video, silent test audio, subtitle, text attachment. Derivative had only video. Fictional metadata/captions/attachment and chapter controls absent; output tag keys explicitly checked. |
| Original vs derivative | Separate SHA-256 commitments, original files unchanged, existing output path refused without altering its prior report. |
| Software gate | One Rust unit test (including one-pixel error/changed item rejection), locked dependency checks, formatting and strict Clippy PASS. |

**Environment:** native Linux x86_64; Rust 1.100.1; ImageMagick 7.1.1-43,
FFmpeg 7.1.6. A lossless RGB H.264 derivative enabled exact pixel comparison;
ordinary phone exports may be lossy, and a production client must validate
the actual codecs and review workflow. No visible image or video was
uploaded to a public service. Windows 11 passed on 26 December after a compatibility fix; native mobile execution remains pending.

[Reproduce the Rust tool](../experiments/satsisquorum-media-redaction/README.md) ·
[Machine-readable result and provenance](evidence/satsisquorum-n02-redaction-linux.json).

## Proposed product flow (not implemented)

1. Record a neutral, well-framed parcel and opening without showing unnecessary
   personal information. Preserve the private original.
2. On the device, propose masked regions from a carefully reviewed local
   tool. The person confirms the regions, including frame entrances,
   reflections, labels and audio. No unsupported automatic acceptance.
3. Export flattened redacted evidence, preserving relevant chronology when
   feasible. Inspect the rendered artifact and check streams, metadata and
   additional privacy leaks. Keep original and derivative checksums distinct.
4. Sign a case-scoped manifest that states transformations and evidence
   limitations. Send only the minimized derivative to authorized reviewers
   under the separately designed transport. Do not imply the derivative is
   an untouched original.
5. Where a redaction makes the evidence insufficient, offer a lawful,
   purpose-limited exception or referral. Never decide fault based on a
   refusal to reveal unnecessary personal data.

Passing known synthetic controls neither detects unknown PII nor establishes
authentic physical evidence, truthful human review, cryptographic anonymity,
real encrypted storage, Nostr interoperability, compliance or complete N02.
Those stages must receive separate validation.

See [N02 evidence and privacy roundtable](satsisquorum-physical-evidence-privacy.md)
and [N01 linked synthetic settlement](satsisquorum-n01.md).

## Windows 11 compatibility follow-up (26 December)

The initial execution on FFprobe 9.1 stopped because `closed_captions` was omitted without `-analyze_frames`, not because the report established leaked captions. The corrected probe decodes all 48 frames, requires explicit zero captions and rejects unknown auxiliary frame data. Both platforms passed two unit tests, formatting, strict Clippy and the full synthetic media fixture; 0/48 incomplete frames passed, with 44 exposed planted regions, and exactly one output track. The original source and failed run were preserved. Different encoder versions need not produce identical video bytes. [Cross-platform receipt](evidence/n02a-caption-compatibility-2026-12-26.json). This is not a general media anonymity test.

Follow-up Windows continuity: [N02-B](satsisquorum-n02b-continuity.md#native-windows-11-reproduction--26-december) passed with the corrected derivative; the derivative hash was cross-checked.
