use std::ffi::CString;
use std::io::{BufRead, BufReader};
use std::mem;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub struct GstreamerProcess {
    pub pid: u32,
    pub stderr_lines: Arc<Mutex<Vec<String>>>,
}

pub fn spawn_gstreamer(fd: i32, node_id: u32, gst_port: u16) -> Result<GstreamerProcess, String> {
    let gst_launch = "gst-launch-1.0";
    let mut child = Command::new(gst_launch)
        .arg("pipewiresrc")
        .arg(format!("fd={}", fd))
        .arg(format!("path={}", node_id))
        .arg("!")
        .arg("videoconvert")
        .arg("!")
        .arg("jpegenc")
        .arg("!")
        .arg("multipartmux")
        .arg("!")
        .arg("tcpserversink")
        .arg("host=127.0.0.1")
        .arg(format!("port={}", gst_port))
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
    std::mem::forget(child);
    Ok(GstreamerProcess { pid, stderr_lines })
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

        let mut device = uinput::Device::new(fd);
        let _ = device.send(uinput::event::controller::Digi::Touch, 0);
        let _ = device.send(uinput::event::controller::Digi::Pen, 1);
        let _ = device.synchronize();
        let _ = device.send(uinput::event::controller::Digi::Touch, 0);
        let _ = device.send(uinput::event::controller::Digi::Pen, 0);
        let _ = device.synchronize();
        device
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
