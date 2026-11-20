// Deshacer y rehacer (RF-16) con copias del estado, que es inmutable: cada cambio
// produce un objeto nuevo y el historial solo guarda referencias.

export interface Historial<T> {
  pasado: T[];
  presente: T;
  futuro: T[];
  /** Clave del último cambio: varios cambios seguidos con la misma (arrastrar un
   *  keyframe, escribir en un campo) se deshacen de una vez. */
  grupo: string | null;
}

/** Cambios que se recuerdan; los más viejos se olvidan. */
export const LIMITE = 200;

export function iniciar<T>(presente: T): Historial<T> {
  return { pasado: [], presente, futuro: [], grupo: null };
}

export function aplicar<T>(h: Historial<T>, nuevo: T, grupo: string | null = null): Historial<T> {
  if (nuevo === h.presente) return h;
  if (grupo !== null && grupo === h.grupo) {
    return { ...h, presente: nuevo, futuro: [] };
  }
  const pasado = [...h.pasado, h.presente].slice(-LIMITE);
  return { pasado, presente: nuevo, futuro: [], grupo };
}

/** Cierra el grupo actual: el siguiente cambio, aunque tenga la misma clave, es otro paso. */
export function cerrarGrupo<T>(h: Historial<T>): Historial<T> {
  return h.grupo === null ? h : { ...h, grupo: null };
}

export function deshacer<T>(h: Historial<T>): Historial<T> {
  const anterior = h.pasado.at(-1);
  if (anterior === undefined) return h;
  return { pasado: h.pasado.slice(0, -1), presente: anterior, futuro: [h.presente, ...h.futuro], grupo: null };
}

export function rehacer<T>(h: Historial<T>): Historial<T> {
  const [siguiente, ...resto] = h.futuro;
  if (siguiente === undefined) return h;
  return { pasado: [...h.pasado, h.presente], presente: siguiente, futuro: resto, grupo: null };
}
