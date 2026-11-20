// Segundo que se ve, al día cuadro por cuadro. Al reproducir solo lo leen el cabezal y
// el contador; volver a renderizar todo el editor 24 veces por segundo le quitaba
// cuadros a la vista previa (RNF-04). El estado del editor se pone al día al pausar.

import { useSyncExternalStore } from 'react';

let valor = 0;
const oyentes = new Set<() => void>();

export const reloj = {
  leer: () => valor,
  fijar(v: number) {
    if (v === valor) return;
    valor = v;
    for (const f of oyentes) f();
  },
  suscribir(f: () => void) {
    oyentes.add(f);
    return () => {
      oyentes.delete(f);
    };
  },
};

export function useReloj(): number {
  return useSyncExternalStore(reloj.suscribir, reloj.leer);
}
