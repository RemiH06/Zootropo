// Cambios a un muñeco (capa `volumen`) como funciones puras, igual que operaciones.ts.

import { type RutaCapa, type RutaToma, cambiarCapa, capa, idLibre, parametrosIniciales, toma } from './operaciones.ts';
import type { Asset, Capa, ParametrosVolumen, PiezaVolumen, Proyecto, PuntoRelieve } from './proyecto.ts';

/** Lo que da importar un personaje: assets y piezas, de abajo a arriba. */
export interface Importado {
  assets: Asset[];
  piezas: PiezaVolumen[];
}

function volumenInicial(piezas: PiezaVolumen[]): ParametrosVolumen {
  return {
    giro: 0,
    inclinacion: 0,
    piezas,
    grosor: 1,
    luz_azimut: -40,
    luz_altura: 35,
    bandas: 3,
    brillo: true,
    borde: true,
    contorno: 2.2,
    sombra: '#7a6a9c',
    tinta: '#20121c',
    acabado: 'pintado',
    pinceladas: 1,
  };
}

/** Agrega el personaje como una capa nueva que gira de −30° a 30°, como `zootropo importar`. */
export function agregarMuneco(p: Proyecto, r: RutaToma, importado: Importado): [Proyecto, RutaCapa] {
  const assets = [...p.assets];
  // Un asset del proyecto puede tener ya ese id (otra versión del dibujo).
  const ids = new Map<string, string>();
  for (const a of importado.assets) {
    const igual = assets.find((x) => x.ruta === a.ruta && x.capa === a.capa && x.hash === a.hash);
    const id = igual?.id ?? idLibre(a.id, assets.map((x) => x.id));
    if (!igual) assets.push({ ...a, id });
    ids.set(a.id, id);
  }
  const t = toma(p, r);
  const nueva: Capa = {
    id: idLibre('muneco', t.capas.map((c) => c.id)),
    tipo: 'volumen',
    parametros: { ...parametrosIniciales(), colores_originales: true },
    volumen: volumenInicial(importado.piezas.map((q) => ({ ...q, fuente: ids.get(q.fuente) ?? q.fuente }))),
    pistas: [
      {
        parametro: 'giro',
        keyframes: [
          { t: 0, valor: -30, curva: 'ease-in-out' },
          { t: t.duracion, valor: 30, curva: 'lineal' },
        ],
      },
    ],
  };
  const escenas = p.escenas.map((e, i) =>
    i !== r.escena ? e : { ...e, tomas: e.tomas.map((x, j) => (j !== r.toma ? x : { ...x, capas: [...x.capas, nueva] })) },
  );
  return [{ ...p, assets, escenas }, { escena: r.escena, toma: r.toma, capa: t.capas.length }];
}

export function cambiarVolumen(p: Proyecto, r: RutaCapa, cambios: Partial<ParametrosVolumen>): Proyecto {
  return cambiarCapa(p, r, (c) => (c.volumen ? { ...c, volumen: { ...c.volumen, ...cambios } } : c));
}

/** Un valor `undefined` en `cambios` quita el campo: la pieza vuelve a lo de omisión. */
export function cambiarPieza(p: Proyecto, r: RutaCapa, id: string, cambios: Partial<PiezaVolumen>): Proyecto {
  let piezas = capa(p, r).volumen?.piezas ?? [];
  // Un recorte une dos detalles de la misma pieza: si este cambia de pieza, se suelta.
  if ('padre' in cambios || 'detalle' in cambios) {
    piezas = piezas.map((q) => (q.recorte && (q.id === id || q.recorte === id) ? { ...q, recorte: undefined } : q));
  }
  return cambiarVolumen(p, r, { piezas: piezas.map((q) => (q.id === id ? { ...q, ...cambios } : q)) });
}

/** Piezas a las que se puede coser `id`: sólidas y que no cuelguen de ella. */
export function padresPosibles(piezas: PiezaVolumen[], id: string): string[] {
  const cuelga = (q: PiezaVolumen): boolean => {
    let actual: PiezaVolumen | undefined = q;
    for (let n = 0; actual && n <= piezas.length; n++) {
      if (actual.id === id) return true;
      const padre: string | undefined = actual.padre;
      actual = piezas.find((x) => x.id === padre);
    }
    return false;
  };
  return piezas.filter((q) => !q.detalle && !cuelga(q)).map((q) => q.id);
}

/**
 * Sube (1) o baja (−1) una pieza en el orden del dibujo: cambia de lugar con la sólida
 * que sigue, o un detalle con el que sigue en su misma pieza. Sin lugar, no cambia nada.
 */
export function moverPieza(p: Proyecto, r: RutaCapa, id: string, delta: -1 | 1): Proyecto {
  const piezas = [...(capa(p, r).volumen?.piezas ?? [])];
  const yo = piezas.find((q) => q.id === id);
  if (!yo) return p;
  const grupo = piezas.filter((q) => (yo.detalle ? q.detalle && q.padre === yo.padre : !q.detalle));
  const otra = grupo[grupo.indexOf(yo) + delta];
  if (!otra) return p;
  const [i, j] = [piezas.indexOf(yo), piezas.indexOf(otra)];
  [piezas[i], piezas[j]] = [otra, yo];
  return cambiarVolumen(p, r, { piezas });
}

/**
 * Vuelve detalle una pieza (se pega a su padre y pierde su volumen y sus giros) o la
 * vuelve sólida otra vez (y pierde su pista `visible`).
 */
export function ponerDetalle(p: Proyecto, r: RutaCapa, id: string, detalle: boolean): Proyecto {
  const sinPistas = (q: Proyecto) => cambiarCapa(q, r, (c) => ({ ...c, pistas: c.pistas.filter((x) => x.pieza !== id) }));
  if (!detalle) return sinPistas(cambiarPieza(p, r, id, { detalle: undefined }));
  const q = cambiarPieza(p, r, id, {
    detalle: true,
    perfil: undefined,
    radio: undefined,
    relieve: undefined,
    pivote: undefined,
    profundidad: undefined,
  });
  return sinPistas(q);
}

export function cambiarPunto(p: Proyecto, r: RutaCapa, id: string, i: number, cambios: Partial<PuntoRelieve>): Proyecto {
  const relieve = capa(p, r).volumen?.piezas.find((q) => q.id === id)?.relieve ?? [];
  return cambiarPieza(p, r, id, { relieve: relieve.map((x, k) => (k === i ? { ...x, ...cambios } : x)) });
}

export function agregarPunto(p: Proyecto, r: RutaCapa, id: string, punto: PuntoRelieve): Proyecto {
  const relieve = capa(p, r).volumen?.piezas.find((q) => q.id === id)?.relieve ?? [];
  return cambiarPieza(p, r, id, { relieve: [...relieve, punto] });
}

export function borrarPunto(p: Proyecto, r: RutaCapa, id: string, i: number): Proyecto {
  const relieve = capa(p, r).volumen?.piezas.find((q) => q.id === id)?.relieve ?? [];
  const quedan = relieve.filter((_, k) => k !== i);
  return cambiarPieza(p, r, id, { relieve: quedan.length ? quedan : undefined });
}

/** El proyecto con el muñeco quieto en ese ángulo: para revisarlo sin tocar su animación. */
export function conVistaLibre(p: Proyecto, r: RutaToma, id: string, vista: { giro: number; inclinacion: number }): Proyecto {
  return cambiarCapa(p, { ...r, capa: toma(p, r).capas.findIndex((c) => c.id === id) }, (c) =>
    c.volumen
      ? {
          ...c,
          volumen: { ...c.volumen, ...vista },
          pistas: c.pistas.filter((x) => x.pieza || (x.parametro !== 'giro' && x.parametro !== 'inclinacion')),
        }
      : c,
  );
}

/** Ids de los assets que alguna pieza usa. */
export function fuentesDePiezas(p: Proyecto): Set<string> {
  const capas = p.escenas.flatMap((e) => e.tomas.flatMap((t) => t.capas));
  return new Set(capas.flatMap((c) => c.volumen?.piezas.map((q) => q.fuente) ?? []));
}
