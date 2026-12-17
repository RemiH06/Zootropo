// Banco de la vista previa en Node: carga un proyecto en el núcleo WASM, dibuja todos
// los cuadros de una toma y da fps y el SHA-256 de los cuadros, que debe coincidir con
// el de `zootropo render` a la misma resolución y fps (RNF-03).
//
//   node editor/scripts/banco.ts <proyecto.zoo.json> <toma> [ANCHOxALTO] [fps]

import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Nucleo } from '../src/nucleo.ts';
import type { Proyecto } from '../src/proyecto.ts';
import { leerAsset } from './assets.ts';

const [ruta, toma, resolucion = '1920x1080', fpsTexto] = process.argv.slice(2);
if (!ruta || !toma) {
  console.error('uso: node editor/scripts/banco.ts <proyecto.zoo.json> <toma> [ANCHOxALTO] [fps]');
  process.exit(2);
}
const raiz = join(dirname(fileURLToPath(import.meta.url)), '../..');
const wasm = await readFile(join(raiz, 'target/wasm32-unknown-unknown/release/zootropo_wasm.wasm'));
const nucleo = await Nucleo.crear(wasm);

const json = await readFile(ruta, 'utf8');
const proyecto = JSON.parse(json) as Proyecto;
for (const a of proyecto.assets) nucleo.asset(a.id, leerAsset(dirname(ruta), a));

const [ancho, alto] = resolucion.split('x').map(Number);
const fps = fpsTexto ? Number(fpsTexto) : proyecto.fps;
let inicio = performance.now();
nucleo.cargar(json, toma, ancho, alto, fps);
const preparar = performance.now() - inicio;

const hash = createHash('sha256');
const n = nucleo.cuadros();
let peor = 0;
inicio = performance.now();
for (let i = 0; i < n; i++) {
  const antes = performance.now();
  hash.update(nucleo.dibujar(i));
  peor = Math.max(peor, performance.now() - antes);
}
const total = performance.now() - inicio;
console.log(`preparar ${preparar.toFixed(0)} ms; ${n} cuadros a ${ancho}x${alto}`);
console.log(`${(n / (total / 1000)).toFixed(1)} fps en promedio, peor cuadro ${peor.toFixed(1)} ms`);
console.log(`sha256 ${hash.digest('hex')}`);
