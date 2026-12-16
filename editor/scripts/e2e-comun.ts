// Arnés de las pruebas de punta a punta: el editor de producción en Chrome real
// (Playwright, canal `chrome`) con el backend de Tauri fingido desde Node sobre
// archivos de verdad. Importarlo levanta el servidor y abre la página.

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { type Page, chromium } from 'playwright';
import { build, preview } from 'vite';

export const editor = join(dirname(fileURLToPath(import.meta.url)), '..');
export const raiz = join(editor, '..');
export const capturas = resolve(process.argv[2] ?? mkdtempSync(join(tmpdir(), 'zootropo-e2e-')));
const resultados: string[] = [];
export const anotar = (s: string) => {
  resultados.push(s);
  console.log(s);
};
export function verificar(condicion: boolean, mensaje: string): asserts condicion {
  if (!condicion) throw new Error(`falló: ${mensaje}`);
}

export const sha256 = (datos: Uint8Array | Uint8ClampedArray | string) => createHash('sha256').update(datos).digest('hex');

// --- Backend fingido ---
/** El proyecto que abre o guarda el backend, las figuras que «elige» y lo último guardado. */
export const fingido = { proyecto: '', porElegir: [] as string[], guardado: '' };
/** El CLI nativo: renderiza lo que guardó el editor e importa como el backend. */
export const cli = join(raiz, 'target/release/zootropo');
async function backend(cmd: string, args: Record<string, string>): Promise<unknown> {
  const carpeta = dirname(fingido.proyecto);
  switch (cmd) {
    case 'abrir':
      return { ruta: fingido.proyecto, json: readFileSync(fingido.proyecto, 'utf8') };
    case 'nuevo':
      writeFileSync(fingido.proyecto, args.json);
      return { ruta: fingido.proyecto, json: args.json };
    case 'guardar':
      fingido.guardado = args.json;
      writeFileSync(fingido.proyecto, args.json);
      return null;
    case 'elegir_asset': {
      const archivo = fingido.porElegir.shift()!;
      return {
        ruta: relative(carpeta, archivo).replaceAll('\\', '/'),
        hash: `sha256:${sha256(readFileSync(archivo))}`,
        nombre: archivo.split(/[\\/]/).at(-1),
      };
    }
    case 'importar_muneco': {
      // El mismo código de Rust que usa el backend (zootropo::importar), por el CLI.
      const salida = join(carpeta, `importado-${Date.now()}.zoo.json`);
      execFileSync(cli, ['importar', fingido.porElegir.shift()!, '-o', salida]);
      const p = JSON.parse(readFileSync(salida, 'utf8')) as {
        assets: unknown[];
        escenas: { tomas: { capas: { volumen: { piezas: unknown[] } }[] }[] }[];
      };
      return { assets: p.assets, piezas: p.escenas[0].tomas[0].capas[0].volumen.piezas };
    }
    case 'actualizar_muneco': {
      const copia = join(carpeta, `actualizado-${Date.now()}.zoo.json`);
      writeFileSync(copia, args.json);
      const texto = execFileSync(cli, ['actualizar', copia, fingido.porElegir.shift()!, '--toma', args.toma, '--capa', args.capa], { encoding: 'utf8' });
      const lista = (que: string) => texto.match(new RegExp(`${que}: (.*)`))?.[1].trim().split(', ') ?? [];
      return {
        json: readFileSync(copia, 'utf8'),
        nuevas: lista('piezas nuevas'),
        quitadas: lista('piezas quitadas'),
        con_puntos_movidos: lista('movidos al dibujo en'),
      };
    }
    case 'leer_asset': {
      const datos = readFileSync(join(carpeta, args.ruta));
      verificar(`sha256:${sha256(datos)}` === args.hash, `hash de ${args.ruta}`);
      return { __bytes: datos.toString('base64') };
    }
    default:
      throw new Error(`comando sin fingir: ${cmd}`);
  }
}

const tauriFingido = () => {
  const w = window as unknown as Record<string, unknown>;
  w.__TAURI_INTERNALS__ = {
    transformCallback: (cb: unknown) => {
      const id = Math.floor(Math.random() * 1e9);
      w[`_${id}`] = cb;
      return id;
    },
    invoke: async (cmd: string, args: Record<string, unknown>) => {
      if (cmd.startsWith('plugin:event|')) return 1;
      const r = (await (w.__backend as (c: string, a: unknown) => Promise<unknown>)(cmd, args ?? {})) as {
        __bytes?: string;
      } | null;
      if (r && r.__bytes) return Uint8Array.from(atob(r.__bytes), (c) => c.charCodeAt(0)).buffer;
      return r;
    },
    metadata: { currentWindow: { label: 'principal' }, currentWebview: { label: 'principal' } },
  };
};

// --- Ayudas sobre la página ---
export const hashLienzo = (page: Page) =>
  page.evaluate(async () => {
    const c = document.querySelector('canvas')!;
    const datos = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
    const h = await crypto.subtle.digest('SHA-256', datos);
    return [...new Uint8Array(h)].map((b) => b.toString(16).padStart(2, '0')).join('');
  });

export async function cuadros(page: Page, n: number) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  for (let i = 0; i < n; i++) await page.keyboard.press('ArrowRight');
}

export async function campo(page: Page, etiqueta: string, valor: string) {
  const input = page.getByLabel(etiqueta, { exact: true });
  await input.fill(valor);
  await input.blur();
}

// --- Arranque ---
// El bundle de producción, como lo empaqueta Tauri (y sin esperar a que Vite prepare
// las dependencias del modo de desarrollo en la primera visita).
const config = { root: editor, configFile: join(editor, 'vite.config.ts'), logLevel: 'error' as const };
await build(config);
// ZOO_E2E_PUERTO: otro puerto si el editor ya está abierto en el suyo (npm run tauri dev).
const puerto = Number(process.env.ZOO_E2E_PUERTO ?? 5158);
const servidor = await preview({ ...config, preview: { port: puerto, strictPort: true, host: '127.0.0.1' } });
const navegador = await chromium.launch({ channel: 'chrome' });
export const page: Page = await navegador.newPage({ viewport: { width: 1440, height: 900 } });
export const erroresConsola: string[] = [];
page.on('pageerror', (e) => erroresConsola.push(e.stack ?? e.message));
page.on('console', (m) => m.type() === 'error' && erroresConsola.push(m.text()));
page.on('response', (r) => r.status() >= 400 && erroresConsola.push(`${r.status()} ${r.url()}`));
await page.exposeFunction('__backend', backend);
await page.addInitScript(tauriFingido);

await page.goto(`http://127.0.0.1:${puerto}/`);

export async function cerrar() {
  await navegador.close();
  await servidor.close();
}
