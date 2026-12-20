// Screen recording: wf-recorder captures the image (the whole focused screen, or an area drawn with slurp), or
// window_cast.rs the image of one window, while the sound is captured as usual by the recorder; at the end ffmpeg puts the
// mixed sound and the image together in one file: MP4 or MKV without encoding the image again, WebM by encoding it in VP9. The image goes through the video chip (VAAPI) when it can: a software encoder is only
// the fallback. The part written during the capture is Matroska, which stays readable if the capture is killed.
// Media arithmetic: sizes, bytes and seconds stay far below 2^52 (an hour is 691 MB) and samples are clamped to the
// i16 range before they are cast, on a 64-bit target only
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

/// What is filmed.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A whole screen, by its name (None: let wf-recorder take the only one).
    Output(Option<String>),
    /// A rectangle, in the "X,Y `WxH`" form of slurp.
    Area(String),
    /// One window: its niri id and its size in pixels.
    Window(u64, u32, u32),
}

/// The formats of a screen recording.
pub const FORMATS: [&str; 3] = ["mp4", "mkv", "webm"];
/// The choices of what is filmed.
pub const CHOICES: [&str; 4] = ["none", "screen", "area", "window"];

/// The target of a choice ("screen", "area" or "window"). None: the user gave up drawing the area or picking the window.
pub fn target(choice: &str) -> Result<Option<Target>, String> {
    if choice == "window" {
        return pick_window();
    }
    if choice != "area" {
        return Ok(Some(Target::Output(focused_output())));
    }
    let out = Command::new("slurp").stderr(Stdio::null()).output().map_err(|e| format!("slurp: {e} (package slurp)"))?;
    let geometry = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok((out.status.success() && !geometry.is_empty()).then_some(Target::Area(geometry)))
}

fn niri(args: &[&str]) -> Option<serde_json::Value> {
    let out = Command::new("niri").args(["msg", "--json"]).args(args).stderr(Stdio::null()).output().ok()?;
    serde_json::from_slice(&out.stdout).ok()
}

/// The window clicked by the user (Escape: none).
fn pick_window() -> Result<Option<Target>, String> {
    let picked = niri(&["pick-window"]).ok_or("niri does not answer")?;
    let Some(id) = picked.get("id").and_then(serde_json::Value::as_u64) else {
        log::info!("window pick: cancelled");
        return Ok(None);
    };
    log::info!("window pick: window {id}");
    let size = |i: usize| picked.pointer(&format!("/layout/window_size/{i}")).and_then(serde_json::Value::as_f64);
    let scale = niri(&["focused-output"]).and_then(|o| o.pointer("/logical/scale")?.as_f64()).unwrap_or(1.0);
    let (width, height) = (size(0).ok_or("the size of the window is unknown")?, size(1).ok_or("the size of the window is unknown")?);
    // The encoders want even sizes
    let even = |v: f64| ((v * scale).round() as u32).max(64) & !1;
    Ok(Some(Target::Window(id, even(width), even(height))))
}

/// The screen niri has the focus on.
fn focused_output() -> Option<String> {
    niri(&["focused-output"])?.get("name")?.as_str().map(String::from)
}

fn render_node() -> Option<PathBuf> {
    let mut nodes: Vec<PathBuf> = fs::read_dir("/dev/dri")
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("renderD")))
        .collect();
    nodes.sort();
    nodes.into_iter().next()
}

/// The arguments of wf-recorder: 30 images a second, also while nothing moves (-D), so the video lasts as long as the sound.
pub fn arguments(target: &Target, vaapi: Option<&Path>, out: &Path) -> Vec<String> {
    let mut args: Vec<String> = ["-y", "-r", "30", "-D"].map(String::from).to_vec();
    match vaapi {
        Some(node) => args.extend(["-c".into(), "h264_vaapi".into(), "-d".into(), node.display().to_string()]),
        None => args.extend(["-c", "libx264", "-p", "preset=veryfast", "-x", "yuv420p"].map(String::from)),
    }
    match target {
        Target::Output(Some(name)) => args.extend(["-o".into(), name.clone()]),
        // Not filmed by wf-recorder
        Target::Output(None) | Target::Window(..) => {}
        Target::Area(geometry) => args.extend(["-g".into(), geometry.clone()]),
    }
    args.extend(["-f".into(), out.display().to_string()]);
    args
}

/// Starts the capture of the image: the video chip first, the software encoder if the first one quits at once.
pub fn spawn(target: &Target, out: &Path, log: &Path) -> Result<Child, String> {
    if let Target::Window(id, width, height) = target {
        return spawn_window(*id, *width, *height, out, log);
    }
    let node = render_node();
    let mut tries: Vec<Option<&Path>> = vec![None];
    if let Some(node) = node.as_deref() {
        tries.insert(0, Some(node));
    }
    for vaapi in tries {
        let errors = File::create(log).map_or_else(|_| Stdio::null(), Stdio::from);
        let mut child = Command::new("wf-recorder")
            .args(arguments(target, vaapi, out))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(errors)
            // Its own process group, like the sound captures
            .process_group(0)
            .spawn()
            .map_err(|e| format!("wf-recorder: {e} (package wf-recorder)"))?;
        sleep(Duration::from_millis(800));
        if matches!(child.try_wait(), Ok(None)) {
            return Ok(child);
        }
    }
    let why = fs::read_to_string(log).unwrap_or_default();
    Err(format!("the screen could not be recorded: {}", why.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("wf-recorder quit")))
}

/// The process that films one window; it is ready once the video has its header.
fn spawn_window(id: u64, width: u32, height: u32, out: &Path, log: &Path) -> Result<Child, String> {
    let errors = File::create(log).map_or_else(|_| Stdio::null(), Stdio::from);
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .args(["capture-window", &id.to_string(), &width.to_string(), &height.to_string()])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(errors)
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;
    for _ in 0..50 {
        sleep(Duration::from_millis(100));
        if !matches!(child.try_wait(), Ok(None)) {
            break;
        }
        if out.metadata().is_ok_and(|m| m.len() > 0) {
            return Ok(child);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    let why = fs::read_to_string(log).unwrap_or_default();
    Err(format!("the window could not be recorded: {}", why.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("no image came")))
}

fn duration_of(path: &Path) -> Option<f64> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Tags of the copied H.264 stream: limited range (what the encoders write), BT.601 colours.
const RANGE_FIX: &str = "h264_metadata=video_full_range_flag=0:matrix_coefficients=6:colour_primaries=1:transfer_characteristics=1";

/// The arguments of ffmpeg. `ahead` is by how many seconds the sound is longer than the image: both captures end together,
/// so a longer sound started earlier (its start is cut) and a shorter one started later (it is delayed).
fn mux_arguments(video: &Path, sound: Option<&Path>, ahead: f64, format: &str, out: &Path) -> Vec<String> {
    let text = |p: &Path| p.display().to_string();
    let mut args: Vec<String> = ["-v", "error", "-nostdin", "-y", "-i"].map(String::from).to_vec();
    // wf-recorder writes limited-range BT.601 video but tags it full range, so players do not expand it and blacks turn grey.
    // WebM is re-encoded: a filter declares the true range of its input; mp4 and mkv are copied, so their tags are corrected.
    args.push(text(video));
    if let Some(sound) = sound {
        let option = if ahead >= 0.0 { "-ss" } else { "-itsoffset" };
        args.extend([option.into(), format!("{:.3}", ahead.abs()), "-i".into(), text(sound)]);
        let codec = if format == "webm" { "libopus" } else { "aac" };
        args.extend(["-map", "0:v:0", "-map", "1:a:0", "-c:a", codec, "-b:a", "128k"].map(String::from));
    }
    let image: &[&str] = match format {
        "mkv" => &["-c:v", "copy", "-bsf:v", RANGE_FIX, "-f", "matroska"],
        // The video chip cannot write VP9: the fastest software setting
        "webm" => &["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-row-mt", "1", "-vf", "setparams=range=tv", "-crf", "34", "-b:v", "0", "-f", "webm"],
        _ => &["-c:v", "copy", "-bsf:v", RANGE_FIX, "-movflags", "+faststart", "-f", "mp4"],
    };
    args.extend(image.iter().map(std::string::ToString::to_string));
    args.push(text(out));
    args
}

/// Writes the file (its extension gives the format) from the captured image and, if there is one, the sound (a WAV file). The file only gets its name
/// once complete.
pub fn mux(video: &Path, sound: Option<&Path>, out: &Path) -> Result<(), String> {
    let ahead = match sound {
        Some(s) => {
            let (_, bytes) = crate::recorder::wav_data(s)?;
            let image = duration_of(video).ok_or("the recorded image cannot be read")?;
            bytes as f64 / (48_000.0 * 4.0) - image
        }
        None => 0.0,
    };
    let format = out.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
    let tmp = out.with_extension(format!("{format}.part"));
    let run = Command::new("ffmpeg")
        .args(mux_arguments(video, sound, ahead, format, &tmp))
        .output()
        .map_err(|e| format!("ffmpeg: {e} (package ffmpeg6)"))?;
    if !run.status.success() {
        let _ = fs::remove_file(&tmp);
        let why = String::from_utf8_lossy(&run.stderr);
        return Err(why.lines().last().unwrap_or("ffmpeg failed").to_string());
    }
    fs::rename(&tmp, out).map_err(|e| e.to_string())
}

/// The length of a screen recording in seconds.
pub fn video_duration(path: &Path) -> Option<f64> {
    match path.extension()?.to_str()? {
        "mp4" => mp4_duration(path),
        "mkv" | "webm" => matroska_duration(path),
        _ => None,
    }
}

/// The length of a Matroska or `WebM` file, from the `Info` element near its start.
fn matroska_duration(path: &Path) -> Option<f64> {
    let mut head = Vec::new();
    File::open(path).ok()?.take(64 * 1024).read_to_end(&mut head).ok()?;
    // The value of the element with this id: the id, a length on one or more bytes, the bytes
    let value = |id: &[u8], from: usize| -> Option<(usize, &[u8])> {
        let at = from + head[from..].windows(id.len()).position(|w| w == id)? + id.len();
        let first = *head.get(at)?;
        let width = first.leading_zeros() as usize + 1;
        if width > 8 {
            return None;
        }
        let rest = head.get(at + 1..at + width)?;
        let size = rest.iter().fold(u64::from(first) & (0xff >> width), |n, b| (n << 8) | u64::from(*b)) as usize;
        Some((at, head.get(at + width..(at + width).checked_add(size)?)?))
    };
    let (info, _) = value(&[0x15, 0x49, 0xA9, 0x66], 0).unwrap_or((0, &[]));
    if info == 0 {
        return None;
    }
    let scale = value(&[0x2A, 0xD7, 0xB1], info).map_or(1_000_000, |(_, v)| v.iter().fold(0u64, |n, b| (n << 8) | u64::from(*b)));
    let (_, raw) = value(&[0x44, 0x89], info)?;
    let length = match raw.len() {
        4 => f64::from(f32::from_be_bytes(raw.try_into().ok()?)),
        8 => f64::from_be_bytes(raw.try_into().ok()?),
        _ => return None,
    };
    Some(length * scale as f64 / 1e9)
}

/// The length of an MP4 file in seconds, from its `mvhd` header (no program is started: the library reads every file).
pub fn mp4_duration(path: &Path) -> Option<f64> {
    let mut file = File::open(path).ok()?;
    let end = file.metadata().ok()?.len();
    find_mvhd(&mut file, 0, end)
}

fn find_mvhd(file: &mut File, mut at: u64, end: u64) -> Option<f64> {
    while at + 8 <= end {
        let mut head = [0u8; 8];
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut head).ok()?;
        let mut size = u64::from(u32::from_be_bytes(head[..4].try_into().ok()?));
        let mut skip = 8;
        if size == 1 {
            let mut wide = [0u8; 8];
            file.read_exact(&mut wide).ok()?;
            size = u64::from_be_bytes(wide);
            skip = 16;
        } else if size == 0 {
            size = end - at;
        }
        if size < skip || size > end - at {
            return None;
        }
        match &head[4..] {
            b"moov" => return find_mvhd(file, at + skip, at + size),
            b"mvhd" => {
                let mut body = [0u8; 32];
                file.seek(SeekFrom::Start(at + skip)).ok()?;
                file.read_exact(&mut body).ok()?;
                let be32 = |i: usize| u64::from(u32::from_be_bytes([body[i], body[i + 1], body[i + 2], body[i + 3]]));
                // Version 0: 32-bit times; version 1: 64-bit
                let (scale, length) =
                    if body[0] == 0 { (be32(12), be32(16)) } else { (be32(20), (be32(24) << 32) | be32(28)) };
                return (scale > 0).then(|| length as f64 / scale as f64);
            }
            _ => at += size,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_capture_takes_the_area_and_the_video_chip() {
        let a = arguments(&Target::Area("10,10 300x200".into()), Some(Path::new("/dev/dri/renderD128")), Path::new("/v.mkv"));
        assert!(a.windows(2).any(|w| w == ["-g", "10,10 300x200"]));
        assert!(a.windows(2).any(|w| w == ["-c", "h264_vaapi"]));
        let b = arguments(&Target::Output(Some("eDP-1".into())), None, Path::new("/v.mkv"));
        assert!(b.windows(2).any(|w| w == ["-o", "eDP-1"]));
        assert!(b.windows(2).any(|w| w == ["-c", "libx264"]));
    }

    #[test]
    fn the_sound_is_aligned_on_the_end_of_the_image() {
        let (v, s, o) = (Path::new("/v.mkv"), Path::new("/s.wav"), Path::new("/o.mp4"));
        assert!(mux_arguments(v, Some(s), 0.8, "mp4", o).windows(2).any(|w| w == ["-ss", "0.800"]));
        assert!(mux_arguments(v, Some(s), -0.25, "mp4", o).windows(2).any(|w| w == ["-itsoffset", "0.250"]));
        assert!(!mux_arguments(v, None, 0.0, "mp4", o).contains(&"-map".to_string()));
    }

    #[test]
    fn the_range_of_the_video_is_declared_limited() {
        let (v, o) = (Path::new("/v.mkv"), Path::new("/o"));
        for f in ["mp4", "mkv"] {
            assert!(mux_arguments(v, None, 0.0, f, o).windows(2).any(|w| w == ["-bsf:v", RANGE_FIX]), "{f}");
        }
        let w = mux_arguments(v, None, 0.0, "webm", o);
        let at = |x: &str| w.iter().position(|a| a == x).unwrap();
        assert!(w.windows(2).any(|p| p == ["-vf", "setparams=range=tv"]));
        assert!(at("-vf") > at("/v.mkv"), "an output option comes after its input");
    }

    #[test]
    fn each_format_has_its_codecs_and_matroska_has_a_length() {
        let (v, s, o) = (Path::new("/v.mkv"), Path::new("/s.wav"), Path::new("/o"));
        assert!(mux_arguments(v, Some(s), 0.0, "webm", o).windows(2).any(|w| w == ["-c:a", "libopus"]));
        assert!(mux_arguments(v, Some(s), 0.0, "webm", o).windows(2).any(|w| w == ["-c:v", "libvpx-vp9"]));
        assert!(mux_arguments(v, None, 0.0, "mkv", o).windows(2).any(|w| w == ["-c:v", "copy"]));
        let mut file = vec![0x1A, 0x45, 0xDF, 0xA3, 0x80, 0x15, 0x49, 0xA9, 0x66, 0x92];
        file.extend([0x2A, 0xD7, 0xB1, 0x83, 0x0F, 0x42, 0x40, 0x44, 0x89, 0x88]);
        file.extend(6500f64.to_be_bytes());
        let path = std::env::temp_dir().join(format!("fili-recorder-ebml-{}.mkv", std::process::id()));
        fs::write(&path, file).unwrap();
        assert_eq!(video_duration(&path), Some(6.5));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn reads_the_length_of_an_mp4() {
        let boxed = |name: &[u8], body: &[u8]| [&(body.len() as u32 + 8).to_be_bytes()[..], name, body].concat();
        let mut mvhd = vec![0u8; 100];
        mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mvhd[16..20].copy_from_slice(&12_500u32.to_be_bytes());
        let file = [boxed(b"ftyp", b"isom"), boxed(b"moov", &boxed(b"mvhd", &mvhd))].concat();
        let path = std::env::temp_dir().join(format!("fili-recorder-mvhd-{}.mp4", std::process::id()));
        fs::write(&path, file).unwrap();
        assert_eq!(mp4_duration(&path), Some(12.5));
        fs::write(&path, b"not a video").unwrap();
        assert_eq!(mp4_duration(&path), None);
        let _ = fs::remove_file(path);
    }
}
