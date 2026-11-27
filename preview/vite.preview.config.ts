import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";

// The real UI with the Tauri APIs mocked (UI review, screenshots, demo video). Fictional data.
export default defineConfig({
  root: path.resolve(import.meta.dirname, ".."),
  plugins: [react()],
  resolve: {
    alias: {
      "@tauri-apps/api/core": path.resolve(import.meta.dirname, "mock-core.ts"),
      "@tauri-apps/api/webview": path.resolve(import.meta.dirname, "mock-webview.ts"),
      "@tauri-apps/plugin-dialog": path.resolve(import.meta.dirname, "mock-dialog.ts"),
    },
  },
  server: { port: 1470, strictPort: true },
});
