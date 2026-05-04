export function readNumberParam(urlParams, name, defaultValue, min, max) {
    const raw = urlParams.get(name);
    if (raw == null || raw === '') return defaultValue;
    const value = Number(raw);
    if (!Number.isFinite(value)) return defaultValue;
    return Math.min(max, Math.max(min, value));
}

export function parseViewerConfig(search) {
    const urlParams = new URLSearchParams(search);
    const autoApi = urlParams.get('api');
    const penDebug = ['1', 'true', 'yes', 'on'].includes(
        (urlParams.get('pen_debug') || '').toLowerCase()
    );

    return {
        urlParams,
        autoApi,
        penDebug,
        interactionTuning: {
            tapMaxMovePx: readNumberParam(urlParams, 'tap_move', 12, 4, 64),
            tapMaxDurationMs: readNumberParam(urlParams, 'tap_ms', 250, 80, 700),
            doubleTapMaxDelayMs: readNumberParam(urlParams, 'double_tap_ms', 300, 120, 900),
            doubleTapMaxDistPx: readNumberParam(urlParams, 'double_tap_move', 24, 6, 80),
            longPressMs: readNumberParam(urlParams, 'long_press_ms', 450, 180, 1800),
            dragStartMovePx: readNumberParam(urlParams, 'drag_px', 14, 4, 90),
            dragStartMovePxTouch: readNumberParam(urlParams, 'drag_px_touch', 6, 2, 90),
            dragStartMovePxPen: readNumberParam(urlParams, 'drag_px_pen', 4, 1, 90),
            panScale: readNumberParam(urlParams, 'pan_scale', 1.7, 0.2, 5.0),
            pinchScale: readNumberParam(urlParams, 'pinch_scale', 1.0, 0.15, 4.0),
            pinchActivationPx: readNumberParam(urlParams, 'pinch_activation_px', 12, 4, 72),
            touchPanMode: (urlParams.get('touch_pan_mode') || 'two_finger').toLowerCase()
        }
    };
}
