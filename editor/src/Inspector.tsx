import { type Editor, type Seleccion, rutaCapa } from './App.tsx';
import { CampoCasilla, CampoColor, CampoNumero, CampoOpciones, CampoTexto } from './Campos.tsx';
import { EditorCurva } from './EditorCurva.tsx';
import { BotonIcono } from './iconos.tsx';
import {
  type RutaCapa,
  borrarKeyframe,
  cambiarCapa,
  cambiarKeyframe,
  cambiarProyecto,
  cambiarToma,
  capa as capaDe,
  fijarValor,
  keyframeEn,
  moverKeyframe,
  ponerKeyframe,
  renombrarEscena,
  toma as tomaDe,
  valorActual,
} from './operaciones.ts';
import { type Animable, animablesDe } from './parametros.ts';
import type { Capa, ParametrosVectorizacion, Proyecto } from './proyecto.ts';

const VECTORIZACION: ParametrosVectorizacion = {
  modo: 'regiones',
  colores: 8,
  umbral: 0.5,
  tolerancia: 1,
  area_minima: 16,
  omitir_fondo: true,
};

function esRaster(p: Proyecto, id: string): boolean {
  return /\.(png|jpe?g)$/i.test(p.assets.find((a) => a.id === id)?.ruta ?? '');
}

/** La vectorización es obligatoria si la capa usa un PNG o JPG y prohibida si no. */
function conVectorizacionAlDia(p: Proyecto, c: Capa): Capa {
  const raster = [c.fuente, ...(c.destinos ?? [])].some((id) => esRaster(p, id));
  if (raster && !c.vectorizacion) return { ...c, vectorizacion: VECTORIZACION };
  if (!raster && c.vectorizacion) {
    const { vectorizacion: _, ...resto } = c;
    return resto;
  }
  return c;
}

/** Tiempo en el cuadro más cercano. */
function alCuadro(t: number, fps: number) {
  return Math.round(t * fps) / fps;
}

export function Inspector({ editor }: { editor: Editor }) {
  const { proyecto, sel } = editor;
  const rc = rutaCapa(sel);
  return (
    <aside className="inspector" aria-label="Inspector">
      {rc && sel.keyframe && <SeccionKeyframe editor={editor} r={rc} sel={sel} />}
      {rc && <SeccionCapa editor={editor} r={rc} />}
      <SeccionToma editor={editor} />
      <SeccionProyecto editor={editor} />
      {!proyecto.assets.length && (
        <section className="seccion">
          <p className="vacio">
            Para empezar: guarda el proyecto, agrega una figura y una capa. Cada parámetro tiene un botón de
            keyframe que lo anima desde el cuadro actual.
          </p>
        </section>
      )}
    </aside>
  );
}

function SeccionKeyframe({ editor, r, sel }: { editor: Editor; r: RutaCapa; sel: Seleccion }) {
  const { proyecto, cambiar, soltar, setSel } = editor;
  const { parametro, indice } = sel.keyframe!;
  const capa = capaDe(proyecto, r);
  const pista = capa.pistas.find((p) => p.parametro === parametro)!;
  const k = pista.keyframes[indice];
  const ultimo = indice === pista.keyframes.length - 1;
  const grupo = `kf:${capa.id}:${parametro}`;
  return (
    <section className="seccion" aria-label="Keyframe">
      <h2>
        Keyframe de {parametro}
        <BotonIcono
          icono="borrar"
          etiqueta="Borrar keyframe"
          atajo="Supr"
          onClick={() => {
            if (cambiar(borrarKeyframe(proyecto, r, parametro, indice))) setSel({ ...sel, keyframe: null });
          }}
        />
      </h2>
      <CampoNumero
        etiqueta="Segundo"
        valor={k.t}
        paso={1 / proyecto.fps}
        min={0}
        onCambio={(t) => {
          const [p, i] = moverKeyframe(proyecto, r, parametro, indice, alCuadro(t, proyecto.fps));
          if (p !== proyecto && cambiar(p, `${grupo}:t`)) {
            setSel({ ...sel, keyframe: { parametro, indice: i } });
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
          onCambio={(v) => cambiar(cambiarKeyframe(proyecto, r, parametro, indice, { valor: v }), `${grupo}:v`)}
          onSoltar={soltar}
        />
      ) : (
        <CampoNumero
          etiqueta="Valor"
          valor={k.valor}
          onCambio={(v) => cambiar(cambiarKeyframe(proyecto, r, parametro, indice, { valor: v }), `${grupo}:v`)}
          onSoltar={soltar}
        />
      )}
      {ultimo ? (
        <p className="sub">Es el último keyframe: su curva no se usa hasta que haya otro después.</p>
      ) : (
        <EditorCurva
          curva={k.curva}
          onCambio={(c) => cambiar(cambiarKeyframe(proyecto, r, parametro, indice, { curva: c }), `${grupo}:c`)}
          onSoltar={soltar}
        />
      )}
    </section>
  );
}

function SeccionCapa({ editor, r }: { editor: Editor; r: RutaCapa }) {
  const { proyecto, cambiar, soltar, tiempo, setSel, sel } = editor;
  const capa = capaDe(proyecto, r);
  const p = capa.parametros;
  const cambiarC = (f: (c: Capa) => Capa) => cambiar(cambiarCapa(proyecto, r, (c) => conVectorizacionAlDia(proyecto, f(c))));
  const opcionesAssets = proyecto.assets.map((a) => ({ valor: a.id, etiqueta: a.id }));

  const botonClave = (a: Animable) => {
    const i = keyframeEn(capa, a.parametro, tiempo);
    const tienePista = capa.pistas.some((x) => x.parametro === a.parametro);
    return i >= 0 ? (
      <BotonIcono
        icono="quitarClave"
        etiqueta={`Quitar el keyframe de ${a.etiqueta.toLowerCase()} en este cuadro`}
        presionado
        onClick={() => cambiar(borrarKeyframe(proyecto, r, a.parametro, i))}
      />
    ) : (
      <BotonIcono
        icono="clave"
        etiqueta={`${tienePista ? 'Agregar' : 'Animar'} ${a.etiqueta.toLowerCase()}: keyframe en este cuadro`}
        onClick={() => {
          const q = ponerKeyframe(proyecto, r, a.parametro, tiempo);
          if (cambiar(q)) setSel({ ...sel, keyframe: { parametro: a.parametro, indice: keyframeEn(capaDe(q, r), a.parametro, tiempo) } });
        }}
      />
    );
  };

  return (
    <section className="seccion" aria-label="Capa">
      <h2>{capa.tipo === 'morph' ? 'Capa de morphing' : 'Capa de epiciclos'}</h2>
      <CampoTexto etiqueta="Id" valor={capa.id} onCambio={(id) => cambiarC((c) => ({ ...c, id }))} />
      <CampoOpciones
        etiqueta={capa.tipo === 'morph' ? 'Primera forma' : 'Figura'}
        valor={capa.fuente}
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
            onClick={() => cambiarC((c) => ({ ...c, destinos: [...(c.destinos ?? []), c.destinos?.at(-1) ?? c.fuente] }))}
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

      <h2 style={{ marginTop: 12 }}>Animables · en {tiempo.toFixed(2)} s</h2>
      {animablesDe(capa).map((a) => {
        const animado = capa.pistas.some((x) => x.parametro === a.parametro);
        const actual = valorActual(capa, a.parametro, tiempo);
        const grupo = `campo:${capa.id}:${a.parametro}`;
        return a.parametro === 'color' ? (
          <CampoColor
            key={a.parametro}
            etiqueta={a.etiqueta}
            valor={String(actual)}
            animado={animado}
            onCambio={(v) => cambiar(fijarValor(proyecto, r, a.parametro, v, tiempo), grupo)}
            onSoltar={soltar}
            extra={botonClave(a)}
          />
        ) : (
          <CampoNumero
            key={a.parametro}
            etiqueta={a.etiqueta}
            valor={Number(actual)}
            paso={a.paso}
            min={a.min}
            max={a.max}
            animado={animado}
            onCambio={(v) => cambiar(fijarValor(proyecto, r, a.parametro, v, tiempo), grupo)}
            onSoltar={soltar}
            extra={botonClave(a)}
          />
        );
      })}

      <h2 style={{ marginTop: 12 }}>Trazo</h2>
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
      <h2 style={{ marginTop: 12 }}>Vectorización</h2>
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
