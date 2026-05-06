import { mapClientToRelative } from './geometry.js';

export function getPointerKind(e) {
    const t = e && e.pointerType ? e.pointerType : '';
    if (t === 'pen' || t === 'touch' || t === 'mouse') return t;
    return 'unknown';
}

export function createInputApi({ streamImg, apiPort }) {
    const endpoint = apiPort
        ? `${window.location.protocol}//${window.location.hostname || '127.0.0.1'}:${apiPort}/input`
        : '/input';
    let queuedPenPayloads = [];
    let penFlushScheduled = false;
    let penSendChain = Promise.resolve();

    function postPayload(payload) {
        return fetch(endpoint, {
            method: 'POST',
            credentials: 'include',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify(payload)
        });
    }

    function flushQueuedPenPayloads() {
        penFlushScheduled = false;
        if (queuedPenPayloads.length === 0) return;

        const payloads = queuedPenPayloads;
        queuedPenPayloads = [];
        const body = payloads.length === 1 ? payloads[0] : payloads;

        penSendChain = penSendChain
            .catch(() => {})
            .then(() => postPayload(body))
            .catch(err => console.error(err));
    }

    function schedulePenFlush() {
        if (penFlushScheduled) return;
        penFlushScheduled = true;
        queueMicrotask(flushQueuedPenPayloads);
    }

    function postInput(payload) {
        if (payload.pointer_type === 'pen') {
            queuedPenPayloads.push(payload);
            schedulePenFlush();
            return;
        }

        postPayload(payload).catch(err => console.error(err));
    }

    function buildBasePayload(e, mapped, pointerType) {
        return {
            x: mapped.x,
            y: mapped.y,
            pointer_type: pointerType || getPointerKind(e),
            pressure: typeof e.pressure === 'number' ? e.pressure : null,
            tilt_x: typeof e.tiltX === 'number' ? e.tiltX : null,
            tilt_y: typeof e.tiltY === 'number' ? e.tiltY : null
        };
    }

    function sendMotion(e) {
        const mapped = mapClientToRelative(streamImg, e.clientX, e.clientY);
        if (!mapped) return null;

        postInput({
            event_type: 'motion',
            ...buildBasePayload(e, mapped),
            button: null,
            state: null,
            delta_x: null,
            delta_y: null,
            zoom_delta: null
        });
        return mapped;
    }

    function sendButtonAt(e, button, state) {
        const mapped = mapClientToRelative(streamImg, e.clientX, e.clientY);
        if (!mapped) return false;

        postInput({
            event_type: 'button',
            ...buildBasePayload(e, mapped),
            button,
            state,
            delta_x: null,
            delta_y: null,
            zoom_delta: null
        });
        return true;
    }

    function sendScrollAt(e, dx, dy, pointerType) {
        const mapped = mapClientToRelative(streamImg, e.clientX, e.clientY);
        if (!mapped) return false;

        postInput({
            event_type: 'scroll',
            ...buildBasePayload(e, mapped, pointerType),
            button: null,
            state: null,
            delta_x: dx,
            delta_y: dy,
            zoom_delta: null
        });
        return true;
    }

    function sendZoomAt(e, delta, pointerType) {
        const mapped = mapClientToRelative(streamImg, e.clientX, e.clientY);
        if (!mapped) return false;

        postInput({
            event_type: 'zoom',
            ...buildBasePayload(e, mapped, pointerType),
            button: null,
            state: null,
            delta_x: null,
            delta_y: null,
            zoom_delta: delta
        });
        return true;
    }

    return {
        sendMotion,
        sendButtonAt,
        sendScrollAt,
        sendZoomAt
    };
}
