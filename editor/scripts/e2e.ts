// Prueba de punta a punta del editor en Chrome real (Playwright, canal `chrome`).
// El backend de Tauri se finge desde Node con archivos de verdad, así que recorre
// la interfaz tal como la usa Remi:
//   A. Abre ejemplos/morph: el cuadro del lienzo es el del núcleo (RNF-03), cuánto
//      tarda la vista previa en reflejar un cambio (RF-09), y cuánto tarda en animarse
//      el corazón con 1024 epiciclos a 1080p y a cuántos fps se reproduce (RNF-04).
//   B. Arma desde cero el clip corazón → estrella → trébol, lo guarda y lo renderiza
//      con el CLI (criterio de cierre de la iteración 4, simulado).
//
//   npm run wasm && node scripts/e2e.ts [carpeta para capturas]

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { type Page, chromium } from 'playwright';
import { build, preview } from 'vite';
import { Nucleo } from '../src/nucleo.ts';

const editor = join(dirname(fileURLToPath(import.meta.url)), '..');
const raiz = join(editor, '..');
const capturas = resolve(process.argv[2] ?? mkdtempSync(join(tmpdir(), 'zootropo-e2e-')));
const resultados: string[] = [];
const anotar = (s: string) => {
  resultados.push(s);
  console.log(s);
};
function verificar(condicion: boolean, mensaje: string): asserts condicion {
  if (!condicion) throw new Error(`falló: ${mensaje}`);
}

const sha256 = (datos: Uint8Array | Uint8ClampedArray | string) => createHash('sha256').update(datos).digest('hex');

// --- Backend fingido ---
let rutaProyecto = '';
let porElegir: string[] = [];
let guardado = '';
async function backend(cmd: string, args: Record<string, string>): Promise<unknown> {
  const carpeta = dirname(rutaProyecto);
  switch (cmd) {
    case 'abrir':
      return { ruta: rutaProyecto, json: readFileSync(rutaProyecto, 'utf8') };
    case 'nuevo':
      writeFileSync(rutaProyecto, args.json);
      return { ruta: rutaProyecto, json: args.json };
    case 'guardar':
      guardado = args.json;
      writeFileSync(rutaProyecto, args.json);
      return null;
    case 'elegir_asset': {
      const archivo = porElegir.shift()!;
      return {
        ruta: relative(carpeta, archivo).replaceAll('\\', '/'),
        hash: `sha256:${sha256(readFileSync(archivo))}`,
        nombre: archivo.split(/[\\/]/).at(-1),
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
const hashLienzo = (page: Page) =>
  page.evaluate(async () => {
    const c = document.querySelector('canvas')!;
    const datos = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
    const h = await crypto.subtle.digest('SHA-256', datos);
    return [...new Uint8Array(h)].map((b) => b.toString(16).padStart(2, '0')).join('');
  });

async function cuadros(page: Page, n: number) {
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  for (let i = 0; i < n; i++) await page.keyboard.press('ArrowRight');
}

async function campo(page: Page, etiqueta: string, valor: string) {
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
const page = await navegador.newPage({ viewport: { width: 1440, height: 900 } });
const erroresConsola: string[] = [];
page.on('pageerror', (e) => erroresConsola.push(e.message));
page.on('console', (m) => m.type() === 'error' && erroresConsola.push(m.text()));
page.on('response', (r) => r.status() >= 400 && erroresConsola.push(`${r.status()} ${r.url()}`));
await page.exposeFunction('__backend', backend);
await page.addInitScript(tauriFingido);

try {
  await page.goto(`http://127.0.0.1:${puerto}/`);
  await page.getByRole('button', { name: 'Abrir proyecto' }).waitFor();
  await page.screenshot({ path: join(capturas, '0-vacio.png') });

  // === A. Abrir ejemplos/morph ===
  rutaProyecto = join(raiz, 'ejemplos/morph.zoo.json');
  await page.getByRole('button', { name: 'Abrir proyecto' }).click();
  await page.getByRole('button', { name: /^capa-1 morph/ }).click();
  await page.getByLabel('Calidad').selectOption('0.25');
  await page.waitForTimeout(800);
  await cuadros(page, 60);
  await page.waitForTimeout(600);
  const enLienzo = await hashLienzo(page);
  const nucleo = await Nucleo.crear(readFileSync(join(raiz, 'target/wasm32-unknown-unknown/release/zootropo_wasm.wasm')));
  const proyecto = JSON.parse(readFileSync(rutaProyecto, 'utf8')) as { assets: { id: string; ruta: string }[] };
  for (const a of proyecto.assets) nucleo.asset(a.id, readFileSync(join(dirname(rutaProyecto), a.ruta)));
  nucleo.cargar(readFileSync(rutaProyecto, 'utf8'), 'toma-1', 480, 270, 24);
  const esperado = sha256(nucleo.dibujar(60));
  verificar(enLienzo === esperado, `cuadro 60 del lienzo (${enLienzo}) igual al del núcleo (${esperado})`);
  anotar(`RNF-03: el cuadro 60 del lienzo a 480x270 es idéntico al del núcleo (sha256 ${esperado.slice(0, 12)}…)`);
  await page.screenshot({ path: join(capturas, '1-morph.png') });

  // RF-09: cambiar un valor y ver el lienzo cambiar.
  await page.getByLabel('Calidad').selectOption('1');
  await page.waitForTimeout(1500);
  // Del evento de escritura al siguiente cuadro pintado, medido dentro de la página.
  const tiempos: number[] = [];
  for (const g of ['6', '8', '3', '5', '7', '4.5']) {
    const input = page.getByLabel('Grosor', { exact: true });
    await input.focus();
    tiempos.push(
      await input.evaluate(
        (el: HTMLInputElement, valor) =>
          new Promise<number>((listo) => {
            const lienzo = document.querySelector('canvas')!;
            const antes = lienzo.dataset.pintados;
            const t0 = performance.now();
            const fijar = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
            fijar.call(el, valor);
            el.dispatchEvent(new Event('input', { bubbles: true }));
            const ver = () => (lienzo.dataset.pintados !== antes ? listo(Math.round(performance.now() - t0)) : requestAnimationFrame(ver));
            ver();
          }),
        g,
      ),
    );
  }
  anotar(`RF-09: la vista previa a 1920x1080 refleja un cambio de grosor en ${tiempos.join(', ')} ms`);
  verificar(Math.max(...tiempos) < 100, 'cada cambio se ve en menos de 100 ms');
  await page.getByLabel('Grosor', { exact: true }).blur();
  await page.keyboard.press('Control+z');
  await page.waitForTimeout(200);
  verificar((await page.getByLabel('Grosor', { exact: true }).inputValue()) === '4', 'Ctrl+Z regresa el grosor a 4 (los cambios del campo son un solo paso)');

  // RNF-04: corazón con 1024 epiciclos a 1080p.
  rutaProyecto = join(raiz, 'ejemplos/corazon.zoo.json');
  await page.getByRole('button', { name: 'Abrir proyecto' }).click();
  await page.waitForTimeout(1500);
  // A los fps del proyecto (24) y a 60, para ver la capacidad y no el tope del proyecto.
  for (const fpsProyecto of ['24', '60']) {
    await campo(page, 'Cuadros/s', fpsProyecto);
    await page.waitForTimeout(1000);
    const nombre = `corazón (1024 epiciclos) con el proyecto a ${fpsProyecto} fps`;
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    verificar(await page.getByRole('button', { name: /^Reproducir/ }).isDisabled(), 'sin animar, reproducir está bloqueado');
    // Espacio anima la toma entera y reproduce al terminar.
    await page.keyboard.press('Space');
    await page.getByRole('button', { name: 'Toma animada' }).waitFor({ timeout: 300_000 });
    const animada = await page.locator('.estado').textContent();
    await page.waitForTimeout(3000);
    const fps = await page.locator('.fps').textContent();
    await page.screenshot({ path: join(capturas, `2-reproduciendo-${fpsProyecto}.png`) });
    await page.keyboard.press('Space');
    anotar(`RNF-04: ${nombre}: ${animada?.replace(/^● /, '')}; ${fps} al reproducir (${await page.evaluate(() => navigator.hardwareConcurrency)} núcleos)`);
    verificar(Number(fps?.split(' ')[0]) >= Math.min(Number(fpsProyecto), 30) - 1, 'la toma animada se reproduce a sus fps');
  }

  // === B. Armar el clip de la iteración 3 desde cero ===
  const trabajo = mkdtempSync(join(tmpdir(), 'zootropo-clip-'));
  rutaProyecto = join(trabajo, 'clip.zoo.json');
  porElegir = ['corazon', 'estrella', 'trebol'].map((n) => join(raiz, 'muestras', `${n}.svg`));
  await page.getByRole('button', { name: 'Proyecto nuevo' }).click();
  await page.getByRole('button', { name: 'morph' }).click(); // sin figuras: pide la primera
  // Un morph nuevo ya se mueve, como el de `zootropo nuevo`: avance y forma con 2
  // keyframes cada uno. El clip de abajo se arma a mano, así que se borran (Supr).
  const porOmision = page.locator('.keyframe');
  await porOmision.first().waitFor();
  verificar((await porOmision.count()) === 4, 'un morph nuevo nace con avance y forma animados (4 keyframes)');
  anotar('Morph nuevo: nace con avance y forma animados, como el de zootropo nuevo');
  while ((await porOmision.count()) > 0) {
    await porOmision.first().click();
    await page.keyboard.press('Delete');
  }
  await page.getByRole('button', { name: /^Agregar figura/ }).click();
  await page.getByRole('button', { name: /^Agregar figura/ }).click();
  await page.getByLabel('Forma 2').selectOption('estrella');
  await page.getByRole('button', { name: 'Agregar forma' }).click();
  await page.getByLabel('Forma 3').selectOption('trebol');
  await campo(page, 'Duración (s)', '6');
  await page.getByRole('button', { name: 'Ir al inicio' }).click();

  // Avance de 0 a 1 en el primer segundo.
  await page.getByRole('button', { name: /^Animar avance/ }).click();
  await campo(page, 'Avance', '0');
  await cuadros(page, 24);
  await campo(page, 'Avance', '1');
  // Forma: corazón hasta 1 s, estrella de 2.5 a 3.5 s, trébol desde 5 s.
  await page.getByRole('button', { name: /^Animar forma/ }).click();
  await cuadros(page, 36);
  await campo(page, 'Forma', '1');
  // En 3.5 s la forma ya vale 1: escribir 1 no cambia nada, así que va el botón de keyframe.
  await cuadros(page, 24);
  await page.getByRole('button', { name: /^Agregar forma: keyframe/ }).click();
  await cuadros(page, 36);
  await campo(page, 'Forma', '2');
  // Curvas suaves en las dos transiciones.
  for (const segundo of ['1.00', '3.50']) {
    await page.getByRole('button', { name: new RegExp(`^Keyframe de forma en ${segundo} s`) }).click();
    await page.getByRole('button', { name: 'Ease-in-out' }).click();
  }
  await page.keyboard.press('Control+s');
  await page.waitForTimeout(300);
  await page.screenshot({ path: join(capturas, '3-armado.png') });

  verificar(guardado !== '', 'el proyecto se guardó');
  const clip = JSON.parse(guardado) as { escenas: { tomas: { capas: { pistas: { parametro: string; keyframes: unknown[] }[] }[] }[] }[] };
  const pistas = clip.escenas[0].tomas[0].capas[0].pistas;
  anotar(`Clip armado: ${pistas.map((p) => `${p.parametro} con ${p.keyframes.length} keyframes`).join(', ')}`);
  verificar(pistas.find((p) => p.parametro === 'forma')?.keyframes.length === 4, 'forma con 4 keyframes');
  const cli = join(raiz, 'target/release/zootropo');
  const salida = execFileSync(cli, ['render', rutaProyecto, '--resolucion', '480x270', '--fps', '12'], { encoding: 'utf8' });
  anotar(`CLI sobre el proyecto guardado: ${salida.trim().split('\n').join(' · ')}`);
  execFileSync(cli, ['render', rutaProyecto, '--salida', join(capturas, 'clip-del-editor.mp4')], { encoding: 'utf8' });
  anotar(`Video del clip armado en el editor: ${join(capturas, 'clip-del-editor.mp4')}`);

  // === C. RF-12: un proyecto de 2 escenas y 3 tomas se abre y se navega toma por toma ===
  rutaProyecto = join(raiz, 'ejemplos/escenas.zoo.json');
  await page.getByRole('button', { name: 'Abrir proyecto' }).click();
  await page.getByLabel('Calidad').selectOption('0.25');
  const escenas = JSON.parse(readFileSync(rutaProyecto, 'utf8')) as { assets: { id: string; ruta: string }[] };
  for (const a of escenas.assets) nucleo.asset(a.id, readFileSync(join(dirname(rutaProyecto), a.ruta)));
  for (const toma of ['dresscat', 'morph']) {
    await page.getByRole('button', { name: new RegExp(`^${toma} \\d`) }).click();
    await page.waitForTimeout(1500);
    await cuadros(page, 60);
    await page.waitForTimeout(800);
    nucleo.cargar(readFileSync(rutaProyecto, 'utf8'), toma, 480, 270, 24);
    const esperadoToma = sha256(nucleo.dibujar(60));
    verificar((await hashLienzo(page)) === esperadoToma, `toma ${toma}: el cuadro 60 del lienzo es el del núcleo`);
  }
  // Al abrir, la primera toma (un PNG) no debe intentar cargar antes de que lleguen sus bytes.
  const aviso = await page.locator('.estado').textContent();
  verificar((await page.locator('.estado.error').count()) === 0, `sin aviso de error al abrir y navegar: «${aviso}»`);
  await page.screenshot({ path: join(capturas, '4-escenas.png') });
  anotar('RF-12: escenas.zoo.json (2 escenas, 3 tomas) abre y al elegir dresscat y morph el lienzo muestra el cuadro de cada toma');

  verificar(erroresConsola.length === 0, `sin errores en la consola: ${erroresConsola.join(' | ')}`);
  anotar(`Capturas en ${capturas}`);
} catch (e) {
  await page.screenshot({ path: join(capturas, 'fallo.png') });
  const keyframes = await page.locator('.keyframe').evaluateAll((ks) => ks.map((k) => k.getAttribute('aria-label')));
  console.error('keyframes en pantalla:', keyframes);
  throw e;
} finally {
  await navegador.close();
  await servidor.close();
}
