import { type Editor } from './App.tsx';
import { CampoColor, CampoNumero, CampoTexto } from './Campos.tsx';
import { CamposAnimables } from './CamposAnimables.tsx';
import { type RutaCapa, cambiarCapa, capa as capaDe } from './operaciones.ts';
import { animablesDe } from './parametros.ts';
import type { ParametrosHumo } from './proyecto.ts';

type Numerico = { [K in keyof ParametrosHumo]: ParametrosHumo[K] extends number ? K : never }[keyof ParametrosHumo];

/** [campo, etiqueta, paso, mínimo, máximo]. Las medidas van en alturas de la columna. */
const FORMA: [Numerico, string, number, number?, number?][] = [
  ['ritmo', 'Bocanadas/s', 0.5, 0.1, 240],
  ['vida', 'Vida (s)', 0.5, 0.1, 120],
  ['radio', 'Radio al salir', 0.005, 0.001, 1],
  ['crecimiento', 'Crecimiento', 0.2, 0.1, 50],
  ['ancho', 'Ancho de la boca', 0.01, 0, 10],
  ['viento', 'Viento', 0.05, -10, 10],
  ['turbulencia', 'Turbulencia', 0.02, 0, 10],
];
const DIBUJO: [Numerico, string, number, number?, number?][] = [
  ['suavidad', 'Orilla difusa', 0.05, 0, 1],
  ['opacidad', 'Opacidad', 0.05, 0, 1],
  ['cadencia', 'Dibujos/s', 1, 1, 240],
  ['luz_azimut', 'Luz, azimut', 5],
  ['luz_altura', 'Luz, altura', 5],
  ['semilla', 'Semilla', 1, 0, 4294967295],
];

/** Una columna de humo: de dónde sale, cómo se mueve y cómo se pinta. */
export function SeccionHumo({ editor, r }: { editor: Editor; r: RutaCapa }) {
  const { proyecto, cambiar, soltar, tiempo } = editor;
  const capa = capaDe(proyecto, r);
  const h = capa.humo!;
  const poner = (cambios: Partial<ParametrosHumo>) =>
    cambiar(
      cambiarCapa(proyecto, r, (c) => ({ ...c, humo: { ...h, ...cambios } })),
      `humo:${capa.id}:${Object.keys(cambios)[0]}`,
    );
  const campos = (lista: typeof FORMA) =>
    lista.map(([k, etiqueta, paso, min, max]) => (
      <CampoNumero
        key={k}
        etiqueta={etiqueta}
        valor={h[k]}
        paso={paso}
        min={min}
        max={max}
        onCambio={(v) => poner({ [k]: k === 'cadencia' || k === 'semilla' ? Math.round(v) : v })}
        onSoltar={soltar}
      />
    ));
  return (
    <section className="seccion" aria-label="Capa">
      <h2>Humo</h2>
      <CampoTexto
        etiqueta="Id"
        valor={capa.id}
        onCambio={(id) => cambiar(cambiarCapa(proyecto, r, (c) => ({ ...c, id })))}
      />
      <h3>Animables · en {tiempo.toFixed(2)} s</h3>
      <CamposAnimables editor={editor} r={r} lista={animablesDe(capa)} />
      <h3>Columna</h3>
      {campos(FORMA)}
      <h3>Dibujo</h3>
      {campos(DIBUJO)}
      <CampoColor etiqueta="Sombra" valor={h.sombra} onCambio={(sombra) => poner({ sombra })} onSoltar={soltar} />
    </section>
  );
}
