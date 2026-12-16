// Imágenes de las piezas para la mesa: la URL con que se pintan y su máscara, para
// saber qué pieza se tocó y dónde se juntan dos. Los pixeles del render no salen de aquí.

import type { PiezaVolumen } from './proyecto.ts';

export interface ImagenPieza {
  url: string;
  ancho: number;
  alto: number;
  /** 1 donde hay dibujo. Misma regla que `malla::silueta` del núcleo. */
  mascara: Uint8Array;
}

export async function leerImagen(datos: Uint8Array): Promise<ImagenPieza> {
  const blob = new Blob([datos.slice()]);
  const mapa = await createImageBitmap(blob);
  const { width: ancho, height: alto } = mapa;
  const ctx = new OffscreenCanvas(ancho, alto).getContext('2d')!;
  ctx.drawImage(mapa, 0, 0);
  mapa.close();
  return { url: URL.createObjectURL(blob), ancho, alto, mascara: mascaraDe(ctx.getImageData(0, 0, ancho, alto).data) };
}

/** Por alfa si la imagen tiene transparencia; si es opaca, lo que difiere de la esquina. */
export function mascaraDe(px: Uint8ClampedArray): Uint8Array {
  const n = px.length / 4;
  const m = new Uint8Array(n);
  let transparente = false;
  for (let i = 0; i < n; i++) {
    if (px[i * 4 + 3] >= 128) m[i] = 1;
    else transparente = true;
  }
  if (transparente) return m;
  for (let i = 0; i < n; i++) {
    let d = 0;
    for (let k = 0; k < 3; k++) d += Math.abs(px[i * 4 + k] - px[k]);
    m[i] = d > 96 ? 1 : 0;
  }
  return m;
}

export type Punto = [number, number];

function dentro(q: PiezaVolumen, img: ImagenPieza, i: number): boolean {
  return !!q.completa || img.mascara[i] === 1;
}

/** ¿El punto del lienzo cae en el dibujo de la pieza? */
export function toca(q: PiezaVolumen, img: ImagenPieza, [x, y]: Punto): boolean {
  const [ox, oy] = q.origen ?? [0, 0];
  const px = Math.floor(x - ox);
  const py = Math.floor(y - oy);
  return px >= 0 && py >= 0 && px < img.ancho && py < img.alto && dentro(q, img, py * img.ancho + px);
}

/** Centro de los pixeles de una pieza, o de los que comparte con otra (`null` si ninguno). */
export function centro(q: PiezaVolumen, img: ImagenPieza, otra?: PiezaVolumen, imgOtra?: ImagenPieza): Punto | null {
  const [ox, oy] = q.origen ?? [0, 0];
  let [sx, sy, n] = [0, 0, 0];
  for (let y = 0; y < img.alto; y++) {
    for (let x = 0; x < img.ancho; x++) {
      if (!dentro(q, img, y * img.ancho + x)) continue;
      if (otra && imgOtra && !toca(otra, imgOtra, [x + ox, y + oy])) continue;
      sx += x + ox + 0.5;
      sy += y + oy + 0.5;
      n++;
    }
  }
  return n ? [sx / n, sy / n] : null;
}

/** Pixel de la pieza más cercano a un punto: el centro de una pieza curva cae fuera de ella. */
export function masCercano(q: PiezaVolumen, img: ImagenPieza, [x, y]: Punto): Punto {
  const [ox, oy] = q.origen ?? [0, 0];
  let mejor: Punto = [x, y];
  let d = Infinity;
  for (let j = 0; j < img.alto; j++) {
    for (let i = 0; i < img.ancho; i++) {
      if (!dentro(q, img, j * img.ancho + i)) continue;
      const e = (i + ox + 0.5 - x) ** 2 + (j + oy + 0.5 - y) ** 2;
      if (e < d) {
        d = e;
        mejor = [Math.floor(i + ox), Math.floor(j + oy)];
      }
    }
  }
  return mejor;
}

/** Un bulto local de tamaño proporcional al dibujo de la pieza. */
export function puntoNuevo(img: ImagenPieza, [x, y]: Punto) {
  const area = img.mascara.reduce((s, v) => s + v, 0);
  const radio = Math.max(8, Math.round(Math.sqrt(area) / 4));
  return { x, y, altura: Math.round(radio / 2), radio };
}

/** Donde gira la pieza si no se le pone pivote: el centro de su unión con el padre, o el suyo. */
export function pivotePorOmision(q?: PiezaVolumen, img?: ImagenPieza, padre?: PiezaVolumen, imgPadre?: ImagenPieza): Punto | null {
  if (!q || !img || q.detalle) return null;
  return (padre && imgPadre && centro(q, img, padre, imgPadre)) || centro(q, img);
}
