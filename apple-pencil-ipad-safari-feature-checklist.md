# Apple Pencil + iPad Air 4 + Safari: Feature Checklist

**Target environment:** iPad Air 4, Apple Pencil 2, Safari on iPadOS, web-only (no native app).

> Scope: this checklist only includes features that are realistic for a Safari web viewer controlling a remote desktop stream.

---

## 1) Core Pointer Interaction

- [x] **Move Virtual Cursor** with Pencil (`pointerType: "pen"`)
- [x] **Single Tap / Click**
- [x] **Double Tap / Double Click**
- [x] **Long Press / Context Click**
- [x] **Drag Initiation and Drop**
- [x] **Scroll / Pan** (two-finger pan mode)
- [~] **Pinch / Zoom** intentionally removed from runtime behavior for iPad Safari stability

## 2) Form and Input Controls

- [x] **Check/Uncheck Checkboxes**
- [x] **Radio Button Selection**
- [x] **Select Dropdowns**
- [x] **Slider/Range Manipulation**
- [x] **Date/Time Picker Activation**
- [x] **File Input Activation** (tap opens picker flow)

## 3) Device-Specific Signal Handling

- [x] **Pressure Sensitivity** (`PointerEvent.pressure`)
- [x] **Tilt Data Usage** (`tiltX`, `tiltY`) for advanced behavior
- [x] **Touch vs Pencil Distinction** (`pointerType: "touch"` vs `"pen"`)
- [x] **Visual Pencil Feedback** (cursor/ring behavior)

## 4) Gesture and UX Tuning

- [x] **Configurable Tap/Drag/Long-Press Thresholds**
- [x] **Configurable Pan/Pinch Sensitivity**
- [x] **Profile Presets** (Precision/Balanced/Fast)
- [x] **Browser-Interference Mitigation** (selection/contextmenu/drag suppression where possible)

## 5) Reliability and Session Behavior

- [ ] **10-Minute Continuous Stability Test**
- [ ] **Reconnect Stability** (close/reopen Safari tab)
- [ ] **Profile Comparison Pass** (Precision vs Balanced vs Fast on same tasks)

---

## Removed from scope (not realistic for this environment)

The following were removed because they are not feasible or not reliable in Safari web-only mode on iPad Air 4:

1. **Apple Pencil Hover** (hardware unsupported on iPad Air 4).
2. **Apple Pencil hardware double-tap button integration** (not exposed to Safari Web APIs).
3. **OS-level/tab-level browser management features** (true Safari tab open/close/switch/back-forward/reload control from a webpage).
4. **Guaranteed suppression of iPadOS system edge gestures** (outside web app control).
5. **Native-app-level direct system markup workflows** (requires native app capabilities, out of web-only scope).

---

## Implementation Notes

- Use Pointer Events for all interactions.
- Keep both Pencil and finger paths supported unless intentionally restricted.
- Use custom long-press detection for context-click behavior.
- Do not rely on hover-only UX.
- Validate behavior on real device with Excalidraw and at least one form-heavy page.

---

## References

- [MDN Pointer Events](https://developer.mozilla.org/en-US/docs/Web/API/Pointer_events)
- [WebKit Pointer Events](https://webkit.org/blog-files/pointer-events/Pointer-Events.html)
- [WebKit Scribble in Safari](https://webkit.org/blog/11577/handwriting-and-scribble-in-safari-14/)

---

**Legend**

- [ ] Not yet implemented
- [x] Implemented
- [~] Partial / experimental
