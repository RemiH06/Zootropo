// Tipos del formato `.zoo.json` (versión 13), los mismos que `zootropo-core::proyecto`.
// El núcleo es quien valida: el editor manda el JSON y muestra su error si lo hay.

export type Curva =
  | 'lineal'
  | 'escalon'
  | 'ease-in'
  | 'ease-out'
  | 'ease-in-out'
  | { bezier: [number, number, number, number] };

export type Parametro =
  | 'terminos'
  | 'avance'
  | 'grosor'
  | 'escala'
  | 'relleno'
  | 'forma'
  | 'x'
  | 'y'
  | 'rotacion'
  | 'color'
  | 'giro'
  | 'inclinacion'
  | 'luz_azimut'
  | 'luz_altura'
  | 'visible'
  | 'mueve_x'
  | 'mueve_y'
  | 'onda'
  | 'dobla'
  | 'flexion'
  | 'abduccion'
  | 'torsion'
  | 'activacion';

export interface Keyframe {
  t: number;
  /** Número en todas las pistas salvo `color`, que lleva `#rrggbb` o `#rrggbbaa`. */
  valor: number | string;
  curva: Curva;
}

export interface Pista {
  parametro: Parametro;
  /** Solo en capas `volumen`: la pieza que gira sobre su pivote. Sin ella, la capa entera. */
  pieza?: string;
  /** Con `flexion`, `abduccion` o `torsion`: el hueso de la malla de `pieza`. Se edita en el archivo. */
  hueso?: string;
  /** Con `activacion`: el músculo de la malla de `pieza`. Se edita en el archivo. */
  musculo?: string;
  keyframes: Keyframe[];
}

export interface ParametrosFourier {
  muestras: number;
  terminos: number;
  avance: number;
  orden?: 'simultaneo' | 'secuencial';
  grosor: number;
  escala: number;
  color: string;
  colores_originales?: boolean;
  relleno?: number;
  epiciclos: boolean;
  color_epiciclos: string;
  forma?: number;
  x?: number;
  y?: number;
  rotacion?: number;
}

export interface ParametrosVectorizacion {
  modo: 'regiones' | 'linea';
  colores: number;
  umbral: number;
  tolerancia: number;
  area_minima: number;
  omitir_fondo: boolean;
}

export type Perfil = 'globo' | 'bisel' | 'lamina';

/** Punto de altura en pixeles del lienzo del personaje. Sin `radio` se reparte por la pieza. */
export interface PuntoRelieve {
  x: number;
  y: number;
  altura: number;
  radio?: number;
}

/** Una pieza del muñeco. Lo que falta vale lo de omisión del núcleo. */
export interface PiezaVolumen {
  id: string;
  fuente: string;
  origen?: [number, number];
  grosor?: number;
  profundidad?: number;
  padre?: string;
  pivote?: [number, number];
  detalle?: boolean;
  /** Otro detalle de la misma pieza: este solo se ve donde aquel tiene tinta. */
  recorte?: string;
  /** Toda la imagen es la pieza, aunque sea opaca (un cielo). */
  completa?: boolean;
  /** Misma piel que su padre: se une con él, sin ganarle encima. */
  piel?: boolean;
  perfil?: Perfil;
  radio?: number;
  relieve?: PuntoRelieve[];
  /** Ondea como tela desde su pivote. Se edita en el archivo. */
  onda?: { direccion: number; amplitud: number; largo: number; velocidad: number; fase?: number };
  /** Id de un asset JSON con su forma en 3D: no se infla. */
  malla?: string;
  /** Hasta dónde gira, en grados desde como está dibujada; una pista que se pasa se dibuja en el límite. */
  limites?: Partial<Record<'giro' | 'inclinacion' | 'rotacion', [number, number]>>;
  /** Da luz en vez de recibirla: se ve de su color, sin sombra ni rayado. */
  luz_propia?: boolean;
}

export interface ParametrosVolumen {
  giro: number;
  inclinacion: number;
  /** De abajo a arriba, como el dibujo. */
  piezas: PiezaVolumen[];
  grosor: number;
  luz_azimut: number;
  luz_altura: number;
  bandas: number;
  brillo: boolean;
  borde: boolean;
  contorno: number;
  sombra: string;
  tinta: string;
  /** Sin él, `vinilo`: cada pieza se ilumina por su lado. */
  acabado?: 'vinilo' | 'pintado';
  /** Tamaño de las pinceladas del acabado pintado; sin él, ninguna. */
  pinceladas?: number;
  /** Color de la luz del acabado pintado; sin él, un blanco apenas cálido. */
  color_luz?: string;
}

/** Una columna de humo. Las medidas van en alturas de la columna (la `escala` de la capa). */
export interface ParametrosHumo {
  ritmo: number;
  vida: number;
  radio: number;
  crecimiento: number;
  ancho: number;
  viento: number;
  turbulencia: number;
  suavidad: number;
  opacidad: number;
  cadencia: number;
  luz_azimut: number;
  luz_altura: number;
  sombra: string;
  semilla: number;
}

export interface Capa {
  id: string;
  tipo: 'fourier' | 'morph' | 'volumen' | 'humo' | 'dunas';
  /** Falta en las capas `volumen` (cada pieza trae la suya) y en las `humo` y `dunas`. */
  fuente?: string;
  destinos?: string[];
  parametros: ParametrosFourier;
  vectorizacion?: ParametrosVectorizacion;
  volumen?: ParametrosVolumen;
  humo?: ParametrosHumo;
  /** Un desierto por fórmula (ver `ParametrosDunas` en el núcleo). Se edita en el archivo. */
  dunas?: Record<string, unknown>;
  pistas: Pista[];
}

export interface Toma {
  id: string;
  duracion: number;
  capas: Capa[];
  /** Resplandor, viñeta, grano y contraste de la cámara. Se edita en el archivo. */
  cine?: Record<string, number>;
}

export interface Escena {
  id: string;
  nombre: string;
  tomas: Toma[];
}

export interface Asset {
  id: string;
  ruta: string;
  /** Si `ruta` es un `.ora`, el id de la capa que se usa. */
  capa?: string;
  hash: string;
}

export interface Proyecto {
  version: number;
  fps: number;
  resolucion: [number, number];
  semilla: number;
  fondo: string;
  assets: Asset[];
  escenas: Escena[];
}

export const VERSION = 13;

/** Los animables que una capa `volumen` guarda en su bloque `volumen`. */
export type ParametroVolumen = 'giro' | 'inclinacion' | 'luz_azimut' | 'luz_altura';
export function esDeVolumen(p: Parametro): p is ParametroVolumen {
  return p === 'giro' || p === 'inclinacion' || p === 'luz_azimut' || p === 'luz_altura';
}

/** Los giros de un hueso de la malla de una pieza. */
export type ParametroHueso = 'flexion' | 'abduccion' | 'torsion';
export function esDeHueso(p: Parametro): p is ParametroHueso {
  return p === 'flexion' || p === 'abduccion' || p === 'torsion';
}

/** Los que solo tienen sentido en una pieza: siempre van con pista. */
export type ParametroPieza = 'visible' | 'mueve_x' | 'mueve_y' | 'onda' | 'dobla' | 'activacion' | ParametroHueso;
export function esDePieza(p: Parametro): p is ParametroPieza {
  return p === 'visible' || p === 'mueve_x' || p === 'mueve_y' || p === 'onda' || p === 'dobla' || p === 'activacion' || esDeHueso(p);
}

/** Valor fijo de un parámetro, el que vale cuando no tiene pista. */
export function valorFijo(p: ParametrosFourier, parametro: Exclude<Parametro, ParametroVolumen | ParametroPieza>): number | string {
  switch (parametro) {
    case 'terminos':
      return p.terminos;
    case 'avance':
      return p.avance;
    case 'grosor':
      return p.grosor;
    case 'escala':
      return p.escala;
    case 'relleno':
      return p.relleno ?? 0;
    case 'forma':
      return p.forma ?? 0;
    case 'x':
      return p.x ?? 0;
    case 'y':
      return p.y ?? 0;
    case 'rotacion':
      return p.rotacion ?? 0;
    case 'color':
      return p.color;
  }
}

/** Puntos de control de la cúbica de una curva; `null` en lineal y escalón. */
export function control(c: Curva): [number, number, number, number] | null {
  if (typeof c === 'object') return c.bezier;
  switch (c) {
    case 'ease-in':
      return [0.42, 0, 1, 1];
    case 'ease-out':
      return [0, 0, 0.58, 1];
    case 'ease-in-out':
      return [0.42, 0, 0.58, 1];
    default:
      return null;
  }
}

/** y de la cúbica de (0, 0) a (1, 1) en x = u; misma bisección que `pistas.rs`. */
export function bezier([x1, y1, x2, y2]: [number, number, number, number], u: number): number {
  const b = (s: number, p1: number, p2: number) => s * (3 * (1 - s) * ((1 - s) * p1 + s * p2) + s * s);
  let bajo = 0;
  let alto = 1;
  for (let i = 0; i < 60; i++) {
    const medio = 0.5 * (bajo + alto);
    if (b(medio, x1, x2) < u) bajo = medio;
    else alto = medio;
  }
  return b(0.5 * (bajo + alto), y1, y2);
}

/** Keyframes alrededor de `t` y la fracción ya curvada entre ellos (0 si no hay siguiente). */
function tramo(pista: Pista, t: number): [Keyframe, Keyframe | null, number] {
  const ks = pista.keyframes;
  let siguiente = 0;
  while (siguiente < ks.length && ks[siguiente].t <= t) siguiente++;
  if (siguiente === 0) return [ks[0], null, 0];
  const a = ks[siguiente - 1];
  const b = ks[siguiente];
  if (!b || a.curva === 'escalon') return [a, null, 0];
  const u = (t - a.t) / (b.t - a.t);
  const p = control(a.curva);
  return [a, b, p ? bezier(p, u) : u];
}

/** Valor de la pista en el segundo `t`, como lo calcula el núcleo (para mostrarlo). */
export function valorEn(pista: Pista, t: number): number | string {
  const [a, b, u] = tramo(pista, t);
  if (!b) return a.valor;
  if (typeof a.valor === 'string' || typeof b.valor === 'string') {
    return mezclarColor(String(a.valor), String(b.valor), u);
  }
  return a.valor + (b.valor - a.valor) * u;
}

// Color en Oklab, como `Rgba::mezclar` (solo para mostrar el valor; el render lo hace el núcleo).
function aLineal(c: number) {
  const v = c / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}
function aSrgb(v: number) {
  const c = v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055;
  return Math.round(Math.min(1, Math.max(0, c)) * 255);
}
function oklab([r, g, b]: number[]): number[] {
  const [lr, lg, lb] = [r, g, b].map(aLineal);
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
function desdeOklab([L, A, B]: number[]): number[] {
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map(aSrgb);
}

export function leerColor(hex: string): [number, number, number, number] {
  const h = hex.replace('#', '');
  const v = (i: number) => parseInt(h.slice(i, i + 2), 16);
  return [v(0), v(2), v(4), h.length === 8 ? v(6) : 255];
}

export function escribirColor([r, g, b, a]: number[]): string {
  const dos = (v: number) => v.toString(16).padStart(2, '0');
  return `#${dos(r)}${dos(g)}${dos(b)}${a === 255 ? '' : dos(a)}`;
}

export function mezclarColor(a: string, b: string, t: number): string {
  if (t <= 0) return a;
  if (t >= 1) return b;
  const ca = leerColor(a);
  const cb = leerColor(b);
  const la = oklab(ca);
  const lb = oklab(cb);
  const rgb = desdeOklab(la.map((v, i) => (1 - t) * v + t * lb[i]));
  return escribirColor([...rgb, Math.round((1 - t) * ca[3] + t * cb[3])]);
}
