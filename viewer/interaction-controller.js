import { createInteractionRuntime } from './interaction-runtime.js';
import { installNativeInteractionGuards } from './interaction-native.js';
import { attachTouchInteractionHandlers } from './interaction-touch.js';
import { attachPointerInteractionHandlers } from './interaction-pointer.js';

export function attachInteractionController({
    streamImg,
    interactionTuning,
    sendMotion,
    sendButtonAt,
    sendScrollAt,
    sendZoomAt,
    updateCursor,
    clearCursor
}) {
    const runtime = createInteractionRuntime({
        interactionTuning,
        sendButtonAt,
        sendScrollAt,
        sendZoomAt,
        updateCursor
    });

    installNativeInteractionGuards(streamImg);

    attachTouchInteractionHandlers({
        streamImg,
        runtime
    });

    attachPointerInteractionHandlers({
        streamImg,
        runtime,
        sendMotion,
        sendButtonAt,
        sendScrollAt,
        updateCursor,
        clearCursor
    });
}
