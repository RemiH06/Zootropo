import { useEffect, useRef, useState } from 'react';
import type { Mensaje } from './App.tsx';
import { BotonIcono } from './iconos.tsx';
import type { VistaPrevia } from './vista-previa.ts';

interface Props {
  vista: VistaPrevia;
  json: string;
  tomaId: string;
  resolucion: [number, number];
  fps: number;
  duracion: number;
  tiempo: number;
  setTiempo: (t: number) => void;
  assetsListos: number;
  avisar: (m: Mensaje) => void;
}

const CALIDADES = [
  { valor: 1, etiqueta: 'Completa' },
  { valor: 0.5, etiqueta: 'Mitad' },
  { valor: 0.25, etiqueta: 'Cuarto' },
];

/** Lado par y de 16 o más, como pide el núcleo. */
function lado(v: number, calidad: number) {
  return Math.max(16, Math.round((v * calidad) / 2) * 2);
}

/**
 * Vista previa: el mismo dibujo que el render final, a la resolución elegida (RNF-03).
 * En pausa dibuja el cuadro del cabezal; al reproducir pide cuadros por adelantado a
 * todos los workers y muestra el que toca según el reloj, saltando los que no llegan.
 */
export function Lienzo(props: Props) {
  const { vista, json, tomaId, resolucion, fps, duracion, tiempo, setTiempo, assetsListos, avisar } = props;
  const lienzo = useRef<HTMLCanvasElement>(null);
  const [calidad, setCalidad] = useState(1);
  const [cuadros, setCuadros] = useState(0);
  const [cargada, setCargada] = useState(0);
  const [reproduciendo, setReproduciendo] = useState(false);
  const [fpsMedido, setFpsMedido] = useState<number | null>(null);
  const ancho = lado(resolucion[0], calidad);
  const alto = lado(resolucion[1], calidad);
  const cuadro = Math.min(Math.round(tiempo * fps), Math.max(cuadros - 1, 0));

  const pintar = (pixeles: Uint8ClampedArray<ArrayBuffer>) => {
    const ctx = lienzo.current?.getContext('2d');
    if (!ctx || pixeles.length !== ancho * alto * 4) return;
    ctx.putImageData(new ImageData(pixeles, ancho, alto), 0, 0);
  };

  // Cada cambio del proyecto o de la resolución vuelve a cargar la toma en los workers.
  useEffect(() => {
    let vigente = true;
    vista.cargar(json, tomaId, ancho, alto, fps).then(
      (n) => {
        if (!vigente) return;
        setCuadros(n);
        setCargada((c) => c + 1);
      },
      (e: Error) => {
        if (vigente && e.message !== 'reemplazada') avisar({ texto: e.message, error: true });
      },
    );
    return () => {
      vigente = false;
    };
  }, [vista, json, tomaId, ancho, alto, fps, assetsListos, avisar]);

  // En pausa: el cuadro del cabezal; si el cabezal se mueve, el pedido viejo se descarta.
  useEffect(() => {
    if (reproduciendo || !cargada) return;
    let vigente = true;
    vista.cancelar();
    vista.solicitar(cuadro).then((px) => {
      if (vigente && px) pintar(px);
    });
    return () => {
      vigente = false;
    };
    // `pintar` depende de ancho y alto, que ya cambian `cargada`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [vista, cuadro, cargada, reproduciendo]);

  // Reproducción.
  const tiempoInicial = useRef(0);
  tiempoInicial.current = tiempo;
  useEffect(() => {
    if (!reproduciendo || !cuadros) return;
    let vivo = true;
    const listos = new Map<number, Uint8ClampedArray<ArrayBuffer>>();
    const adelanto = 8;
    let inicio = performance.now() - tiempoInicial.current * 1000;
    let siguiente = Math.min(Math.round(tiempoInicial.current * fps), cuadros - 1);
    let ultimo = -1;
    const mostrados: number[] = [];
    let raf = 0;

    // Los pedidos llegan hasta el último cuadro; la siguiente vuelta pide desde 0.
    const pedir = () => {
      while (vista.pendientes() < adelanto && siguiente < cuadros) {
        const i = siguiente++;
        vista.solicitar(i).then((px) => {
          if (vivo && px) listos.set(i, px);
        });
      }
    };
    const paso = (ahora: number) => {
      if (!vivo) return;
      let objetivo = Math.floor(((ahora - inicio) / 1000) * fps);
      if (objetivo >= cuadros) {
        // Vuelve a empezar: la toma se reproduce en bucle.
        inicio = ahora;
        objetivo = 0;
        ultimo = -1;
        siguiente = 0;
        listos.clear();
      }
      // El cuadro que toca o, si no llegó, el más reciente que sí.
      let mostrar = -1;
      for (const i of listos.keys()) if (i <= objetivo && i > ultimo && i > mostrar) mostrar = i;
      if (mostrar >= 0) {
        pintar(listos.get(mostrar)!);
        ultimo = mostrar;
        mostrados.push(ahora);
        setTiempo(mostrar / fps);
        for (const i of listos.keys()) if (i <= mostrar) listos.delete(i);
      }
      while (mostrados.length && mostrados[0] < ahora - 1000) mostrados.shift();
      if (ahora - inicio > 1000 || objetivo > fps) setFpsMedido(mostrados.length);
      pedir();
      raf = requestAnimationFrame(paso);
    };
    vista.cancelar();
    pedir();
    raf = requestAnimationFrame(paso);
    return () => {
      vivo = false;
      cancelAnimationFrame(raf);
      vista.cancelar();
      setFpsMedido(null);
    };
    // Se reinicia al cambiar el proyecto (`cargada`), no con cada avance del tiempo.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [reproduciendo, cargada, cuadros, fps, vista]);

  const irA = (i: number) => setTiempo(Math.min(Math.max(i, 0), Math.max(cuadros - 1, 0)) / fps);

  // Espacio reproduce o pausa; las flechas avanzan un cuadro (fuera de los campos).
  const teclas = useRef<(e: KeyboardEvent) => void>(() => {});
  teclas.current = (e) => {
    const t = e.target;
    if (t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLButtonElement) return;
    if (e.key === ' ') {
      e.preventDefault();
      setReproduciendo((r) => !r);
    } else if (e.key === 'ArrowRight' && !reproduciendo) irA(cuadro + 1);
    else if (e.key === 'ArrowLeft' && !reproduciendo) irA(cuadro - 1);
    else if (e.key === 'Home') irA(0);
  };
  useEffect(() => {
    const f = (e: KeyboardEvent) => teclas.current(e);
    window.addEventListener('keydown', f);
    return () => window.removeEventListener('keydown', f);
  }, []);

  const objetivo = Math.min(fps, 30);
  return (
    <section className="escenario" aria-label="Vista previa">
      <div className="rendija">
        <canvas
          ref={lienzo}
          width={ancho}
          height={alto}
          style={{ aspectRatio: `${resolucion[0]} / ${resolucion[1]}` }}
          aria-label={`Cuadro ${cuadro + 1} de ${cuadros} de la toma ${tomaId}`}
          role="img"
        />
      </div>
      <div className="transporte">
        <BotonIcono icono="inicio" etiqueta="Ir al inicio" atajo="Inicio" onClick={() => irA(0)} />
        <BotonIcono icono="anterior" etiqueta="Cuadro anterior" atajo="←" onClick={() => irA(cuadro - 1)} disabled={reproduciendo} />
        <BotonIcono
          icono={reproduciendo ? 'pausar' : 'reproducir'}
          etiqueta={reproduciendo ? 'Pausar' : 'Reproducir'}
          atajo="Espacio"
          onClick={() => setReproduciendo(!reproduciendo)}
          presionado={reproduciendo}
        />
        <BotonIcono icono="siguiente" etiqueta="Cuadro siguiente" atajo="→" onClick={() => irA(cuadro + 1)} disabled={reproduciendo} />
        <span>
          {String(cuadro + 1).padStart(4, ' ')}/{cuadros} · {tiempo.toFixed(2)}/{duracion.toFixed(2)} s
        </span>
        <label>
          <span className="sub">Calidad </span>
          <select value={calidad} onChange={(e) => setCalidad(Number(e.target.value))}>
            {CALIDADES.map((c) => (
              <option key={c.valor} value={c.valor}>
                {c.etiqueta} ({lado(resolucion[0], c.valor)}x{lado(resolucion[1], c.valor)})
              </option>
            ))}
          </select>
        </label>
        <span className={`fps${fpsMedido !== null && fpsMedido < objetivo ? ' bajo' : ''}`} aria-live="off">
          {fpsMedido === null ? `${fps} fps` : `${fpsMedido} de ${fps} fps`}
        </span>
      </div>
    </section>
  );
}
