// Copia el núcleo compilado a WASM a public/, donde Vite y Tauri lo sirven.
import { copyFile, mkdir } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const editor = join(dirname(fileURLToPath(import.meta.url)), '..');
await mkdir(join(editor, 'public'), { recursive: true });
await copyFile(
  join(editor, '../target/wasm32-unknown-unknown/release/zootropo_wasm.wasm'),
  join(editor, 'public/zootropo.wasm'),
);
