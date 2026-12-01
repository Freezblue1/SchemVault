import "@testing-library/jest-dom/vitest";
import { afterEach } from "vitest";
import { cleanup } from "@testing-library/react";

// jsdom has no Tauri runtime. `convertFileSrc` only needs this one function; it mirrors the
// address shape Tauri uses on macOS and Linux.
// (Script tests run in plain Node, without a window.)
if (typeof window !== "undefined") {
  const w = window as unknown as { __TAURI_INTERNALS__?: Record<string, unknown> };
  w.__TAURI_INTERNALS__ = {
    ...w.__TAURI_INTERNALS__,
    convertFileSrc: (path: string, protocol = "asset") => `${protocol}://localhost/${encodeURIComponent(path)}`,
  };
}

afterEach(() => cleanup());
