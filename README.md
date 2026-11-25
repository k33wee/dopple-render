# Dopple Render

Dopple Render is a COSMIC applet for LAN screen mirroring and remote browser-based control.

- Start sharing from the panel popup.
- Open the generated URL or scan the QR code from any device on your network.
- Control the shared screen with mouse, touch, or Apple Pencil.

For the authoritative snapshot of implemented features, interaction decisions, and current limitations, see:

- `docs/CURRENT_STATE_AND_DESIGN_CHOICES.md`

## What is currently implemented

### Core streaming

- PipeWire portal screen capture integration.
- GStreamer MJPEG stream pipeline tuned for low-latency browser playback (currently capped at 60 FPS on this setup).
- Built-in Axum stream endpoint (`/stream`) for browser playback.
- Built-in Axum control server (`/input`) and viewer page (`/` and `/viewer.html`).
- Optional Secure LAN mode (HTTPS via local self-signed certificate).
- Optional password protection with viewer login prompt (`/auth/*` + session cookie auth).
- Live host-side pointer toggle to enable/disable remote input without stopping the stream.
- Auto-generated viewer URL and QR code in applet popup.
- Compact live popup with collapsible `Viewer URL` and `Session info` cards.

### Remote input pipeline

- Pointer event ingestion over HTTP JSON.
- Absolute pointer mapping into host screen coordinates.
- Left/middle/right button injection via uinput.
- Scroll injection via relative wheel events (vertical + horizontal).
- Window-aware coordinate mapping using an explicit popup-selected pointer target (`Fullscreen / source` or a live window).

### Apple Pencil / touch interaction (implemented)

#### Cursor and pointer control

- Move virtual cursor with Pointer Events (`pointerType` aware).
- Single tap / click.
- Double tap / double click.
- Long press / context click (right click simulation).
- Drag-and-drop initiation (press-hold on movement threshold + release).
- Scroll / pan gesture support.
- Pinch-to-zoom support with intentional two-finger mode locking.
- Touch-safe selection mode: single-finger touch moves cursor without clicking; selection/activation is double-tap.
- Double-tap-and-hold touch drag: second tap held down acts as left-button hold + move.

#### Form and input controls

- Check/uncheck checkboxes.
- Radio button selection.
- Select dropdown interaction.
- Slider/range manipulation.
- Date/time picker activation.
- File input activation (tap to open picker flow on remote page).

#### Device features

- Apple Pencil pressure capture (`PointerEvent.pressure`) and forwarding.
- Touch vs pen distinction in event payloads and handling.
- Visual pointer feedback with pressure-responsive cursor size.
- Ordered pen-event transport to reduce stroke bridging from request reordering.
- Deferred pen warm-up on first real pen coordinates to keep mirroring startup cursor-neutral.

### Interaction customization

- Applet profile selector:
  - Precision
  - Balanced (default)
  - Fast
- Profile selection instantly regenerates:
  - Viewer URL
  - QR code payload
- URL-level tuning params for custom gesture behavior.

### Browser-conflict mitigation

- Viewer surface suppresses many native browser interactions (context menu, selection, dragstart, gesture events, etc.) to prioritize remote-control behavior.
- Note: OS-level edge/system gestures (especially on iPadOS) cannot be fully disabled by web apps.

## Not fully implemented yet (known gaps)

- Full accessibility validation (VoiceOver/ARIA/contrast audit).
- Clipboard workflow overlays.
- Back/forward/reload/tab/search UI layer.
- Annotation/drawing overlays.
- Formal accessibility validation for custom touch behavior and zoom interactions.
- Strict focus-gating of remote input based on a true portal-provided selected-window identity is still not implemented because the screencast portal did not expose a direct reliable compositor-window identifier on this tested setup (`stream_id`/`mapping_id` were `None` or not usable as a toplevel id bridge).

## Quick start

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

Install Rust stable via rustup: https://rustup.rs

### 2) Build and run

```bash
git clone https://github.com/k33wee/dopple-render.git
cd dopple-render
cargo build --release
cargo run -- --standalone
```

`--standalone` opens the popup as a regular window when no panel hosts the applet,
which is the quickest way to try it.

## Build/Install with just

Requires `just` and the build dependencies listed above.

```bash
# format check, clippy, and tests
just check

# build release binary
just build

# install applet files (default prefix: /usr)
sudo just install

# uninstall installed applet files
sudo just uninstall
```

### 3) Use

1. Click the Dopple Render panel icon.
2. In **This mirror**, open **Connection** and choose:
   - **HTTP (insecure)** for a trusted network
   - **HTTPS** for a self-signed certificate (optionally with a password)
3. Keep the default share port (`4242`) or enter a different port.
4. Open **Interaction** and choose a gesture profile (optional).
5. Click **Start mirroring** and pick a screen or window in the portal dialog.
6. Scan the QR code or copy the link.
7. If using HTTPS, trust the generated self-signed certificate on your client device.
8. Open **Pointer target** to choose where remote input lands:
   - **Fullscreen / source** for display-level mapping
   - a specific window for window-targeted mapping
9. Control from the browser. **Stream** lets you change FPS and JPEG quality while live.

Port note:

- The share port defaults to `4242` and can be changed before starting mirroring.
- If the chosen port is already in use, startup will fail with a bind error and you can retry with a different port.

### Password-protected sessions

- Before starting, open **Connection**, choose **HTTPS**, and enable **Require password**.
- Viewer clients are prompted for password before stream/control access.
- Protected endpoints:
  - `GET /stream`
  - `POST /input`
- Session auth uses an HTTP-only cookie after successful `POST /auth/login`.

Security note:

- Passwords are only honored over HTTPS; switching back to HTTP clears the password.

## Gesture tuning parameters

The viewer accepts optional query parameters.

Example:

```text
http://HOST:API_PORT/?api=API_PORT&tap_ms=240&tap_move=10&long_press_ms=420&drag_px=12&drag_px_touch=6&drag_px_pen=4&pan_scale=1.9&pinch_scale=1.0&pinch_activation_px=12&touch_pan_mode=two_finger
```

In Secure LAN mode, the same URL shape is used with `https://`.

Parameters:

- `tap_move` (px): max movement for tap click.
- `tap_ms` (ms): max duration for tap click.
- `double_tap_ms` (ms): max interval for double-tap.
- `double_tap_move` (px): max spacing for double-tap.
- `long_press_ms` (ms): hold duration for right-click.
- `drag_px` (px): generic drag start threshold.
- `drag_px_touch` (px): touch-specific drag threshold.
- `drag_px_pen` (px): pen-specific drag threshold.
- `pan_scale` (float): pan sensitivity.
- `pinch_scale` (float): pinch sensitivity before backend zoom mapping.
- `pinch_activation_px` (px): minimum two-finger distance change needed before the gesture locks into zoom mode.
- `touch_pan_mode`:
  - `two_finger` (default): single-touch prioritizes cursor move + double-tap selection, two-finger handles pan.
  - `single_finger`: one-finger pan behavior.

Pinch zoom is implemented as a deliberate two-finger mode lock: once the gesture clearly trends toward distance change, the viewer maps it to host zoom with a Ctrl+wheel chord centered on the pinch midpoint.

### Profile defaults

Precision:

- `tap_ms=220`
- `tap_move=9`
- `double_tap_ms=260`
- `double_tap_move=18`
- `long_press_ms=420`
- `drag_px=11`
- `drag_px_touch=5`
- `drag_px_pen=3`
- `pan_scale=1.25`
- `pinch_scale=0.85`
- `pinch_activation_px=10`
- `touch_pan_mode=two_finger`

Balanced:

- `tap_ms=250`
- `tap_move=12`
- `double_tap_ms=300`
- `double_tap_move=24`
- `long_press_ms=450`
- `drag_px=14`
- `drag_px_touch=6`
- `drag_px_pen=4`
- `pan_scale=1.7`
- `pinch_scale=1.0`
- `pinch_activation_px=12`
- `touch_pan_mode=two_finger`

Fast:

- `tap_ms=300`
- `tap_move=16`
- `double_tap_ms=360`
- `double_tap_move=32`
- `long_press_ms=520`
- `drag_px=18`
- `drag_px_touch=8`
- `drag_px_pen=5`
- `pan_scale=2.15`
- `pinch_scale=1.2`
- `pinch_activation_px=14`
- `touch_pan_mode=two_finger`

## Troubleshooting

- Ensure `gst-launch-1.0` is in PATH.
- Ensure Wayland + portal access is available.
- Ensure firewall allows dynamic stream/control ports.
- If scroll doesn’t work, verify uinput permissions and kernel input support.
