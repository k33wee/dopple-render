import { mapClientToRelative } from './geometry.js';
import { getPointerKind } from './input-api.js';

export function createCursorController({ cursor, streamImg }) {
    function updateCursor(e, mapped) {
        const info = mapped || mapClientToRelative(streamImg, e.clientX, e.clientY);
        if (!info) {
            cursor.classList.remove('visible', 'pen', 'touch', 'mouse');
            return;
        }

        const kind = getPointerKind(e);
        cursor.classList.remove('pen', 'touch', 'mouse');
        if (kind === 'pen' || kind === 'touch' || kind === 'mouse') {
            cursor.classList.add(kind);
        }

        const pressure = typeof e.pressure === 'number' ? e.pressure : 0;
        const size = Math.round(14 + Math.max(0, Math.min(1, pressure)) * 18);
        cursor.style.width = `${size}px`;
        cursor.style.height = `${size}px`;

        if (kind === 'pen' && typeof e.tiltX === 'number' && typeof e.tiltY === 'number') {
            const tx = Math.max(-90, Math.min(90, e.tiltX));
            const ty = Math.max(-90, Math.min(90, e.tiltY));
            const mag = Math.min(1, Math.hypot(tx, ty) / 90);
            const angle = Math.atan2(ty, tx) * (180 / Math.PI);
            const sx = 1 + mag * 0.35;
            const sy = 1 - mag * 0.2;
            cursor.style.transform = `translate(-50%, -50%) rotate(${angle}deg) scale(${sx}, ${sy})`;
        } else {
            cursor.style.transform = 'translate(-50%, -50%)';
        }

        cursor.style.left = `${e.clientX}px`;
        cursor.style.top = `${e.clientY}px`;
        cursor.classList.add('visible');
    }

    function clearCursor() {
        cursor.classList.remove('visible', 'pen', 'touch', 'mouse');
    }

    return {
        updateCursor,
        clearCursor
    };
}
