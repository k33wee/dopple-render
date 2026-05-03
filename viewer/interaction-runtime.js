import {
    distance,
    midpoint,
    makePseudoPointer,
    touchListMidpoint,
    touchListDistance
} from './geometry.js';
import { getPointerKind } from './input-api.js';

export function createInteractionRuntime({
    interactionTuning,
    sendButtonAt,
    sendScrollAt,
    sendZoomAt,
    updateCursor
}) {
    const runtime = {
        activePointers: new Map(),
        pointerStarts: new Map(),
        lastTap: null,
        pendingTouchTap: null,
        gesture: {
            mode: 'none',
            midpoint: null
        },
        touchGesture: {
            active: false,
            mode: 'none',
            midpoint: null,
            startMidpoint: null,
            distance: 0,
            startDistance: 0,
            pendingDx: 0,
            pendingDy: 0,
            pendingZoom: 0,
            emitMidpoint: null,
            flushRaf: 0
        },
        tuning: {
            tapMaxMovePx: interactionTuning.tapMaxMovePx,
            tapMaxDurationMs: interactionTuning.tapMaxDurationMs,
            doubleTapMaxDelayMs: interactionTuning.doubleTapMaxDelayMs,
            doubleTapMaxDistPx: interactionTuning.doubleTapMaxDistPx,
            longPressMs: interactionTuning.longPressMs,
            dragStartMovePx: interactionTuning.dragStartMovePx,
            dragStartMovePxTouch: interactionTuning.dragStartMovePxTouch,
            dragStartMovePxPen: interactionTuning.dragStartMovePxPen,
            panScale: interactionTuning.panScale,
            twoFingerPanScale: interactionTuning.panScale * 0.45,
            pinchScale: interactionTuning.pinchScale,
            pinchActivationPx: interactionTuning.pinchActivationPx,
            twoFingerModeLockRatio: 1.15,
            touchPanMode: interactionTuning.touchPanMode
        }
    };

    runtime.sendClickFromPointerEvent = (e, button) => {
        const downOk = sendButtonAt(e, button, 1);
        if (!downOk) return false;
        return sendButtonAt(e, button, 0);
    };

    runtime.sendDoubleClickFromPointerEvent = e => {
        runtime.sendClickFromPointerEvent(e, 0);
        setTimeout(() => {
            runtime.sendClickFromPointerEvent(e, 0);
        }, 24);
        return true;
    };

    runtime.shouldHandlePointer = e => (
        e.pointerType === 'pen'
        || e.pointerType === 'touch'
        || e.pointerType === 'mouse'
    );

    runtime.activeTouchPointerCount = () => (
        [...runtime.activePointers.values()].filter(p => p.pointerType === 'touch').length
    );

    runtime.clearLongPressTimer = pointerId => {
        const start = runtime.pointerStarts.get(pointerId);
        if (start && start.longPressTimer) {
            clearTimeout(start.longPressTimer);
            start.longPressTimer = null;
        }
    };

    runtime.beginLongPressTimer = e => {
        const start = runtime.pointerStarts.get(e.pointerId);
        if (!start) return;

        start.longPressTimer = setTimeout(() => {
            const cur = runtime.pointerStarts.get(e.pointerId);
            if (!cur || cur.dragging || cur.ended) return;
            if (cur.pointerType === 'touch' && (runtime.touchGesture.active || runtime.activeTouchPointerCount() !== 1)) {
                return;
            }

            const heldMs = Date.now() - cur.t;
            const moved = Math.hypot((cur.lastX || cur.x) - cur.x, (cur.lastY || cur.y) - cur.y);
            if (heldMs >= runtime.tuning.longPressMs && moved <= runtime.tuning.tapMaxMovePx) {
                cur.contextFired = true;
                runtime.sendClickFromPointerEvent(e, 2);
            }
        }, runtime.tuning.longPressMs);
    };

    runtime.dragThresholdForPointerType = pointerType => {
        if (pointerType === 'touch') return runtime.tuning.dragStartMovePxTouch;
        if (pointerType === 'pen') return runtime.tuning.dragStartMovePxPen;
        return runtime.tuning.dragStartMovePx;
    };

    runtime.flushTouchGesture = () => {
        runtime.touchGesture.flushRaf = 0;
        const dx = runtime.touchGesture.pendingDx;
        const dy = runtime.touchGesture.pendingDy;
        const zoom = runtime.touchGesture.pendingZoom;
        const mid = runtime.touchGesture.emitMidpoint;

        runtime.touchGesture.pendingDx = 0;
        runtime.touchGesture.pendingDy = 0;
        runtime.touchGesture.pendingZoom = 0;

        if (!mid) return;

        const pseudo = makePseudoPointer(null, mid.x, mid.y, 'touch');
        if (runtime.touchGesture.mode === 'pinch-zoom') {
            if (Math.abs(zoom) >= 0.01) {
                sendZoomAt(pseudo, zoom, 'touch');
            }
        } else {
            if (Math.abs(dx) < 0.01 && Math.abs(dy) < 0.01) return;
            sendScrollAt(pseudo, dx, dy, 'touch');
        }

        updateCursor(pseudo);
    };

    runtime.scheduleTouchGestureFlush = () => {
        if (runtime.touchGesture.flushRaf) return;
        runtime.touchGesture.flushRaf = requestAnimationFrame(runtime.flushTouchGesture);
    };

    runtime.finishTouchGesture = remainingTouches => {
        if (remainingTouches && remainingTouches.length >= 2) {
            runtime.touchGesture.active = true;
            runtime.touchGesture.mode = 'undecided';
            runtime.touchGesture.midpoint = touchListMidpoint(remainingTouches);
            runtime.touchGesture.startMidpoint = runtime.touchGesture.midpoint;
            runtime.touchGesture.distance = touchListDistance(remainingTouches);
            runtime.touchGesture.startDistance = runtime.touchGesture.distance;
            return;
        }

        if (runtime.touchGesture.flushRaf) {
            cancelAnimationFrame(runtime.touchGesture.flushRaf);
            runtime.flushTouchGesture();
        }

        runtime.touchGesture.active = false;
        runtime.touchGesture.mode = 'none';
        runtime.touchGesture.midpoint = null;
        runtime.touchGesture.startMidpoint = null;
        runtime.touchGesture.distance = 0;
        runtime.touchGesture.startDistance = 0;
        runtime.touchGesture.pendingDx = 0;
        runtime.touchGesture.pendingDy = 0;
        runtime.touchGesture.pendingZoom = 0;
        runtime.touchGesture.emitMidpoint = null;

        if (!remainingTouches || remainingTouches.length === 0) {
            runtime.gesture.mode = 'none';
            runtime.gesture.midpoint = null;
        }
    };

    runtime.maybeStartGestureMode = () => {
        const touches = [...runtime.activePointers.values()].filter(p => p.pointerType === 'touch');
        if (touches.length >= 2) {
            runtime.gesture.mode = 'two-finger-pan';
            runtime.gesture.midpoint = midpoint(touches[0], touches[1]);
        } else if (
            touches.length === 1
            && runtime.gesture.mode === 'none'
            && runtime.tuning.touchPanMode === 'single_finger'
        ) {
            runtime.gesture.mode = 'touch-pan';
        } else if (touches.length === 0) {
            runtime.gesture.mode = 'none';
            runtime.gesture.midpoint = null;
        }
    };

    runtime.createTapRecord = e => ({
        t: Date.now(),
        x: e.clientX,
        y: e.clientY,
        pointerType: getPointerKind(e)
    });

    runtime.isDoubleTap = nowTap => (
        runtime.lastTap
        && nowTap.pointerType === runtime.lastTap.pointerType
        && (nowTap.t - runtime.lastTap.t) <= runtime.tuning.doubleTapMaxDelayMs
        && distance(nowTap, runtime.lastTap) <= runtime.tuning.doubleTapMaxDistPx
    );

    return runtime;
}
