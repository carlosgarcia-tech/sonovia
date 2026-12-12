import { defineConfig } from "vite";

// The Tauri dev server contract: fixed port, no fallback, so the shell always
// points at the same URL.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    target: "es2022",
    sourcemap: false,
  },
});
