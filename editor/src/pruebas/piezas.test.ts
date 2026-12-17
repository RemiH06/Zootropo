import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { centro, mascaraDe, masCercano, toca } from '../imagenes.ts';
import { Nucleo } from '../nucleo.ts';
import { agregarHumo, borrarKeyframe, cambiarToma, capa, fijarValor, keyframeEn, moverKeyframe, ponerKeyframe, proyectoVacio, valorActual } from '../operaciones.ts';
import { filasDe } from '../parametros.ts';
import { agregarMuneco, agregarPunto, borrarPunto, cambiarPieza, conVistaLibre, moverPieza, padresPosibles, ponerDetalle } from '../piezas.ts';
import type { Proyecto } from '../proyecto.ts';

const raiz = join(import.meta.dirname, '../../..');
let nucleo: Nucleo;
beforeAll(async () => {
  nucleo = await Nucleo.crear(readFileSync(join(raiz, 'target/wasm32-unknown-unknown/release/zootropo_wasm.wasm')));
});

const r = { escena: 0, toma: 0, capa: 0 };
const asset = (id: string, n = '0') => ({ id, ruta: `p/${id}.png`, hash: `sha256:${n.repeat(64)}` });
const importado = {
  assets: ['cola', 'cuerpo', 'cabeza', 'ojos'].map((id) => asset(id)),
  piezas: [
    { id: 'cola', fuente: 'cola', padre: 'cuerpo' },
    { id: 'cuerpo', fuente: 'cuerpo' },
    { id: 'cabeza', fuente: 'cabeza', padre: 'cuerpo' },
    { id: 'ojos', fuente: 'ojos', padre: 'cabeza', detalle: true },
  ],
};
const gato = () => agregarMuneco(proyectoVacio(), r, importado)[0];
const valido = (p: Proyecto) => nucleo.validar(JSON.stringify(p));
const ids = (p: Proyecto) => capa(p, r).volumen!.piezas.map((q) => q.id);

describe('muñecos', () => {
  it('importar da una capa válida, y otra versión del dibujo no choca con la primera', () => {
    const p = gato();
    valido(p);
    const otra = { ...importado, assets: importado.assets.map((a) => ({ ...a, hash: asset('', '1').hash })) };
    const [q, r2] = agregarMuneco(p, r, otra);
    valido(q);
    expect(r2.capa).toBe(1);
    expect(q.assets).toHaveLength(8);
    expect(capa(q, r2).volumen!.piezas[1]).toMatchObject({ id: 'cuerpo', fuente: 'cuerpo-2' });
    // La misma versión reusa los assets.
    expect(agregarMuneco(p, r, importado)[0].assets).toHaveLength(4);
    // Dos capas iguales de un mismo .ora son dos assets.
    const deOra = { ...importado, assets: importado.assets.map((a) => ({ ...a, ruta: 'gato.ora', capa: a.id })) };
    const [o] = agregarMuneco(proyectoVacio(), r, deOra);
    valido(o);
    expect(o.assets.map((a) => a.capa)).toEqual(['cola', 'cuerpo', 'cabeza', 'ojos']);
  });

  it('una pieza no se cose a sí misma, a sus hijas ni a un detalle', () => {
    const piezas = capa(gato(), r).volumen!.piezas;
    expect(padresPosibles(piezas, 'cuerpo')).toEqual([]);
    expect(padresPosibles(piezas, 'cabeza')).toEqual(['cola', 'cuerpo']);
  });

  it('el orden salta los detalles y se detiene en los extremos', () => {
    const p = gato();
    expect(ids(moverPieza(p, r, 'cuerpo', 1))).toEqual(['cola', 'cabeza', 'cuerpo', 'ojos']);
    expect(moverPieza(p, r, 'cabeza', 1)).toBe(p);
    expect(moverPieza(p, r, 'ojos', -1)).toBe(p);
  });

  it('volver detalle una pieza quita lo que un detalle no lleva', () => {
    let p = agregarPunto(gato(), r, 'cola', { x: 1, y: 1, altura: 5 });
    p = cambiarPieza(p, r, 'cola', { perfil: 'bisel', radio: 8, pivote: [1, 2] });
    p = fijarValor(p, r, 'rotacion', 10, 0, 'cola');
    valido(p);
    p = ponerDetalle(p, r, 'cola', true);
    valido(p);
    expect(capa(p, r).pistas.some((x) => x.pieza === 'cola')).toBe(false);
    valido(ponerDetalle(p, r, 'cola', false));
  });

  it('borrar el último punto quita la lista', () => {
    const p = agregarPunto(gato(), r, 'cuerpo', { x: 1, y: 1, altura: 5 });
    expect(JSON.stringify(borrarPunto(p, r, 'cuerpo', 0))).not.toContain('relieve');
  });

  it('la pista de una pieza no se mezcla con la de la capa', () => {
    let p = fijarValor(gato(), r, 'giro', 20, 1, 'cabeza');
    p = ponerKeyframe(p, r, 'giro', 3, 'cabeza');
    valido(p);
    const c = capa(p, r);
    expect(valorActual(c, 'giro', 1, 'cabeza')).toBe(20);
    expect(valorActual(c, 'giro', 0)).toBe(-30);
    expect(keyframeEn(c, 'giro', 1)).toBe(-1);
    const [movida, i] = moverKeyframe(p, r, 'giro', 1, 2, 'cabeza');
    expect(i).toBe(1);
    expect(capa(movida, r).pistas.map((x) => x.keyframes.at(-1)!.t)).toEqual([10, 2]);
    const sola = borrarKeyframe(borrarKeyframe(movida, r, 'giro', 0, 'cabeza'), r, 'giro', 0, 'cabeza');
    expect(capa(sola, r).pistas).toHaveLength(1);
    expect(valorActual(capa(sola, r), 'giro', 1, 'cabeza')).toBe(0);
  });

  it('al acortar la toma, el keyframe del final se va con ella', () => {
    const fin = (p: Proyecto) => capa(p, r).pistas.map((x) => x.keyframes.at(-1)!.t);
    const p = gato();
    expect(fin(p)).toEqual([10]);
    const corta = cambiarToma(p, r, { duracion: 2 });
    expect(fin(corta)).toEqual([2]);
    expect(fin(cambiarToma(corta, r, { duracion: 6 }))).toEqual([6]);
    // No si otro keyframe queda después del nuevo final, ni si no estaba en el final.
    const medio = ponerKeyframe(p, r, 'giro', 5);
    expect(fin(cambiarToma(medio, r, { duracion: 3 }))).toEqual([10]);
    expect(fin(cambiarToma(fijarValor(p, r, 'rotacion', 5, 4, 'cabeza'), r, { duracion: 8 }))).toEqual([8, 4]);
    expect(fin(cambiarToma(p, r, { id: 'otra' }))).toEqual([10]);
  });

  it('las filas ponen primero la pieza elegida y conservan las animadas', () => {
    const p = fijarValor(gato(), r, 'rotacion', 5, 0, 'cola');
    const filas = filasDe(capa(p, r), 'cabeza').map((a) => `${a.pieza ?? ''}:${a.parametro}`);
    expect(filas.slice(0, 7)).toEqual(['cabeza:rotacion', 'cabeza:giro', 'cabeza:inclinacion', 'cabeza:mueve_x', 'cabeza:mueve_y', 'cola:rotacion', ':giro']);
  });

  it('los parámetros de la luz se guardan en el muñeco', () => {
    const p = fijarValor(gato(), r, 'luz_azimut', 60, 0);
    valido(p);
    expect(capa(p, r).volumen!.luz_azimut).toBe(60);
  });

  it('la vista de revisión quita solo el giro de la capa', () => {
    const p = fijarValor(gato(), r, 'giro', 20, 1, 'cabeza');
    const q = conVistaLibre(p, r, 'muneco', { giro: 80, inclinacion: 5 });
    valido(q);
    expect(capa(q, r).volumen).toMatchObject({ giro: 80, inclinacion: 5 });
    expect(capa(q, r).pistas.map((x) => x.pieza)).toEqual(['cabeza']);
  });
});

describe('imágenes de la mesa', () => {
  // Una U de 5x4: el centro cae en el hueco.
  const u = ['1...1', '1...1', '1...1', '11111'].join('');
  const px = new Uint8ClampedArray([...u].flatMap((c) => (c === '1' ? [9, 9, 9, 255] : [0, 0, 0, 0])));
  const img = { url: '', ancho: 5, alto: 4, mascara: mascaraDe(px) };
  const q = { id: 'u', fuente: 'u', origen: [10, 20] as [number, number] };

  it('la máscara, el toque y el centro respetan el origen', () => {
    expect(toca(q, img, [10, 20])).toBe(true);
    expect(toca(q, img, [12, 21])).toBe(false);
    const c = centro(q, img)!;
    expect(c[0]).toBeCloseTo(12.5);
    expect(toca(q, img, c)).toBe(false);
    expect(toca(q, img, masCercano(q, img, c))).toBe(true);
  });

  it('una imagen opaca usa el color de la esquina como fondo', () => {
    const opaca = new Uint8ClampedArray([255, 255, 255, 255, 0, 0, 0, 255]);
    expect([...mascaraDe(opaca)]).toEqual([0, 1]);
  });
});

describe('humo y detalles que se apagan', () => {
  it('una columna nueva es válida, sus valores son los del núcleo y no repite semilla', () => {
    const [p, a] = agregarHumo(proyectoVacio(), r);
    const [q, b] = agregarHumo(p, r);
    valido(q);
    expect([capa(q, a).humo!.semilla, capa(q, b).humo!.semilla]).toEqual([0, 1]);
    expect(filasDe(capa(q, a)).map((f) => f.parametro)).toEqual(['escala', 'x', 'y', 'color']);
    valido(fijarValor(ponerKeyframe(q, a, 'x', 0), a, 'x', 0.3, 1));
  });

  it('un detalle se anima con «visible», en escalón, y la pierde al volverse pieza', () => {
    let p = gato();
    expect(valorActual(capa(p, r), 'visible', 0, 'ojos')).toBe(1);
    expect(filasDe(capa(p, r), 'ojos')[0]).toMatchObject({ parametro: 'visible', pieza: 'ojos' });
    p = fijarValor(ponerKeyframe(p, r, 'visible', 0, 'ojos'), r, 'visible', 0, 1, 'ojos');
    valido(p);
    expect(capa(p, r).pistas.find((x) => x.pieza === 'ojos')!.keyframes.map((k) => k.curva)).toEqual(['escalon', 'escalon']);
    const q = ponerDetalle(p, r, 'ojos', false);
    valido(q);
    expect(capa(q, r).pistas.some((x) => x.pieza === 'ojos')).toBe(false);
  });

  it('piezas y detalles se mueven con su pista, y un recorte se suelta si cambian de pieza', () => {
    let p = gato();
    for (const pieza of ['cabeza', 'ojos']) {
      expect(filasDe(capa(p, r), pieza).filter((f) => f.pieza).map((f) => f.parametro)).toEqual(expect.arrayContaining(['mueve_x', 'mueve_y']));
      expect(valorActual(capa(p, r), 'mueve_y', 0, pieza)).toBe(0);
      p = fijarValor(p, r, 'mueve_y', -12, 1, pieza);
      expect(valorActual(capa(p, r), 'mueve_y', 1, pieza)).toBe(-12);
    }
    valido(p);
    p = ponerDetalle(p, r, 'cola', true);
    p = cambiarPieza(p, r, 'cola', { padre: 'cabeza' });
    p = cambiarPieza(p, r, 'ojos', { recorte: 'cola' });
    valido(p);
    const recorte = (q: Proyecto) => capa(q, r).volumen!.piezas.find((x) => x.id === 'ojos')!.recorte;
    expect(recorte(p)).toBe('cola');
    const suelta = cambiarPieza(p, r, 'cola', { padre: 'cuerpo' });
    valido(suelta);
    expect(recorte(suelta)).toBeUndefined();
  });
});
