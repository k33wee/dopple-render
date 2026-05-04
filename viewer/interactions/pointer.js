import { distance, midpoint, makePseudoPointer } from "../geometry.js";
import { getPointerKind } from "../input-api.js";
import { preventEvt } from "./native.js";

export function attachPointerInteractionHandlers({
  streamImg,
  runtime,
  sendMotion,
  sendButtonAt,
  sendScrollAt,
  updateCursor,
  clearCursor,
}) {
  const makePenLiftPointer = (e) => ({
    clientX: e.clientX,
    clientY: e.clientY,
    pointerType: "pen",
    pressure: 0,
    tiltX: typeof e.tiltX === "number" ? e.tiltX : 0,
    tiltY: typeof e.tiltY === "number" ? e.tiltY : 0,
  });

  const makePenLiftPointerAt = (x, y, e) => ({
    clientX: x,
    clientY: y,
    pointerType: "pen",
    pressure: 0,
    tiltX: e && typeof e.tiltX === "number" ? e.tiltX : 0,
    tiltY: e && typeof e.tiltY === "number" ? e.tiltY : 0,
  });

  const releasePenPointer = (pointerId, fallbackEvent) => {
    const active = runtime.activePointers.get(pointerId);
    const start = runtime.pointerStarts.get(pointerId);

    const x =
      (active && active.clientX) ||
      (start && start.lastX) ||
      (start && start.x) ||
      (fallbackEvent && fallbackEvent.clientX);
    const y =
      (active && active.clientY) ||
      (start && start.lastY) ||
      (start && start.y) ||
      (fallbackEvent && fallbackEvent.clientY);

    if (typeof x === "number" && typeof y === "number") {
      const releaseEvent = makePenLiftPointerAt(x, y, fallbackEvent);
      runtime.debugPen("synthetic-release", {
        pointerId,
        x,
        y,
        reason: "releasePenPointer",
      });
      sendMotion(releaseEvent);
      sendButtonAt(releaseEvent, 0, 0);
    }

    runtime.clearLongPressTimer(pointerId);
    runtime.activePointers.delete(pointerId);
    runtime.pointerStarts.delete(pointerId);
  };

  streamImg.addEventListener("pointerdown", (e) => {
    if (!runtime.shouldHandlePointer(e)) return;

    if (e.pointerType === "pen") {
      runtime.debugPen("pointerdown", {
        pointerId: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        pressure: typeof e.pressure === "number" ? e.pressure : null,
      });

      // Always terminate any previous pen contact before starting a new
      // pointerdown sequence. This avoids occasional stale-contact bridging
      // where drawing apps connect the old endpoint to the resume point.
      const preDownLift = makePenLiftPointer(e);
      runtime.debugPen("predown-lift", {
        pointerId: e.pointerId,
        x: e.clientX,
        y: e.clientY,
      });
      sendMotion(preDownLift);
      sendButtonAt(preDownLift, 0, 0);

      for (const [id, pointer] of runtime.activePointers.entries()) {
        if (id !== e.pointerId && pointer.pointerType === "pen") {
          releasePenPointer(id, e);
        }
      }
    }

    runtime.activePointers.set(e.pointerId, {
      pointerId: e.pointerId,
      pointerType: e.pointerType || "unknown",
      clientX: e.clientX,
      clientY: e.clientY,
      pressure: typeof e.pressure === "number" ? e.pressure : 0,
    });

    runtime.pointerStarts.set(e.pointerId, {
      x: e.clientX,
      y: e.clientY,
      lastX: e.clientX,
      lastY: e.clientY,
      t: Date.now(),
      dragging: false,
      dragDownSent: false,
      doubleTapHoldActive: false,
      contextFired: false,
      ended: false,
      longPressTimer: null,
      pointerType: e.pointerType || "unknown",
    });

    if (e.pointerType !== "touch" && e.target && e.target.setPointerCapture) {
      try {
        e.target.setPointerCapture(e.pointerId);
      } catch (_) {
        // Ignore capture failures.
      }
    }

    const mapped = sendMotion(e);
    updateCursor(e, mapped);
    runtime.beginLongPressTimer(e);

    if (e.pointerType === "touch") {
      const now = Date.now();
      if (
        runtime.pendingTouchTap &&
        now - runtime.pendingTouchTap.t <= runtime.tuning.doubleTapMaxDelayMs &&
        distance({ x: e.clientX, y: e.clientY }, runtime.pendingTouchTap) <=
          runtime.tuning.doubleTapMaxDistPx
      ) {
        const start = runtime.pointerStarts.get(e.pointerId);
        if (start) {
          runtime.clearLongPressTimer(e.pointerId);
          start.dragging = true;
          start.doubleTapHoldActive = sendButtonAt(e, 0, 1);
          start.dragDownSent = start.doubleTapHoldActive;
        }
        runtime.pendingTouchTap = null;
      }
    }

    runtime.maybeStartGestureMode();
    preventEvt(e);
  });

  streamImg.addEventListener("pointermove", (e) => {
    if (!runtime.shouldHandlePointer(e)) return;
    if (!runtime.activePointers.has(e.pointerId) && e.pointerType !== "mouse")
      return;

    if (e.pointerType === "pen") {
      runtime.debugPen("pointermove", {
        pointerId: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        pressure: typeof e.pressure === "number" ? e.pressure : null,
      });
    }

    const active = runtime.activePointers.get(e.pointerId) || {
      pointerId: e.pointerId,
      pointerType: e.pointerType || "unknown",
      clientX: e.clientX,
      clientY: e.clientY,
      pressure: typeof e.pressure === "number" ? e.pressure : 0,
    };

    const prevActiveX = active.clientX;
    const prevActiveY = active.clientY;
    active.clientX = e.clientX;
    active.clientY = e.clientY;
    active.pressure = typeof e.pressure === "number" ? e.pressure : 0;
    active.pointerType = e.pointerType || active.pointerType;
    runtime.activePointers.set(e.pointerId, active);

    const start = runtime.pointerStarts.get(e.pointerId);
    const prevStartX = start ? start.lastX : e.clientX;
    const prevStartY = start ? start.lastY : e.clientY;
    if (start) {
      start.lastX = e.clientX;
      start.lastY = e.clientY;
    }

    if (e.pointerType === "touch" && runtime.touchGesture.active) {
      preventEvt(e);
      return;
    }

    runtime.maybeStartGestureMode();

    if (runtime.gesture.mode === "two-finger-pan") {
      const touches = [...runtime.activePointers.values()].filter(
        (p) => p.pointerType === "touch",
      );
      if (touches.length >= 2) {
        const mid = midpoint(touches[0], touches[1]);
        const prevMid = runtime.gesture.midpoint || mid;
        const panDx = mid.x - prevMid.x;
        const panDy = mid.y - prevMid.y;

        if (Math.abs(panDx) > 0.5 || Math.abs(panDy) > 0.5) {
          const pseudo = makePseudoPointer(e, mid.x, mid.y, "touch");
          sendScrollAt(
            pseudo,
            -panDx * runtime.tuning.panScale,
            -panDy * runtime.tuning.panScale,
            "touch",
          );
        }
        runtime.gesture.midpoint = mid;
        updateCursor(makePseudoPointer(e, mid.x, mid.y, "touch"));
      }
      preventEvt(e);
      return;
    }

    if (runtime.gesture.mode === "touch-pan" && e.pointerType === "touch") {
      const dx = e.clientX - (start ? prevStartX : prevActiveX);
      const dy = e.clientY - (start ? prevStartY : prevActiveY);
      sendScrollAt(
        e,
        -dx * runtime.tuning.panScale,
        -dy * runtime.tuning.panScale,
        "touch",
      );
      updateCursor(e);
      preventEvt(e);
      return;
    }

    const mapped = sendMotion(e);
    updateCursor(e, mapped);

    if (start) {
      const moved = Math.hypot(e.clientX - start.x, e.clientY - start.y);
      if (moved > runtime.tuning.tapMaxMovePx) {
        runtime.clearLongPressTimer(e.pointerId);
      }

      const pointerType = start.pointerType || e.pointerType;
      const dragThreshold = runtime.dragThresholdForPointerType(pointerType);

      if (pointerType === "touch") {
        if (
          !start.dragging &&
          moved >= dragThreshold &&
          start.doubleTapHoldActive
        ) {
          start.dragging = true;
          start.dragDownSent = true;
        }
      } else if (!start.dragging && moved >= dragThreshold) {
        start.dragging = true;
        start.dragDownSent = sendButtonAt(e, 0, 1);
      }
    }

    preventEvt(e);
  });

  streamImg.addEventListener("pointerup", (e) => {
    if (!runtime.shouldHandlePointer(e)) return;

    if (e.pointerType === "touch" && runtime.touchGesture.active) {
      runtime.clearLongPressTimer(e.pointerId);
      runtime.activePointers.delete(e.pointerId);
      runtime.pointerStarts.delete(e.pointerId);
      runtime.maybeStartGestureMode();
      preventEvt(e);
      return;
    }

    const start = runtime.pointerStarts.get(e.pointerId);
    const pointerKind = (start && start.pointerType) || getPointerKind(e);
    const isPenPointer = pointerKind === "pen";
    if (isPenPointer) {
      runtime.debugPen("pointerup", {
        pointerId: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        pressure: typeof e.pressure === "number" ? e.pressure : null,
      });
    }
    const releaseEvent =
      isPenPointer ? makePenLiftPointer(e) : e;

    const mapped = sendMotion(releaseEvent);
    updateCursor(e, mapped);
    runtime.clearLongPressTimer(e.pointerId);

    if (start) {
      const dt = Date.now() - start.t;
      const dx = e.clientX - start.x;
      const dy = e.clientY - start.y;
      const moved = Math.hypot(dx, dy);

      if (start.dragging && start.dragDownSent) {
        sendButtonAt(releaseEvent, 0, 0);
      } else if (isPenPointer) {
        // Always force pen tip-up semantics even for non-drag taps.
        sendButtonAt(releaseEvent, 0, 0);
      } else if (
        !start.contextFired &&
        dt <= runtime.tuning.tapMaxDurationMs &&
        moved <= runtime.tuning.tapMaxMovePx
      ) {
        if ((start.pointerType || getPointerKind(e)) === "touch") {
          runtime.pendingTouchTap = {
            t: Date.now(),
            x: e.clientX,
            y: e.clientY,
          };
          setTimeout(() => {
            if (
              runtime.pendingTouchTap &&
              Date.now() - runtime.pendingTouchTap.t >
                runtime.tuning.doubleTapMaxDelayMs
            ) {
              runtime.pendingTouchTap = null;
            }
          }, runtime.tuning.doubleTapMaxDelayMs + 10);
        } else {
          const nowTap = runtime.createTapRecord(e);
          if (runtime.isDoubleTap(nowTap)) {
            runtime.sendDoubleClickFromPointerEvent(e);
            runtime.lastTap = null;
          } else {
            runtime.sendClickFromPointerEvent(e, 0);
            runtime.lastTap = nowTap;
          }
        }
      }
    }

    runtime.activePointers.delete(e.pointerId);
    runtime.pointerStarts.delete(e.pointerId);
    runtime.maybeStartGestureMode();
    if (runtime.activePointers.size === 0) {
      clearCursor();
    }
    preventEvt(e);
  });

  streamImg.addEventListener("pointercancel", (e) => {
    const active = runtime.activePointers.get(e.pointerId);
    const start = runtime.pointerStarts.get(e.pointerId);
    const pointerKind =
      (active && active.pointerType) ||
      (start && start.pointerType) ||
      getPointerKind(e);
    if (pointerKind === "pen") {
      runtime.debugPen("pointercancel", {
        pointerId: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        pressure: typeof e.pressure === "number" ? e.pressure : null,
      });
      releasePenPointer(e.pointerId, e);
      runtime.maybeStartGestureMode();
      if (runtime.activePointers.size === 0) {
        clearCursor();
      }
      preventEvt(e);
      return;
    }

    runtime.clearLongPressTimer(e.pointerId);
    runtime.activePointers.delete(e.pointerId);
    runtime.pointerStarts.delete(e.pointerId);
    runtime.maybeStartGestureMode();
    if (runtime.activePointers.size === 0) {
      clearCursor();
    }
    preventEvt(e);
  });

  streamImg.addEventListener("pointerleave", () => {
    if (runtime.activePointers.size === 0) {
      clearCursor();
    }
  });

  streamImg.addEventListener("pointerout", (e) => {
    const active = runtime.activePointers.get(e.pointerId);
    if (active && active.pointerType === "pen") {
      runtime.debugPen("pointerout", {
        pointerId: e.pointerId,
        x: e.clientX,
        y: e.clientY,
        pressure: typeof e.pressure === "number" ? e.pressure : null,
      });
      releasePenPointer(e.pointerId, e);
      runtime.maybeStartGestureMode();
      if (runtime.activePointers.size === 0) {
        clearCursor();
      }
      preventEvt(e);
      return;
    }

    if (runtime.activePointers.size === 0) {
      clearCursor();
    }
  });

  if (!window.PointerEvent) {
    streamImg.onmousemove = (e) => {
      sendMotion(e);
      updateCursor(e);
    };
    streamImg.onmousedown = (e) => {
      sendMotion(e);
      updateCursor(e);
    };
    streamImg.ontouchmove = (e) => {
      if (e.touches && e.touches[0]) {
        const pseudo = {
          clientX: e.touches[0].clientX,
          clientY: e.touches[0].clientY,
          pointerType: "touch",
          pressure: 0,
        };
        sendMotion(pseudo);
        updateCursor(pseudo);
        e.preventDefault();
      }
    };
    streamImg.ontouchstart = streamImg.ontouchmove;
  }
}
