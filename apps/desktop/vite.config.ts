import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Tauri expects a fixed dev port (see src-tauri/tauri.conf.json → build.devUrl).
const DEV_PORT = 1420;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: DEV_PORT,
    strictPort: true,
    // Rust changes are handled by `tauri dev`, not Vite.
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
