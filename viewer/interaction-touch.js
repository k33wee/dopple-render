import { touchListMidpoint, touchListDistance } from './geometry.js';
import { preventEvt } from './interaction-native.js';

export function attachTouchInteractionHandlers({
    streamImg,
    runtime
}) {
    streamImg.addEventListener('touchstart', e => {
        if (e.touches && e.touches.length >= 2) {
            runtime.touchGesture.active = true;
            runtime.touchGesture.mode = 'undecided';
            runtime.touchGesture.midpoint = touchListMidpoint(e.touches);
            runtime.touchGesture.startMidpoint = runtime.touchGesture.midpoint;
            runtime.touchGesture.distance = touchListDistance(e.touches);
            runtime.touchGesture.startDistance = runtime.touchGesture.distance;
            runtime.touchGesture.pendingDx = 0;
            runtime.touchGesture.pendingDy = 0;
            runtime.touchGesture.pendingZoom = 0;
            runtime.touchGesture.emitMidpoint = runtime.touchGesture.midpoint;
            runtime.pendingTouchTap = null;

            runtime.pointerStarts.forEach((start, pointerId) => {
                if (start.pointerType === 'touch') {
                    runtime.clearLongPressTimer(pointerId);
                }
            });

            preventEvt(e);
        }
    }, { passive: false });

    streamImg.addEventListener('touchmove', e => {
        if (!e.touches || e.touches.length < 2) return;

        const mid = touchListMidpoint(e.touches);
        const dist = touchListDistance(e.touches);
        if (!mid || !dist) return;

        const prevMid = runtime.touchGesture.midpoint || mid;
        const prevDist = runtime.touchGesture.distance || dist;
        const panDx = mid.x - prevMid.x;
        const panDy = mid.y - prevMid.y;
        const pinchDelta = dist - prevDist;

        runtime.touchGesture.active = true;
        runtime.touchGesture.midpoint = mid;
        runtime.gesture.midpoint = mid;
        runtime.touchGesture.distance = dist;

        if (runtime.touchGesture.mode === 'undecided') {
            const startMid = runtime.touchGesture.startMidpoint || mid;
            const totalPan = Math.hypot(mid.x - startMid.x, mid.y - startMid.y);
            const totalPinch = Math.abs(dist - (runtime.touchGesture.startDistance || dist));

            if (
                totalPinch >= runtime.tuning.pinchActivationPx
                && totalPinch > totalPan * runtime.tuning.twoFingerModeLockRatio
            ) {
                runtime.touchGesture.mode = 'pinch-zoom';
                runtime.gesture.mode = 'pinch-zoom';
                runtime.touchGesture.pendingDx = 0;
                runtime.touchGesture.pendingDy = 0;
            } else if (
                totalPan >= 1.2
                && totalPan > totalPinch * runtime.tuning.twoFingerModeLockRatio
            ) {
                runtime.touchGesture.mode = 'two-finger-pan';
                runtime.gesture.mode = 'two-finger-pan';
                runtime.touchGesture.pendingZoom = 0;
            } else {
                preventEvt(e);
                return;
            }
        }

        if (runtime.touchGesture.mode === 'pinch-zoom') {
            if (Math.abs(pinchDelta) > 0.15) {
                runtime.touchGesture.pendingZoom += pinchDelta * runtime.tuning.pinchScale;
                runtime.touchGesture.emitMidpoint = mid;
                runtime.scheduleTouchGestureFlush();
            }
        } else if (Math.abs(panDx) > 0.4 || Math.abs(panDy) > 0.4) {
            runtime.touchGesture.pendingDx += panDx * runtime.tuning.twoFingerPanScale;
            runtime.touchGesture.pendingDy += -panDy * runtime.tuning.twoFingerPanScale;
            runtime.touchGesture.emitMidpoint = mid;
            runtime.scheduleTouchGestureFlush();
        }

        preventEvt(e);
    }, { passive: false });

    streamImg.addEventListener('touchend', e => {
        runtime.finishTouchGesture(e.touches);
        preventEvt(e);
    }, { passive: false });

    streamImg.addEventListener('touchcancel', e => {
        runtime.finishTouchGesture(e.touches);
        preventEvt(e);
    }, { passive: false });
}
