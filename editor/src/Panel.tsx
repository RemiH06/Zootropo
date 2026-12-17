import { type Editor, rutaCapa } from './App.tsx';
import { BotonIcono } from './iconos.tsx';
import { agregarCapa, agregarEscena, agregarHumo, agregarToma, borrarCapa, moverCapa, toma as tomaDe } from './operaciones.ts';
import { moverPieza } from './piezas.ts';
import type { Capa } from './proyecto.ts';

function descripcion(c: Capa): string {
  if (c.humo) return 'humo';
  if (c.dunas) return 'dunas';
  if (c.volumen) return `${c.volumen.piezas.length} piezas`;
  return c.tipo === 'morph' ? `morph ${c.fuente} → ${c.destinos?.join(' → ')}` : (c.fuente ?? '');
}

/** Figuras del proyecto, escenas con sus tomas y capas de la toma elegida. */
export function Panel({ editor }: { editor: Editor }) {
  const { proyecto, sel, setSel, cambiar } = editor;
  const toma = tomaDe(proyecto, sel);
  const rc = rutaCapa(sel);
  const elegida = rc && toma.capas[rc.capa];
  const piezas = elegida?.volumen?.piezas;

  const nuevaCapa = async (tipo: 'fourier' | 'morph') => {
    let p = proyecto;
    let fuente = p.assets[0]?.id;
    if (!fuente) {
      const agregado = await editor.agregarAsset();
      if (!agregado) return;
      p = agregado.proyecto;
      fuente = agregado.id;
    }
    // Un morph empieza yendo a la segunda figura si la hay; si no, a sí misma.
    const destinos = tipo === 'morph' ? [p.assets[1]?.id ?? fuente] : [];
    const [q, r] = agregarCapa(p, sel, tipo, fuente, destinos);
    if (cambiar(q)) setSel({ ...r, keyframe: null });
  };

  return (
    <nav className="panel" aria-label="Proyecto">
      <section className="seccion">
        <h2>
          Figuras
          <BotonIcono icono="mas" etiqueta="Agregar figura (SVG, PNG o JPG)" atajo="Ctrl+I" onClick={() => void editor.agregarAsset()} />
        </h2>
        {proyecto.assets.length === 0 ? (
          <p className="vacio">Sin figuras. Agrega un SVG, PNG o JPG.</p>
        ) : (
          <ul className="lista">
            {proyecto.assets.map((a) => (
              <li key={a.id} title={a.ruta}>
                <span className="item" style={{ cursor: 'default' }}>
                  {a.id} <span className="sub">{a.ruta.split('/').at(-1)}{a.capa && ` · ${a.capa}`}</span>
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="seccion">
        <h2>
          Escenas y tomas
          <BotonIcono
            icono="escena"
            etiqueta="Agregar escena"
            onClick={() => {
              const [p, r] = agregarEscena(proyecto);
              if (cambiar(p)) setSel({ ...r, capa: null, keyframe: null });
            }}
          />
        </h2>
        {proyecto.escenas.map((e, i) => (
          <div key={e.id}>
            <div className="sub" style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              {e.nombre}
              <BotonIcono
                icono="mas"
                etiqueta={`Agregar toma a ${e.nombre}`}
                onClick={() => {
                  const [p, r] = agregarToma(proyecto, i);
                  if (cambiar(p)) setSel({ ...r, capa: null, keyframe: null });
                }}
              />
            </div>
            <ul className="lista">
              {e.tomas.map((t, j) => (
                <li key={t.id}>
                  <button
                    type="button"
                    className="item"
                    aria-current={sel.escena === i && sel.toma === j}
                    onClick={() => {
                      setSel({ escena: i, toma: j, capa: t.capas.length ? 0 : null, keyframe: null });
                      editor.setTiempo(0);
                    }}
                  >
                    {t.id} <span className="sub">{t.duracion} s</span>
                  </button>
                </li>
              ))}
            </ul>
          </div>
        ))}
      </section>

      <section className="seccion">
        <h2>
          Capas de {toma.id}
        </h2>
        <div className="presets agregar">
          <button type="button" className="boton" title="Agregar capa de epiciclos" onClick={() => void nuevaCapa('fourier')}>
            + epiciclos
          </button>
          <button type="button" className="boton" title="Agregar capa de morphing" onClick={() => void nuevaCapa('morph')}>
            + morph
          </button>
          <button
            type="button"
            className="boton"
            title="Importar un personaje por capas: un .ora de Krita, o varios PNG (el primero por nombre va abajo)"
            onClick={() => void editor.importarMuneco()}
          >
            + muñeco
          </button>
          <button
            type="button"
            className="boton"
            title="Agregar una columna de humo o vapor"
            onClick={() => {
              const [p, r] = agregarHumo(proyecto, sel);
              if (cambiar(p)) setSel({ ...r, keyframe: null });
            }}
          >
            + humo
          </button>
        </div>
        {toma.capas.length === 0 ? (
          <p className="vacio">La toma no tiene capas.</p>
        ) : (
          <ul className="lista">
            {toma.capas.map((c, k) => (
              <li key={c.id}>
                <button
                  type="button"
                  className="item"
                  aria-current={sel.capa === k}
                  onClick={() => setSel({ ...sel, capa: k, keyframe: null })}
                >
                  {c.id} <span className="sub">{descripcion(c)}</span>
                </button>
                {sel.capa === k && rc && (
                  <>
                    <BotonIcono icono="subir" etiqueta="Dibujar antes (más abajo)" onClick={() => {
                      if (k > 0 && cambiar(moverCapa(proyecto, rc, -1))) setSel({ ...sel, capa: k - 1 });
                    }} disabled={k === 0} />
                    <BotonIcono icono="bajar" etiqueta="Dibujar después (más arriba)" onClick={() => {
                      if (k < toma.capas.length - 1 && cambiar(moverCapa(proyecto, rc, 1))) setSel({ ...sel, capa: k + 1 });
                    }} disabled={k === toma.capas.length - 1} />
                    <BotonIcono icono="borrar" etiqueta={`Borrar ${c.id}`} onClick={() => {
                      if (cambiar(borrarCapa(proyecto, rc))) setSel({ ...sel, capa: null, keyframe: null });
                    }} />
                  </>
                )}
              </li>
            ))}
          </ul>
        )}
      </section>

      {rc && piezas && (
        <section className="seccion" aria-label="Piezas">
          <h2>
            Piezas de {elegida.id}
            <BotonIcono
              icono="actualizar"
              etiqueta="Actualizar el dibujo, con los mismos ajustes"
              onClick={() => void editor.actualizarMuneco()}
            />
          </h2>
          {/* De arriba a abajo, como las capas de Krita. */}
          <ul className="lista">
            {[...piezas].reverse().map((q) => (
              <li key={q.id}>
                <button
                  type="button"
                  className="item"
                  aria-current={sel.pieza === q.id}
                  onClick={() => setSel({ ...sel, pieza: sel.pieza === q.id ? null : q.id, keyframe: null })}
                >
                  {q.id} <span className="sub">{q.padre ? `${q.detalle ? 'pegada' : 'cosida'} a ${q.padre}` : 'suelta'}</span>
                </button>
                {sel.pieza === q.id &&
                  ([1, -1] as const).map((d) => {
                    const movida = moverPieza(proyecto, rc, q.id, d);
                    return (
                      <BotonIcono
                        key={d}
                        icono={d === 1 ? 'subir' : 'bajar'}
                        etiqueta={d === 1 ? 'Más al frente en el dibujo' : 'Más atrás en el dibujo'}
                        onClick={() => cambiar(movida)}
                        disabled={movida === proyecto}
                      />
                    );
                  })}
              </li>
            ))}
          </ul>
        </section>
      )}
    </nav>
  );
}
