// Los bytes de un asset desde Node, para las pruebas y el banco: el archivo, o el PNG de
// su capa si es un `.ora`. La capa se reconoce por su hash, que es lo que el proyecto
// garantiza; por nombre la buscan el núcleo y el backend.

import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { inflateRawSync } from 'node:zlib';
import type { Asset } from '../src/proyecto.ts';

export const hashDe = (datos: Uint8Array) => `sha256:${createHash('sha256').update(datos).digest('hex')}`;

export function leerAsset(carpeta: string, a: Pick<Asset, 'ruta' | 'capa' | 'hash'>): Buffer {
  const archivo = readFileSync(join(carpeta, a.ruta));
  const datos = a.capa === undefined ? archivo : archivosDeZip(archivo).find((d) => hashDe(d) === a.hash);
  if (!datos || hashDe(datos) !== a.hash) throw new Error(`${a.ruta}${a.capa ? ` (capa ${a.capa})` : ''} cambió desde que se agregó al proyecto`);
  return datos;
}

/** El contenido de cada archivo de un zip, por su directorio central. */
function archivosDeZip(d: Buffer): Buffer[] {
  const fin = d.lastIndexOf(Buffer.from('PK\x05\x06', 'latin1'));
  let p = d.readUInt32LE(fin + 16);
  return Array.from({ length: d.readUInt16LE(fin + 10) }, () => {
    const local = d.readUInt32LE(p + 42);
    const inicio = local + 30 + d.readUInt16LE(local + 26) + d.readUInt16LE(local + 28);
    const bruto = d.subarray(inicio, inicio + d.readUInt32LE(p + 20));
    const datos = d.readUInt16LE(p + 10) === 8 ? inflateRawSync(bruto) : bruto;
    p += 46 + d.readUInt16LE(p + 28) + d.readUInt16LE(p + 30) + d.readUInt16LE(p + 32);
    return datos;
  });
}
