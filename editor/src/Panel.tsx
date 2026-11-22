import { type Editor, rutaCapa } from './App.tsx';
import { BotonIcono } from './iconos.tsx';
import { agregarCapa, agregarEscena, agregarToma, borrarCapa, moverCapa, toma as tomaDe } from './operaciones.ts';

/** Figuras del proyecto, escenas con sus tomas y capas de la toma elegida. */
export function Panel({ editor }: { editor: Editor }) {
  const { proyecto, sel, setSel, cambiar } = editor;
  const toma = tomaDe(proyecto, sel);
  const rc = rutaCapa(sel);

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
                  {a.id} <span className="sub">{a.ruta.split('/').at(-1)}</span>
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
          <span>
            <BotonIcono icono="mas" etiqueta="Agregar capa de epiciclos" onClick={() => void nuevaCapa('fourier')} />
            <button type="button" className="boton" title="Agregar capa de morphing" onClick={() => void nuevaCapa('morph')}>
              morph
            </button>
          </span>
        </h2>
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
                  {c.id} <span className="sub">{c.tipo === 'morph' ? `morph ${c.fuente} → ${c.destinos?.join(' → ')}` : c.fuente}</span>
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
    </nav>
  );
}
