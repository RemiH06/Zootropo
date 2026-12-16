import { useLayoutEffect, useRef, useState } from 'react';
import { type Editor, rutaCapa } from './App.tsx';
import { FormaKeyframe } from './iconos.tsx';
import { capa as capaDe, moverKeyframe, ponerKeyframe, toma as tomaDe } from './operaciones.ts';
import { type Animable, esPistaDe, filasDe, nombreDe } from './parametros.ts';
import type { Curva } from './proyecto.ts';
import { useReloj } from './reloj.ts';

function tipoDeCurva(c: Curva): string {
  if (typeof c === 'object') return 'bezier';
  return c.startsWith('ease') ? 'ease' : c;
}

/** Ancho en pixeles de un elemento, al día con su tamaño. */
function useAncho<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [ancho, setAncho] = useState(600);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setAncho(el.clientWidth));
    ro.observe(el);
    setAncho(el.clientWidth);
    return () => ro.disconnect();
  }, []);
  return [ref, ancho] as const;
}

/**
 * Línea de tiempo de la capa elegida (RF-09): un carril por parámetro animable. Clic
 * o arrastre en la regla mueve el cabezal; doble clic en un carril pone un keyframe
 * ahí; un keyframe se arrastra o, enfocado, se mueve un cuadro con las flechas.
 */
export function LineaDeTiempo({ editor }: { editor: Editor }) {
  const { proyecto, sel, setSel, tiempo, setTiempo, cambiar, soltar } = editor;
  const toma = tomaDe(proyecto, sel);
  const rc = rutaCapa(sel);
  const capa = rc ? capaDe(proyecto, rc) : null;
  const fps = proyecto.fps;
  const [carriles, ancho] = useAncho<HTMLDivElement>();
  const margen = 8;
  const util = Math.max(ancho - 2 * margen, 1);
  const aX = (t: number) => margen + (t / toma.duracion) * util;
  const alCuadro = (t: number) => Math.round(Math.min(Math.max(t, 0), toma.duracion) * fps) / fps;
  const deX = (x: number) => alCuadro(((x - margen) / util) * toma.duracion);

  const xEn = (e: { clientX: number }, el: Element) => e.clientX - el.getBoundingClientRect().left;

  const arrastrarCabezal = (e: React.PointerEvent<HTMLDivElement>) => {
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    setTiempo(deX(xEn(e, el)));
    const mover = (ev: PointerEvent) => setTiempo(deX(xEn(ev, el)));
    const fin = () => {
      el.removeEventListener('pointermove', mover);
      el.removeEventListener('pointerup', fin);
    };
    el.addEventListener('pointermove', mover);
    el.addEventListener('pointerup', fin);
  };

  const arrastrarKeyframe = ({ parametro, pieza }: Animable, indice: number) => (e: React.PointerEvent<HTMLButtonElement>) => {
    if (!rc) return;
    e.stopPropagation();
    const carril = e.currentTarget.parentElement!;
    e.currentTarget.setPointerCapture(e.pointerId);
    let actual = { proyecto, indice };
    const t0 = capaDe(proyecto, rc).pistas.find((p) => esPistaDe(p, { parametro, pieza }))!.keyframes[indice].t;
    setSel({ ...sel, keyframe: { parametro, pieza, indice } });
    setTiempo(t0);
    const boton = e.currentTarget;
    const mover = (ev: PointerEvent) => {
      const t = deX(xEn(ev, carril));
      const [p, i] = moverKeyframe(actual.proyecto, rc, parametro, actual.indice, t, pieza);
      if (p === actual.proyecto) return;
      if (cambiar(p, 'arrastre-keyframe')) {
        actual = { proyecto: p, indice: i };
        setSel({ ...sel, keyframe: { parametro, pieza, indice: i } });
        setTiempo(t);
      }
    };
    const fin = () => {
      boton.removeEventListener('pointermove', mover);
      boton.removeEventListener('pointerup', fin);
      soltar();
    };
    boton.addEventListener('pointermove', mover);
    boton.addEventListener('pointerup', fin);
  };

  const teclasKeyframe = ({ parametro, pieza }: Animable, indice: number, t: number) => (e: React.KeyboardEvent) => {
    if (!rc || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return;
    e.preventDefault();
    const nuevoT = alCuadro(t + (e.key === 'ArrowRight' ? 1 : -1) / fps);
    const [p, i] = moverKeyframe(proyecto, rc, parametro, indice, nuevoT, pieza);
    if (p !== proyecto && cambiar(p, `teclado-keyframe:${pieza ?? ''}:${parametro}`)) {
      setSel({ ...sel, keyframe: { parametro, pieza, indice: i } });
      setTiempo(nuevoT);
    }
  };

  // Marcas de la regla: una por cuadro si caben a 4 px o más; si no, por segundo.
  const porCuadro = util / (toma.duracion * fps);
  const marcas: { t: number; segundo: boolean }[] = [];
  const pasoMarca = porCuadro >= 4 ? 1 / fps : porCuadro * fps >= 30 ? 0.5 : 1;
  for (let t = 0; t <= toma.duracion + 1e-9; t += pasoMarca) {
    const redondo = Math.round(t * 1000) / 1000;
    marcas.push({ t: redondo, segundo: Math.abs(redondo - Math.round(redondo)) < 1e-6 });
  }
  const cadaEtiqueta = Math.max(1, Math.ceil(36 / (util / toma.duracion)));

  const filas = capa ? filasDe(capa, sel.pieza) : [];
  const claveDe = (a: Pick<Animable, 'parametro' | 'pieza'>) => `${a.pieza ?? ''}:${a.parametro}`;

  return (
    <section className="linea" aria-label="Línea de tiempo">
      <div className="linea-esquina">
        <Segundos />
      </div>
      <div
        className="regla"
        onPointerDown={arrastrarCabezal}
        role="slider"
        tabIndex={0}
        aria-label="Cabezal"
        aria-valuemin={0}
        aria-valuemax={toma.duracion}
        aria-valuenow={tiempo}
        aria-valuetext={`${tiempo.toFixed(2)} segundos`}
      >
        {marcas.map((m) => (
          <div
            key={m.t}
            className={`marca-regla${m.segundo ? ' segundo' : ''}`}
            style={{ left: aX(m.t), height: m.segundo ? 10 : 5 }}
          />
        ))}
        {marcas
          .filter((m) => m.segundo && Math.round(m.t) % cadaEtiqueta === 0)
          .map((m) => (
            <span key={`e${m.t}`} className="etiqueta-regla" style={{ left: aX(m.t) }}>
              {Math.round(m.t)}
            </span>
          ))}
        <Cabezal aX={aX} />
      </div>
      <div className="filas">
        <div className="nombres">
          {capa ? (
            filas.map((a) => (
              <div key={claveDe(a)} className={capa.pistas.some((p) => esPistaDe(p, a)) ? 'con-pista' : ''} title={nombreDe(a)}>
                {a.pieza ? `${a.pieza} · ${a.etiqueta.toLowerCase()}` : a.etiqueta}
              </div>
            ))
          ) : (
            <div>Elige una capa</div>
          )}
        </div>
        <div className="carriles" ref={carriles} onPointerDown={arrastrarCabezal}>
          {capa &&
            rc &&
            filas.map((a) => {
              const pista = capa.pistas.find((p) => esPistaDe(p, a));
              const ks = pista?.keyframes ?? [];
              return (
                <div
                  key={claveDe(a)}
                  className="carril"
                  onDoubleClick={(e) => {
                    const t = deX(xEn(e, e.currentTarget));
                    const p = ponerKeyframe(proyecto, rc, a.parametro, t, a.pieza);
                    if (cambiar(p)) {
                      const nuevos = capaDe(p, rc).pistas.find((x) => esPistaDe(x, a))!.keyframes;
                      setSel({ ...sel, keyframe: { parametro: a.parametro, pieza: a.pieza, indice: nuevos.findIndex((k) => k.t === t) } });
                      setTiempo(t);
                    }
                  }}
                >
                  {ks.length > 1 && <div className="tramo" style={{ left: aX(ks[0].t), width: aX(ks.at(-1)!.t) - aX(ks[0].t) }} />}
                  {ks.map((k, i) => {
                    const elegido = !!sel.keyframe && claveDe(sel.keyframe) === claveDe(a) && sel.keyframe.indice === i;
                    return (
                      <button
                        key={`${i}-${k.t}`}
                        type="button"
                        className="keyframe"
                        style={{ left: aX(k.t) }}
                        aria-pressed={elegido}
                        aria-label={`Keyframe de ${nombreDe(a)} en ${k.t.toFixed(2)} s, curva ${tipoDeCurva(k.curva)}`}
                        title={`${k.t.toFixed(2)} s · ${typeof k.valor === 'number' ? +k.valor.toFixed(4) : k.valor} · ${typeof k.curva === 'object' ? 'bezier' : k.curva}`}
                        onPointerDown={arrastrarKeyframe(a, i)}
                        onKeyDown={teclasKeyframe(a, i, k.t)}
                        onDoubleClick={(e) => e.stopPropagation()}
                      >
                        <FormaKeyframe curva={tipoDeCurva(k.curva)} />
                      </button>
                    );
                  })}
                </div>
              );
            })}
          <Cabezal aX={aX} />
        </div>
      </div>
    </section>
  );
}

/** Cabezal al día con el reloj: al reproducir se mueve sin renderizar la línea entera. */
function Cabezal({ aX }: { aX: (t: number) => number }) {
  return <div className="cabezal" style={{ left: aX(useReloj()) }} />;
}

function Segundos() {
  return <>{useReloj().toFixed(2)} s</>;
}
