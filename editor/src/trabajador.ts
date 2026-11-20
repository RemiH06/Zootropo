// Worker de la vista previa: una instancia del núcleo que dibuja los cuadros que le
// piden. Cada cuadro depende solo de su número (RNF-10), así que varios workers pueden
// dibujar cuadros distintos a la vez.

import { Nucleo } from './nucleo.ts';

export type AlTrabajador =
  | { tipo: 'iniciar'; modulo: WebAssembly.Module }
  | { tipo: 'asset'; id: string; datos: Uint8Array }
  | {
      tipo: 'cargar';
      version: number;
      json: string;
      toma: string;
      ancho: number;
      alto: number;
      fps: number;
      /** Cuadro que se dibuja en cuanto termina de cargar (vista previa en pausa). */
      dibujar: number | null;
    }
  | { tipo: 'dibujar'; version: number; i: number };

export type DelTrabajador =
  | { tipo: 'cargado'; version: number; cuadros: number; pixeles: ArrayBuffer | null }
  | { tipo: 'error'; version: number; mensaje: string }
  | { tipo: 'cuadro'; version: number; i: number; pixeles: ArrayBuffer | null };

let nucleo: Nucleo | null = null;
// Los mensajes llegan en orden, pero instanciar es asíncrono: lo demás espera a que termine.
let listo: Promise<void> = Promise.resolve();
let cargada = -1;

function responder(m: DelTrabajador, transferir: Transferable[] = []) {
  (self as unknown as Worker).postMessage(m, transferir);
}

self.onmessage = (evento: MessageEvent<AlTrabajador>) => {
  const m = evento.data;
  listo = listo.then(async () => {
    if (m.tipo === 'iniciar') {
      nucleo = await Nucleo.desdeModulo(m.modulo);
      return;
    }
    if (!nucleo) return;
    switch (m.tipo) {
      case 'asset':
        nucleo.asset(m.id, m.datos);
        break;
      case 'cargar':
        try {
          nucleo.cargar(m.json, m.toma, m.ancho, m.alto, m.fps);
          cargada = m.version;
          const cuadros = nucleo.cuadros();
          const pixeles = m.dibujar !== null && m.dibujar < cuadros ? nucleo.dibujar(m.dibujar).slice().buffer : null;
          responder({ tipo: 'cargado', version: m.version, cuadros, pixeles }, pixeles ? [pixeles] : []);
        } catch (e) {
          cargada = -1;
          responder({ tipo: 'error', version: m.version, mensaje: (e as Error).message });
        }
        break;
      case 'dibujar': {
        // Sin toma válida de esa versión no hay cuadro que dar.
        if (cargada !== m.version || m.i >= nucleo.cuadros()) {
          responder({ tipo: 'cuadro', version: m.version, i: m.i, pixeles: null });
          break;
        }
        const copia = nucleo.dibujar(m.i).slice().buffer;
        responder({ tipo: 'cuadro', version: m.version, i: m.i, pixeles: copia }, [copia]);
        break;
      }
    }
  });
};
