import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// Puerto 5158 (58 = carpeta), registrado en 48.SkillShot/PORTS.md. Solo localhost:
// la app empaquetada sirve los archivos desde Tauri y no abre ningún puerto.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5158, strictPort: true, host: '127.0.0.1' },
  preview: { port: 5158, strictPort: true, host: '127.0.0.1' },
  build: { target: 'es2022' },
  test: { environment: 'node' },
});
