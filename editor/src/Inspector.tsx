import { type Editor, type Seleccion, rutaCapa } from './App.tsx';
import { CampoCasilla, CampoColor, CampoNumero, CampoOpciones, CampoTexto } from './Campos.tsx';
import { CamposAnimables } from './CamposAnimables.tsx';
import { EditorCurva } from './EditorCurva.tsx';
import { BotonIcono } from './iconos.tsx';
import {
  type RutaCapa,
  borrarKeyframe,
  cambiarCapa,
  conVectorizacionAlDia,
  cambiarKeyframe,
  cambiarProyecto,
  cambiarToma,
  capa as capaDe,
  moverKeyframe,
  renombrarEscena,
  toma as tomaDe,
} from './operaciones.ts';
import { SeccionHumo } from './InspectorHumo.tsx';
import { SeccionMuneco, SeccionPieza } from './InspectorVolumen.tsx';
import { animablesDe, esPistaDe } from './parametros.ts';
import type { Capa, Parametro, ParametrosVectorizacion } from './proyecto.ts';

/** Parámetros cuyo nombre en el formato no se lee bien en un título. */
const NOMBRES: Partial<Record<Parametro, string>> = {
  rotacion: 'rotación',
  inclinacion: 'inclinación',
  luz_azimut: 'azimut de la luz',
  luz_altura: 'altura de la luz',
};

/** Tiempo en el cuadro más cercano. */
function alCuadro(t: number, fps: number) {
  return Math.round(t * fps) / fps;
}

export function Inspector({ editor }: { editor: Editor }) {
  const { proyecto, sel } = editor;
  const rc = rutaCapa(sel);
  const pieza = rc && capaDe(proyecto, rc).volumen?.piezas.find((q) => q.id === sel.pieza);
  return (
    <aside className="inspector" aria-label="Inspector">
      {rc && sel.keyframe && <SeccionKeyframe editor={editor} r={rc} sel={sel} />}
      {rc && pieza && <SeccionPieza editor={editor} r={rc} q={pieza} />}
      {rc &&
        (capaDe(proyecto, rc).volumen ? (
          <SeccionMuneco editor={editor} r={rc} />
        ) : capaDe(proyecto, rc).humo ? (
          <SeccionHumo editor={editor} r={rc} />
        ) : capaDe(proyecto, rc).dunas ? (
          <section className="seccion">
            <p className="vacio">Este desierto se edita en el archivo .zoo.json, en el bloque «dunas».</p>
          </section>
        ) : (
          <SeccionCapa editor={editor} r={rc} />
        ))}
      <SeccionToma editor={editor} />
      <SeccionProyecto editor={editor} />
      {!proyecto.assets.length && (
        <section className="seccion">
          <p className="vacio">
            Para empezar: guarda el proyecto, y agrega una figura y una capa o importa un personaje por capas con el
            botón «+ muñeco». Cada parámetro tiene un botón de
            keyframe que lo anima desde el cuadro actual.
          </p>
        </section>
      )}
    </aside>
  );
}

function SeccionKeyframe({ editor, r, sel }: { editor: Editor; r: RutaCapa; sel: Seleccion }) {
  const { proyecto, cambiar, soltar, setSel } = editor;
  const { parametro, indice, pieza } = sel.keyframe!;
  const capa = capaDe(proyecto, r);
  const pista = capa.pistas.find((p) => esPistaDe(p, { parametro, pieza }))!;
  const k = pista.keyframes[indice];
  const ultimo = indice === pista.keyframes.length - 1;
  const grupo = `kf:${capa.id}:${pieza ?? ''}:${parametro}`;
  return (
    <section className="seccion" aria-label="Keyframe">
      <h2>
        Keyframe de {NOMBRES[parametro] ?? parametro}
        {pieza && ` de ${pieza}`}
        <BotonIcono
          icono="borrar"
          etiqueta="Borrar keyframe"
          atajo="Supr"
          onClick={() => {
            if (cambiar(borrarKeyframe(proyecto, r, parametro, indice, pieza))) setSel({ ...sel, keyframe: null });
          }}
        />
      </h2>
      <CampoNumero
        etiqueta="Segundo"
        valor={k.t}
        paso={1 / proyecto.fps}
        min={0}
        onCambio={(t) => {
          const [p, i] = moverKeyframe(proyecto, r, parametro, indice, alCuadro(t, proyecto.fps), pieza);
          if (p !== proyecto && cambiar(p, `${grupo}:t`)) {
            setSel({ ...sel, keyframe: { parametro, pieza, indice: i } });
            editor.setTiempo(alCuadro(t, proyecto.fps));
          }
        }}
        onSoltar={soltar}
      />
      {typeof k.valor === 'string' ? (
        <CampoColor
          etiqueta="Valor"
          valor={k.valor}
          conAlfa
          onCambio={(v) => cambiar(cambiarKeyframe(proyecto, r, parametro, indice, { valor: v }, pieza), `${grupo}:v`)}
          onSoltar={soltar}
        />
      ) : (
        <CampoNumero
          etiqueta="Valor"
          valor={k.valor}
          onCambio={(v) => cambiar(cambiarKeyframe(proyecto, r, parametro, indice, { valor: v }, pieza), `${grupo}:v`)}
          onSoltar={soltar}
        />
      )}
      {ultimo ? (
        <p className="sub">Es el último keyframe: su curva no se usa hasta que haya otro después.</p>
      ) : (
        <EditorCurva
          curva={k.curva}
          onCambio={(c) => cambiar(cambiarKeyframe(proyecto, r, parametro, indice, { curva: c }, pieza), `${grupo}:c`)}
          onSoltar={soltar}
        />
      )}
    </section>
  );
}

function SeccionCapa({ editor, r }: { editor: Editor; r: RutaCapa }) {
  const { proyecto, cambiar, soltar, tiempo } = editor;
  const capa = capaDe(proyecto, r);
  const p = capa.parametros;
  const cambiarC = (f: (c: Capa) => Capa) => cambiar(cambiarCapa(proyecto, r, (c) => conVectorizacionAlDia(proyecto, f(c))));
  const opcionesAssets = proyecto.assets.map((a) => ({ valor: a.id, etiqueta: a.id }));

  return (
    <section className="seccion" aria-label="Capa">
      <h2>{capa.tipo === 'morph' ? 'Capa de morphing' : 'Capa de epiciclos'}</h2>
      <CampoTexto etiqueta="Id" valor={capa.id} onCambio={(id) => cambiarC((c) => ({ ...c, id }))} />
      <CampoOpciones
        etiqueta={capa.tipo === 'morph' ? 'Primera forma' : 'Figura'}
        valor={capa.fuente ?? ''}
        opciones={opcionesAssets}
        onCambio={(fuente) => cambiarC((c) => ({ ...c, fuente }))}
      />
      {capa.tipo === 'morph' &&
        (capa.destinos ?? []).map((d, i) => (
          <CampoOpciones
            key={i}
            etiqueta={`Forma ${i + 2}`}
            valor={d}
            opciones={opcionesAssets}
            onCambio={(nuevo) => cambiarC((c) => ({ ...c, destinos: c.destinos!.map((x, j) => (j === i ? nuevo : x)) }))}
          />
        ))}
      {capa.tipo === 'morph' && (
        <div className="presets">
          <button
            type="button"
            className="boton"
            onClick={() => cambiarC((c) => ({ ...c, destinos: [...(c.destinos ?? []), c.destinos?.at(-1) ?? c.fuente!] }))}
          >
            Agregar forma
          </button>
          <button
            type="button"
            className="boton"
            disabled={(capa.destinos?.length ?? 0) <= 1}
            onClick={() =>
              cambiarC((c) => {
                const destinos = c.destinos!.slice(0, -1);
                // Si `forma` pasaba del nuevo último destino, se queda en él.
                return { ...c, destinos, parametros: { ...c.parametros, forma: Math.min(c.parametros.forma ?? 0, destinos.length) } };
              })
            }
          >
            Quitar la última
          </button>
        </div>
      )}

      <h3>Animables · en {tiempo.toFixed(2)} s</h3>
      <CamposAnimables editor={editor} r={r} lista={animablesDe(capa)} />

      <h3>Trazo</h3>
      <CampoNumero
        etiqueta="Muestras"
        valor={p.muestras}
        paso={2}
        min={4}
        onCambio={(v) => cambiarC((c) => ({ ...c, parametros: { ...c.parametros, muestras: Math.round(v / 2) * 2 } }))}
        onSoltar={soltar}
      />
      <CampoOpciones
        etiqueta="Orden"
        valor={p.orden ?? 'simultaneo'}
        opciones={[
          { valor: 'simultaneo', etiqueta: 'Todos a la vez' },
          { valor: 'secuencial', etiqueta: 'Uno tras otro' },
        ]}
        onCambio={(orden) => cambiarC((c) => ({ ...c, parametros: { ...c.parametros, orden } }))}
      />
      <CampoCasilla
        etiqueta="Colores propios"
        valor={p.colores_originales ?? false}
        onCambio={(v) => cambiarC((c) => ({ ...c, parametros: { ...c.parametros, colores_originales: v } }))}
      />
      <CampoCasilla
        etiqueta="Epiciclos"
        valor={p.epiciclos}
        onCambio={(v) => cambiarC((c) => ({ ...c, parametros: { ...c.parametros, epiciclos: v } }))}
      />
      <CampoColor
        etiqueta="Color de epiciclos"
        valor={p.color_epiciclos}
        conAlfa
        onCambio={(v) => cambiar(cambiarCapa(proyecto, r, (c) => ({ ...c, parametros: { ...c.parametros, color_epiciclos: v } })), `campo:${capa.id}:ce`)}
        onSoltar={soltar}
      />
      {capa.vectorizacion && <SeccionVectorizacion editor={editor} r={r} v={capa.vectorizacion} />}
    </section>
  );
}

function SeccionVectorizacion({ editor, r, v }: { editor: Editor; r: RutaCapa; v: ParametrosVectorizacion }) {
  const { proyecto, cambiar, soltar } = editor;
  const capa = capaDe(proyecto, r);
  const poner = (cambios: Partial<ParametrosVectorizacion>, grupo?: string) =>
    cambiar(cambiarCapa(proyecto, r, (c) => ({ ...c, vectorizacion: { ...v, ...cambios } })), grupo);
  return (
    <>
      <h3>Vectorización</h3>
      <CampoOpciones
        etiqueta="Modo"
        valor={v.modo}
        opciones={[
          { valor: 'regiones', etiqueta: 'Regiones de color' },
          { valor: 'linea', etiqueta: 'Dibujo de línea' },
        ]}
        onCambio={(modo) => poner({ modo })}
      />
      {v.modo === 'regiones' ? (
        <CampoNumero etiqueta="Colores" valor={v.colores} paso={1} min={2} max={16} onCambio={(colores) => poner({ colores: Math.round(colores) }, `vec:${capa.id}:c`)} onSoltar={soltar} />
      ) : (
        <CampoNumero etiqueta="Umbral" valor={v.umbral} paso={0.05} min={0} max={1} onCambio={(umbral) => poner({ umbral }, `vec:${capa.id}:u`)} onSoltar={soltar} />
      )}
      <CampoNumero etiqueta="Tolerancia" valor={v.tolerancia} paso={0.1} min={0} onCambio={(tolerancia) => poner({ tolerancia }, `vec:${capa.id}:t`)} onSoltar={soltar} />
      <CampoNumero etiqueta="Área mínima" valor={v.area_minima} paso={1} min={1} onCambio={(a) => poner({ area_minima: Math.round(a) }, `vec:${capa.id}:a`)} onSoltar={soltar} />
      {v.modo === 'regiones' && (
        <CampoCasilla etiqueta="Sin fondo" valor={v.omitir_fondo} onCambio={(omitir_fondo) => poner({ omitir_fondo })} />
      )}
    </>
  );
}

function SeccionToma({ editor }: { editor: Editor }) {
  const { proyecto, sel, cambiar, soltar } = editor;
  const toma = tomaDe(proyecto, sel);
  const escena = proyecto.escenas[sel.escena];
  return (
    <section className="seccion" aria-label="Toma">
      <h2>Toma</h2>
      <CampoTexto etiqueta="Escena" valor={escena.nombre} onCambio={(n) => cambiar(renombrarEscena(proyecto, sel.escena, n))} />
      <CampoTexto etiqueta="Id" valor={toma.id} onCambio={(id) => cambiar(cambiarToma(proyecto, sel, { id }))} />
      <CampoNumero
        etiqueta="Duración (s)"
        valor={toma.duracion}
        paso={0.5}
        min={0.1}
        onCambio={(duracion) => cambiar(cambiarToma(proyecto, sel, { duracion }), `toma:${toma.id}:d`)}
        onSoltar={soltar}
      />
    </section>
  );
}

function SeccionProyecto({ editor }: { editor: Editor }) {
  const { proyecto, cambiar, soltar } = editor;
  return (
    <section className="seccion" aria-label="Proyecto">
      <h2>Proyecto</h2>
      <CampoNumero
        etiqueta="Ancho"
        valor={proyecto.resolucion[0]}
        paso={2}
        min={16}
        onCambio={(a) => cambiar(cambiarProyecto(proyecto, { resolucion: [Math.round(a), proyecto.resolucion[1]] }), 'proy:w')}
        onSoltar={soltar}
      />
      <CampoNumero
        etiqueta="Alto"
        valor={proyecto.resolucion[1]}
        paso={2}
        min={16}
        onCambio={(h) => cambiar(cambiarProyecto(proyecto, { resolucion: [proyecto.resolucion[0], Math.round(h)] }), 'proy:h')}
        onSoltar={soltar}
      />
      <CampoNumero
        etiqueta="Cuadros/s"
        valor={proyecto.fps}
        paso={1}
        min={1}
        max={240}
        onCambio={(fps) => cambiar(cambiarProyecto(proyecto, { fps: Math.round(fps) }), 'proy:fps')}
        onSoltar={soltar}
      />
      <CampoColor etiqueta="Fondo" valor={proyecto.fondo} onCambio={(fondo) => cambiar(cambiarProyecto(proyecto, { fondo }), 'proy:fondo')} onSoltar={soltar} />
    </section>
  );
}
