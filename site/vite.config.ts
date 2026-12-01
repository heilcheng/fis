import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import { cloudflare } from "@cloudflare/vite-plugin";
// Built into ../docs/site so the page can be served as static files (GitHub Pages or any host).
export default defineConfig({ base: './', plugins: [react(), cloudflare()], build: { target: 'es2022', outDir: '../docs/site', emptyOutDir: true } })