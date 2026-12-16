// Íconos propios, trazados a 16x16 con el mismo grosor. Cada botón que los usa lleva
// `aria-label` y `title`.

import type { ReactNode } from 'react';

const trazos = {
  nuevo: <path d="M4 1.5h5l3 3v10H4zM9 1.5v3h3M8 7.5v5M5.5 10h5" />,
  abrir: <path d="M1.5 4V13h12V5.5H7.5L6 4zM1.5 7h12" />,
  guardar: <path d="M2.5 2.5h9l2 2v9h-11zM5 2.5v4h5v-4M5 13.5V10h6v3.5" />,
  guardarComo: <path d="M2.5 2.5h7l2 2V8M5 2.5v4h4v-4M2.5 2.5v11h5M10 10.5h4M12 8.5v4" />,
  deshacer: <path d="M5 3 2 6l3 3M2 6h7.5a4 4 0 0 1 0 8H6" />,
  rehacer: <path d="m11 3 3 3-3 3M14 6H6.5a4 4 0 0 0 0 8H10" />,
  exportar: <path d="M2.5 9.5v4h11v-4M8 2v8M5 7l3 3 3-3" />,
  reproducir: <path d="M4.5 2.5v11l9-5.5z" />,
  pausar: <path d="M5 2.5v11M11 2.5v11" />,
  inicio: <path d="M3.5 2.5v11M13 2.5 6 8l7 5.5z" />,
  anterior: <path d="M12 2.5 5 8l7 5.5zM4 2.5v11" />,
  siguiente: <path d="m4 2.5 7 5.5-7 5.5zM12 2.5v11" />,
  mas: <path d="M8 3v10M3 8h10" />,
  borrar: <path d="M2.5 4.5h11M6 4.5V2.5h4v2M4 4.5l1 9h6l1-9" />,
  subir: <path d="M8 13V3M4 7l4-4 4 4" />,
  bajar: <path d="M8 3v10M4 9l4 4 4-4" />,
  clave: <path d="m8 2 6 6-6 6-6-6z" />,
  quitarClave: <path d="m8 2 6 6-6 6-6-6zM5 8h6" />,
  ayuda: <path d="M8 1.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM6 6.2a2 2 0 1 1 2.8 1.8c-.5.3-.8.7-.8 1.3v.5M8 11.6v.4" />,
  actualizar: <path d="M13 5.5A5.5 5.5 0 0 0 3 5M3 2v3h3M3 10.5A5.5 5.5 0 0 0 13 11M13 14v-3h-3" />,
  escena: <path d="M1.5 3.5h13v9h-13zM1.5 6h13M4 3.5v2.5M7 3.5v2.5M10 3.5v2.5M13 3.5v2.5" />,
};

export type NombreIcono = keyof typeof trazos;

export function Icono({ nombre }: { nombre: NombreIcono }): ReactNode {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      {trazos[nombre]}
    </svg>
  );
}

interface PropsBoton {
  icono: NombreIcono;
  etiqueta: string;
  onClick: () => void;
  disabled?: boolean;
  presionado?: boolean;
  atajo?: string;
}

/** Botón de solo ícono: la etiqueta va en `aria-label` y en el globo (`title`). */
export function BotonIcono({ icono, etiqueta, onClick, disabled, presionado, atajo }: PropsBoton) {
  return (
    <button
      type="button"
      className="boton"
      aria-label={etiqueta}
      title={atajo ? `${etiqueta} (${atajo})` : etiqueta}
      onClick={onClick}
      disabled={disabled}
      aria-pressed={presionado}
    >
      <Icono nombre={icono} />
    </button>
  );
}

/** Forma del keyframe según su curva: rombo lineal, cuadro escalón, círculo ease, gota Bézier. */
export function FormaKeyframe({ curva }: { curva: string }) {
  const forma =
    curva === 'lineal' ? (
      <path d="M7 1l6 6-6 6-6-6z" />
    ) : curva === 'escalon' ? (
      <rect x="2" y="2" width="10" height="10" />
    ) : curva === 'bezier' ? (
      <path d="M7 1c3 3 6 5 6 8a6 4 0 0 1-12 0c0-3 3-5 6-8z" />
    ) : (
      <circle cx="7" cy="7" r="5.5" />
    );
  return (
    <svg viewBox="0 0 14 14" aria-hidden="true" focusable="false">
      {forma}
    </svg>
  );
}
