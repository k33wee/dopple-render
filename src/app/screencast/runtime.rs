use std::process::{Command, Stdio};

pub fn spawn_gstreamer(fd: i32, node_id: u32, gst_port: u16) -> Result<u32, String> {
    let gst_launch = "gst-launch-1.0";
    let child = Command::new(gst_launch)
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

    let pid = child.id();
    std::mem::forget(child);
    Ok(pid)
}

pub fn create_uinput_device() -> uinput::Device {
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
