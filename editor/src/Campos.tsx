import { type ReactNode, useEffect, useId, useState } from 'react';
import { escribirColor, leerColor } from './proyecto.ts';

interface PropsNumero {
  etiqueta: string;
  valor: number;
  onCambio: (v: number) => void;
  onSoltar?: () => void;
  paso?: number;
  min?: number;
  max?: number;
  animado?: boolean;
  extra?: ReactNode;
}

/**
 * Número que se aplica mientras se escribe (cada valor pasa por el núcleo); si el
 * texto a medias no es un número, se espera. Al salir del campo muestra el valor real.
 */
export function CampoNumero({ etiqueta, valor, onCambio, onSoltar, paso, min, max, animado, extra }: PropsNumero) {
  const id = useId();
  // Solo lo que se está escribiendo. Copiar el valor al estado con un efecto hacía un
  // render de más por cuadro, y con la flecha presionada React cortaba (error 185).
  const [borrador, setBorrador] = useState<string | null>(null);
  const texto = String(+valor.toFixed(6));
  return (
    <div className={`campo${animado ? ' animado' : ''}`}>
      <label htmlFor={id}>{etiqueta}</label>
      <input
        id={id}
        type="number"
        value={borrador ?? texto}
        step={paso || 'any'}
        min={min}
        max={max}
        onFocus={() => setBorrador(texto)}
        onBlur={() => {
          setBorrador(null);
          onSoltar?.();
        }}
        onChange={(e) => {
          setBorrador(e.target.value);
          const v = Number(e.target.value);
          if (e.target.value.trim() !== '' && Number.isFinite(v)) onCambio(v);
        }}
      />
      {extra ?? <span />}
    </div>
  );
}

interface PropsColor {
  etiqueta: string;
  valor: string;
  onCambio: (v: string) => void;
  onSoltar?: () => void;
  /** Muestra la opacidad (el selector de color del sistema no la tiene). */
  conAlfa?: boolean;
  animado?: boolean;
  extra?: ReactNode;
}

export function CampoColor({ etiqueta, valor, onCambio, onSoltar, conAlfa, animado, extra }: PropsColor) {
  const id = useId();
  const [r, g, b, a] = leerColor(valor);
  return (
    <div className={`campo${animado ? ' animado' : ''}`}>
      <label htmlFor={id}>{etiqueta}</label>
      <span style={{ display: 'flex', gap: 4 }}>
        <input
          id={id}
          type="color"
          value={escribirColor([r, g, b, 255])}
          onChange={(e) => {
            const [nr, ng, nb] = leerColor(e.target.value);
            onCambio(escribirColor([nr, ng, nb, a]));
          }}
          onBlur={onSoltar}
        />
        {conAlfa && (
          <input
            type="number"
            aria-label={`Opacidad de ${etiqueta.toLowerCase()}, de 0 a 100`}
            title="Opacidad (%)"
            min={0}
            max={100}
            step={5}
            style={{ width: 64 }}
            value={Math.round((a / 255) * 100)}
            onChange={(e) => {
              const v = Math.min(100, Math.max(0, Number(e.target.value) || 0));
              onCambio(escribirColor([r, g, b, Math.round((v / 100) * 255)]));
            }}
            onBlur={onSoltar}
          />
        )}
      </span>
      {extra ?? <span />}
    </div>
  );
}

interface PropsOpciones<T extends string> {
  etiqueta: string;
  valor: T;
  opciones: { valor: T; etiqueta: string }[];
  onCambio: (v: T) => void;
}

export function CampoOpciones<T extends string>({ etiqueta, valor, opciones, onCambio }: PropsOpciones<T>) {
  const id = useId();
  return (
    <div className="campo">
      <label htmlFor={id}>{etiqueta}</label>
      <select id={id} value={valor} onChange={(e) => onCambio(e.target.value as T)}>
        {opciones.map((o) => (
          <option key={o.valor} value={o.valor}>
            {o.etiqueta}
          </option>
        ))}
      </select>
      <span />
    </div>
  );
}

interface PropsCasilla {
  etiqueta: string;
  valor: boolean;
  onCambio: (v: boolean) => void;
  /** Lo que significa estar marcada, junto a la casilla. */
  texto?: string;
  ayuda?: string;
  disabled?: boolean;
}

export function CampoCasilla({ etiqueta, valor, onCambio, texto, ayuda, disabled }: PropsCasilla) {
  const id = useId();
  return (
    <div className="campo" title={ayuda}>
      <label htmlFor={id}>{etiqueta}</label>
      <span className="casilla">
        <input
          id={id}
          type="checkbox"
          checked={valor}
          disabled={disabled}
          aria-description={ayuda}
          onChange={(e) => onCambio(e.target.checked)}
        />
        {texto && <span className="sub">{texto}</span>}
      </span>
      <span />
    </div>
  );
}

export function CampoTexto({ etiqueta, valor, onCambio }: { etiqueta: string; valor: string; onCambio: (v: string) => void }) {
  const id = useId();
  const [texto, setTexto] = useState(valor);
  useEffect(() => setTexto(valor), [valor]);
  // El id se aplica al salir del campo: a medio escribir puede chocar con otro.
  return (
    <div className="campo">
      <label htmlFor={id}>{etiqueta}</label>
      <input
        id={id}
        type="text"
        value={texto}
        onChange={(e) => setTexto(e.target.value)}
        onBlur={() => {
          if (texto !== valor) onCambio(texto);
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
        }}
      />
      <span />
    </div>
  );
}
