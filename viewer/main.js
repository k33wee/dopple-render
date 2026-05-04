import { parseViewerConfig } from "./config.js";
import { getViewerDom, hideInfo, showInfo } from "./dom.js";
import { createInputApi } from "./input-api.js";
import { createCursorController } from "./cursor.js";
import { attachInteractionController } from "./interactions/controller.js";

const { autoPort, autoApi, interactionTuning } = parseViewerConfig(
  window.location.search,
);
const { container, streamImg, cursor, info } = getViewerDom();
let infoHideTimeout = null;

if (!autoPort) {
  showInfo(info, "Missing ?port= query parameter in URL.", true);
} else {
  const host = window.location.hostname || "127.0.0.1";
  connectStream(`http://${host}:${autoPort}`, autoApi);
}

function connectStream(url, apiPort) {
  if (!url) {
    showInfo(info, "Missing stream URL", true);
    return;
  }

  const { sendMotion, sendButtonAt, sendScrollAt, sendZoomAt } = createInputApi(
    {
      streamImg,
      apiPort,
    },
  );
  const { updateCursor, clearCursor } = createCursorController({
    cursor,
    streamImg,
  });

  streamImg.src = `${url}?t=${Date.now()}`;
  container.classList.add("visible");

  attachInteractionController({
    streamImg,
    interactionTuning,
    sendMotion,
    sendButtonAt,
    sendScrollAt,
    sendZoomAt,
    updateCursor,
    clearCursor,
  });

  streamImg.onload = () => {
    showInfo(info, `Connected to stream: ${url}`, false);

    if (infoHideTimeout) {
      window.clearTimeout(infoHideTimeout);
    }

    infoHideTimeout = window.setTimeout(() => {
      hideInfo(info);
      infoHideTimeout = null;
    }, 5000);

    console.info("Interaction tuning:", interactionTuning);
  };

  streamImg.onerror = () => {
    if (infoHideTimeout) {
      window.clearTimeout(infoHideTimeout);
      infoHideTimeout = null;
    }

    showInfo(
      info,
      "Failed to connect to stream. Make sure the applet is running and sharing.",
      true,
    );
    container.classList.remove("visible");
  };
}
