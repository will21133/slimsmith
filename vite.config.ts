import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
export default defineConfig({ base: './', plugins: [react()], build: { target: 'safari16', outDir: 'dist' }, server: { port: 5189, strictPort: true, host: '127.0.0.1' }, clearScreen: false });
