// Hash de todos los cuadros de una toma con el núcleo para el navegador
// (wasm32-unknown-unknown), para compararlo con el de `zootropo render`.
//   node scripts/hash-toma.ts ../ejemplos/volumen.zoo.json toma-1 960 540 2
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { Nucleo } from '../src/nucleo.ts';
import type { Proyecto } from '../src/proyecto.ts';
import { leerAsset } from './assets.ts';

const [ruta, toma, ancho, alto, fps] = process.argv.slice(2);
const nucleo = await Nucleo.crear(readFileSync(join(import.meta.dirname, '../../target/wasm32-unknown-unknown/release/zootropo_wasm.wasm')));
const proyecto = JSON.parse(readFileSync(ruta, 'utf8')) as Proyecto;
for (const a of proyecto.assets) nucleo.asset(a.id, leerAsset(dirname(ruta), a));
nucleo.cargar(readFileSync(ruta, 'utf8'), toma, +ancho, +alto, +fps);
const h = createHash('sha256');
for (let i = 0; i < nucleo.cuadros(); i++) h.update(nucleo.dibujar(i));
console.log(`sha256 ${h.digest('hex')}`);
