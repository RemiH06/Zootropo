// Reparte el dibujo de cuadros entre varios workers con el núcleo (RNF-04: 30 fps a
// 1080p con 1 000 epiciclos no caben en un solo hilo con margen).

import type { AlTrabajador, DelTrabajador } from './trabajador.ts';

export interface Carga {
  cuadros: number;
  pixeles: Uint8ClampedArray<ArrayBuffer> | null;
}

interface Pedido {
  i: number;
  version: number;
  resolver: (pixeles: Uint8ClampedArray<ArrayBuffer> | null) => void;
}

export class VistaPrevia {
  private readonly trabajadores: Worker[];
  private libres: Worker[];
  private cola: Pedido[] = [];
  private readonly ocupados = new Map<Worker, Pedido>();
  private version = 0;
  private cargando: {
    version: number;
    /** El worker que además dibuja el cuadro pedido; su respuesta resuelve la carga. */
    quien: Worker;
    resolver: (r: Carga) => void;
    rechazar: (e: Error) => void;
  } | null = null;

  /** La carga más nueva, que espera a que termine la que va en curso. */
  private enEspera: { lanzar: () => void; rechazar: (e: Error) => void } | null = null;

  constructor(modulo: WebAssembly.Module, cuantos: number) {
    this.trabajadores = Array.from({ length: cuantos }, () => {
      const w = new Worker(new URL('./trabajador.ts', import.meta.url), { type: 'module' });
      w.onmessage = (e: MessageEvent<DelTrabajador>) => this.recibir(w, e.data);
      this.enviar(w, { tipo: 'iniciar', modulo });
      return w;
    });
    this.libres = [...this.trabajadores];
  }

  /** Workers que conviene usar: uno menos que los núcleos (la interfaz necesita uno), de 1 a 4. */
  static cuantos(): number {
    return Math.max(1, Math.min(4, (navigator.hardwareConcurrency || 2) - 1));
  }

  private enviar(w: Worker, m: AlTrabajador) {
    w.postMessage(m);
  }

  asset(id: string, datos: Uint8Array) {
    for (const w of this.trabajadores) this.enviar(w, { tipo: 'asset', id, datos: datos.slice() });
  }

  /**
   * Carga el proyecto en todos los workers y, si se pide, dibuja de una vez el cuadro
   * `dibujar` (sin otro viaje de ida y vuelta: así un cambio se ve antes). Resuelve con
   * los cuadros de la toma, o rechaza con el error del núcleo. Los cuadros pedidos antes
   * de esta llamada se descartan.
   *
   * Va una a la vez: si llegan varias con otra en curso, solo se manda la última y las
   * de en medio se rechazan con «reemplazada». Así, al arrastrar, los workers no
   * acumulan cargas viejas.
   */
  cargar(json: string, toma: string, ancho: number, alto: number, fps: number, dibujar: number | null = null): Promise<Carga> {
    this.cancelar();
    this.enEspera?.rechazar(new Error('reemplazada'));
    this.enEspera = null;
    return new Promise<Carga>((resolver, rechazar) => {
      const lanzar = () => {
        const version = ++this.version;
        // Uno libre, si lo hay, para no esperar a que termine otro cuadro.
        const quien = this.libres.at(-1) ?? this.trabajadores[0];
        this.cargando = { version, quien, resolver, rechazar };
        for (const w of this.trabajadores) {
          this.enviar(w, { tipo: 'cargar', version, json, toma, ancho, alto, fps, dibujar: w === quien ? dibujar : null });
        }
      };
      if (this.cargando) this.enEspera = { lanzar, rechazar };
      else lanzar();
    });
  }

  /** Pide el cuadro `i`; resuelve con sus pixeles, o con null si se canceló o cambió el proyecto. */
  solicitar(i: number): Promise<Uint8ClampedArray<ArrayBuffer> | null> {
    return new Promise((resolver) => {
      this.cola.push({ i, version: this.version, resolver });
      this.despachar();
    });
  }

  /** Descarta los pedidos que aún no empiezan (al saltar a otro punto de la línea de tiempo). */
  cancelar() {
    for (const p of this.cola) p.resolver(null);
    this.cola = [];
  }

  /** Pedidos en cola o en curso. */
  pendientes(): number {
    return this.cola.length + this.ocupados.size;
  }

  private despachar() {
    while (this.libres.length && this.cola.length) {
      const w = this.libres.pop()!;
      const p = this.cola.shift()!;
      this.ocupados.set(w, p);
      this.enviar(w, { tipo: 'dibujar', version: p.version, i: p.i });
    }
  }

  private recibir(w: Worker, m: DelTrabajador) {
    if (m.tipo === 'cuadro') {
      const p = this.ocupados.get(w);
      this.ocupados.delete(w);
      this.libres.push(w);
      if (p) p.resolver(m.pixeles && m.version === this.version ? new Uint8ClampedArray(m.pixeles) : null);
      this.despachar();
      return;
    }
    const c = this.cargando;
    if (!c || m.version !== c.version || w !== c.quien) return;
    this.cargando = null;
    if (m.tipo === 'cargado') c.resolver({ cuadros: m.cuadros, pixeles: m.pixeles && new Uint8ClampedArray(m.pixeles) });
    else c.rechazar(new Error(m.mensaje));
    const sigue = this.enEspera;
    this.enEspera = null;
    sigue?.lanzar();
  }

  cerrar() {
    this.cancelar();
    for (const w of this.trabajadores) w.terminate();
  }
}
