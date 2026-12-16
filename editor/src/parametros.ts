import type { Capa, Parametro, Pista } from './proyecto.ts';

export interface Animable {
  parametro: Parametro;
  etiqueta: string;
  paso: number;
  min?: number;
  max?: number;
  /** Solo en capas morph. */
  soloMorph?: boolean;
  /** En un muñeco, la pieza que gira; sin ella, la capa entera. */
  pieza?: string;
}

/** Parámetros animables en el orden en que salen en el inspector y la línea de tiempo (RF-09). */
export const ANIMABLES: Animable[] = [
  { parametro: 'avance', etiqueta: 'Avance', paso: 0.01, min: 0, max: 1 },
  { parametro: 'terminos', etiqueta: 'Epiciclos', paso: 1, min: 1 },
  { parametro: 'forma', etiqueta: 'Forma', paso: 0.05, min: 0, soloMorph: true },
  { parametro: 'escala', etiqueta: 'Escala', paso: 0.01, min: 0.01 },
  { parametro: 'x', etiqueta: 'X', paso: 0.01 },
  { parametro: 'y', etiqueta: 'Y', paso: 0.01 },
  { parametro: 'rotacion', etiqueta: 'Rotación', paso: 1 },
  { parametro: 'grosor', etiqueta: 'Grosor', paso: 0.5, min: 0.1 },
  { parametro: 'relleno', etiqueta: 'Relleno', paso: 0.05, min: 0, max: 1 },
  { parametro: 'color', etiqueta: 'Color', paso: 0 },
];

const DE_VOLUMEN: Animable[] = [
  { parametro: 'giro', etiqueta: 'Giro', paso: 1 },
  { parametro: 'inclinacion', etiqueta: 'Inclinación', paso: 1 },
  ...ANIMABLES.filter((a) => ['escala', 'x', 'y', 'color'].includes(a.parametro)),
  { parametro: 'luz_azimut', etiqueta: 'Luz, azimut', paso: 5 },
  { parametro: 'luz_altura', etiqueta: 'Luz, altura', paso: 5 },
];

/** Los giros de una pieza sobre su pivote y cuánto se corre; de un detalle, si se ve y cuánto se corre. */
export function animablesDePieza(pieza: string, detalle = false): Animable[] {
  const mueve: Animable[] = [
    { parametro: 'mueve_x', etiqueta: 'Mover en X (px)', paso: 1, pieza },
    { parametro: 'mueve_y', etiqueta: 'Mover en Y (px)', paso: 1, pieza },
  ];
  if (detalle) return [{ parametro: 'visible', etiqueta: 'Visible', paso: 1, min: 0, max: 1, pieza }, ...mueve];
  return [
    { parametro: 'rotacion', etiqueta: 'Ladeo', paso: 1, pieza },
    { parametro: 'giro', etiqueta: 'Giro', paso: 1, pieza },
    { parametro: 'inclinacion', etiqueta: 'Inclinación', paso: 1, pieza },
    ...mueve,
  ];
}

/** ¿La pista anima esto? (El mismo parámetro puede tener una pista por pieza.) */
export function esPistaDe(p: Pista, a: { parametro: Parametro; pieza?: string }): boolean {
  return p.parametro === a.parametro && p.pieza === a.pieza;
}

/** Nombre completo, para textos fuera de la sección de la pieza. */
export function nombreDe(a: Animable): string {
  return a.pieza ? `${a.etiqueta.toLowerCase()} de ${a.pieza}` : a.etiqueta.toLowerCase();
}

/** Filas de la línea de tiempo: primero la pieza elegida y las que ya se animan. */
export function filasDe(capa: Capa, pieza?: string | null): Animable[] {
  if (capa.tipo !== 'volumen') return animablesDe(capa);
  const animadas = new Set(capa.pistas.flatMap((p) => p.pieza ?? []));
  if (pieza) animadas.delete(pieza);
  const deId = (id?: string | null) => {
    const q = capa.volumen?.piezas.find((x) => x.id === id);
    return q ? animablesDePieza(q.id, q.detalle) : [];
  };
  return [
    ...deId(pieza),
    ...[...animadas].flatMap((id) => deId(id).filter((a) => capa.pistas.some((p) => esPistaDe(p, a)))),
    ...animablesDe(capa),
  ];
}

export function animablesDe(capa: Capa): Animable[] {
  if (capa.tipo === 'humo') return ANIMABLES.filter((a) => ['escala', 'x', 'y', 'color'].includes(a.parametro));
  if (capa.tipo === 'volumen') {
    // Con los colores del dibujo, el color de la capa no se usa.
    return DE_VOLUMEN.filter((a) => a.parametro !== 'color' || !capa.parametros.colores_originales);
  }
  return ANIMABLES.filter((a) => !a.soloMorph || capa.tipo === 'morph').map((a) => {
    if (a.parametro === 'terminos') return { ...a, max: capa.parametros.muestras };
    if (a.parametro === 'forma') return { ...a, max: capa.destinos?.length ?? 0 };
    return a;
  });
}
