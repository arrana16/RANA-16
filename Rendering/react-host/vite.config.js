import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  preview: { allowedHosts: ["abdur-rahmans-macbook-pro.tail17b895.ts.net"] },
});
