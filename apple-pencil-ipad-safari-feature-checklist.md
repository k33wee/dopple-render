# Apple Pencil + iPad Air 4 + Safari Browsing: Implementation Feature Checklist

**Device context**: iPad Air 4 (2020), Apple Pencil 2, Mobile Safari (latest iPadOS 17–2024).

> **Note:** The iPad Air 4 with Apple Pencil 2 supports all major Pencil input except "Hover" (which is exclusive to M2 iPad Pro and later).

---

## 📋 Core Interaction Features

### 1. Cursor and Pointer Control

- [x] **Move Virtual Cursor** with Pencil (simulate mouse pointer)
  - Use Pointer Events API (`pointerType: "pen"`)
  - Support visual cursor indicator
- [x] **Single Tap / Click**
  - Tap to activate buttons/links (fires `pointerdown`/`pointerup`/`click`)
- [ ] **Double Tap / Double Click**
  - Detect fast two consecutive taps for special actions (e.g., word select)
- [ ] **Long Press / Context Menu**
  - Simulate right-click/context menu (show after 500ms hold)
- [ ] **Drag and Drop Initiation**
  - Support Pencil-driven drag (e.g., for files, text, images)
- [ ] **Scroll / Pan**
  - Scroll entire page or container using Pencil drag
- [ ] **Zoom/Pinch**
  - (Pencil + finger or two-finger pinch, not Pencil-only)

### 2. Text Input and Selection

- [ ] **Text Selection**
  - Pencil drag to select text (native in editable fields, may need custom logic for overlays)
- [ ] **Text Field Editing**
  - Pencil tap to focus input
  - Support Apple Scribble (handwriting-to-text, native on iPadOS > 14)
- [ ] **Clipboard Actions**
  - Enable copy/cut/paste with Pencil-targeted text and form fields

### 3. Form and Input Controls

- [ ] **Check/Uncheck Checkboxes**
- [ ] **Radio Button Selection**
- [ ] **Select Dropdowns**
- [ ] **Manipulate Sliders/Range Inputs**
- [ ] **Date/Time Pickers**
- [ ] **Interact With File Inputs** (open picker with tap)

### 4. Webpage Navigation & Controls

- [ ] **Back/Forward Navigation**
  - Via on-screen buttons or custom Pencil gestures
- [ ] **Reload/Refresh Page**
  - Button or swipe-down gesture
- [ ] **Tab Management (Custom Tabs UI)**
  - Open/close/switch tabs with dedicated area or gesture
- [ ] **Find in Page**
  - Show overlay on Pencil gesture or menu selection
- [ ] **Open/Download Files**
  - Support saving with Pencil events

### 5. Drawing/Inking & Annotation

- [ ] **Ink on Canvas/SVG**
  - Use Pencil with Canvas/SVG for signatures, annotation, sketching
- [ ] **Direct Markup on Webpage/Image/PDF** _(optional, advanced)_
  - Add annotation/markup overlay, export/share

### 6. Device Features & Compatibility

- [ ] **Apple Pencil Pressure Sensitivity**
  - Read `.pressure` property from PointerEvent to control brush thickness, etc.
- [ ] **Angle/Tilt Data**
  - Use `.tiltX`, `.tiltY` for advanced drawing
- [ ] **Scribble Support (Handwriting)**
  - Native in inputs or custom (Canvas recognition, optional)
- [ ] **Hardware Double-Tap Action** _(Pencil 2 only, not accessible to web apps)_
  - Only available to native apps, not Safari
- [ ] **Screen Keyboard Integration**
  - Support showing/hiding keyboard when needed
- [ ] **Accessibility**
  - Ensure compatibility with VoiceOver, ARIA, dynamic contrast modes

### 7. Advanced User Experience Options

- [ ] **Customizable Gestures** _(UI/UX only, not OS-integrated)_
  - Map Pencil gestures to page actions (menu-driven)
- [ ] **Multi-finger with Pencil Combo**
  - E.g., finger pan & Pencil select/draw (test in Safari — some limitations)
- [ ] **Touch vs. Pencil Distinction**
  - Use PointerEvents for explicit input separation
- [ ] **Visual Feedback for Pencil Use**
  - Show a ring/highlight when Pencil is in use
- [ ] **Page/Component Magnification**
  - Hold Pencil + gesture to activate magnifier (accessibility enhancement)

### 8. Miscellaneous and Productivity Enhancements

- [ ] **Page Screenshot + Annotation**
- [ ] **Multi-window/Web Split View** (depends on PWA/native capabilities)
- [ ] **Download Manager** UI with Pencil support
- [ ] **Bookmark/Favorite Management**

---

## 🧑‍💻 Implementation Notes

- **Dual Support – Pencil & Finger:**
  - Features implemented using the Pointer Events API will work for both Apple Pencil (`pointerType: "pen"`) and finger/touch (`pointerType: "touch"`).
  - Unless you explicitly filter for only one input type, your UI will support both Pencil and finger by default!
  - Do not use CSS (`touch-action: none;`) or JS to block touch unless you want a Pencil-only area.
  - **Recommended:** Test with both finger and Pencil. Design UI and controls so they remain usable by either.
- **Pointer Events:** All interactive features should use Pointer Events API (`pointerType: "pen"`) for precise Pencil handling.
- **Scribble & Input:** iPadOS adds native handwriting-to-text everywhere, but ensure input fields are not explicitly blocking it (e.g., with `readonly`).
- **Context Menu:** Fallback to custom time-based trigger for Pencil; Safari’s default context menu appears on finger tap-and-hold (not Pencil).
- **No Hover API:** Hover is **not supported** on Air 4 (M1 iPad Pro or newer only). Design without hover-only behaviors.
- **Hardware double-tap:** Not accessible to Safari (Web APIs don’t expose Pencil 2’s hardware double-tap).
- **Accessibility:** Test all UI for screen reader, contrast, and keyboard navigation compatibility.

### Example Event Handling

```js
// Listen for both pencil and finger events
myElement.addEventListener("pointerdown", (evt) => {
  if (evt.pointerType === "pen") {
    // Pencil-specific (e.g., pressure/annotation)
  } else if (evt.pointerType === "touch") {
    // Finger-specific
  }
  // For all: shared code here (tap, drag, etc.)
});
```

- Most standard browser and form actions "just work" with either input.

---

## 📝 References

- [Pointer Events for Stylus (MDN)](https://developer.mozilla.org/en-US/docs/Web/API/Pointer_events)
- [Using Apple Pencil with web pages (WebKit)](https://webkit.org/blog-files/pointer-events/Pointer-Events.html)
- [Apple Scribble and Safari](https://webkit.org/blog/11577/handwriting-and-scribble-in-safari-14/)
- [Example: Drawing on Canvas with Stylus](https://codesandbox.io/s/stylus-drawing-example-apple-pencil-k48q1d?file=/src/index.js)

---

**Legend:**

- [ ] Not yet implemented
- [x] Implemented
- [~] Partially complete / experimental

Update this checklist as you build each feature.
