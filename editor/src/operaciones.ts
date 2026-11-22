// Cambios al proyecto como funciones puras: reciben un proyecto y devuelven otro, sin
// tocar el original (así el historial puede guardar referencias). No validan: el
// editor pasa el resultado por el núcleo antes de aceptarlo.

import {
  type Asset,
  type Capa,
  type Curva,
  type Keyframe,
  type Parametro,
  type ParametrosFourier,
  type ParametrosVectorizacion,
  type Pista,
  type Proyecto,
  type Toma,
  VERSION,
  valorEn,
  valorFijo,
} from './proyecto.ts';

/** Dónde está una toma: índices de escena y de toma. */
export interface RutaToma {
  escena: number;
  toma: number;
}

export interface RutaCapa extends RutaToma {
  capa: number;
}

/** Dos keyframes a menos de esto se consideran el mismo tiempo (medio cuadro a 240 fps). */
const MISMO_TIEMPO = 1 / 480;

export function proyectoVacio(): Proyecto {
  return {
    version: VERSION,
    fps: 24,
    resolucion: [1920, 1080],
    semilla: 0,
    fondo: '#16141c',
    assets: [],
    escenas: [{ id: 'escena-1', nombre: 'Escena 1', tomas: [{ id: 'toma-1', duracion: 10, capas: [] }] }],
  };
}

export function parametrosIniciales(): ParametrosFourier {
  return {
    muestras: 1024,
    terminos: 1024,
    avance: 1,
    orden: 'simultaneo',
    grosor: 4,
    escala: 0.8,
    color: '#f2ead8',
    colores_originales: false,
    relleno: 0,
    epiciclos: true,
    color_epiciclos: '#8f88b880',
  };
}

const VECTORIZACION: ParametrosVectorizacion = {
  modo: 'regiones',
  colores: 8,
  umbral: 0.5,
  tolerancia: 1,
  area_minima: 16,
  omitir_fondo: true,
};

export function esRaster(p: Proyecto, id: string): boolean {
  return /\.(png|jpe?g)$/i.test(p.assets.find((a) => a.id === id)?.ruta ?? '');
}

/** La vectorización es obligatoria si la capa usa un PNG o JPG y prohibida si no. */
export function conVectorizacionAlDia(p: Proyecto, c: Capa): Capa {
  const raster = [c.fuente, ...(c.destinos ?? [])].some((id) => esRaster(p, id));
  if (raster && !c.vectorizacion) return { ...c, vectorizacion: VECTORIZACION };
  if (!raster && c.vectorizacion) {
    const { vectorizacion: _, ...resto } = c;
    return resto;
  }
  return c;
}

/**
 * Pistas con que nace una capa, las mismas de `zootropo nuevo`: sin ellas una capa
 * nueva no se mueve. Sola, dibuja la figura en el 80 % de la toma. En morph, dibuja
 * la primera en el 30 % y en el resto se transforma en cada forma, con un bloque por
 * transición: 20 % quieta, 60 % cambiando, 20 % quieta.
 */
function pistasIniciales(tipo: Capa['tipo'], duracion: number, formas: number): Pista[] {
  // Tiempos al milésimo, como el CLI: 0.3 + 0.7 · 0.8 no da exacto en binario.
  const k = (t: number, valor: number): Keyframe => ({ t: Math.round(t * 1000) / 1000, valor, curva: 'lineal' });
  const morph = tipo === 'morph';
  const pistas: Pista[] = [{ parametro: 'avance', keyframes: [k(0, 0), k(duracion * (morph ? 0.3 : 0.8), 1)] }];
  if (morph && formas > 0) {
    const bloque = (duracion * 0.7) / formas;
    const keyframes = Array.from({ length: formas }, (_, i) => {
      const inicio = duracion * 0.3 + bloque * i;
      return [k(inicio + bloque * 0.2, i), k(inicio + bloque * 0.8, i + 1)];
    }).flat();
    pistas.push({ parametro: 'forma', keyframes });
  }
  return pistas;
}

export function toma(p: Proyecto, r: RutaToma): Toma {
  return p.escenas[r.escena].tomas[r.toma];
}

export function capa(p: Proyecto, r: RutaCapa): Capa {
  return toma(p, r).capas[r.capa];
}

function conToma(p: Proyecto, r: RutaToma, f: (t: Toma) => Toma): Proyecto {
  return {
    ...p,
    escenas: p.escenas.map((e, i) =>
      i !== r.escena ? e : { ...e, tomas: e.tomas.map((t, j) => (j !== r.toma ? t : f(t))) },
    ),
  };
}

function conCapa(p: Proyecto, r: RutaCapa, f: (c: Capa) => Capa): Proyecto {
  return conToma(p, r, (t) => ({ ...t, capas: t.capas.map((c, k) => (k !== r.capa ? c : f(c))) }));
}

/** Id libre con la forma `base-N`. */
export function idLibre(base: string, usados: Iterable<string>): string {
  const ocupados = new Set(usados);
  if (!ocupados.has(base)) return base;
  for (let n = 2; ; n++) if (!ocupados.has(`${base}-${n}`)) return `${base}-${n}`;
}

// --- Proyecto, escenas y tomas ---

export function cambiarProyecto(p: Proyecto, cambios: Partial<Pick<Proyecto, 'fps' | 'resolucion' | 'fondo'>>): Proyecto {
  return { ...p, ...cambios };
}

export function agregarAsset(p: Proyecto, asset: Omit<Asset, 'id'>, nombre: string): [Proyecto, string] {
  const existente = p.assets.find((a) => a.ruta === asset.ruta && a.hash === asset.hash);
  if (existente) return [p, existente.id];
  const base = nombre.replace(/\.[^.]*$/, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'asset';
  const id = idLibre(base, p.assets.map((a) => a.id));
  return [{ ...p, assets: [...p.assets, { id, ...asset }] }, id];
}

function idsDeTomasYEscenas(p: Proyecto): string[] {
  return p.escenas.flatMap((e) => [e.id, ...e.tomas.map((t) => t.id)]);
}

export function agregarToma(p: Proyecto, escena: number): [Proyecto, RutaToma] {
  const id = idLibre('toma-1', idsDeTomasYEscenas(p));
  const nueva: Toma = { id, duracion: 10, capas: [] };
  const escenas = p.escenas.map((e, i) => (i !== escena ? e : { ...e, tomas: [...e.tomas, nueva] }));
  return [{ ...p, escenas }, { escena, toma: p.escenas[escena].tomas.length }];
}

export function agregarEscena(p: Proyecto): [Proyecto, RutaToma] {
  const ids = idsDeTomasYEscenas(p);
  const id = idLibre(`escena-${p.escenas.length + 1}`, ids);
  const tomaId = idLibre('toma-1', ids);
  const escena = { id, nombre: `Escena ${p.escenas.length + 1}`, tomas: [{ id: tomaId, duracion: 10, capas: [] }] };
  return [{ ...p, escenas: [...p.escenas, escena] }, { escena: p.escenas.length, toma: 0 }];
}

export function cambiarToma(p: Proyecto, r: RutaToma, cambios: Partial<Pick<Toma, 'id' | 'duracion'>>): Proyecto {
  return conToma(p, r, (t) => ({ ...t, ...cambios }));
}

export function renombrarEscena(p: Proyecto, escena: number, nombre: string): Proyecto {
  return { ...p, escenas: p.escenas.map((e, i) => (i !== escena ? e : { ...e, nombre })) };
}

// --- Capas ---

export function agregarCapa(p: Proyecto, r: RutaToma, tipo: Capa['tipo'], fuente: string, destinos: string[] = []): [Proyecto, RutaCapa] {
  const t = toma(p, r);
  const morph = tipo === 'morph';
  // Como `zootropo nuevo`: una foto o ilustración va con sus colores y rellena, y sola
  // se dibuja región por región (todas a la vez saturan).
  const raster = [fuente, ...destinos].some((id) => esRaster(p, id));
  const nueva: Capa = conVectorizacionAlDia(p, {
    id: idLibre('capa-1', t.capas.map((c) => c.id)),
    tipo,
    fuente,
    ...(morph ? { destinos } : {}),
    parametros: {
      ...parametrosIniciales(),
      ...(morph || raster ? { colores_originales: true, relleno: raster ? 1 : 0.5 } : {}),
      ...(raster && !morph ? { orden: 'secuencial' as const } : {}),
    },
    pistas: pistasIniciales(tipo, t.duracion, morph ? destinos.length : 0),
  });
  return [conToma(p, r, (tm) => ({ ...tm, capas: [...tm.capas, nueva] })), { ...r, capa: t.capas.length }];
}

export function borrarCapa(p: Proyecto, r: RutaCapa): Proyecto {
  return conToma(p, r, (t) => ({ ...t, capas: t.capas.filter((_, k) => k !== r.capa) }));
}

export function moverCapa(p: Proyecto, r: RutaCapa, delta: -1 | 1): Proyecto {
  const destino = r.capa + delta;
  return conToma(p, r, (t) => {
    if (destino < 0 || destino >= t.capas.length) return t;
    const capas = [...t.capas];
    [capas[r.capa], capas[destino]] = [capas[destino], capas[r.capa]];
    return { ...t, capas };
  });
}

/** Cambia lo que no se anima de la capa: tipo, fuente, destinos, vectorización, orden... */
export function cambiarCapa(p: Proyecto, r: RutaCapa, f: (c: Capa) => Capa): Proyecto {
  return conCapa(p, r, f);
}

// --- Parámetros y keyframes ---

function pistaDe(c: Capa, parametro: Parametro): Pista | undefined {
  return c.pistas.find((p) => p.parametro === parametro);
}

/** Valor del parámetro en el segundo `t`: el de su pista o el fijo. */
export function valorActual(c: Capa, parametro: Parametro, t: number): number | string {
  const pista = pistaDe(c, parametro);
  return pista ? valorEn(pista, t) : valorFijo(c.parametros, parametro);
}

function conValorFijo(p: ParametrosFourier, parametro: Parametro, valor: number | string): ParametrosFourier {
  if (parametro === 'color') return { ...p, color: String(valor) };
  const v = Number(valor);
  if (parametro === 'terminos') return { ...p, terminos: Math.round(v) };
  return { ...p, [parametro]: v };
}

/**
 * Pone el valor de un parámetro en el segundo `t`, como en cualquier editor de
 * animación: si tiene pista, crea o corrige el keyframe en `t`; si no, cambia el fijo.
 */
export function fijarValor(p: Proyecto, r: RutaCapa, parametro: Parametro, valor: number | string, t: number): Proyecto {
  return conCapa(p, r, (c) => {
    if (!pistaDe(c, parametro)) return { ...c, parametros: conValorFijo(c.parametros, parametro, valor) };
    return conKeyframeEn(c, parametro, t, valor);
  });
}

function conKeyframeEn(c: Capa, parametro: Parametro, t: number, valor: number | string): Capa {
  const pista = pistaDe(c, parametro);
  const keyframes = pista ? [...pista.keyframes] : [];
  const i = keyframes.findIndex((k) => Math.abs(k.t - t) < MISMO_TIEMPO);
  if (i >= 0) {
    keyframes[i] = { ...keyframes[i], valor };
  } else {
    // El nuevo toma la curva del keyframe anterior, para no cambiar cómo se ve el tramo.
    const antes = keyframes.filter((k) => k.t < t).at(-1);
    keyframes.push({ t, valor, curva: antes?.curva ?? 'lineal' });
    keyframes.sort((a, b) => a.t - b.t);
  }
  const nueva: Pista = { parametro, keyframes };
  return { ...c, pistas: pista ? c.pistas.map((x) => (x === pista ? nueva : x)) : [...c.pistas, nueva] };
}

/** Agrega un keyframe en `t` con el valor que el parámetro ya tiene ahí (crea la pista si falta). */
export function ponerKeyframe(p: Proyecto, r: RutaCapa, parametro: Parametro, t: number): Proyecto {
  return conCapa(p, r, (c) => conKeyframeEn(c, parametro, t, valorActual(c, parametro, t)));
}

/** Índice del keyframe en `t`, o -1. */
export function keyframeEn(c: Capa, parametro: Parametro, t: number): number {
  return pistaDe(c, parametro)?.keyframes.findIndex((k) => Math.abs(k.t - t) < MISMO_TIEMPO) ?? -1;
}

/** Quita un keyframe; si era el último, quita la pista y el parámetro vuelve a su valor fijo. */
export function borrarKeyframe(p: Proyecto, r: RutaCapa, parametro: Parametro, indice: number): Proyecto {
  return conCapa(p, r, (c) => {
    const pista = pistaDe(c, parametro);
    if (!pista) return c;
    const keyframes = pista.keyframes.filter((_, i) => i !== indice);
    return {
      ...c,
      pistas: keyframes.length
        ? c.pistas.map((x) => (x === pista ? { ...x, keyframes } : x))
        : c.pistas.filter((x) => x !== pista),
    };
  });
}

/**
 * Mueve un keyframe al segundo `t` (acotado a la toma). Devuelve el proyecto y el nuevo
 * índice; si ya hay otro keyframe en ese tiempo, no lo mueve.
 */
export function moverKeyframe(p: Proyecto, r: RutaCapa, parametro: Parametro, indice: number, t: number): [Proyecto, number] {
  const c = capa(p, r);
  const pista = pistaDe(c, parametro);
  if (!pista) return [p, indice];
  const tt = Math.min(Math.max(t, 0), toma(p, r).duracion);
  if (pista.keyframes.some((k, i) => i !== indice && Math.abs(k.t - tt) < MISMO_TIEMPO)) return [p, indice];
  const movido: Keyframe = { ...pista.keyframes[indice], t: tt };
  const keyframes = pista.keyframes.map((k, i) => (i === indice ? movido : k)).sort((a, b) => a.t - b.t);
  const nuevo = conCapa(p, r, (cc) => ({
    ...cc,
    pistas: cc.pistas.map((x) => (x.parametro === parametro ? { ...x, keyframes } : x)),
  }));
  return [nuevo, keyframes.indexOf(movido)];
}

export function cambiarKeyframe(
  p: Proyecto,
  r: RutaCapa,
  parametro: Parametro,
  indice: number,
  cambios: { valor?: number | string; curva?: Curva },
): Proyecto {
  return conCapa(p, r, (c) => ({
    ...c,
    pistas: c.pistas.map((x) =>
      x.parametro !== parametro ? x : { ...x, keyframes: x.keyframes.map((k, i) => (i === indice ? { ...k, ...cambios } : k)) },
    ),
  }));
}
