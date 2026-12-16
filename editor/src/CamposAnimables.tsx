import type { Editor } from './App.tsx';
import { CampoColor, CampoNumero } from './Campos.tsx';
import { BotonIcono } from './iconos.tsx';
import {
  type RutaCapa,
  borrarKeyframe,
  capa as capaDe,
  fijarValor,
  keyframeEn,
  ponerKeyframe,
  valorActual,
} from './operaciones.ts';
import { type Animable, esPistaDe, nombreDe } from './parametros.ts';

/** Un campo por parámetro animable, cada uno con su botón de keyframe. */
export function CamposAnimables({ editor, r, lista }: { editor: Editor; r: RutaCapa; lista: Animable[] }) {
  const { proyecto, cambiar, soltar, tiempo, setSel, sel } = editor;
  const capa = capaDe(proyecto, r);
  return lista.map((a) => {
    const animado = capa.pistas.some((x) => esPistaDe(x, a));
    const actual = valorActual(capa, a.parametro, tiempo, a.pieza);
    const i = keyframeEn(capa, a.parametro, tiempo, a.pieza);
    const poner = (v: number | string) =>
      cambiar(
        fijarValor(proyecto, r, a.parametro, v, tiempo, a.pieza),
        `campo:${capa.id}:${a.pieza ?? ''}:${a.parametro}`,
      );
    const boton =
      i >= 0 ? (
        <BotonIcono
          icono="quitarClave"
          etiqueta={`Quitar el keyframe de ${nombreDe(a)} en este cuadro`}
          presionado
          onClick={() => cambiar(borrarKeyframe(proyecto, r, a.parametro, i, a.pieza))}
        />
      ) : (
        <BotonIcono
          icono="clave"
          etiqueta={`${animado ? 'Agregar' : 'Animar'} ${nombreDe(a)}: keyframe en este cuadro`}
          onClick={() => {
            const q = ponerKeyframe(proyecto, r, a.parametro, tiempo, a.pieza);
            const indice = keyframeEn(capaDe(q, r), a.parametro, tiempo, a.pieza);
            if (cambiar(q)) setSel({ ...sel, keyframe: { parametro: a.parametro, pieza: a.pieza, indice } });
          }}
        />
      );
    const comunes = { etiqueta: a.etiqueta, animado, onSoltar: soltar, extra: boton, onCambio: poner };
    return a.parametro === 'color' ? (
      <CampoColor key={a.parametro} {...comunes} valor={String(actual)} />
    ) : (
      <CampoNumero key={a.parametro} {...comunes} valor={Number(actual)} paso={a.paso} min={a.min} max={a.max} />
    );
  });
}
