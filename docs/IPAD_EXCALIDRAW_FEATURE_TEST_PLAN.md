# iPad + Apple Pencil 2 + Safari Test Plan (Excalidraw)

This document is a practical validation checklist for testing Dopple Render features using:

- iPad
- Apple Pencil 2
- Safari
- Excalidraw in the remote viewer

Use this to verify expected behavior and provide precise feedback.

## 1) Test Environment

### Required setup
- Host machine running Dopple Render on the same LAN as iPad.
- Mirroring session started from applet.
- Open generated URL (or QR) on iPad Safari.
- Load Excalidraw in the mirrored desktop/browser.

### Recommended host prep
- Use a large canvas in Excalidraw.
- Ensure host has stable FPS and no CPU overload.
- Close unrelated heavy apps.

### Recommended iPad prep
- Disable Low Power Mode.
- Keep Safari tab active (foreground).
- Use Apple Pencil 2 charged and paired.

## 2) Test Profiles

Repeat core tests with all 3 profiles:

1. Precision
2. Balanced
3. Fast

Record differences in:
- Responsiveness
- Accidental drag/click
- Pan comfort
- Precision for small UI targets

## 3) Pass/Fail Rating Scale

For each test case, rate:

- Pass: works as expected consistently
- Partial: works but inconsistent or degraded
- Fail: not working / wrong behavior

For Partial/Fail, include:
- What happened
- Expected behavior
- Repro steps
- Frequency (e.g. 2/10, 7/10)

## 4) Core Feature Checklist (Excalidraw-focused)

## 4.1 Cursor movement and precision

### TC-01: Pencil hover/move mapping
Steps:
1. Move Pencil tip slowly across iPad screen surface.
2. Observe remote cursor in Excalidraw canvas.

Expected:
- Cursor tracks movement smoothly.
- No large jumps or axis inversion.
- Edge-to-edge mapping feels proportional.

Record:
- Any jitter, lag spikes, dead zones.

### TC-02: Fine target precision
Steps:
1. In Excalidraw, target small UI elements (tool buttons, tiny handles).
2. Try selecting accurately at least 10 times.

Expected:
- Can hit small controls reliably.
- Precision profile should be easiest for tiny targets.

## 4.2 Tap, double tap, long press

### TC-03: Single tap/click
Steps:
1. Tap different toolbar tools with Pencil.
2. Tap canvas once to place objects.

Expected:
- One tap = one click.
- No unintended drag on simple taps.

### TC-04: Double tap/double click behavior
Steps:
1. Rapidly double tap a shape or editable area.
2. Repeat at different speeds.

Expected:
- Double tap should trigger expected double-click-style action (when Excalidraw supports one).
- No false triple/extra clicks.

### TC-05: Long press/right click behavior
Steps:
1. Long press on a shape.
2. Repeat on empty canvas.

Expected:
- Long press maps to context click/right-click behavior where applicable.
- No accidental right-click on short taps.

## 4.3 Drag and drop / object manipulation

### TC-06: Drag initiation threshold
Steps:
1. Tap and move slightly (very small motion).
2. Tap and move clearly beyond threshold.

Expected:
- Small motion should still behave like tap when below threshold.
- Clear motion should initiate drag reliably.

### TC-07: Object drag accuracy
Steps:
1. Create 5 objects.
2. Drag each object to a specific location.

Expected:
- Object follows pointer smoothly.
- Drop occurs correctly on release.
- No random release or stuck drag state.

## 4.4 Pan and zoom gestures

### TC-08: Canvas pan
Steps:
1. Use configured pan gesture behavior in viewer.
2. Pan in all directions across the canvas.

Expected:
- Pan direction and speed are predictable.
- No browser-native page scroll interference.

### TC-09: Two-finger pan smoothness
Steps:
1. Perform repeated two-finger pans at slow, medium, and fast speed.
2. Test horizontal and vertical movement separately.

Expected:
- Panning remains smooth and predictable.
- Horizontal direction feels correct.
- Scroll amount is controlled and not overly aggressive.

### TC-10: Pinch zoom mode lock
Steps:
1. Perform slow pinch-out and pinch-in gestures centered over the canvas.
2. Repeat with small, medium, and large span changes.
3. Verify that deliberate pinch motion causes zoom instead of pan.

Expected:
- The gesture reliably locks into zoom once distance change is clearly dominant.
- Zoom direction feels correct.
- Accidental zoom does not happen during ordinary two-finger pan.

### TC-11: Pan / pointer conflict resilience
Steps:
1. Alternate quickly between draw, pan, touch move, and double-tap selection.
2. Repeat for ~1 minute.

Expected:
- Input mode switches remain stable.
- No lock-ups or stuck gesture state.

## 4.5 Pressure handling and visual feedback

### TC-12: Pressure-sensitive cursor feedback
Steps:
1. Press lightly vs firmly with Pencil.
2. Observe viewer cursor feedback behavior.

Expected:
- Pressure changes reflected by cursor feedback if enabled.
- Strong press should produce visibly different feedback from light press.

### TC-13: Pressure effect in drawing
Steps:
1. Select an Excalidraw tool or host drawing tool configuration that visibly reacts to pressure.
2. Draw very light strokes, then medium strokes, then hard strokes.
3. Repeat with slow and fast movement.

Expected:
- Stroke output should visibly differ with pressure if the selected tool supports it.
- No severe flicker or erratic pressure interpretation.

## 4.6 Browser interference suppression

### TC-14: No unwanted text/image selection
Steps:
1. Do many drag gestures on canvas and near UI.
2. Attempt rapid interactions.

Expected:
- No Safari text-selection handles appear.
- No image drag ghost or accidental browser dragstart.

### TC-15: Context menu suppression correctness
Steps:
1. Long press near non-control areas.
2. Try edge gestures cautiously.

Expected:
- Remote intended behavior should win for in-viewer interactions.
- iPadOS system edge gestures may still appear (known platform limit).

## 4.7 Session reliability

### TC-16: 10-minute continuous use
Steps:
1. Use Excalidraw continuously for 10 minutes.
2. Include draw, drag, pan, pinch zoom, double-tap selection, and tool switching.

Expected:
- No progressive lag buildup.
- No frozen controls.
- No disconnection under stable network.

### TC-17: Reconnect behavior
Steps:
1. Close and reopen Safari tab.
2. Resume session using same URL.

Expected:
- Viewer reconnects cleanly.
- Controls function without restarting host app (if server still active).

## 5) Optional Extended Checks (Outside Excalidraw)

Excalidraw does not exercise every web form control deeply. If needed, also validate on a form-heavy page:

- Checkbox
- Radio
- Select dropdown
- Range slider
- Date/time input
- File input activation

## 6) Explicitly out of scope for current runtime

These should not be treated as failures during current testing:

- Apple Pencil hover
- Apple Pencil hardware double-tap button integration

## 7) Bug Report Template

Use this template per issue:

- Test Case ID: (e.g., TC-09)
- Profile: Precision / Balanced / Fast
- Device: iPad model + iPadOS version
- Browser: Safari version
- Frequency: X/Y attempts
- Actual behavior:
- Expected behavior:
- Repro steps:
- Severity: Low / Medium / High / Critical
- Notes (network quality, host load, etc.):

## 8) Final Feedback Summary Template

After running all tests, summarize:

- Overall profile winner: Precision / Balanced / Fast
- Most reliable features:
- Least reliable features:
- Top 3 issues to fix first:
- Suggested default profile for iPad + Pencil:

---

If you want, I can also generate a compact one-page version of this checklist optimized for quick repeated regression passes.
