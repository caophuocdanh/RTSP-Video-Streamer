use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};
use std::thread;
use std::time::Duration;

use crate::probe::{VideoInfo, find_ffmpeg, find_mediamtx, new_hidden_command};

const MAX_LOG_LINES: usize = 200;

pub fn get_local_ipv4() -> Option<Ipv4Addr> {
    match local_ip_address::local_ip() {
        Ok(IpAddr::V4(v4)) if !v4.is_loopback() => Some(v4),
        _ => None,
    }
}

pub fn format_rtsp_url(
    host: &str,
    port: u16,
    stream_path: &str,
    username: &str,
    password: &str,
) -> String {
    let clean_path = stream_path.trim().trim_start_matches('/');
    let path_segment = if clean_path.is_empty() {
        "live"
    } else {
        clean_path
    };

    let user = username.trim();
    if user.is_empty() {
        format!("rtsp://{host}:{port}/{path_segment}")
    } else {
        let enc_user = urlencoding::encode(user);
        let enc_pass = urlencoding::encode(password);
        format!("rtsp://{enc_user}:{enc_pass}@{host}:{port}/{path_segment}")
    }
}

#[derive(Debug, Clone)]
pub struct StreamConfig {
    pub local_port: u16,
    pub stream_path: String,
    pub username: String,
    pub password: String,
    pub loop_enabled: bool,
    pub force_h264: bool,
    pub tcp_only_rtsp: bool,
}

#[derive(Debug, Clone)]
pub struct EngineSnapshot {
    pub running: bool,
    pub status_text: String,
    pub current_index: usize,
    pub logs: Vec<String>,
}

impl Default for EngineSnapshot {
    fn default() -> Self {
        Self {
            running: false,
            status_text: "Đang dừng".to_string(),
            current_index: 0,
            logs: Vec::new(),
        }
    }
}

enum EngineCommand {
    SwitchTo(usize),
    UpdateOptions {
        playlist: Vec<VideoInfo>,
        loop_enabled: bool,
        force_h264: bool,
    },
    Stop,
}

struct SharedState {
    running: bool,
    status_text: String,
    current_index: usize,
    logs: VecDeque<String>,
}

impl SharedState {
    fn push_log(&mut self, msg: impl Into<String>) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(msg.into());
    }
}

pub struct StreamEngine {
    shared: Arc<Mutex<SharedState>>,
    cmd_tx: Option<Sender<EngineCommand>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl StreamEngine {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(Mutex::new(SharedState {
                running: false,
                status_text: "Đang dừng".to_string(),
                current_index: 0,
                logs: VecDeque::new(),
            })),
            cmd_tx: None,
            worker: None,
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let guard = self.shared.lock().unwrap();
        EngineSnapshot {
            running: guard.running,
            status_text: guard.status_text.clone(),
            current_index: guard.current_index,
            logs: guard.logs.iter().cloned().collect(),
        }
    }

    pub fn start(&mut self, playlist: Vec<VideoInfo>, start_index: usize, cfg: StreamConfig) {
        self.stop();

        if playlist.is_empty() {
            let mut guard = self.shared.lock().unwrap();
            guard.status_text = "Lỗi: Chưa chọn video nào".to_string();
            return;
        }

        let (tx, rx) = mpsc::channel();
        {
            let mut guard = self.shared.lock().unwrap();
            guard.running = true;
            guard.current_index = start_index.min(playlist.len() - 1);
            guard.status_text = "Đang khởi động MediaMTX...".to_string();
            guard.logs.clear();
        }

        let shared = Arc::clone(&self.shared);
        let handle = thread::spawn(move || {
            run_engine_worker(shared, rx, playlist, start_index, cfg);
        });

        self.cmd_tx = Some(tx);
        self.worker = Some(handle);
    }

    pub fn switch_to(&self, index: usize) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(EngineCommand::SwitchTo(index));
        }
    }

    pub fn update_options(&self, playlist: Vec<VideoInfo>, loop_enabled: bool, force_h264: bool) {
        if let Some(tx) = &self.cmd_tx {
            let _ = tx.send(EngineCommand::UpdateOptions {
                playlist,
                loop_enabled,
                force_h264,
            });
        }
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.cmd_tx.take() {
            let _ = tx.send(EngineCommand::Stop);
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        let mut guard = self.shared.lock().unwrap();
        guard.running = false;
        if guard.status_text.starts_with("Đang phát")
            || guard.status_text.starts_with("Đang khởi động")
        {
            guard.status_text = "Đã dừng".to_string();
        }
    }
}

impl Drop for StreamEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn yaml_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn generate_mediamtx_config(cfg: &StreamConfig) -> String {
    let transports = if cfg.tcp_only_rtsp {
        "[tcp]"
    } else {
        "[udp, tcp]"
    };

    let auth_block = if cfg.username.trim().is_empty() {
        "authInternalUsers:\n  - user: any\n    pass:\n    ips: []\n    permissions:\n      - action: publish\n      - action: read\n      - action: playback\n".to_string()
    } else {
        format!(
            "authInternalUsers:\n  - user: {}\n    pass: {}\n    ips: []\n    permissions:\n      - action: publish\n      - action: read\n      - action: playback\n",
            yaml_single_quote(cfg.username.trim()),
            yaml_single_quote(&cfg.password)
        )
    };

    format!(
        "logLevel: info\n\
         logDestinations: [stdout]\n\
         authMethod: internal\n\
         {auth_block}\
         rtsp: true\n\
         rtspTransports: {transports}\n\
         rtspEncryption: \"no\"\n\
         rtspAddress: :{port}\n\
         rtspAuthMethods: [basic]\n\
         rtmp: false\n\
         hls: false\n\
         webrtc: false\n\
         srt: false\n\
         paths:\n  all_others:\n",
        port = cfg.local_port
    )
}

pub fn build_ffmpeg_args(
    video: &VideoInfo,
    single_video_loop: bool,
    force_h264: bool,
    publish_url: &str,
) -> Vec<String> {
    let mut args = vec!["-hide_banner".to_string(), "-loglevel".to_string(), "warning".to_string(), "-re".to_string()];

    if single_video_loop {
        args.push("-stream_loop".to_string());
        args.push("-1".to_string());
    }

    args.push("-i".to_string());
    args.push(video.path.to_string_lossy().to_string());

    let transcode_video = force_h264 || video.needs_video_transcode();
    if transcode_video {
        args.extend([
            "-c:v".to_string(),
            "libx264".to_string(),
            "-preset".to_string(),
            "veryfast".to_string(),
            "-tune".to_string(),
            "zerolatency".to_string(),
            "-pix_fmt".to_string(),
            "yuv420p".to_string(),
            "-g".to_string(),
            "60".to_string(),
        ]);
    } else {
        args.extend(["-c:v".to_string(), "copy".to_string()]);
    }

    if video.audio_codec.is_some() {
        if transcode_video || video.needs_audio_transcode() {
            args.extend(["-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "128k".to_string()]);
        } else {
            args.extend(["-c:a".to_string(), "copy".to_string()]);
        }
    } else {
        args.push("-an".to_string());
    }

    args.extend([
        "-rtsp_transport".to_string(),
        "tcp".to_string(),
        "-f".to_string(),
        "rtsp".to_string(),
        publish_url.to_string(),
    ]);

    args
}

fn spawn_log_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    prefix: &'static str,
    shared: Arc<Mutex<SharedState>>,
) {
    thread::spawn(move || {
        let buf = BufReader::new(reader);
        for line in buf.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let mut guard = shared.lock().unwrap();
                guard.push_log(format!("[{prefix}] {trimmed}"));
            }
        }
    });
}

fn kill_child(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

fn run_engine_worker(
    shared: Arc<Mutex<SharedState>>,
    rx: Receiver<EngineCommand>,
    mut playlist: Vec<VideoInfo>,
    start_index: usize,
    cfg: StreamConfig,
) {
    let Some(mediamtx_bin) = find_mediamtx() else {
        let mut guard = shared.lock().unwrap();
        guard.running = false;
        guard.status_text = "Lỗi: Không tìm thấy mediamtx.exe (trong ./bin/ hoặc PATH)".to_string();
        return;
    };

    let Some(ffmpeg_bin) = find_ffmpeg() else {
        let mut guard = shared.lock().unwrap();
        guard.running = false;
        guard.status_text = "Lỗi: Không tìm thấy ffmpeg.exe (trong PATH hoặc C:\\ffmpeg)".to_string();
        return;
    };

    if let Err(e) = TcpListener::bind(("0.0.0.0", cfg.local_port)) {
        let mut guard = shared.lock().unwrap();
        guard.running = false;
        guard.status_text = format!("Lỗi: Port {} đang bị chiếm ({e})", cfg.local_port);
        return;
    }

    let config_path: PathBuf = std::env::temp_dir().join(format!("rtsp_mediamtx_{}.yml", std::process::id()));
    let yaml_content = generate_mediamtx_config(&cfg);
    if let Err(e) = std::fs::write(&config_path, yaml_content) {
        let mut guard = shared.lock().unwrap();
        guard.running = false;
        guard.status_text = format!("Lỗi ghi cấu hình MediaMTX: {e}");
        return;
    }

    let mut mediamtx_child = match new_hidden_command(&mediamtx_bin)
        .arg(&config_path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(mut c) => {
            if let Some(out) = c.stdout.take() {
                spawn_log_reader(out, "MediaMTX", Arc::clone(&shared));
            }
            if let Some(err) = c.stderr.take() {
                spawn_log_reader(err, "MediaMTX", Arc::clone(&shared));
            }
            Some(c)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&config_path);
            let mut guard = shared.lock().unwrap();
            guard.running = false;
            guard.status_text = format!("Lỗi chạy MediaMTX: {e}");
            return;
        }
    };

    thread::sleep(Duration::from_millis(450));
    if let Some(c) = mediamtx_child.as_mut()
        && let Ok(Some(status)) = c.try_wait()
    {
        let _ = std::fs::remove_file(&config_path);
        let mut guard = shared.lock().unwrap();
        guard.running = false;
        guard.status_text = format!("MediaMTX thoát sớm với mã: {status}");
        return;
    }

    let publish_url = format_rtsp_url(
        "127.0.0.1",
        cfg.local_port,
        &cfg.stream_path,
        &cfg.username,
        &cfg.password,
    );

    let mut current_index = start_index.min(playlist.len().saturating_sub(1));
    let mut loop_enabled = cfg.loop_enabled;
    let mut force_h264 = cfg.force_h264;
    let mut ffmpeg_child: Option<Child> = None;

    'outer: loop {
        if playlist.is_empty() {
            break;
        }
        if current_index >= playlist.len() {
            current_index = 0;
        }

        let current_video = playlist[current_index].clone();
        let single_loop = loop_enabled && playlist.len() == 1;
        let args = build_ffmpeg_args(&current_video, single_loop, force_h264, &publish_url);

        {
            let mut guard = shared.lock().unwrap();
            guard.current_index = current_index;
            guard.status_text = format!("Đang phát: {}", current_video.file_name());
            guard.push_log(format!(
                "[FFmpeg] Bắt đầu stream {} ({})",
                current_video.file_name(),
                current_video.summary()
            ));
        }

        ffmpeg_child = match new_hidden_command(&ffmpeg_bin)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(mut c) => {
                if let Some(out) = c.stdout.take() {
                    spawn_log_reader(out, "FFmpeg", Arc::clone(&shared));
                }
                if let Some(err) = c.stderr.take() {
                    spawn_log_reader(err, "FFmpeg", Arc::clone(&shared));
                }
                Some(c)
            }
            Err(e) => {
                let mut guard = shared.lock().unwrap();
                guard.status_text = format!("Lỗi chạy FFmpeg: {e}");
                guard.push_log(format!("[FFmpeg] Lỗi: {e}"));
                break;
            }
        };

        loop {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    EngineCommand::Stop => break 'outer,
                    EngineCommand::SwitchTo(idx) => {
                        kill_child(&mut ffmpeg_child);
                        current_index = idx;
                        continue 'outer;
                    }
                    EngineCommand::UpdateOptions {
                        playlist: new_pl,
                        loop_enabled: new_loop,
                        force_h264: new_force,
                    } => {
                        playlist = new_pl;
                        loop_enabled = new_loop;
                        force_h264 = new_force;
                    }
                }
            }

            if let Some(c) = mediamtx_child.as_mut()
                && let Ok(Some(status)) = c.try_wait()
            {
                let mut guard = shared.lock().unwrap();
                guard.status_text = format!("MediaMTX đã dừng đột ngột ({status})");
                break 'outer;
            }

            if let Some(c) = ffmpeg_child.as_mut() {
                match c.try_wait() {
                    Ok(Some(status)) => {
                        ffmpeg_child = None;
                        if !status.success() {
                            let mut guard = shared.lock().unwrap();
                            guard.push_log(format!("[FFmpeg] Kết thúc với mã {status}"));
                            if playlist.len() == 1 {
                                guard.status_text = format!("FFmpeg dừng với lỗi ({status})");
                                break 'outer;
                            }
                        }
                        if current_index + 1 < playlist.len() {
                            current_index += 1;
                            continue 'outer;
                        } else if loop_enabled {
                            current_index = 0;
                            continue 'outer;
                        } else {
                            let mut guard = shared.lock().unwrap();
                            guard.status_text = "Đã phát xong danh sách".to_string();
                            break 'outer;
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let mut guard = shared.lock().unwrap();
                        guard.push_log(format!("[FFmpeg] Lỗi theo dõi tiến trình: {e}"));
                        break 'outer;
                    }
                }
            }

            thread::sleep(Duration::from_millis(100));
        }
    }

    kill_child(&mut ffmpeg_child);
    kill_child(&mut mediamtx_child);
    let _ = std::fs::remove_file(&config_path);

    let mut guard = shared.lock().unwrap();
    guard.running = false;
    if guard.status_text.starts_with("Đang phát") || guard.status_text.starts_with("Đang khởi động")
    {
        guard.status_text = "Đã dừng".to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn formats_rtsp_url_with_and_without_auth() {
        assert_eq!(
            format_rtsp_url("127.0.0.1", 8554, "/live", "admin", "p@ss:1"),
            "rtsp://admin:p%40ss%3A1@127.0.0.1:8554/live"
        );
        assert_eq!(
            format_rtsp_url("192.168.1.10", 9000, "cam1", "", ""),
            "rtsp://192.168.1.10:9000/cam1"
        );
    }

    #[test]
    fn generates_mediamtx_yaml_with_auth_and_custom_port() {
        let cfg = StreamConfig {
            local_port: 9554,
            stream_path: "live".to_string(),
            username: "cam_user".to_string(),
            password: "p'ass:123".to_string(),
            loop_enabled: true,
            force_h264: false,
            tcp_only_rtsp: true,
        };
        let yaml = generate_mediamtx_config(&cfg);
        assert!(yaml.contains("rtspAddress: :9554"));
        assert!(yaml.contains("rtspTransports: [tcp]"));
        assert!(yaml.contains("user: 'cam_user'"));
        assert!(yaml.contains("pass: 'p''ass:123'"));
    }

    #[test]
    fn builds_transcode_args_for_av1_and_copy_for_h264() {
        let av1 = VideoInfo {
            path: PathBuf::from("rtsp.mp4"),
            video_codec: "av1".to_string(),
            audio_codec: Some("aac".to_string()),
            width: 1920,
            height: 1080,
            duration_secs: None,
        };
        let args_av1 = build_ffmpeg_args(&av1, true, false, "rtsp://127.0.0.1:8554/live");
        assert!(args_av1.contains(&"-stream_loop".to_string()));
        assert!(args_av1.contains(&"libx264".to_string()));

        let h264 = VideoInfo {
            path: PathBuf::from("h264.mp4"),
            video_codec: "h264".to_string(),
            audio_codec: Some("aac".to_string()),
            width: 1920,
            height: 1080,
            duration_secs: None,
        };
        let args_h264 = build_ffmpeg_args(&h264, false, false, "rtsp://127.0.0.1:8554/live");
        assert!(!args_h264.contains(&"-stream_loop".to_string()));
        assert!(args_h264.contains(&"copy".to_string()));
        assert!(!args_h264.contains(&"libx264".to_string()));
    }

    #[test]
    #[ignore = "Requires D:\\rtsp\\rtsp.mp4, mediamtx.exe, and ffmpeg/ffprobe"]
    fn e2e_rtsp_stream_auth_and_port_change() {
        use crate::probe::{find_ffprobe, probe_video};

        let sample = PathBuf::from(r"D:\rtsp\rtsp.mp4");
        assert!(sample.is_file(), "Missing sample video D:\\rtsp\\rtsp.mp4");
        let info = probe_video(&sample).expect("ffprobe should parse rtsp.mp4");
        assert_eq!(info.video_codec, "av1");

        let ffprobe = find_ffprobe().expect("ffprobe.exe required");

        for port in [18554_u16, 19554_u16] {
            let mut engine = StreamEngine::new();
            let cfg = StreamConfig {
                local_port: port,
                stream_path: "live".to_string(),
                username: "testuser".to_string(),
                password: "testpass".to_string(),
                loop_enabled: true,
                force_h264: false,
                tcp_only_rtsp: true,
            };
            engine.start(vec![info.clone()], 0, cfg);

            // Wait up to 12 seconds for stream to become readable with valid credentials
            let good_url = format!("rtsp://testuser:testpass@127.0.0.1:{port}/live");
            let mut valid_ok = false;
            let mut last_stdout = String::new();
            for _ in 0..24 {
                thread::sleep(Duration::from_millis(500));
                let out = new_hidden_command(&ffprobe)
                    .args([
                        "-v",
                        "error",
                        "-rtsp_transport",
                        "tcp",
                        "-show_entries",
                        "stream=codec_name,codec_type,width,height",
                        "-of",
                        "default=noprint_wrappers=1",
                        &good_url,
                    ])
                    .output()
                    .expect("run ffprobe");
                if out.status.success() {
                    last_stdout = String::from_utf8_lossy(&out.stdout).to_string();
                    if last_stdout.contains("codec_name=h264") {
                        valid_ok = true;
                        break;
                    }
                }
            }
            assert!(
                valid_ok,
                "Expected H.264 RTSP stream on port {port}, logs: {:?}",
                engine.snapshot().logs
            );
            assert!(last_stdout.contains("width=1920"));
            assert!(last_stdout.contains("height=1080"));

            // Verify wrong password is rejected
            let bad_url = format!("rtsp://testuser:wrongpass@127.0.0.1:{port}/live");
            let bad_out = new_hidden_command(&ffprobe)
                .args(["-v", "error", "-rtsp_transport", "tcp", &bad_url])
                .output()
                .expect("run ffprobe bad auth");
            assert!(!bad_out.status.success(), "Wrong password must be rejected");

            engine.stop();
            thread::sleep(Duration::from_millis(300));
        }
    }
}
