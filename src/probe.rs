use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, PartialEq)]
pub struct VideoInfo {
    pub path: PathBuf,
    pub video_codec: String,
    pub audio_codec: Option<String>,
    pub width: u32,
    pub height: u32,
    pub duration_secs: Option<f64>,
}

impl VideoInfo {
    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| self.path.display().to_string())
    }

    pub fn needs_video_transcode(&self) -> bool {
        self.video_codec.to_lowercase() != "h264"
    }

    pub fn needs_audio_transcode(&self) -> bool {
        matches!(self.audio_codec.as_deref(), Some(c) if c.to_lowercase() != "aac")
    }

    pub fn summary(&self) -> String {
        let res = if self.width > 0 && self.height > 0 {
            format!("{}x{}", self.width, self.height)
        } else {
            "?x?".to_string()
        };
        let audio = self.audio_codec.as_deref().unwrap_or("no-audio");
        let mode = if self.needs_video_transcode() {
            "transcode H.264"
        } else {
            "copy H.264"
        };
        format!("{res} | {}/{audio} | {mode}", self.video_codec)
    }
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    #[serde(default)]
    streams: Vec<FfprobeStream>,
    format: Option<FfprobeFormat>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
}

/// Locate a binary by checking next to the current executable, `./bin/`, common Windows paths, and `PATH`.
pub fn find_binary(name: &str, extra_dirs: &[&str]) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    };

    if let Ok(cur_exe) = std::env::current_exe() {
        for ancestor in cur_exe.ancestors().skip(1).take(4) {
            for candidate in [ancestor.join(&exe_name), ancestor.join("bin").join(&exe_name)] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    for candidate in [
        PathBuf::from(&exe_name),
        PathBuf::from("bin").join(&exe_name),
    ] {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    for dir in extra_dirs {
        let candidate = Path::new(dir).join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

pub fn find_ffmpeg() -> Option<PathBuf> {
    find_binary("ffmpeg", &[r"C:\ffmpeg", r"C:\ffmpeg\bin"])
}

pub fn find_ffprobe() -> Option<PathBuf> {
    find_binary("ffprobe", &[r"C:\ffmpeg", r"C:\ffmpeg\bin"])
}

pub fn find_mediamtx() -> Option<PathBuf> {
    find_binary("mediamtx", &[r"C:\mediamtx"])
}

pub fn new_hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn parse_ffprobe_json(path: &Path, json_str: &str) -> Result<VideoInfo, String> {
    let parsed: FfprobeOutput =
        serde_json::from_str(json_str).map_err(|e| format!("Failed to parse ffprobe JSON: {e}"))?;

    let video_stream = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"))
        .ok_or_else(|| "File does not contain a video stream".to_string())?;

    let audio_stream = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("audio"));

    let duration_secs = parsed
        .format
        .and_then(|f| f.duration)
        .and_then(|d| d.parse::<f64>().ok());

    Ok(VideoInfo {
        path: path.to_path_buf(),
        video_codec: video_stream
            .codec_name
            .clone()
            .unwrap_or_else(|| "unknown".to_string()),
        audio_codec: audio_stream.and_then(|s| s.codec_name.clone()),
        width: video_stream.width.unwrap_or(0),
        height: video_stream.height.unwrap_or(0),
        duration_secs,
    })
}

pub fn probe_video(path: &Path) -> Result<VideoInfo, String> {
    let ffprobe = find_ffprobe().ok_or_else(|| "ffprobe.exe not found in PATH or C:\\ffmpeg".to_string())?;
    let output = new_hidden_command(ffprobe)
        .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .output()
        .map_err(|e| format!("Failed to run ffprobe: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ffprobe failed: {stderr}"));
    }

    let json_str = String::from_utf8_lossy(&output.stdout);
    parse_ffprobe_json(path, &json_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_av1_aac_and_marks_transcode() {
        let json = r#"{
            "streams": [
                {"codec_type": "video", "codec_name": "av1", "width": 1920, "height": 1080},
                {"codec_type": "audio", "codec_name": "aac"}
            ],
            "format": {"duration": "120.5"}
        }"#;
        let info = parse_ffprobe_json(Path::new("rtsp.mp4"), json).unwrap();
        assert_eq!(info.video_codec, "av1");
        assert_eq!(info.audio_codec.as_deref(), Some("aac"));
        assert_eq!(info.width, 1920);
        assert_eq!(info.height, 1080);
        assert!(info.needs_video_transcode());
        assert!(!info.needs_audio_transcode());
    }

    #[test]
    fn parses_h264_no_audio_without_video_transcode() {
        let json = r#"{
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 1280, "height": 720}
            ]
        }"#;
        let info = parse_ffprobe_json(Path::new("clip.mp4"), json).unwrap();
        assert!(!info.needs_video_transcode());
        assert!(!info.needs_audio_transcode());
        assert!(info.audio_codec.is_none());
    }
}
