import { useEffect, useMemo, useRef, useState } from 'react';
import { type Editor, rutaCapa } from './App.tsx';
import { type Punto, pivotePorOmision, puntoNuevo, toca } from './imagenes.ts';
import { capa as capaDe } from './operaciones.ts';
import { agregarPunto, borrarPunto, cambiarPieza, cambiarPunto } from './piezas.ts';
import type { PiezaVolumen } from './proyecto.ts';

/** Radio de las asas en pixeles de pantalla. */
const ASA = 8;

/** El pivote o el índice de un punto de altura. */
type Asa = 'pivote' | number;

/**
 * Mesa de piezas: el dibujo plano, de frente, donde se elige una pieza con un clic y
 * se arrastran su pivote y sus puntos de altura. Trabaja en pixeles del dibujo, los
 * mismos del proyecto; el volumen se ve al lado.
 */
export function Mesa({ editor }: { editor: Editor }) {
  const { proyecto, sel, setSel, cambiar, imagenes } = editor;
  const r = rutaCapa(sel)!;
  const piezas = capaDe(proyecto, r).volumen!.piezas;
  const elegida = piezas.find((q) => q.id === sel.pieza);
  const svg = useRef<SVGSVGElement>(null);
  const [escala, setEscala] = useState(1);
  // Lo que se arrastra se ve al instante y se aplica al soltar: cada cambio rearma el muñeco.
  const [arrastre, setArrastre] = useState<{ que: Asa; en: Punto } | null>(null);

  const img = (q: PiezaVolumen | undefined) => (q ? imagenes.get(q.fuente) : undefined);
  const faltan = piezas.some((q) => !img(q));
  const ancho = Math.max(1, ...piezas.map((q) => (q.origen?.[0] ?? 0) + (img(q)?.ancho ?? 0)));
  const alto = Math.max(1, ...piezas.map((q) => (q.origen?.[1] ?? 0) + (img(q)?.alto ?? 0)));

  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const medir = () => setEscala(Math.min(el.clientWidth / ancho, el.clientHeight / alto) || 1);
    const ro = new ResizeObserver(medir);
    ro.observe(el);
    medir();
    return () => ro.disconnect();
  }, [ancho, alto, faltan]);

  const padre = elegida?.padre ? piezas.find((q) => q.id === elegida.padre) : undefined;
  const pivoteAuto = useMemo(
    () => pivotePorOmision(elegida, img(elegida), padre, img(padre)),
    // Recorre pixeles: solo cuando cambian las piezas que cuentan.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [elegida?.fuente, elegida?.origen, elegida?.detalle, padre?.fuente, padre?.origen, imagenes],
  );

  const aDibujo = (e: { clientX: number; clientY: number }): Punto => {
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(svg.current!.getScreenCTM()!.inverse());
    return [Math.round(p.x), Math.round(p.y)];
  };
  /** La sólida de más arriba en ese punto; un detalle cuenta como la pieza donde está pegado. */
  const piezaEn = (p: Punto) => [...piezas].reverse().find((q) => !q.detalle && img(q) && toca(q, img(q)!, p));

  const aplicar = (que: Asa, en: Punto) => {
    if (!elegida) return;
    if (que === 'pivote') cambiar(cambiarPieza(proyecto, r, elegida.id, { pivote: en }));
    else if (toca(elegida, img(elegida)!, en)) cambiar(cambiarPunto(proyecto, r, elegida.id, que, { x: en[0], y: en[1] }));
    else editor.avisar({ texto: `El punto de altura tiene que quedar sobre ${elegida.id}`, error: true });
  };

  const tomarAsa = (que: Asa) => (e: React.PointerEvent<SVGGElement>) => {
    e.stopPropagation();
    const asa = e.currentTarget;
    asa.setPointerCapture(e.pointerId);
    asa.focus();
    let en: Punto | null = null;
    const mover = (ev: PointerEvent) => {
      en = aDibujo(ev);
      setArrastre({ que, en });
    };
    const fin = () => {
      asa.removeEventListener('pointermove', mover);
      asa.removeEventListener('pointerup', fin);
      asa.removeEventListener('pointercancel', fin);
      setArrastre(null);
      if (en) aplicar(que, en);
    };
    asa.addEventListener('pointermove', mover);
    asa.addEventListener('pointerup', fin);
    asa.addEventListener('pointercancel', fin);
  };

  /** Flechas: un pixel del dibujo, o diez con Shift. Supr quita el punto o suelta el pivote. */
  const teclas = (que: Asa, [x, y]: Punto) => (e: React.KeyboardEvent) => {
    const paso = e.shiftKey ? 10 : 1;
    const delta: Record<string, Punto> = {
      ArrowLeft: [-paso, 0],
      ArrowRight: [paso, 0],
      ArrowUp: [0, -paso],
      ArrowDown: [0, paso],
    };
    if (e.key in delta) {
      aplicar(que, [Math.round(x + delta[e.key][0]), Math.round(y + delta[e.key][1])]);
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && elegida) {
      cambiar(
        que === 'pivote'
          ? cambiarPieza(proyecto, r, elegida.id, { pivote: undefined })
          : borrarPunto(proyecto, r, elegida.id, que),
      );
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  const k = 1 / escala;
  const pivote = arrastre?.que === 'pivote' ? arrastre.en : (elegida?.pivote ?? pivoteAuto);
  return (
    <div className="mesa">
      {faltan ? (
        <p className="vacio">Cargando el dibujo…</p>
      ) : (
        <svg
          ref={svg}
          viewBox={`0 0 ${ancho} ${alto}`}
          aria-label="Mesa de piezas"
          onPointerDown={(e) => {
            const q = piezaEn(aDibujo(e));
            if (q?.id !== sel.pieza) setSel({ ...sel, pieza: q?.id ?? null, keyframe: null });
          }}
          onDoubleClick={(e) => {
            const en = aDibujo(e);
            if (elegida && !elegida.detalle && piezaEn(en) === elegida) {
              cambiar(agregarPunto(proyecto, r, elegida.id, puntoNuevo(img(elegida)!, en)));
            }
          }}
        >
          {piezas.map((q) => {
            const i = img(q)!;
            const suya = !elegida || q === elegida || (q.detalle && q.padre === elegida.id);
            return (
              <image
                key={q.id}
                href={i.url}
                x={q.origen?.[0] ?? 0}
                y={q.origen?.[1] ?? 0}
                width={i.ancho}
                height={i.alto}
                opacity={suya ? 1 : 0.28}
              />
            );
          })}
          {elegida && !elegida.detalle && (
            <>
              {(elegida.relieve ?? []).map((p, i) => {
                const en: Punto = arrastre?.que === i ? arrastre.en : [p.x, p.y];
                return (
                  <g key={i}>
                    {p.radio &&
                      ['alcance orilla', 'alcance'].map((c) => <circle key={c} className={c} cx={en[0]} cy={en[1]} r={p.radio} />)}
                    <g
                      className={`asa-altura${p.altura < 0 ? ' hunde' : ''}`}
                      role="button"
                      tabIndex={0}
                      aria-label={`Punto de altura ${i + 1}: ${p.altura} px`}
                      transform={`translate(${en[0]} ${en[1]}) scale(${k})`}
                      onPointerDown={tomarAsa(i)}
                      onKeyDown={teclas(i, en)}
                      onDoubleClick={(e) => e.stopPropagation()}
                    >
                      <circle r={ASA} />
                      <text y={4}>{i + 1}</text>
                    </g>
                  </g>
                );
              })}
              {pivote && (
                <g
                  className={`asa-pivote${elegida.pivote || arrastre?.que === 'pivote' ? '' : ' auto'}`}
                  role="button"
                  tabIndex={0}
                  aria-label={`Pivote de ${elegida.id}${elegida.pivote ? '' : ' (automático)'}`}
                  transform={`translate(${pivote[0]} ${pivote[1]}) scale(${k})`}
                  onPointerDown={tomarAsa('pivote')}
                  onKeyDown={teclas('pivote', pivote)}
                  onDoubleClick={(e) => e.stopPropagation()}
                >
                  <circle r={ASA + 3} />
                  <path d={`M${-ASA - 8} 0H${ASA + 8}M0 ${-ASA - 8}V${ASA + 8}`} />
                </g>
              )}
            </>
          )}
        </svg>
      )}
      <p className="sub pie">
        {!elegida
          ? 'Clic en una pieza para elegirla'
          : elegida.detalle
            ? `${elegida.id} es un detalle pegado a ${elegida.padre}`
            : 'Arrastra la cruz (pivote) · doble clic: punto de altura'}
      </p>
    </div>
  );
}
