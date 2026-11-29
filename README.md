# dopple-render

![GitHub License](https://img.shields.io/github/license/k33wee/dopple-render)
![GitHub Repo stars](https://img.shields.io/github/stars/k33wee/dopple-render)

COSMIC panel applet for mirroring your screen to any browser on the LAN, with remote control from mouse, touch, and Apple Pencil.

Share a screen or window, scan the QR code from a tablet or phone, and drive the desktop from the browser as if you were touching it.

<img src="./resources/screenshots/home.png" alt="Dopple Render home page with connection, interaction, stream, and share port rows and the Start mirroring button" width="360">

## Usage

Open **COSMIC Settings → Desktop → Panel → Applets** and add "Dopple Render" to your panel.
You might need to log out and back in to see the applet in the list of available applets.

Click the panel icon, then:

1. In **This mirror**, open **Connection** and choose **HTTP (insecure)** for a trusted network or **HTTPS** for a self-signed certificate (optionally with a password).
2. Keep the default share port (`4242`) or enter a different one; if the port is taken, startup fails with a bind error and you can pick another.
3. Open **Interaction** and choose how responsive touch and Pencil gestures should feel.
4. Press **Start mirroring** and pick a screen or window in the portal dialog.
5. Scan the QR code or press **Copy link**, then open the URL on the other device. With HTTPS, trust the self-signed certificate on that device once.
6. Open **Pointer target** to choose where remote input lands: **Fullscreen / source** for display-level mapping, or a specific window.
7. Open **Stream** to change FPS and JPEG quality while live (viewers reconnect briefly).
8. **Stop mirroring** ends the session; the portal remembers the source for next time.

The panel icon shows a live badge while a mirror is running.

## Guides

<details>
<summary>Features</summary>

- PipeWire portal capture of a screen or window, streamed as MJPEG by GStreamer (1–60 fps, JPEG quality 1–100, changeable live)
- Built-in HTTP server: viewer page (`/`), stream (`/stream`), input (`/input`), status
- HTTPS with a locally generated certificate, optional password with viewer login and a session cookie
- Remote pointer: absolute mapping through the compositor's logical output layout (correct on scaled displays), left/middle/right click, horizontal and vertical scroll, all through a virtual uinput mouse
- Touch: tap, double tap, long press for right click, double-tap-and-hold drag, two-finger pan, pinch-to-zoom with mode locking
- Apple Pencil: pressure and tilt capture, ordered pen events, pressure-responsive cursor, through a virtual uinput pen
- Interaction profiles (Precision, Balanced, Fast) baked into the viewer URL; switching updates the URL and QR code instantly
- Pointer target selection: the whole shared source, or one of the live windows reported by the compositor
- Remote input can be disabled from the host while the stream keeps running
- Known gaps: clipboard overlays, browser navigation UI, annotation layers, and a formal accessibility audit. The full list lives in `docs/CURRENT_STATE_AND_DESIGN_CHOICES.md`.

</details>

<details>
<summary>Install with just</summary>

Requires Rust 1.93+ (https://rustup.rs), GStreamer, PipeWire, and the libcosmic build dependencies:

```bash
sudo apt install \
  libpipewire-0.3-dev libspa-0.2-dev \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-tools gstreamer1.0-libav \
  libinput-dev libuinput-dev libgtk-3-dev libxcb1-dev libxkbcommon-dev \
  libssl-dev libdbus-1-dev libudev-dev libclang-dev \
  pkg-config build-essential cmake just
```

```bash
# format check, clippy, Rust tests, and viewer tests (Node.js for the last)
just check

# build the release binary
just build

# install system-wide under /usr (restart the panel to see it)
sudo just install
sudo just uninstall
```

For development, `just run` opens the popup as a regular window (`--standalone`).

</details>

<details>
<summary>Troubleshooting</summary>

- Ensure `gst-launch-1.0` is in PATH.
- Ensure Wayland and portal access are available (the screencast portal must be running).
- Ensure the firewall allows the share port.
- If scroll or clicks do nothing, verify uinput permissions and kernel input support.
- If the QR code or URL shows the wrong address, check that `local_ipaddress` can see the LAN interface; the viewer URL uses the machine's local IP.

</details>

<details>
<summary>Gesture tuning parameters</summary>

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

</details>

<details>
<summary>Technical notes</summary>

- App ID: `io.github.k33wee.dopple_render`
- The stream is served by an Axum server on the share port; the GStreamer pipeline is a child process fed by the PipeWire fd from the portal
- Everything that exists only while a mirror runs (server, pipeline, certificate) is owned by one `Session`; stopping is dropping it
- The viewer is a static page (`viewer.html` + `viewer/`) served by the app, tuned for Safari on iPadOS
- Built on [libcosmic](https://github.com/pop-os/libcosmic)

</details>

## Attribution

- "COSMIC" is a desktop environment by System76.
