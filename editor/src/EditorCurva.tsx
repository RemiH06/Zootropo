import { useRef } from 'react';
import { type Curva, bezier, control } from './proyecto.ts';

const PRESETS: { curva: Curva; etiqueta: string }[] = [
  { curva: 'lineal', etiqueta: 'Lineal' },
  { curva: 'escalon', etiqueta: 'Escalón' },
  { curva: 'ease-in', etiqueta: 'Ease-in' },
  { curva: 'ease-out', etiqueta: 'Ease-out' },
  { curva: 'ease-in-out', etiqueta: 'Ease-in-out' },
];

// El cuadro va de x 0 a 1 y deja aire arriba y abajo para curvas que rebasan.
const ABAJO = -0.4;
const ARRIBA = 1.4;
const aY = (v: number) => ARRIBA - v;

/**
 * Curva del tramo que sale del keyframe (RF-10): botones con las de siempre y una
 * Bézier cúbica con dos asas que se arrastran, como `cubic-bezier` de CSS.
 */
export function EditorCurva({
  curva,
  onCambio,
  onSoltar,
}: {
  curva: Curva;
  onCambio: (c: Curva) => void;
  onSoltar: () => void;
}) {
  const caja = useRef<SVGSVGElement>(null);
  const puntos = control(curva) ?? (curva === 'lineal' ? [1 / 3, 1 / 3, 2 / 3, 2 / 3] : null);
  const ruta = (() => {
    if (curva === 'escalon') return `M0 ${aY(0)} H1 V${aY(1)}`;
    const p = puntos!;
    const muestras = Array.from({ length: 49 }, (_, i) => i / 48);
    return muestras.map((u, i) => `${i ? 'L' : 'M'}${u} ${aY(bezier(p, u))}`).join(' ');
  })();

  const arrastrar = (asa: 0 | 1) => (e: React.PointerEvent<SVGLineElement>) => {
    const svg = caja.current;
    if (!svg || !puntos) return;
    (e.target as Element).setPointerCapture(e.pointerId);
    const mover = (ev: PointerEvent) => {
      const r = svg.getBoundingClientRect();
      const x = Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width));
      const y = Math.min(ARRIBA - 0.02, Math.max(ABAJO + 0.02, ARRIBA - ((ev.clientY - r.top) / r.height) * (ARRIBA - ABAJO)));
      const p = [...puntos] as [number, number, number, number];
      p[asa * 2] = +x.toFixed(3);
      p[asa * 2 + 1] = +y.toFixed(3);
      onCambio({ bezier: p });
    };
    const fin = () => {
      window.removeEventListener('pointermove', mover);
      window.removeEventListener('pointerup', fin);
      onSoltar();
    };
    window.addEventListener('pointermove', mover);
    window.addEventListener('pointerup', fin);
  };

  // Con el teclado: flechas mueven el asa enfocada 0.02 (Shift: 0.1).
  const teclas = (asa: 0 | 1) => (e: React.KeyboardEvent) => {
    if (!puntos) return;
    const d = e.shiftKey ? 0.1 : 0.02;
    const dx = e.key === 'ArrowRight' ? d : e.key === 'ArrowLeft' ? -d : 0;
    const dy = e.key === 'ArrowUp' ? d : e.key === 'ArrowDown' ? -d : 0;
    if (!dx && !dy) return;
    e.preventDefault();
    const p = [...puntos] as [number, number, number, number];
    p[asa * 2] = +Math.min(1, Math.max(0, p[asa * 2] + dx)).toFixed(3);
    p[asa * 2 + 1] = +Math.min(ARRIBA, Math.max(ABAJO, p[asa * 2 + 1] + dy)).toFixed(3);
    onCambio({ bezier: p });
  };

  return (
    <div>
      <svg
        ref={caja}
        className="curva-caja"
        viewBox={`0 0 1 ${ARRIBA - ABAJO}`}
        preserveAspectRatio="none"
        role="group"
        aria-label="Curva del tramo: tiempo a la derecha, valor hacia arriba"
      >
        <line className="rejilla" x1={0} x2={1} y1={aY(0)} y2={aY(0)} />
        <line className="rejilla" x1={0} x2={1} y1={aY(1)} y2={aY(1)} />
        {puntos && curva !== 'escalon' && (
          <>
            <line className="brazo" x1={0} y1={aY(0)} x2={puntos[0]} y2={aY(puntos[1])} />
            <line className="brazo" x1={1} y1={aY(1)} x2={puntos[2]} y2={aY(puntos[3])} />
          </>
        )}
        <path className="trazo" d={ruta} vectorEffect="non-scaling-stroke" style={{ strokeWidth: 2 }} />
        {puntos &&
          curva !== 'escalon' &&
          ([0, 1] as const).map((asa) => (
            // Línea de largo cero con punta redonda y grosor en pixeles: un círculo aunque
            // la caja se estire (un <circle> saldría ovalado).
            <line
              key={asa}
              className="asa"
              x1={puntos[asa * 2]}
              y1={aY(puntos[asa * 2 + 1])}
              x2={puntos[asa * 2]}
              y2={aY(puntos[asa * 2 + 1])}
              vectorEffect="non-scaling-stroke"
              tabIndex={0}
              role="slider"
              aria-label={`Asa ${asa + 1}: x ${puntos[asa * 2]}, y ${puntos[asa * 2 + 1]}`}
              aria-valuenow={puntos[asa * 2 + 1]}
              onPointerDown={arrastrar(asa)}
              onKeyDown={teclas(asa)}
              onBlur={onSoltar}
            />
          ))}
      </svg>
      <div className="presets">
        {PRESETS.map((p) => (
          <button
            key={p.etiqueta}
            type="button"
            className="boton"
            aria-pressed={curva === p.curva}
            onClick={() => {
              onCambio(p.curva);
              onSoltar();
            }}
          >
            {p.etiqueta}
          </button>
        ))}
      </div>
      <p className="sub" style={{ margin: '6px 0 0' }}>
        {typeof curva === 'object'
          ? `cubic-bezier(${curva.bezier.join(', ')})`
          : 'Arrastra un asa para editar la curva a mano.'}
      </p>
    </div>
  );
}
