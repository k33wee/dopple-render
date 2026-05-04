import { createInteractionRuntime } from "./runtime.js";
import { installNativeInteractionGuards } from "./native.js";
import { attachTouchInteractionHandlers } from "./touch.js";
import { attachPointerInteractionHandlers } from "./pointer.js";

export function attachInteractionController({
  streamImg,
  interactionTuning,
  penDebug,
  sendMotion,
  sendButtonAt,
  sendScrollAt,
  sendZoomAt,
  updateCursor,
  clearCursor,
}) {
  const runtime = createInteractionRuntime({
    interactionTuning,
    penDebug,
    sendButtonAt,
    sendScrollAt,
    sendZoomAt,
    updateCursor,
  });

  installNativeInteractionGuards(streamImg);

  attachTouchInteractionHandlers({
    streamImg,
    runtime,
  });

  attachPointerInteractionHandlers({
    streamImg,
    runtime,
    sendMotion,
    sendButtonAt,
    sendScrollAt,
    updateCursor,
    clearCursor,
  });
}
