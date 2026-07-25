import { logDebug, logError, logWarn } from "@rustpad/logger";

function formatBytes(bytes) {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(bytes % (1024 * 1024) ? 1 : 0)} MB`;
  if (bytes >= 1024) return `${Math.ceil(bytes / 1024)} KB`;
  return `${bytes} B`;
}

function validateUploadSize(body) {
  if (!(body instanceof FormData)) return;
  const maxBytes = Number(window.__RUSTPAD_CONFIG__?.uploadMaxSizeBytes || 0);
  if (!Number.isFinite(maxBytes) || maxBytes <= 0) return;
  for (const value of body.values()) {
    if (value instanceof File && value.size > maxBytes) {
      const error = new Error(`The selected file is ${formatBytes(value.size)}. The upload limit is ${formatBytes(maxBytes)}.`);
      error.status = 413;
      throw error;
    }
  }
}

export async function api(path, options = {}) {
  validateUploadSize(options.body);
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 12000);
  try {
    const headers = new Headers(options.headers || {});
    if (!(options.body instanceof FormData) && !headers.has("content-type")) headers.set("content-type", "application/json");
    const started = performance.now();
    logDebug("api.request", { method: options.method || "GET", path });
    const response = await fetch(path, { ...options, headers, signal: controller.signal });
    const durationMs = Math.round(performance.now() - started);
    logDebug("api.response", { method: options.method || "GET", path, status: response.status, durationMs });
    const contentType = response.headers.get("content-type") || "";
    const data = contentType.includes("application/json") ? await response.json().catch(() => ({})) : {};
    if (!response.ok) {
      const defaults = { 400: "Invalid request.", 401: "Authentication required.", 403: "Access denied.", 404: "The requested resource was not found.", 405: "This operation is not allowed.", 409: "The requested change conflicts with existing data.", 413: "The selected file exceeds the allowed upload limit.", 429: "Too many requests. Try again later.", 500: "Server error. Try again later.", 503: "Service temporarily unavailable." };
      const requestError = new Error(data.error || defaults[response.status] || `Request failed (${response.status}).`);
      requestError.status = response.status;
      logWarn("api.failed", { method: options.method || "GET", path, status: response.status, message: requestError.message });
      throw requestError;
    }
    return data;
  } catch (error) {
    if (error.name === "AbortError") { logWarn("api.timeout", { method: options.method || "GET", path }); throw new Error("Timed out"); }
    logError("api.network_error", error, { method: options.method || "GET", path });
    if (options.body instanceof FormData && error instanceof TypeError) {
      throw new Error("Upload failed before the server returned a response. The file may exceed the server or proxy upload limit.");
    }
    throw error;
  } finally { clearTimeout(timeout); }
}
