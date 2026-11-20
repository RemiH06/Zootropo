import type { Capa, Parametro } from './proyecto.ts';

export interface Animable {
  parametro: Parametro;
  etiqueta: string;
  paso: number;
  min?: number;
  max?: number;
  /** Solo en capas morph. */
  soloMorph?: boolean;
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

export function animablesDe(capa: Capa): Animable[] {
  return ANIMABLES.filter((a) => !a.soloMorph || capa.tipo === 'morph').map((a) => {
    if (a.parametro === 'terminos') return { ...a, max: capa.parametros.muestras };
    if (a.parametro === 'forma') return { ...a, max: capa.destinos?.length ?? 0 };
    return a;
  });
}
