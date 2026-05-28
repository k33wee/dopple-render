# Dopple Render: Current State and Design Choices

This document is the canonical snapshot of what Dopple Render currently does, which interaction choices were made, and which limitations are intentional.

## 1) Product summary

Dopple Render is a COSMIC applet for:

- sharing a Wayland screen or window over LAN
- viewing that stream in a browser
- remotely controlling the host from mouse, touch, and Apple Pencil input

Primary target workflow:

- host machine running COSMIC/Wayland
- remote client using Safari on iPad Air 4 with Apple Pencil 2
- remote testing focused on Excalidraw and browser-based interaction

## 2) Implemented features

### 2.1 Streaming and transport

- PipeWire screencast portal capture
- GStreamer MJPEG streaming pipeline tuned for low-latency browser playback, currently capped at 60 FPS on this setup
- Axum-based stream endpoint (`/stream`) for MJPEG playback
- Axum-based control server for remote input events (`/input`)
- optional Secure LAN TLS mode (HTTPS with self-signed cert)
- browser viewer page served by the app
- generated share URL and QR code in the applet popup
- compact live popup with collapsible `Viewer URL` and `Session info` cards

### 2.2 Remote pointer and button control

- absolute coordinate mapping from browser viewport into host coordinates
- left, middle, and right click injection
- window-share mapping pinned to a resolved selected window instead of following later focus changes
- mouse/touch scroll injection through virtual wheel events

### 2.3 Touch and Apple Pencil interaction model

#### Pencil

- pencil movement
- pencil tap/click
- pencil double tap/double click
- pencil long press/right click
- pencil drag
- pressure capture and backend forwarding
- tilt capture and backend forwarding
- visual cursor feedback that reacts to pressure and tilt

#### Finger touch

- single-finger move without click
- single-finger long press for right click
- double-tap selection/activation
- double-tap-and-hold drag
- two-finger pan/scroll
- two-finger pinch-to-zoom with intentional mode locking

### 2.4 Form and browser control support

- checkboxes
- radio buttons
- select dropdowns
- sliders/range inputs
- date/time inputs
- file input activation

### 2.5 Interaction tuning

- profile presets: Precision, Balanced, Fast
- query-parameter gesture tuning
- automatic QR/URL regeneration when profile changes
- pinch sensitivity and activation threshold tuning

### 2.6 Apple Pencil host-side injection

Current implementation uses two virtual uinput devices:

- `dopple-render-virtual-mouse`
  - used for mouse + touch style pointer/button/scroll behavior
- `dopple-render-virtual-pen`
  - used for stylus-style pen events
  - exposes pressure and tilt axes

The pen device is configured with:

- `BTN_TOOL_PEN`
- `BTN_TOOL_RUBBER`
- `BTN_TOUCH`
- `BTN_STYLUS`
- `BTN_STYLUS2`
- `ABS_X`
- `ABS_Y`
- `ABS_PRESSURE`
- `ABS_TILT_X`
- `ABS_TILT_Y`
- `INPUT_PROP_DIRECT`

It also uses:

- non-zero X/Y axis resolution via `UI_ABS_SETUP`
- a post-create settle delay
- a deferred pen proximity warm-up sequence triggered at the first real pen coordinates instead of at session startup
- ordered pen-event transport from browser to backend to reduce stroke bridging caused by request reordering

## 3) Current interaction decisions

These are intentional behavior choices, not bugs.

### 3.1 Touch safety over accidental activation

For finger input, single tap does not click.

Reason:

- on iPad Safari, single-finger touch was too likely to cause accidental selection or activation during navigation

Current decision:

- finger move = move cursor only
- finger double tap = activate/click
- finger double-tap-hold = left-button hold + drag
- finger long press = right click

### 3.2 Pinch zoom is intentional and mode-locked

Pinch-to-zoom is supported again, but not as a loose always-on interpretation of every two-finger gesture.

Reason:

- Safari/iPad gesture behavior was previously unreliable in this remote-control model
- loose pinch detection conflicted with stable two-finger pan/scroll
- deliberate mode locking reduces accidental zoom while preserving intentional zoom

Current decision:

- two-finger gestures start in an undecided state
- if midpoint movement dominates, the gesture locks into pan/scroll
- if finger-distance change dominates, the gesture locks into pinch zoom
- pinch zoom is mapped to host zoom using a Ctrl+wheel chord centered on the pinch midpoint

### 3.3 Browser suppression is aggressive on purpose

The viewer suppresses many browser-native interactions.

Reason:

- native selection, drag ghosts, context menus, and gesture handling interfered with remote desktop control

Current decision:

- prioritize remote-control semantics over native browser behavior inside the viewer surface

### 3.4 Profiles are tuned for iPad Safari use

The three profile presets are not abstract presets; they are tuned specifically around observed iPad touch and Pencil behavior.

## 4) COSMIC-specific requirement for pen mapping

For the virtual pen to behave correctly in COSMIC, it may require explicit output mapping.

Current local configuration file:

- `~/.config/cosmic/com.system76.CosmicComp/v1/input_devices`

Current mapping used on this machine:

```text
{
 "dopple-render-virtual-pen": (
    state: Enabled,
    map_to_output: Some("DP-2")
  )
}
```

Important notes:

- the output name must match COSMIC’s real output head name
- `cosmic-randr list` is the preferred way to discover that name
- after changing the mapping, the app/mirroring session should be restarted so the virtual pen device is recreated cleanly

## 5) Known limitations and deferred features

### 5.1 Not currently implemented

- back/forward/reload/find-in-page browser UI layer
- annotation overlay layer
- clipboard workflow overlays
- accessibility audit and formal validation pass

### 5.2 Platform limits

- iPad Air 4 does not support Apple Pencil hover
- Safari does not expose Apple Pencil hardware double-tap button actions
- iPadOS edge/system gestures cannot be fully disabled by a webpage

### 5.3 Portal-selected window identity is not directly exposed here

For window screencast sessions, a desirable future behavior would be:

- allow remote cursor/input only while the originally shared window remains focused on the host

Investigation compared:

- the selected window identity returned by the screencast portal
- the currently focused window identity returned by the COSMIC/Wayland toplevel watcher

Findings on this system:

- `ashpd::desktop::screencast::Stream` exposes `id()` and `mapping_id()` APIs
- however, for the tested window stream, both values were `None`
- the watcher can observe focused windows with:
  - Wayland object IDs
  - title
  - app_id
  - geometry

Implication:

- there is currently no confirmed stable cross-system identifier that directly links
  the portal-selected window to a watcher-observed compositor window

What is implemented now:

- the applet popup exposes an explicit **Pointer target** selector
- the user can choose:
  - **Fullscreen / source** for display-level mapping
  - a specific live window for window-targeted mapping
- once selected, that target remains pinned for coordinate mapping until the user changes it
  or the selected window disappears

What remains unimplemented:

- strict focus-gating or permission decisions based on a true portal-provided selected-window
  identity are still not implemented
- automatic proof that the portal-selected window and the pointer-target window are the same
  compositor object is still not available from the portal metadata on this tested setup

## 6) Current testing posture

Primary real-device testing target:

- iPad Air 4
- Apple Pencil 2
- Safari
- Excalidraw

Current dedicated docs:

- `apple-pencil-ipad-safari-feature-checklist.md`
- `docs/IPAD_EXCALIDRAW_FEATURE_TEST_PLAN.md`

## 7) Important implementation files

### Viewer and browser interaction

- `viewer.html`
- `viewer/`
  - `main.js`
  - `interactions/controller.js`
  - `input-api.js`
  - `geometry.js`
  - `cursor.js`
  - `config.js`
  - `dom.js`
  - `styles.css`

### Backend input model and injection

- `src/app/server/input.rs`
- `src/app/server/state.rs`
- `src/app/screencast/runtime.rs`

### Applet UI and profile generation

- `src/app/ui/model.rs`
- `src/app/ui/share.rs`
- `src/app/ui/popup.rs`
- `src/app/ui/update.rs`
- `src/app/ui/application.rs`

### Window and screen geometry tracking

- `src/app/window_watcher/`

## 8) Recommended next priorities

1. Tune pinch sensitivity on real iPad hardware across the Precision/Balanced/Fast profiles
2. Add a proper pressure-validation test case against a host app/tool that visibly uses pressure
3. Document any required COSMIC tablet mapping setup more prominently in user docs if more machines need it
