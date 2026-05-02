---
# Dopple Render

A modern Linux screen-mirroring and remote-control applet for COSMIC.

- Start sharing from the applet popup.
- Open the generated viewer URL from any device on your LAN.
- Control the shared screen with mouse, touch, or Apple Pencil (Pointer Events).

---

## Features

### Streaming
- Zero-config LAN screen sharing (PipeWire + GStreamer).
- Browser viewer served directly by the Rust app (no external web server).
- Auto-connect viewer URL (`?port=...&api=...`) with no manual setup.

### Remote Input
- Remote virtual cursor movement.
- Explicit input-source distinction (`pointerType`: pen / touch / mouse).
- Single tap click.
- Double tap / double click.
- Long press context click (right click).
- Drag initiation and release (left button hold/release).
- Scroll / pan gestures.
- Two-touch pinch/pan gesture mapping.
- Apple Pencil pressure propagation (`PointerEvent.pressure`) to backend.
- Visual cursor feedback with pressure-based size changes.
- Applet-side interaction profile selector (Precision / Balanced / Fast).
- URL + QR code automatically regenerate when profile changes.

### Interaction Safety
- Native browser interactions are suppressed on the viewer surface to reduce conflicts:
  - text selection
  - image dragging
  - context menu popups
  - touch gesture defaults where possible
- Note: Some OS-level gestures (for example iPad system-edge gestures) cannot be fully disabled by web apps.

---

## Quick Start

### 1) Install dependencies (Debian/Ubuntu example)

```bash
sudo apt install \
  libpipewire-0.3-dev \
  libspa-0.2-dev \
  libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base \
  gstreamer1.0-plugins-good \
  gstreamer1.0-tools \
  gstreamer1.0-libav \
  libinput-dev \
  libuinput-dev \
  libgtk-3-dev \
  libxcb1-dev \
  libxkbcommon-dev \
  pkg-config \
  build-essential \
  libssl-dev \
  libdbus-1-dev \
  libudev-dev \
  libclang-dev
```

Also install Rust stable via rustup: https://rustup.rs

### 2) Build and run

```bash
git clone https://github.com/yourusername/dopple-render.git
cd dopple-render
cargo build --release
cargo run
```

### 3) Use

1. Click the Dopple Render panel icon.
2. Select **Start Mirroring**.
3. Copy the viewer URL shown in the popup.
4. Open it in a browser on another device in the same LAN.
5. Optional: switch interaction profile in the popup; the URL and QR code update instantly.

---

## Viewer Controls (Current Behavior)

- **Move cursor**: move pen/finger/mouse over the viewer.
- **Single click**: short tap.
- **Double click**: two quick taps close together.
- **Right click**: press-and-hold.
- **Drag**: move beyond drag threshold; button is held until release.
- **Scroll/Pan**: one-finger touch drag emits scroll deltas.
- **Pinch**: two-finger pinch/pan emits zoom/pan-like wheel deltas.
- **Pressure feedback**: cursor size changes with stylus pressure.

Applet profile meanings:
- **Precision**: tighter thresholds, slower/more deliberate gestures.
- **Balanced**: default profile for mixed Pencil + touch usage.
- **Fast**: quicker taps/gestures with higher pan/zoom sensitivity.

---

## Gesture Tuning (URL Query Params)

You can tune interaction feel directly from the viewer URL.

If you use the applet profile selector, these parameters are injected automatically into the URL and QR code.

Example:

```text
http://HOST:API_PORT/?port=STREAM_PORT&api=API_PORT&tap_ms=240&tap_move=10&long_press_ms=420&drag_px=12&pan_scale=1.9&pinch_scale=1.6
```

Available parameters:

- `tap_move` (px): max movement allowed for tap click.
- `tap_ms` (ms): max duration allowed for tap click.
- `double_tap_ms` (ms): max delay between taps for double-click.
- `double_tap_move` (px): max distance between taps for double-click.
- `long_press_ms` (ms): hold duration for right-click.
- `drag_px` (px): movement threshold to start drag.
- `drag_px_touch` (px): touch-specific drag threshold (helps sliders/forms).
- `drag_px_pen` (px): pen-specific drag threshold (helps precision controls).
- `pan_scale` (float): touch pan sensitivity.
- `pinch_scale` (float): pinch sensitivity.
- `touch_pan_mode` (`two_finger` or `single_finger`):
  - `two_finger` (default): single-touch is optimized for clicking/dragging form controls; two-finger handles pan/pinch.
  - `single_finger`: restores one-finger pan behavior.

Current default tuning (iPad-friendly):

- `tap_move=12`
- `tap_ms=250`
- `double_tap_ms=300`
- `double_tap_move=24`
- `long_press_ms=450`
- `drag_px=14`
- `pan_scale=1.7`
- `pinch_scale=1.45`

---

## Linux Dependencies (Summary)

Required components include:

- PipeWire 0.3 and headers
- GStreamer 1.0 runtime + dev packages
- uinput dev headers
- GTK3 headers
- Common Rust native build deps (`pkg-config`, `clang`, SSL, DBus, udev, etc.)

If you use Fedora/Arch/other distributions, install equivalent package names.

---

## Troubleshooting

- Ensure `gst-launch-1.0` is installed and available in `PATH`.
- Ensure you run under a Wayland session with portal access.
- If viewer cannot connect, allow the displayed ports through local firewall rules.
- If scrolling does not work, ensure uinput permissions and kernel input support are available.

---

## Development Notes

- Backend + viewer are both served by the Rust applet.
- Main interaction frontend: `viewer.html`
- Input API endpoint: `POST /input`
- Core stack: Rust, Axum, PipeWire portal, GStreamer, uinput, COSMIC/libcosmic.

---

## License

Project license information goes here.
