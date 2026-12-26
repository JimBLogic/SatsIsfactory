//! Synthetic-only offline test of opaque image and video redaction.
//! Not a general evidence sanitiser. No user media or network input.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const W: usize = 640;
const H: usize = 360;
const FRAME: usize = W * H * 3;
const FRAMES: usize = 48;
const FPS: usize = 12;
const META: &str = "SYNTHETIC_META_CANARY_71F2";
const CAPTION: &str = "SYNTHETIC_CAPTION_CANARY_B44D";
const ATTACHMENT: &str = "SYNTHETIC_ATTACHMENT_CANARY_A207";

#[derive(Clone, Copy)]
struct Rect(usize, usize, usize, usize);
impl Rect {
    fn contains(self, x: usize, y: usize) -> bool {
        x >= self.0 && x < self.2 && y >= self.1 && y < self.3
    }
}
const LABEL_MASK: Rect = Rect(10, 40, 335, 115);
const REFLECTION_MASK: Rect = Rect(490, 230, 635, 310);
const ITEM: Rect = Rect(365, 125, 465, 225);

fn run(program: &str, args: &[&str], work: &Path) -> Result<Vec<u8>> {
    let output = Command::new(program)
        .args(args)
        .current_dir(work)
        .output()?;
    if !output.status.success() {
        return Err(format!("{program}: {}", String::from_utf8_lossy(&output.stderr)).into());
    }
    Ok(output.stdout)
}
fn required(ok: bool, message: &str) -> Result<()> {
    if !ok {
        return Err(message.to_owned().into());
    }
    Ok(())
}
fn digest(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn hash_file(p: &Path) -> Result<String> {
    Ok(digest(&fs::read(p)?))
}
fn rectangle(frame: &mut [u8], r: Rect, color: [u8; 3]) {
    for y in r.1..r.3 {
        for x in r.0..r.2 {
            let i = (y * W + x) * 3;
            frame[i..i + 3].copy_from_slice(&color);
        }
    }
}
fn paste(frame: &mut [u8], patch: &[u8], x: usize, y: usize, w: usize, h: usize) {
    for row in 0..h {
        let start = ((y + row) * W + x) * 3;
        frame[start..start + w * 3].copy_from_slice(&patch[row * w * 3..(row + 1) * w * 3]);
    }
}
fn exif_fixture(jpeg: &[u8]) -> Result<Vec<u8>> {
    required(jpeg.starts_with(&[0xff, 0xd8]), "Invalid JPEG fixture")?;
    // Minimal little-endian TIFF APP1 payload. Fictional artist; location
    // 0,0 is deliberately synthetic. This is a metadata removal control.
    let artist = b"FICTIONAL_ARTIST\0";
    let artist_offset = 38u32;
    let gps_offset = artist_offset + artist.len() as u32;
    let rationals = gps_offset + 54;
    let mut tiff = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
    fn entry(v: &mut Vec<u8>, tag: u16, typ: u16, count: u32, data: u32) {
        v.extend(tag.to_le_bytes());
        v.extend(typ.to_le_bytes());
        v.extend(count.to_le_bytes());
        v.extend(data.to_le_bytes());
    }
    tiff.extend(2u16.to_le_bytes());
    entry(&mut tiff, 0x013b, 2, artist.len() as u32, artist_offset);
    entry(&mut tiff, 0x8825, 4, 1, gps_offset);
    tiff.extend(0u32.to_le_bytes());
    tiff.extend(artist);
    tiff.extend(4u16.to_le_bytes());
    entry(&mut tiff, 1, 2, 2, b'N' as u32);
    entry(&mut tiff, 2, 5, 3, rationals);
    entry(&mut tiff, 3, 2, 2, b'E' as u32);
    entry(&mut tiff, 4, 5, 3, rationals + 24);
    tiff.extend(0u32.to_le_bytes());
    for _ in 0..6 {
        tiff.extend(0u32.to_le_bytes());
        tiff.extend(1u32.to_le_bytes());
    }
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend(tiff);
    let mut result = vec![0xff, 0xd8, 0xff, 0xe1];
    result.extend(u16::try_from(payload.len() + 2)?.to_be_bytes());
    result.extend(payload);
    result.extend_from_slice(&jpeg[2..]);
    Ok(result)
}
fn black_region(frame: &[u8], r: Rect) -> bool {
    (r.1..r.3).all(|y| {
        (r.0..r.2).all(|x| {
            let i = (y * W + x) * 3;
            frame[i..i + 3] == [0, 0, 0]
        })
    })
}
fn clean_png_chunks(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return false;
    }
    let mut i = 8;
    let mut idat = false;
    while i + 12 <= bytes.len() {
        let n = u32::from_be_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]) as usize;
        let kind = &bytes[i + 4..i + 8];
        let Some(end) = i.checked_add(12).and_then(|v| v.checked_add(n)) else {
            return false;
        };
        if end > bytes.len() {
            return false;
        }
        match kind {
            b"IHDR" if i == 8 && n == 13 => (),
            b"IDAT" => idat = true,
            b"IEND" => return n == 0 && idat && end == bytes.len(),
            _ => return false,
        }
        i = end;
    }
    false
}
fn allowed_tags(v: &Value, allowed: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|tags| tags.keys().all(|k| allowed.contains(&k.as_str())))
}
fn photo(work: &Path, path: &str) -> Result<Vec<u8>> {
    run(
        "magick",
        &[path, "-alpha", "off", "-depth", "8", "rgb:-"],
        work,
    )
}
fn raw_video(work: &Path, path: &str) -> Result<Vec<u8>> {
    run(
        "ffmpeg",
        &[
            "-v", "error", "-i", path, "-map", "0:v:0", "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
        ],
        work,
    )
}
fn probe(work: &Path, path: &str) -> Result<Value> {
    let bytes = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_format",
            "-show_streams",
            "-show_chapters",
            "-of",
            "json",
            path,
        ],
        work,
    )?;
    Ok(serde_json::from_slice(&bytes)?)
}
// Decode the entire fixed test video. New FFprobe versions expose
// closed_captions only with -analyze_frames; older versions still expose it
// after -show_frames. Independently inspect every decoded frame's side data
// on both paths rather than treating an omitted field as zero.
fn probe_caption_frames(work: &Path, path: &str) -> Result<(Value, &'static str)> {
    let help = run("ffprobe", &["-h", "full"], work)?;
    let help = String::from_utf8_lossy(&help);
    let analyze = help
        .lines()
        .any(|line| line.split_whitespace().next() == Some("-analyze_frames"));
    let mut args = vec!["-v", "error", "-show_frames", "-show_streams"];
    if analyze {
        args.push("-analyze_frames");
    }
    args.extend([
        "-show_entries",
        "frame=media_type:frame_side_data=side_data_type:stream=closed_captions",
        "-of",
        "json",
        path,
    ]);
    let bytes = run("ffprobe", &args, work)?;
    let mode = if analyze {
        "explicit_analyze_frames"
    } else {
        "legacy_full_frame_decode"
    };
    Ok((serde_json::from_slice(&bytes)?, mode))
}
fn captions_absent(probe: &Value) -> bool {
    let Some(streams) = probe["streams"].as_array() else {
        return false;
    };
    if streams.len() != 1 || streams[0]["closed_captions"].as_u64() != Some(0) {
        return false;
    }
    let Some(frames) = probe["frames"].as_array() else {
        return false;
    };
    frames.len() == FRAMES
        && frames.iter().all(|frame| {
            frame["media_type"] == "video"
                && match frame.get("side_data_list") {
                    None => true,
                    Some(side_data) => side_data.as_array().is_some_and(|entries| {
                        entries.iter().all(|entry| {
                            // Only the known x264 encoder SEI category in
                            // this generated fixture. Unknown side data fails
                            // closed; this is not a general media scrubber.
                            entry["side_data_type"] == "H.26[45] User Data Unregistered SEI message"
                        })
                    }),
                }
        })
}
fn content_absent(v: &Value, canary: &str) -> bool {
    !v.to_string().contains(canary)
}
fn pixel_equal_region(a: &[u8], b: &[u8], r: Rect) -> bool {
    (r.1..r.3).all(|y| {
        let start = (y * W + r.0) * 3;
        let end = (y * W + r.2) * 3;
        a[start..end] == b[start..end]
    })
}
/// Every pixel within expected masks must be fully opaque black, and all
/// unmasked pixels (including the item and frame counter) must be unchanged.
/// Lossless synthetic exports are deliberately used for exact comparison.
fn verify_frame(original: &[u8], derivative: &[u8]) -> bool {
    if original.len() != FRAME || derivative.len() != FRAME {
        return false;
    }
    for y in 0..H {
        for x in 0..W {
            let i = (y * W + x) * 3;
            let is_masked = LABEL_MASK.contains(x, y) || REFLECTION_MASK.contains(x, y);
            if is_masked {
                if derivative[i..i + 3] != [0, 0, 0] {
                    return false;
                }
            } else if original[i..i + 3] != derivative[i..i + 3] {
                return false;
            }
        }
    }
    pixel_equal_region(original, derivative, ITEM)
}
fn all_frames(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<FRAME>()
        .0
        .iter()
        .zip(b.as_chunks::<FRAME>().0.iter())
        .filter(|(x, y)| verify_frame(*x, *y))
        .count()
}
fn export_video(work: &Path, out: &str, filter: &str) -> Result<()> {
    run(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-i",
            "original.mkv",
            "-map",
            "0:v:0",
            "-map_metadata",
            "-1",
            "-map_metadata:s:v",
            "-1",
            "-map_chapters",
            "-1",
            "-an",
            "-sn",
            "-dn",
            "-vf",
            filter,
            "-c:v",
            "libx264rgb",
            "-crf",
            "0",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "rgb24",
            "-y",
            out,
        ],
        work,
    )?;
    Ok(())
}
fn video_only(v: &Value) -> bool {
    v["streams"].as_array().is_some_and(|s| {
        s.len() == 1 && s[0]["codec_type"] == "video" && s[0]["disposition"]["attached_pic"] == 0
    }) && v["chapters"].as_array().is_some_and(Vec::is_empty)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    required(
        args.len() == 2 && args[0] == "--synthetic-only",
        "Usage: satsisquorum-media-redaction --synthetic-only FRESH_OUTPUT_DIRECTORY",
    )?;
    let work = Path::new(&args[1]);
    required(!work.exists(), "Refusing existing output directory")?;
    fs::create_dir(work)?;
    let work = work.canonicalize()?;
    let work = work.as_path();
    let magick_version = String::from_utf8(run("magick", &["-version"], work)?)?;
    let ffmpeg_version = String::from_utf8(run("ffmpeg", &["-version"], work)?)?;
    let _ = run("ffprobe", &["-version"], work)?;
    // All data below is explicitly fictional. The visible address-like text is
    // generated once, then placed at known moving coordinates.
    let label = run(
        "magick",
        &[
            "-size",
            "150x54",
            "xc:white",
            "-font",
            "DejaVu-Sans",
            "-pointsize",
            "12",
            "-fill",
            "black",
            "-annotate",
            "+5+16",
            "FAKE PERSON",
            "-annotate",
            "+5+32",
            "TEST STREET 123",
            "-annotate",
            "+5+47",
            "FAKE-ID-834",
            "-depth",
            "8",
            "rgb:-",
        ],
        work,
    )?;
    required(label.len() == 150 * 54 * 3, "Unexpected label size")?;
    let mut frames = Vec::with_capacity(FRAME * FRAMES);
    for n in 0..FRAMES {
        let mut frame = vec![48; FRAME];
        rectangle(&mut frame, Rect(350, 110, 475, 240), [175, 125, 70]);
        rectangle(&mut frame, ITEM, [16, 110, 180]);
        // Generic item-state marker changes over time (preserves chronology).
        rectangle(&mut frame, Rect(380, 150, 390 + n, 165), [250, 220, 40]);
        paste(&mut frame, &label, 20 + 3 * n, 50, 150, 54);
        if (15..=30).contains(&n) {
            // Fictional reflection / barcode canary adjacent to the item.
            rectangle(&mut frame, Rect(505, 245, 620, 294), [235, 235, 235]);
            for x in (510..618).step_by(6) {
                rectangle(&mut frame, Rect(x, 249, x + 3, 288), [0, 0, 0]);
            }
        }
        // Visual frame-sequence marker outside the masks.
        rectangle(&mut frame, Rect(20, 330, 21 + n * 3, 340), [220, 230, 250]);
        frames.extend(frame);
    }
    let photo_frame = &frames[20 * FRAME..21 * FRAME];
    let mut ppm = format!("P6\n{W} {H}\n255\n").into_bytes();
    ppm.extend_from_slice(photo_frame);
    fs::write(work.join("fixture.ppm"), ppm)?;
    run(
        "magick",
        &[
            "fixture.ppm",
            "-set",
            "comment",
            META,
            "-set",
            "author",
            "FICTIONAL_AUTHOR",
            "PNG24:original.png",
        ],
        work,
    )?;
    let photo_hash = hash_file(&work.join("original.png"))?;
    let photo_meta = String::from_utf8(run(
        "magick",
        &["identify", "-verbose", "original.png"],
        work,
    )?)?;
    required(
        photo_meta.contains(META),
        "Photo metadata positive control failed",
    )?;
    let original_photo = photo(work, "original.png")?;
    required(original_photo == photo_frame, "Original photo changed")?;
    run(
        "magick",
        &[
            "original.png",
            "-strip",
            "-fill",
            "black",
            "-stroke",
            "none",
            "-draw",
            "rectangle 10,40 334,114 rectangle 490,230 634,309",
            "PNG24:redacted.png",
        ],
        work,
    )?;
    run(
        "magick",
        &[
            "original.png",
            "-strip",
            "-fill",
            "black",
            "-stroke",
            "none",
            "-draw",
            "rectangle 10,40 334,114",
            "PNG24:incomplete.png",
        ],
        work,
    )?;
    run(
        "magick",
        &[
            "original.png",
            "(",
            "+clone",
            "-crop",
            "325x75+10+40",
            "+repage",
            "-scale",
            "16x4!",
            "-scale",
            "325x75!",
            ")",
            "-geometry",
            "+10+40",
            "-composite",
            "-fill",
            "black",
            "-stroke",
            "none",
            "-draw",
            "rectangle 490,230 634,309",
            "-strip",
            "PNG24:mosaic.png",
        ],
        work,
    )?;
    required(
        !verify_frame(&original_photo, &photo(work, "mosaic.png")?),
        "Mosaic should not meet opaque-region policy",
    )?;
    required(
        clean_png_chunks(&fs::read(work.join("redacted.png"))?),
        "Unexpected PNG ancillary chunks or bytes",
    )?;
    let redacted_photo = photo(work, "redacted.png")?;
    required(
        verify_frame(&original_photo, &redacted_photo),
        "Photo visual gate failed",
    )?;
    required(
        !verify_frame(&original_photo, &photo(work, "incomplete.png")?),
        "Incomplete photo incorrectly passed",
    )?;
    let inspected_photo = String::from_utf8(run(
        "magick",
        &["identify", "-verbose", "redacted.png"],
        work,
    )?)?;
    required(
        !inspected_photo.contains(META) && !inspected_photo.contains("FICTIONAL_AUTHOR"),
        "Photo metadata gate failed",
    )?;
    required(
        !fs::read(work.join("redacted.png"))?
            .windows(META.len())
            .any(|x| x == META.as_bytes()),
        "Photo metadata bytes persisted",
    )?;
    required(
        hash_file(&work.join("original.png"))? == photo_hash,
        "Original photo overwritten",
    )?;
    // Independent EXIF+GPS positive control in a JPEG container.
    run(
        "magick",
        &["fixture.ppm", "-strip", "-quality", "95", "base.jpg"],
        work,
    )?;
    fs::write(
        work.join("original-exif.jpg"),
        exif_fixture(&fs::read(work.join("base.jpg"))?)?,
    )?;
    let exif_hash = hash_file(&work.join("original-exif.jpg"))?;
    let before_exif = String::from_utf8(run(
        "magick",
        &["identify", "-verbose", "original-exif.jpg"],
        work,
    )?)?;
    required(
        before_exif.contains("FICTIONAL_ARTIST")
            && before_exif.contains("GPSLatitude")
            && before_exif.contains("GPSLongitude"),
        "EXIF/GPS positive control failed",
    )?;
    run(
        "magick",
        &[
            "original-exif.jpg",
            "-strip",
            "-fill",
            "black",
            "-stroke",
            "none",
            "-draw",
            "rectangle 10,40 334,114 rectangle 490,230 634,309",
            "PNG24:redacted-exif.png",
        ],
        work,
    )?;
    required(
        clean_png_chunks(&fs::read(work.join("redacted-exif.png"))?),
        "Unexpected EXIF-derived PNG chunks",
    )?;
    let after_exif = String::from_utf8(run(
        "magick",
        &["identify", "-verbose", "redacted-exif.png"],
        work,
    )?)?;
    required(
        !after_exif.contains("FICTIONAL_ARTIST")
            && !after_exif.contains("GPSLatitude")
            && !after_exif.contains("GPSLongitude"),
        "EXIF/GPS persisted in derivative",
    )?;
    required(
        verify_frame(
            &photo(work, "original-exif.jpg")?,
            &photo(work, "redacted-exif.png")?,
        ),
        "JPEG-derived visual gate failed",
    )?;
    required(
        hash_file(&work.join("original-exif.jpg"))? == exif_hash,
        "EXIF original overwritten",
    )?;
    fs::write(work.join("frames.rgb"), &frames)?;
    fs::write(
        work.join("captions.srt"),
        format!("1\n00:00:00,000 --> 00:00:04,000\n{CAPTION}\n"),
    )?;
    fs::write(work.join("attachment.txt"), ATTACHMENT)?;
    fs::write(work.join("chapters.ffmeta"), format!(";FFMETADATA1\ncomment={META}\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=4000\ntitle={META}\n"))?;
    // Silent test audio stream only, not generated speech or audible audio:
    // this exercises explicit track removal in a purely synthetic container.
    run(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgb24",
            "-video_size",
            "640x360",
            "-framerate",
            "12",
            "-i",
            "frames.rgb",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=mono",
            "-i",
            "captions.srt",
            "-i",
            "chapters.ffmeta",
            "-map",
            "0:v:0",
            "-map",
            "1:a:0",
            "-map",
            "2:s:0",
            "-map_metadata",
            "3",
            "-map_chapters",
            "3",
            "-metadata:s:v:0",
            "title=SYNTHETIC_META_CANARY_71F2",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "bgr0",
            "-c:a",
            "pcm_s16le",
            "-c:s",
            "srt",
            "-t",
            "4",
            "-attach",
            "attachment.txt",
            "-metadata:s:t:0",
            "mimetype=text/plain",
            "-y",
            "original.mkv",
        ],
        work,
    )?;
    let before = probe(work, "original.mkv")?;
    required(
        before["streams"].as_array().is_some_and(|s| {
            s.iter().any(|a| a["codec_type"] == "audio")
                && s.iter().any(|a| a["codec_type"] == "subtitle")
                && s.iter().any(|a| a["codec_type"] == "attachment")
        }),
        "Input track controls missing",
    )?;
    required(
        !content_absent(&before, META)
            && before["chapters"].as_array().is_some_and(|s| !s.is_empty()),
        "Input metadata/chapter controls missing",
    )?;
    required(
        fs::read(work.join("original.mkv"))?
            .windows(ATTACHMENT.len())
            .any(|x| x == ATTACHMENT.as_bytes()),
        "Input attachment payload missing",
    )?;
    let caption_dump = run(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-i",
            "original.mkv",
            "-map",
            "0:s:0",
            "-f",
            "srt",
            "-",
        ],
        work,
    )?;
    required(
        String::from_utf8_lossy(&caption_dump).contains(CAPTION),
        "Input caption control missing",
    )?;
    let video_hash = hash_file(&work.join("original.mkv"))?;
    let original_video = raw_video(work, "original.mkv")?;
    required(
        original_video == frames,
        "Original video differs from generated fixture",
    )?;
    export_video(work,"redacted.mp4","drawbox=x=10:y=40:w=325:h=75:color=black:t=fill,drawbox=x=490:y=230:w=145:h=80:color=black:t=fill")?;
    export_video(
        work,
        "incomplete.mp4",
        "drawbox=x=10:y=40:w=170:h=75:color=black:t=fill",
    )?;
    let output_video = raw_video(work, "redacted.mp4")?;
    let incomplete = raw_video(work, "incomplete.mp4")?;
    required(
        output_video.len() == FRAMES * FRAME && incomplete.len() == FRAMES * FRAME,
        "Frame count changed",
    )?;
    // Compare the actual planted data rectangles, not just mask policy:
    // the narrow negative control lets a moving label and reflection escape.
    let mut leaking_incomplete = 0;
    for n in 0..FRAMES {
        let from = n * FRAME;
        let to = from + FRAME;
        let label = Rect(20 + 3 * n, 50, 170 + 3 * n, 104);
        let refl = Rect(505, 245, 620, 294);
        required(
            !black_region(&original_video[from..to], label),
            "Moving label positive control missing",
        )?;
        required(
            black_region(&output_video[from..to], label),
            "Moving label exposure",
        )?;
        if (15..=30).contains(&n) {
            required(
                !black_region(&original_video[from..to], refl),
                "Reflection positive control missing",
            )?;
            required(
                black_region(&output_video[from..to], refl),
                "Reflection exposure",
            )?;
        }
        if !black_region(&incomplete[from..to], label)
            || ((15..=30).contains(&n) && !black_region(&incomplete[from..to], refl))
        {
            leaking_incomplete += 1;
        }
    }
    required(
        leaking_incomplete > 0,
        "Incomplete control did not expose a planted region",
    )?;
    let correct = all_frames(&original_video, &output_video);
    let incorrect = all_frames(&original_video, &incomplete);
    required(correct == FRAMES, "Video every-frame visual gate failed")?;
    required(incorrect < FRAMES, "Incomplete video incorrectly passed")?;
    let after = probe(work, "redacted.mp4")?;
    required(
        allowed_tags(
            &after["format"]["tags"],
            &[
                "major_brand",
                "minor_version",
                "compatible_brands",
                "encoder",
            ],
        ) && allowed_tags(
            &after["streams"][0]["tags"],
            &["language", "handler_name", "vendor_id", "encoder"],
        ),
        "Unexpected output metadata tags",
    )?;
    let (caption_probe, caption_scan_mode) = probe_caption_frames(work, "redacted.mp4")?;
    required(
        captions_absent(&caption_probe),
        "Embedded closed captions, unexpected frame side data or incomplete caption scan",
    )?;
    required(
        video_only(&after),
        "Unexpected audio, attachment, caption or chapter",
    )?;
    for marker in [META, CAPTION, ATTACHMENT] {
        required(content_absent(&after, marker), "Metadata canary persisted")?;
        required(
            !fs::read(work.join("redacted.mp4"))?
                .windows(marker.len())
                .any(|x| x == marker.as_bytes()),
            "Canary bytes persisted",
        )?;
    }
    let time = after["format"]["duration"]
        .as_str()
        .ok_or("Missing duration")?
        .parse::<f64>()?;
    required(
        (time - FRAMES as f64 / FPS as f64).abs() < 0.02,
        "Video duration changed",
    )?;
    required(
        hash_file(&work.join("original.mkv"))? == video_hash,
        "Original video overwritten",
    )?;
    let report = json!({
        "scope":"synthetic fixed known regions only; no real media, generic redaction or human identity tested",
        "status":"PASS_SYNTHETIC_OFFLINE_MEDIA_REDACTION",
        "magick":magick_version.lines().next(),
        "ffmpeg":ffmpeg_version.lines().next(),
        "stills":{"correct_pass":true,"incomplete_rejected":true,"metadata_canary_removed":true,"strict_png_chunks_only":true,"mosaic_rejected_under_opaque_policy":true,"source_unchanged":true,"exif_gps_control_removed":true,"exif_original_sha256":exif_hash,"exif_derivative_sha256":hash_file(&work.join("redacted-exif.png"))?,"original_sha256":photo_hash,"derivative_sha256":hash_file(&work.join("redacted.png"))?},
        "video":{"frames_total":FRAMES,"fps":FPS,"duration_seconds":time,"correct_frames":correct,"incomplete_frames_passing":incorrect,"incomplete_frames_with_planted_region_exposure":leaking_incomplete,"all_unmasked_pixels_unchanged":true,"input_tracks":before["streams"].as_array().map(Vec::len),"output_tracks":after["streams"].as_array().map(Vec::len),"metadata_caption_attachment_chapter_canaries_removed":true,"output_metadata_tag_allowlist":true,"caption_scan_mode":caption_scan_mode,"caption_scan_decoded_frames":FRAMES, "embedded_closed_captions_absent":true,"silent_audio_track_removed":true,"source_unchanged":true,"original_sha256":video_hash,"derivative_sha256":hash_file(&work.join("redacted.mp4"))?},
        "limitations":["Known synthetic rectangles, not automatic detection.","Lossless RGB export and exact pixel comparison; ordinary lossy phone exports may require a different verification policy.","No actual PII, face recognition, audible speech, real GPS location, real shipping records or private file distribution tested.","Passing these fixtures does not prove anonymity or authentic continuous delivery."]
    });
    fs::write(
        work.join("report.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caption_scan_requires_full_decode_explicit_zero_and_known_side_data() {
        let mut fixture = json!({
            "streams": [{"closed_captions": 0}],
            "frames": vec![json!({"media_type": "video"}); FRAMES]
        });
        fixture["frames"][0]["side_data_list"] = json!([
            {"side_data_type": "H.26[45] User Data Unregistered SEI message"}
        ]);
        assert!(captions_absent(&fixture));
        let mut invalid = fixture.clone();
        invalid["streams"][0]
            .as_object_mut()
            .unwrap()
            .remove("closed_captions");
        assert!(!captions_absent(&invalid));
        invalid = fixture.clone();
        invalid["streams"][0]["closed_captions"] = json!(1);
        assert!(!captions_absent(&invalid));
        invalid = fixture.clone();
        invalid["frames"].as_array_mut().unwrap().pop();
        assert!(!captions_absent(&invalid));
        invalid = fixture.clone();
        invalid["frames"][1]["side_data_list"] =
            json!([{"side_data_type": "ATSC A53 Part 4 Closed Captions"}]);
        assert!(!captions_absent(&invalid));
        invalid = fixture.clone();
        invalid["frames"][2]["side_data_list"] = json!([{}]);
        assert!(!captions_absent(&invalid));
        invalid = fixture.clone();
        invalid["frames"][2]["side_data_list"] = json!(null);
        assert!(!captions_absent(&invalid));
        invalid = fixture.clone();
        invalid["frames"][2]["media_type"] = json!("audio");
        assert!(!captions_absent(&invalid));
    }
    #[test]
    fn exact_mask_preserves_item_and_detects_one_pixel_error() {
        let original = vec![50; FRAME];
        let mut derivative = original.clone();
        rectangle(&mut derivative, LABEL_MASK, [0, 0, 0]);
        rectangle(&mut derivative, REFLECTION_MASK, [0, 0, 0]);
        assert!(verify_frame(&original, &derivative));
        derivative[(50 * W + 20) * 3] = 1;
        assert!(!verify_frame(&original, &derivative));
        derivative[(50 * W + 20) * 3] = 0;
        derivative[(130 * W + 370) * 3] = 0;
        assert!(!verify_frame(&original, &derivative));
    }
}
