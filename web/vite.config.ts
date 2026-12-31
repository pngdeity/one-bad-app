import { resolve } from "node:path";
import { defineConfig } from "vite";

const root = import.meta.dirname;

export default defineConfig({
  base: "./",
  build: {
    outDir: "dist",
    assetsInlineLimit: 0,
    target: "es2022",
    rollupOptions: {
      input: {
        main: resolve(root, "index.html"),
        hole: resolve(root, "hole/index.html"),
        iscale: resolve(root, "iscale/index.html"),
        ibeltbuckle: resolve(root, "ibeltbuckle/index.html"),
        birthday: resolve(root, "birthday/index.html"),
      },
    },
  },
  optimizeDeps: {
    exclude: ["./src/wasm/hole_wasm.js"],
  },
});
