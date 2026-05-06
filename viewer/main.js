import { parseViewerConfig } from "./config.js";
import {
  getViewerDom,
  hideAuthError,
  hideAuthOverlay,
  hideInfo,
  showAuthError,
  showAuthOverlay,
  showInfo,
} from "./dom.js";
import { createInputApi } from "./input-api.js";
import { createCursorController } from "./cursor.js";
import { attachInteractionController } from "./interactions/controller.js";

const { autoApi, penDebug, interactionTuning } = parseViewerConfig(window.location.search);
const {
  container,
  streamImg,
  cursor,
  info,
  authOverlay,
  authForm,
  authPassword,
  authError,
} = getViewerDom();
let infoHideTimeout = null;
let reconnectTimeout = null;
let reconnectAttempts = 0;
let streamHasConnected = false;
let streamErrorCheckInFlight = false;

bootstrapAuthAndConnect().catch((err) => {
  console.error(err);
  showInfo(info, "Failed to initialize authentication flow.", true);
});

async function bootstrapAuthAndConnect() {
  const status = await fetch("/auth/status", {
    credentials: "include",
  });

  if (!status.ok) {
    showInfo(info, "Unable to verify access state with server.", true);
    return;
  }

  const data = await status.json();

  if (!data.password_required || data.authorized) {
    hideAuthOverlay(authOverlay);
    connectStream("/stream", autoApi);
    return;
  }

  showAuthOverlay(authOverlay);
  hideAuthError(authError);
  authPassword.value = "";
  authPassword.focus();

  authForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    hideAuthError(authError);

    const password = authPassword.value || "";
    const response = await fetch("/auth/login", {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ password }),
    });

    if (!response.ok) {
      showAuthError(authError, "Invalid password. Please try again.");
      return;
    }

    hideAuthOverlay(authOverlay);
    connectStream("/stream", autoApi);
  });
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

  setStreamSource(url);
  container.classList.add("visible");

  attachInteractionController({
    streamImg,
    interactionTuning,
    penDebug,
    sendMotion,
    sendButtonAt,
    sendScrollAt,
    sendZoomAt,
    updateCursor,
    clearCursor,
  });

  streamImg.onload = () => {
    if (streamHasConnected) {
      return;
    }

    streamHasConnected = true;
    reconnectAttempts = 0;
    if (reconnectTimeout) {
      window.clearTimeout(reconnectTimeout);
      reconnectTimeout = null;
    }

    showInfo(info, `Connected to stream: ${url}`, false);

    if (infoHideTimeout) {
      window.clearTimeout(infoHideTimeout);
    }

    infoHideTimeout = window.setTimeout(() => {
      hideInfo(info);
      infoHideTimeout = null;
    }, 5000);

    console.info("Interaction tuning:", interactionTuning);
    if (penDebug) {
      showInfo(
        info,
        `Pen debug enabled. Open console to inspect pen transitions.`,
        false,
      );
      if (infoHideTimeout) {
        window.clearTimeout(infoHideTimeout);
      }
      infoHideTimeout = window.setTimeout(() => {
        hideInfo(info);
        infoHideTimeout = null;
      }, 7000);
      console.info("pen-debug enabled via ?pen_debug=1");
    }
  };

  streamImg.onerror = () => {
    streamHasConnected = false;

    if (infoHideTimeout) {
      window.clearTimeout(infoHideTimeout);
      infoHideTimeout = null;
    }

    if (!streamErrorCheckInFlight) {
      streamErrorCheckInFlight = true;
      void handleStreamError(url).finally(() => {
        streamErrorCheckInFlight = false;
      });
    }
  };
}

function setStreamSource(url) {
  streamImg.src = `${url}?t=${Date.now()}`;
}

async function handleStreamError(url) {
  const streamState = await fetchStreamState();

  if (streamState === "stopped") {
    if (reconnectTimeout) {
      window.clearTimeout(reconnectTimeout);
      reconnectTimeout = null;
    }

    showInfo(info, "Mirroring session ended. Start mirroring again in the applet.", true);
    return;
  }

  if (streamState === "unauthorized") {
    if (reconnectTimeout) {
      window.clearTimeout(reconnectTimeout);
      reconnectTimeout = null;
    }

    showInfo(info, "Session authorization expired. Reload and sign in again.", true);
    return;
  }

  const nextDelayMs =
    streamState === "unavailable"
      ? Math.min(1500, 250 + reconnectAttempts * 200)
      : Math.min(2000, 250 + reconnectAttempts * 250);

  showInfo(
    info,
    `Stream unavailable (retrying in ${Math.round(nextDelayMs / 1000)}s)...`,
    true,
  );

  if (!reconnectTimeout) {
    reconnectTimeout = window.setTimeout(() => {
      reconnectTimeout = null;
      reconnectAttempts += 1;
      setStreamSource(url);
    }, nextDelayMs);
  }
}

async function fetchStreamState() {
  try {
    const response = await fetch("/stream/status", {
      credentials: "include",
      cache: "no-store",
    });

    if (response.status === 401) {
      return "unauthorized";
    }

    if (!response.ok) {
      return "unknown";
    }

    const data = await response.json();
    return typeof data?.state === "string" ? data.state : "unknown";
  } catch (err) {
    console.warn("Failed to fetch stream status", err);
    return "unknown";
  }
}
