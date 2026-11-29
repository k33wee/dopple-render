use std::ffi::CString;
use std::io::{BufRead, BufReader};
use std::mem;
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const PIPEWIRE_MAX_BUFFERS: &str = "8";
const PIPEWIRE_KEEPALIVE_MS: &str = "1000";
const VIDEOCONVERT_THREADS: &str = "2";
const GST_READY_TIMEOUT: Duration = Duration::from_secs(10);
const GST_READY_POLL_INTERVAL: Duration = Duration::from_millis(200);

pub const MIN_STREAM_FPS: u16 = 1;
pub const MAX_STREAM_FPS: u16 = 60;
pub const MIN_JPEG_QUALITY: u8 = 1;
pub const MAX_JPEG_QUALITY: u8 = 100;
pub const DEFAULT_STREAM_FPS: u16 = MAX_STREAM_FPS;
pub const DEFAULT_JPEG_QUALITY: u8 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamSettings {
    pub max_fps: u16,
    pub jpeg_quality: u8,
}

impl Default for StreamSettings {
    fn default() -> Self {
        Self {
            max_fps: DEFAULT_STREAM_FPS,
            jpeg_quality: DEFAULT_JPEG_QUALITY,
        }
    }
}

impl StreamSettings {
    pub fn new(max_fps: u16, jpeg_quality: u8) -> Result<Self, String> {
        if !(MIN_STREAM_FPS..=MAX_STREAM_FPS).contains(&max_fps) {
            return Err(format!(
                "FPS must be between {} and {}.",
                MIN_STREAM_FPS, MAX_STREAM_FPS
            ));
        }

        if !(MIN_JPEG_QUALITY..=MAX_JPEG_QUALITY).contains(&jpeg_quality) {
            return Err(format!(
                "JPEG quality must be between {} and {}.",
                MIN_JPEG_QUALITY, MAX_JPEG_QUALITY
            ));
        }

        Ok(Self {
            max_fps,
            jpeg_quality,
        })
    }

    pub fn summary(self) -> String {
        format!("{} FPS, JPEG quality {}", self.max_fps, self.jpeg_quality)
    }
}

pub struct GstreamerProcess {
    pub pid: u32,
    pub stderr_lines: Arc<Mutex<Vec<String>>>,
}

#[derive(Debug, Clone)]
pub struct GstRuntime {
    inner: Arc<Mutex<GstRuntimeState>>,
}

#[derive(Debug)]
struct GstRuntimeState {
    fd: i32,
    node_id: u32,
    gst_port: u16,
    pid: u32,
    stderr_lines: Arc<Mutex<Vec<String>>>,
    settings: StreamSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GstStreamState {
    Running,
    Unavailable,
    Stopped,
}

impl GstRuntime {
    /// A runtime with no pipeline, for tests that never touch the stream.
    #[cfg(test)]
    pub(crate) fn detached() -> Self {
        Self {
            inner: Arc::new(Mutex::new(GstRuntimeState {
                fd: -1,
                node_id: 0,
                gst_port: 0,
                pid: 0,
                stderr_lines: Arc::new(Mutex::new(Vec::new())),
                settings: StreamSettings::default(),
            })),
        }
    }

    pub fn new(
        fd: i32,
        node_id: u32,
        gst_port: u16,
        settings: StreamSettings,
    ) -> Result<Self, String> {
        let process = spawn_gstreamer_checked(fd, node_id, gst_port, settings)?;
        Ok(Self {
            inner: Arc::new(Mutex::new(GstRuntimeState {
                fd,
                node_id,
                gst_port,
                pid: process.pid,
                stderr_lines: process.stderr_lines,
                settings,
            })),
        })
    }

    pub fn pid(&self) -> Option<u32> {
        self.inner.lock().ok().map(|s| s.pid)
    }

    pub fn stream_state(&self) -> GstStreamState {
        let Some((pid, fd, port)) = self.inner.lock().ok().map(|s| (s.pid, s.fd, s.gst_port))
        else {
            return GstStreamState::Unavailable;
        };

        if pid == 0 || fd < 0 {
            return GstStreamState::Stopped;
        }

        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            GstStreamState::Running
        } else {
            GstStreamState::Unavailable
        }
    }

    pub fn restart(&self) -> Result<u32, String> {
        let state = self
            .inner
            .lock()
            .map_err(|_| "Failed to lock GstRuntime state for restart".to_string())?;

        Err(format!(
            "In-place gst restart is disabled (fd={}, node_id={}, port={}) because reusing a stale PipeWire remote fd can fail to PAUSE; request a fresh screencast session instead",
            state.fd, state.node_id, state.gst_port
        ))
    }

    pub fn apply_settings(&self, settings: StreamSettings) -> Result<u32, String> {
        let (fd, node_id, gst_port, current_pid, current_settings) = self
            .inner
            .lock()
            .map_err(|_| "Failed to lock GstRuntime state for reconfiguration".to_string())
            .map(|state| {
                (
                    state.fd,
                    state.node_id,
                    state.gst_port,
                    state.pid,
                    state.settings,
                )
            })?;

        if current_pid == 0 || fd < 0 {
            return Err(
                "Cannot update stream settings because mirroring is no longer active.".to_string(),
            );
        }

        if current_settings == settings {
            return Ok(current_pid);
        }

        terminate_gstreamer_process(current_pid);
        thread::sleep(Duration::from_millis(150));

        match spawn_gstreamer_checked(fd, node_id, gst_port, settings) {
            Ok(process) => {
                let pid = process.pid;
                if let Ok(mut state) = self.inner.lock() {
                    state.pid = pid;
                    state.stderr_lines = process.stderr_lines;
                    state.settings = settings;
                }
                Ok(pid)
            }
            Err(apply_err) => {
                log::error!(
                    "Failed to apply new stream settings ({}); attempting to restore previous settings ({})",
                    apply_err,
                    current_settings.summary()
                );

                match spawn_gstreamer_checked(fd, node_id, gst_port, current_settings) {
                    Ok(process) => {
                        if let Ok(mut state) = self.inner.lock() {
                            state.pid = process.pid;
                            state.stderr_lines = process.stderr_lines;
                            state.settings = current_settings;
                        }
                        Err(format!(
                            "Failed to apply new stream settings: {}. Restored previous settings ({}).",
                            apply_err,
                            current_settings.summary()
                        ))
                    }
                    Err(restore_err) => {
                        if let Ok(mut state) = self.inner.lock() {
                            state.pid = 0;
                        }
                        Err(format!(
                            "Failed to apply new stream settings: {}. Failed to restore the previous pipeline: {}. Please stop and start mirroring again.",
                            apply_err, restore_err
                        ))
                    }
                }
            }
        }
    }

    pub fn stop(&self) {
        let Some((pid, fd)) = self.inner.lock().ok().map(|mut s| {
            let pid = s.pid;
            let fd = s.fd;
            s.pid = 0;
            s.fd = -1;
            (pid, fd)
        }) else {
            return;
        };

        if pid != 0 {
            unsafe {
                let r = libc::kill(pid as i32, libc::SIGTERM);
                if r != 0 {
                    log::warn!(
                        "Failed to SIGTERM gst pid {}: {}",
                        pid,
                        std::io::Error::last_os_error()
                    );
                } else {
                    log::info!("Sent SIGTERM to gst pid {}", pid);
                }
            }
        }

        if fd >= 0 {
            unsafe {
                let rc = libc::close(fd);
                if rc != 0 {
                    log::warn!(
                        "Failed to close PipeWire fd {} during gst stop: {}",
                        fd,
                        std::io::Error::last_os_error()
                    );
                } else {
                    log::info!("Closed PipeWire fd {} during gst stop", fd);
                }
            }
        }
    }

    pub fn stderr_summary(&self) -> String {
        let Some(stderr_lines) = self.inner.lock().ok().map(|s| Arc::clone(&s.stderr_lines)) else {
            return "no gst stderr captured".to_string();
        };

        stderr_summary_from_lines(&stderr_lines)
    }
}

fn spawn_gstreamer_checked(
    fd: i32,
    node_id: u32,
    gst_port: u16,
    settings: StreamSettings,
) -> Result<GstreamerProcess, String> {
    let process = spawn_gstreamer(fd, node_id, gst_port, settings)?;

    if let Err(err) = wait_for_gstreamer_port(gst_port, &process.stderr_lines) {
        terminate_gstreamer_process(process.pid);
        return Err(err);
    }

    Ok(process)
}

pub fn spawn_gstreamer(
    fd: i32,
    node_id: u32,
    gst_port: u16,
    settings: StreamSettings,
) -> Result<GstreamerProcess, String> {
    let gst_launch = "gst-launch-1.0";
    log::info!(
        "Starting gst pipeline: port={}, node_id={}, max_fps={}, jpeg_quality={}, pipewire_max_buffers={}",
        gst_port,
        node_id,
        settings.max_fps,
        settings.jpeg_quality,
        PIPEWIRE_MAX_BUFFERS
    );
    let mut child = Command::new(gst_launch)
        .args(gstreamer_command_args(fd, node_id, gst_port, settings))
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;

    let stderr_lines = Arc::new(Mutex::new(Vec::new()));
    if let Some(stderr) = child.stderr.take() {
        let stderr_lines_clone = Arc::clone(&stderr_lines);
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                log::warn!("gst-launch: {}", line);
                if let Ok(mut lines) = stderr_lines_clone.lock() {
                    lines.push(line);
                    if lines.len() > 40 {
                        let excess = lines.len() - 40;
                        lines.drain(0..excess);
                    }
                }
            }
        });
    }

    let pid = child.id();
    mem::forget(child);
    Ok(GstreamerProcess { pid, stderr_lines })
}

fn gstreamer_command_args(
    fd: i32,
    node_id: u32,
    gst_port: u16,
    settings: StreamSettings,
) -> Vec<String> {
    vec![
        "pipewiresrc".to_string(),
        format!("fd={}", fd),
        format!("path={}", node_id),
        "do-timestamp=true".to_string(),
        format!("keepalive-time={}", PIPEWIRE_KEEPALIVE_MS),
        format!("max-buffers={}", PIPEWIRE_MAX_BUFFERS),
        "!".to_string(),
        "queue".to_string(),
        "leaky=downstream".to_string(),
        "max-size-buffers=2".to_string(),
        "max-size-bytes=0".to_string(),
        "max-size-time=0".to_string(),
        "!".to_string(),
        "videorate".to_string(),
        "drop-only=true".to_string(),
        format!("max-rate={}", settings.max_fps),
        "!".to_string(),
        "videoconvert".to_string(),
        format!("n-threads={}", VIDEOCONVERT_THREADS),
        "!".to_string(),
        "jpegenc".to_string(),
        format!("quality={}", settings.jpeg_quality),
        "qos=true".to_string(),
        "!".to_string(),
        "queue".to_string(),
        "leaky=downstream".to_string(),
        "max-size-buffers=2".to_string(),
        "max-size-bytes=0".to_string(),
        "max-size-time=0".to_string(),
        "!".to_string(),
        "multipartmux".to_string(),
        "!".to_string(),
        "tcpserversink".to_string(),
        "host=127.0.0.1".to_string(),
        format!("port={}", gst_port),
        "sync=false".to_string(),
        "recover-policy=latest".to_string(),
        "sync-method=burst".to_string(),
        "burst-format=buffers".to_string(),
        "burst-value=1".to_string(),
        "units-soft-max=4".to_string(),
        "units-max=16".to_string(),
    ]
}

fn wait_for_gstreamer_port(
    gst_port: u16,
    stderr_lines: &Arc<Mutex<Vec<String>>>,
) -> Result<(), String> {
    let start = std::time::Instant::now();
    loop {
        if TcpStream::connect(("127.0.0.1", gst_port)).is_ok() {
            return Ok(());
        }

        if start.elapsed() >= GST_READY_TIMEOUT {
            return Err(format!(
                "GStreamer stream did not become ready on port {} within {:?}. gst stderr: {}",
                gst_port,
                GST_READY_TIMEOUT,
                stderr_summary_from_lines(stderr_lines)
            ));
        }

        thread::sleep(GST_READY_POLL_INTERVAL);
    }
}

fn stderr_summary_from_lines(stderr_lines: &Arc<Mutex<Vec<String>>>) -> String {
    stderr_lines
        .lock()
        .ok()
        .map(|lines| lines.join(" | "))
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "no gst stderr captured".to_string())
}

fn terminate_gstreamer_process(pid: u32) {
    if pid == 0 {
        return;
    }

    unsafe {
        let r = libc::kill(pid as i32, libc::SIGTERM);
        if r != 0 {
            log::warn!(
                "Failed to SIGTERM gst pid {}: {}",
                pid,
                std::io::Error::last_os_error()
            );
        } else {
            log::info!("Sent SIGTERM to gst pid {}", pid);
        }
    }
}

pub fn create_mouse_uinput_device() -> uinput::Device {
    uinput::default()
        .unwrap()
        .name("dopple-render-virtual-mouse")
        .unwrap()
        .event(uinput::event::Controller::Mouse(
            uinput::event::controller::Mouse::Left,
        ))
        .unwrap()
        .event(uinput::event::Controller::Mouse(
            uinput::event::controller::Mouse::Right,
        ))
        .unwrap()
        .event(uinput::event::Controller::Mouse(
            uinput::event::controller::Mouse::Middle,
        ))
        .unwrap()
        .event(uinput::event::Controller::Digi(
            uinput::event::controller::Digi::Touch,
        ))
        .unwrap()
        .event(uinput::event::keyboard::Key::LeftControl)
        .unwrap()
        .event(uinput::event::relative::Wheel::Vertical)
        .unwrap()
        .event(uinput::event::relative::Wheel::Horizontal)
        .unwrap()
        .event(uinput::event::absolute::Position::X)
        .unwrap()
        .max(32767)
        .event(uinput::event::absolute::Position::Y)
        .unwrap()
        .max(32767)
        .create()
        .unwrap()
}

pub fn create_pen_uinput_device() -> uinput::Device {
    unsafe {
        let path = CString::new("/dev/uinput").unwrap();
        let fd = libc::open(path.as_ptr(), libc::O_WRONLY | libc::O_NONBLOCK);
        assert!(fd >= 0, "failed to open /dev/uinput for pen device");

        assert_eq!(uinput_sys::ui_set_evbit(fd, uinput_sys::EV_KEY), 0);
        assert_eq!(uinput_sys::ui_set_evbit(fd, uinput_sys::EV_ABS), 0);
        assert_eq!(uinput_sys::ui_set_keybit(fd, uinput_sys::BTN_TOOL_PEN), 0);
        assert_eq!(
            uinput_sys::ui_set_keybit(fd, uinput_sys::BTN_TOOL_RUBBER),
            0
        );
        assert_eq!(uinput_sys::ui_set_keybit(fd, uinput_sys::BTN_TOUCH), 0);
        assert_eq!(uinput_sys::ui_set_keybit(fd, uinput_sys::BTN_STYLUS), 0);
        assert_eq!(uinput_sys::ui_set_keybit(fd, uinput_sys::BTN_STYLUS2), 0);
        assert_eq!(uinput_sys::ui_set_absbit(fd, uinput_sys::ABS_X), 0);
        assert_eq!(uinput_sys::ui_set_absbit(fd, uinput_sys::ABS_Y), 0);
        assert_eq!(uinput_sys::ui_set_absbit(fd, uinput_sys::ABS_PRESSURE), 0);
        assert_eq!(uinput_sys::ui_set_absbit(fd, uinput_sys::ABS_TILT_X), 0);
        assert_eq!(uinput_sys::ui_set_absbit(fd, uinput_sys::ABS_TILT_Y), 0);
        assert_eq!(
            uinput_sys::ui_set_propbit(fd, uinput_sys::INPUT_PROP_DIRECT),
            0
        );

        let mut dev: uinput_sys::uinput_user_dev = mem::zeroed();
        let name = CString::new("dopple-render-virtual-pen").unwrap();
        let bytes = name.as_bytes_with_nul();
        for (idx, byte) in bytes.iter().enumerate() {
            dev.name[idx] = *byte as libc::c_char;
        }
        dev.id.bustype = 0x03;
        dev.id.vendor = 0x1234;
        dev.id.product = 0x5678;
        dev.id.version = 1;

        let written = libc::write(
            fd,
            &dev as *const _ as *const libc::c_void,
            mem::size_of::<uinput_sys::uinput_user_dev>(),
        );
        assert_eq!(
            written as usize,
            mem::size_of::<uinput_sys::uinput_user_dev>()
        );

        setup_abs_axis(fd, uinput_sys::ABS_X as u16, 0, 32767, 100);
        setup_abs_axis(fd, uinput_sys::ABS_Y as u16, 0, 32767, 100);
        setup_abs_axis(fd, uinput_sys::ABS_PRESSURE as u16, 0, 4095, 0);
        setup_abs_axis(fd, uinput_sys::ABS_TILT_X as u16, -90, 90, 1);
        setup_abs_axis(fd, uinput_sys::ABS_TILT_Y as u16, -90, 90, 1);

        assert_eq!(uinput_sys::ui_dev_create(fd), 0);
        thread::sleep(Duration::from_secs(1));

        uinput::Device::new(fd)
    }
}

fn setup_abs_axis(fd: libc::c_int, code: u16, min: i32, max: i32, resolution: i32) {
    unsafe {
        let abs = libc::uinput_abs_setup {
            code,
            absinfo: libc::input_absinfo {
                value: 0,
                minimum: min,
                maximum: max,
                fuzz: 0,
                flat: 0,
                resolution,
            },
        };

        let rc = libc::ioctl(
            fd,
            linux_raw_sys::ioctl::UI_ABS_SETUP as libc::c_ulong,
            &abs,
        );
        assert_eq!(rc, 0, "failed to configure abs axis {}", code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_stream_settings_are_valid() {
        assert_eq!(
            StreamSettings::default(),
            StreamSettings::new(DEFAULT_STREAM_FPS, DEFAULT_JPEG_QUALITY).expect("defaults")
        );
    }

    #[test]
    fn stream_settings_enforce_bounds() {
        assert!(StreamSettings::new(0, DEFAULT_JPEG_QUALITY).is_err());
        assert!(StreamSettings::new(MAX_STREAM_FPS + 1, DEFAULT_JPEG_QUALITY).is_err());
        assert!(StreamSettings::new(DEFAULT_STREAM_FPS, 0).is_err());
        assert!(
            StreamSettings::new(DEFAULT_STREAM_FPS, MAX_JPEG_QUALITY.saturating_add(1)).is_err()
        );
    }

    #[test]
    fn gstreamer_args_include_requested_stream_settings() {
        let settings = StreamSettings::new(24, 72).expect("settings");
        let args = gstreamer_command_args(11, 22, 33, settings);

        assert!(args.iter().any(|arg| arg == "max-rate=24"));
        assert!(args.iter().any(|arg| arg == "quality=72"));
        assert!(args.iter().any(|arg| arg == "fd=11"));
        assert!(args.iter().any(|arg| arg == "path=22"));
        assert!(args.iter().any(|arg| arg == "port=33"));
    }
}
