import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { aplicar, cerrarGrupo, deshacer, iniciar, rehacer } from '../historial.ts';
import { Nucleo } from '../nucleo.ts';
import {
  agregarAsset,
  agregarCapa,
  cambiarCapa,
  borrarKeyframe,
  capa,
  fijarValor,
  moverKeyframe,
  ponerKeyframe,
  proyectoVacio,
  valorActual,
} from '../operaciones.ts';
import { bezier, control, mezclarColor, type Proyecto, valorEn } from '../proyecto.ts';

const raiz = join(import.meta.dirname, '../../..');
let nucleo: Nucleo;
beforeAll(async () => {
  nucleo = await Nucleo.crear(readFileSync(join(raiz, 'target/wasm32-unknown-unknown/release/zootropo_wasm.wasm')));
});

const HASH = `sha256:${'0'.repeat(64)}`;
const r0 = { escena: 0, toma: 0, capa: 0 };

function conCorazon(): Proyecto {
  const [p, id] = agregarAsset(proyectoVacio(), { ruta: 'corazon.svg', hash: HASH }, 'Corazón.svg');
  // Sin las pistas con que nace la capa: las pruebas arman las suyas.
  const q = agregarCapa(p, { escena: 0, toma: 0 }, 'fourier', id)[0];
  return cambiarCapa(q, r0, (c) => ({ ...c, pistas: [] }));
}

describe('curvas', () => {
  // Los mismos valores que `pistas::curvas_en_cinco_puntos` (numpy, raíces de la cúbica).
  it('coinciden con las del núcleo en 5 puntos', () => {
    const casos: [Parameters<typeof control>[0], [number, number][]][] = [
      ['ease-in', [[0.1, 0.017026609651562948], [0.5, 0.31535681257253945], [0.9, 0.839427845762467]]],
      ['ease-out', [[0.25, 0.3781381308251095], [0.75, 0.9065353492811752]]],
      ['ease-in-out', [[0.25, 0.12916193104731982], [0.5, 0.5]]],
      [{ bezier: [0.25, 0.1, 0.25, 1] }, [[0.5, 0.8024033875848566], [0.9, 0.9943164774845562]]],
      [{ bezier: [0.3, -0.4, 0.7, 1.4] }, [[0.1, -0.05819265859652671], [0.9, 1.0581926585965262]]],
    ];
    for (const [curva, puntos] of casos) {
      for (const [u, y] of puntos) expect(Math.abs(bezier(control(curva)!, u) - y)).toBeLessThan(1e-6);
    }
  });

  it('valor de una pista con escalón, ease y color', () => {
    const pista = {
      parametro: 'avance' as const,
      keyframes: [
        { t: 1, valor: 0, curva: 'ease-in-out' as const },
        { t: 3, valor: 1, curva: 'escalon' as const },
        { t: 4, valor: 0.5, curva: 'lineal' as const },
      ],
    };
    expect(valorEn(pista, 0)).toBe(0);
    expect(valorEn(pista, 2)).toBeCloseTo(0.5, 12);
    expect(valorEn(pista, 3.5)).toBe(1);
    expect(valorEn(pista, 9)).toBe(0.5);
    expect(mezclarColor('#ff0000', '#0000ff', 0)).toBe('#ff0000');
    expect(mezclarColor('#ff0000', '#0000ff', 1)).toBe('#0000ff');
    // El mismo valor que `color::mitad_de_rojo_y_azul` en Rust (y que un cálculo aparte en Python).
    expect(mezclarColor('#ff0000', '#0000ff', 0.5)).toBe('#8c53a2');
  });
});

describe('historial (RF-16)', () => {
  it('20 acciones se deshacen y rehacen sin perder estado', () => {
    let h = iniciar(conCorazon());
    const estados = [h.presente];
    for (let i = 1; i <= 20; i++) {
      h = aplicar(h, fijarValor(h.presente, r0, 'grosor', i, 0));
      estados.push(h.presente);
    }
    for (let i = 19; i >= 0; i--) {
      h = deshacer(h);
      expect(h.presente).toBe(estados[i]);
    }
    expect(deshacer(h)).toBe(h);
    for (let i = 1; i <= 20; i++) {
      h = rehacer(h);
      expect(h.presente).toBe(estados[i]);
    }
    expect(capa(h.presente, r0).parametros.grosor).toBe(20);
  });

  it('un arrastre con la misma clave es un solo paso, y un cambio nuevo borra lo rehacible', () => {
    let h = iniciar(conCorazon());
    for (let i = 1; i <= 5; i++) h = aplicar(h, fijarValor(h.presente, r0, 'escala', i / 10, 0), 'arrastre');
    h = cerrarGrupo(h);
    h = aplicar(h, fijarValor(h.presente, r0, 'escala', 0.9, 0), 'arrastre');
    expect(h.pasado.length).toBe(2);
    h = deshacer(h);
    expect(capa(h.presente, r0).parametros.escala).toBe(0.5);
    h = aplicar(h, fijarValor(h.presente, r0, 'grosor', 7, 0));
    expect(h.futuro.length).toBe(0);
  });
});

describe('operaciones', () => {
  it('fijar un valor sin pista cambia el fijo; con pista crea o corrige el keyframe', () => {
    let p = fijarValor(conCorazon(), r0, 'grosor', 6, 2);
    expect(capa(p, r0).parametros.grosor).toBe(6);
    expect(capa(p, r0).pistas).toEqual([]);

    p = ponerKeyframe(p, r0, 'grosor', 0);
    p = fijarValor(p, r0, 'grosor', 2, 4);
    expect(capa(p, r0).pistas[0].keyframes.map((k) => [k.t, k.valor])).toEqual([
      [0, 6],
      [4, 2],
    ]);
    expect(valorActual(capa(p, r0), 'grosor', 2)).toBeCloseTo(4, 12);
    p = fijarValor(p, r0, 'grosor', 3, 4);
    expect(capa(p, r0).pistas[0].keyframes.length).toBe(2);
    nucleo.validar(JSON.stringify(p));
  });

  it('mover respeta el orden y no encima un keyframe sobre otro', () => {
    let p = ponerKeyframe(conCorazon(), r0, 'avance', 0);
    p = fijarValor(p, r0, 'avance', 0, 6);
    let i: number;
    [p, i] = moverKeyframe(p, r0, 'avance', 0, 8);
    expect(i).toBe(1);
    expect(capa(p, r0).pistas[0].keyframes.map((k) => k.t)).toEqual([6, 8]);
    const antes = p;
    [p, i] = moverKeyframe(p, r0, 'avance', 1, 6);
    expect(p).toBe(antes);
    [p] = moverKeyframe(p, r0, 'avance', 1, 99);
    expect(capa(p, r0).pistas[0].keyframes[1].t).toBe(10);
    nucleo.validar(JSON.stringify(p));
  });

  it('borrar el último keyframe quita la pista', () => {
    let p = ponerKeyframe(conCorazon(), r0, 'rotacion', 1);
    p = borrarKeyframe(p, r0, 'rotacion', 0);
    expect(capa(p, r0).pistas).toEqual([]);
  });

  it('el núcleo rechaza lo inválido con su mensaje', () => {
    const p = fijarValor(conCorazon(), r0, 'terminos', 5000, 0);
    expect(() => nucleo.validar(JSON.stringify(p))).toThrow(/terminos/);
    const color = ponerKeyframe(conCorazon(), r0, 'color', 0);
    nucleo.validar(JSON.stringify(color));
    expect(valorActual(capa(color, r0), 'color', 0)).toBe('#f2ead8');
  });

  it('un asset repetido no se agrega dos veces y los ids no chocan', () => {
    const [p, a] = agregarAsset(proyectoVacio(), { ruta: 'x/corazon.svg', hash: HASH }, 'corazon.svg');
    const [q, b] = agregarAsset(p, { ruta: 'x/corazon.svg', hash: HASH }, 'corazon.svg');
    const [, c] = agregarAsset(q, { ruta: 'y/corazon.svg', hash: HASH }, 'corazon.svg');
    expect([a, b, c]).toEqual(['corazon', 'corazon', 'corazon-2']);
  });
});

describe('capa nueva', () => {
  it('nace moviéndose, como la de `zootropo nuevo`, y con vectorización si es foto', () => {
    let p = proyectoVacio();
    let a: string;
    let b: string;
    [p, a] = agregarAsset(p, { ruta: 'yo-1.jpg', hash: HASH }, 'yo-1.jpg');
    [p, b] = agregarAsset(p, { ruta: 'yo-2.jpg', hash: HASH }, 'yo-2.jpg');
    const c = capa(agregarCapa(p, { escena: 0, toma: 0 }, 'morph', a, [b])[0], r0);
    const tiempos = (parametro: string) => c.pistas.find((x) => x.parametro === parametro)!.keyframes.map((k) => [k.t, k.valor]);
    // Toma de 10 s: dibuja la primera hasta 3 s y se transforma de 4.4 a 8.6 s.
    expect(tiempos('avance')).toEqual([[0, 0], [3, 1]]);
    expect(tiempos('forma')).toEqual([[4.4, 0], [8.6, 1]]);
    expect(c.vectorizacion?.modo).toBe('regiones');
    // La capa de un .ora es un PNG: también se vectoriza.
    const [q, d] = agregarAsset(proyectoVacio(), { ruta: 'yo.ora', capa: 'cara', hash: HASH }, 'cara');
    expect(capa(agregarCapa(q, { escena: 0, toma: 0 }, 'fourier', d, [])[0], r0).vectorizacion?.modo).toBe('regiones');
    expect(c.parametros.relleno).toBe(1);
    expect(() => nucleo.validar(JSON.stringify(agregarCapa(p, { escena: 0, toma: 0 }, 'morph', a, [b])[0]))).not.toThrow();
  });
});
