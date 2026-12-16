import { type CSSProperties, type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { Mensaje } from './App.tsx';
import { enCampo } from './atajos.ts';
import { BotonIcono } from './iconos.tsx';
import type { Proyecto } from './proyecto.ts';
import { reloj, useReloj } from './reloj.ts';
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
  /** Sube cuando llegan assets nuevos a los workers; `null` mientras falte alguno. */
  assetsListos: number | null;
  avisar: (m: Mensaje) => void;
  /** Ninguna capa de la toma tiene keyframes: todos los cuadros salen iguales. */
  quieta: boolean;
  /** Hay un muñeco en la toma: cada cuadro cuesta más y la vista empieza a media calidad. */
  pesada: boolean;
  /** Junto a la vista previa: la mesa de piezas del muñeco elegido. */
  mesa: ReactNode;
  /** Con un muñeco elegido, la vista se arrastra para verlo desde otro ángulo. */
  orbita: Orbita | null;
}

export interface Orbita {
  /** Ángulo con que se revisa el muñeco, o `null` si se ve como en la animación. */
  vista: { giro: number; inclinacion: number } | null;
  /** Suma estos grados al ángulo de revisión. */
  girar: (giro: number, inclinacion: number) => void;
  volver: () => void;
}

/** Grados por pixel arrastrado. */
const GRADOS_POR_PX = 0.5;

const CALIDADES = [
  { valor: 1, etiqueta: 'Completa' },
  { valor: 0.5, etiqueta: 'Mitad' },
  { valor: 0.25, etiqueta: 'Cuarto' },
];

/**
 * Memoria para los cuadros animados. Un cuadro de 1080p son 8.3 MB: 10 s a 24 fps
 * caben (2 GB); si la toma no cabe, se anima a una calidad menor.
 */
const MEMORIA_ANIMACION = 2 ** 31;

/** Cuadros pedidos a la vez al animar: los suficientes para que ningún worker espere. */
const EN_VUELO = 8;

/** Lado par y de 16 o más, como pide el núcleo. */
function lado(v: number, calidad: number) {
  return Math.max(16, Math.round((v * calidad) / 2) * 2);
}

type Cuadro = Uint8ClampedArray<ArrayBuffer>;

function sinPinceladas(json: string): string {
  const p = JSON.parse(json) as Proyecto;
  for (const e of p.escenas) for (const t of e.tomas) for (const c of t.capas) delete c.volumen?.pinceladas;
  return JSON.stringify(p);
}

/**
 * Vista previa: el mismo dibujo que el render final, a la resolución elegida (RNF-03).
 * En pausa dibuja el cuadro del cabezal. Para reproducir hay que animar primero:
 * los workers calculan todos los cuadros de la toma y se reproducen desde memoria,
 * a sus fps exactos aunque cada cuadro tarde en dibujarse más que eso. Cualquier
 * cambio a la toma descarta la animación.
 */
export function Lienzo(props: Props) {
  const { vista, json: jsonToma, tomaId, resolucion, fps, duracion, tiempo, setTiempo, assetsListos, avisar, quieta, pesada, mesa, orbita } = props;
  const lienzo = useRef<HTMLCanvasElement>(null);
  const [calidadElegida, setCalidad] = useState<number | null>(null);
  const [orbitando, setOrbitando] = useState(false);
  // Al girar el muñeco importa que siga a la mano; al soltar vuelve la calidad elegida.
  const calidad = orbitando ? 0.25 : (calidadElegida ?? (pesada ? 0.5 : 1));
  // Por lo mismo, las pinceladas esperan a que se suelte.
  const json = useMemo(() => (orbitando ? sinPinceladas(jsonToma) : jsonToma), [orbitando, jsonToma]);
  const [cuadros, setCuadros] = useState(0);
  const [reproduciendo, setReproduciendo] = useState(false);
  const [fpsMedido, setFpsMedido] = useState<number | null>(null);
  const [animacion, setAnimacion] = useState<{ clave: string; cuadros: Cuadro[] } | null>(null);
  const [progreso, setProgreso] = useState<number | null>(null);
  const ancho = lado(resolucion[0], calidad);
  const alto = lado(resolucion[1], calidad);
  const cuadro = Math.min(Math.round(tiempo * fps), Math.max(cuadros - 1, 0));

  // Todo lo que cambia los pixeles de la toma. La animación solo vale para la suya.
  const clave = `${tomaId}|${ancho}x${alto}|${fps}|${assetsListos}|${json}`;
  const claveActual = useRef(clave);
  claveActual.current = clave;
  const animada = animacion?.clave === clave ? animacion.cuadros : null;
  const animando = progreso !== null;

  const pintar = (pixeles: Cuadro) => {
    const ctx = lienzo.current?.getContext('2d');
    // El lienzo pudo cambiar de tamaño mientras llegaba el cuadro.
    const c = lienzo.current;
    if (!ctx || !c || c.width !== ancho || c.height !== alto || pixeles.length !== ancho * alto * 4) return;
    ctx.putImageData(new ImageData(pixeles, ancho, alto), 0, 0);
    // Contador de cuadros pintados: con él la prueba de punta a punta mide la latencia.
    c.dataset.pintados = String(Number(c.dataset.pintados ?? 0) + 1);
  };

  // Cada cambio del proyecto o de la resolución vuelve a cargar la toma en los workers;
  // el mismo mensaje dibuja el cuadro del cabezal. Va en un efecto de layout para
  // mandarlo antes de que el navegador pinte, no un cuadro de pantalla después.
  const cuadroActual = useRef(cuadro);
  cuadroActual.current = cuadro;
  const [cargada, setCargada] = useState(0);
  useLayoutEffect(() => {
    if (assetsListos === null) return;
    let vigente = true;
    const pedido = cuadroActual.current;
    vista.cargar(json, tomaId, ancho, alto, fps, pedido).then(
      ({ cuadros: n, pixeles }) => {
        // Uno atrasado también se pinta: al arrastrar, la vista sigue a la mano.
        if (pixeles) pintar(pixeles);
        if (!vigente) return;
        setCuadros(n);
        setCargada((c) => c + 1);
        // El cabezal se movió mientras la carga esperaba su turno: falta ese cuadro.
        if (cuadroActual.current !== pedido && cuadroActual.current < n) {
          vista.solicitar(cuadroActual.current).then((px) => vigente && px && pintar(px));
        }
      },
      (e: Error) => {
        if (vigente && e.message !== 'reemplazada') avisar({ texto: e.message, error: true });
      },
    );
    return () => {
      vigente = false;
    };
  }, [vista, json, tomaId, ancho, alto, fps, assetsListos, avisar]);

  // Sin animación vigente no hay qué reproducir (la toma cambió mientras sonaba).
  if (reproduciendo && !animada) setReproduciendo(false);

  // --- Animar ---
  const cancelarAnimacion = useRef<(() => void) | null>(null);
  const reproducirAlTerminar = useRef(false);
  const animarAlCargar = useRef(false);

  const animar = () => {
    if (animando || !cuadros || animada) return;
    if (orbita?.vista) {
      // Se anima la toma, no el ángulo de revisión.
      animarAlCargar.current = true;
      orbita.volver();
      return;
    }
    const porCuadro = (c: number) => lado(resolucion[0], c) * lado(resolucion[1], c) * 4;
    if (porCuadro(calidad) * cuadros > MEMORIA_ANIMACION) {
      const cabe = CALIDADES.find((c) => c.valor < calidad && porCuadro(c.valor) * cuadros <= MEMORIA_ANIMACION);
      if (!cabe) {
        avisar({ texto: `La toma tiene ${cuadros} cuadros: ni en cuarto de calidad cabe en memoria para animarla. Acórtala o baja los fps.`, error: true });
        return;
      }
      // Se anima en cuanto la toma esté cargada a la nueva calidad.
      avisar({ texto: `A calidad ${CALIDADES.find((c) => c.valor === calidad)?.etiqueta.toLowerCase()} la toma no cabe en memoria: se anima a ${cabe.etiqueta.toLowerCase()}.` });
      animarAlCargar.current = true;
      setCalidad(cabe.valor);
      return;
    }
    const clavePedida = clave;
    const n = cuadros;
    const lista: Cuadro[] = new Array(n);
    let hechos = 0;
    let siguiente = 0;
    let vivo = true;
    const inicio = performance.now();
    const terminar = (completa: boolean) => {
      if (!vivo) return;
      vivo = false;
      cancelarAnimacion.current = null;
      setProgreso(null);
      if (completa && claveActual.current === clavePedida) {
        setAnimacion({ clave: clavePedida, cuadros: lista });
        const s = (performance.now() - inicio) / 1000;
        avisar(
          quieta
            ? { texto: 'Animada, pero la toma no tiene keyframes y no se mueve: anima Forma o Avance con el rombo del inspector.', error: true }
            : { texto: `Animada: ${n} cuadros a ${ancho}x${alto} en ${s.toFixed(1)} s` },
        );
        if (reproducirAlTerminar.current) setReproduciendo(true);
      } else {
        avisar({ texto: 'Animación cancelada' });
      }
      reproducirAlTerminar.current = false;
    };
    const pedir = () => {
      while (vivo && siguiente < n && vista.pendientes() < EN_VUELO) {
        const i = siguiente++;
        vista.solicitar(i).then((px) => {
          if (!vivo) return;
          // null: se canceló o la toma cambió mientras tanto.
          if (!px) return terminar(false);
          lista[i] = px;
          hechos++;
          setProgreso(hechos / n);
          if (hechos === n) terminar(true);
          else pedir();
        });
      }
    };
    cancelarAnimacion.current = () => {
      vista.cancelar();
      terminar(false);
    };
    setAnimacion(null);
    setProgreso(0);
    pedir();
  };

  useEffect(() => {
    if (animarAlCargar.current && cuadros) {
      animarAlCargar.current = false;
      animar();
    }
    // Solo cuando termina una carga.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cargada]);

  // Una animación vieja se suelta en cuanto la toma cambia: pueden ser 2 GB. (Cambiar
  // la toma a media animación la cancela sola: la carga nueva descarta los pedidos.)
  useEffect(() => {
    setAnimacion((a) => (a && a.clave !== clave ? null : a));
  }, [clave]);
  useEffect(() => () => cancelarAnimacion.current?.(), []);

  // En pausa: el cuadro del cabezal cuando se mueve, de la animación si la hay; si no,
  // se pide a un worker y, si se mueve otra vez antes de llegar, el pedido se descarta.
  // Mientras se anima no se pide nada: los workers están ocupados con la toma entera.
  useEffect(() => {
    if (reproduciendo || !cuadros) return;
    if (animada) {
      pintar(animada[cuadro]);
      return;
    }
    if (animando) return;
    let vigente = true;
    vista.cancelar();
    vista.solicitar(cuadro).then((px) => {
      if (vigente && px) pintar(px);
    });
    return () => {
      vigente = false;
    };
    // Solo al mover el cabezal, al pausar o al terminar de animar; los cambios del
    // proyecto los dibuja la carga.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [vista, cuadro, reproduciendo, animada]);

  // Reproducción desde la animación, en bucle.
  const tiempoInicial = useRef(0);
  tiempoInicial.current = tiempo;
  useEffect(() => {
    if (!reproduciendo || !animada) return;
    const n = animada.length;
    const inicio = performance.now() - tiempoInicial.current * 1000;
    let ultimo = -1;
    const mostrados: number[] = [];
    let raf = 0;
    const paso = (ahora: number) => {
      const i = Math.floor(((ahora - inicio) / 1000) * fps) % n;
      if (i !== ultimo) {
        pintar(animada[i]);
        ultimo = i;
        mostrados.push(ahora);
        reloj.fijar(i / fps);
      }
      while (mostrados.length && mostrados[0] < ahora - 1000) mostrados.shift();
      if (ahora - inicio > 1000) setFpsMedido(mostrados.length);
      raf = requestAnimationFrame(paso);
    };
    raf = requestAnimationFrame(paso);
    return () => {
      cancelAnimationFrame(raf);
      setFpsMedido(null);
      // El editor se pone al día con el cuadro en que se quedó.
      setTiempo(reloj.leer());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [reproduciendo, animada, fps]);

  // De la duración y no de `cuadros`, que se queda atrás mientras la toma recarga: ahí
  // Fin mandaba el cabezal fuera de la toma recién acortada.
  const ultimo = Math.max(Math.round(duracion * fps) - 1, 0);
  const irA = (i: number) => setTiempo(Math.min(Math.max(i, 0), Math.max(ultimo, 0)) / fps);

  /** Reproduce si ya está animada; si no, anima y reproduce al terminar. */
  const alternar = () => {
    if (reproduciendo) setReproduciendo(false);
    else if (animada) setReproduciendo(true);
    else {
      reproducirAlTerminar.current = true;
      animar();
    }
  };

  const teclas = useRef<(e: KeyboardEvent) => void>(() => {});
  teclas.current = (e) => {
    if (enCampo(e) || e.ctrlKey || e.metaKey || e.altKey) return;
    // En un botón, Espacio lo pica; lo demás sí aplica.
    if (e.key === ' ' && e.target instanceof HTMLButtonElement) return;
    const salto = e.shiftKey ? fps : 1;
    const tecla = e.key.toLowerCase();
    if (e.key === ' ') {
      e.preventDefault();
      alternar();
    } else if (tecla === 'a') animar();
    else if (e.key === 'Escape' && animando) cancelarAnimacion.current?.();
    // Del reloj y no de `cuadro`: dos flechas antes de que React vuelva a dibujar
    // leerían el mismo cuadro y una se perdería.
    else if (e.key === 'ArrowRight' && !reproduciendo) irA(Math.round(reloj.leer() * fps) + salto);
    else if (e.key === 'ArrowLeft' && !reproduciendo) irA(Math.round(reloj.leer() * fps) - salto);
    else if (e.key === 'Home') irA(0);
    else if (e.key === 'End') irA(ultimo);
    else if (['1', '2', '3'].includes(e.key) && !animando) setCalidad(CALIDADES[Number(e.key) - 1].valor);
    else return;
    e.preventDefault();
  };
  useEffect(() => {
    const f = (e: KeyboardEvent) => teclas.current(e);
    window.addEventListener('keydown', f);
    return () => window.removeEventListener('keydown', f);
  }, []);

  const orbitaActual = useRef(orbita);
  orbitaActual.current = orbita;
  const arrastrarVista = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!orbita || reproduciendo || animando || e.button !== 0) return;
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    let [x, y] = [e.clientX, e.clientY];
    const mover = (ev: PointerEvent) => {
      setOrbitando(true);
      orbitaActual.current?.girar((ev.clientX - x) * GRADOS_POR_PX, (y - ev.clientY) * GRADOS_POR_PX);
      [x, y] = [ev.clientX, ev.clientY];
    };
    const fin = () => {
      el.removeEventListener('pointermove', mover);
      el.removeEventListener('pointerup', fin);
      el.removeEventListener('pointercancel', fin);
      setOrbitando(false);
    };
    el.addEventListener('pointermove', mover);
    el.addEventListener('pointerup', fin);
    el.addEventListener('pointercancel', fin);
  };

  const objetivo = Math.min(fps, 30);
  return (
    <section className="escenario" aria-label="Vista previa">
      <div className="vistas">
        {mesa}
        <div className="rendija">
          <div className="marco">
            <canvas
              ref={lienzo}
              width={ancho}
              height={alto}
              className={orbita ? 'orbitable' : undefined}
              style={{ '--razon': resolucion[0] / resolucion[1] } as CSSProperties}
              onPointerDown={arrastrarVista}
              aria-label={`Cuadro ${cuadro + 1} de ${cuadros} de la toma ${tomaId}`}
              role="img"
            />
          </div>
          {orbita && (
            <p className="pie sub">
              {orbita.vista ? (
                <>
                  Revisando a {Math.round(orbita.vista.giro)}° de giro y {Math.round(orbita.vista.inclinacion)}° de
                  inclinación
                  <button type="button" className="boton" onClick={orbita.volver}>
                    Volver a la animación
                  </button>
                </>
              ) : (
                'Arrastra para verlo desde otro ángulo: no cambia la animación'
              )}
            </p>
          )}
        </div>
      </div>
      <div className="transporte">
        <button
          type="button"
          className={`animar${animada ? ' lista' : ''}`}
          onClick={animando ? () => cancelarAnimacion.current?.() : animar}
          disabled={!cuadros || (!!animada && !animando)}
          title={animando ? 'Cancelar la animación (Esc)' : 'Calcular todos los cuadros de la toma para reproducirla fluida (A)'}
          aria-label={animando ? 'Cancelar la animación' : animada ? 'Toma animada' : 'Animar'}
        >
          {animando && <span className="relleno" style={{ width: `${progreso * 100}%` }} aria-hidden="true" />}
          <span className="texto">
            {animando ? `Animando ${Math.round(progreso * 100)} %` : animada ? 'Animada' : 'Animar'}
          </span>
        </button>
        {animando && (
          <span
            className="oculto"
            role="progressbar"
            aria-label="Animando"
            aria-valuenow={Math.round(progreso * 100)}
            aria-valuemin={0}
            aria-valuemax={100}
          />
        )}
        <BotonIcono icono="inicio" etiqueta="Ir al inicio" atajo="Inicio" onClick={() => irA(0)} />
        <BotonIcono icono="anterior" etiqueta="Cuadro anterior" atajo="←" onClick={() => irA(cuadro - 1)} disabled={reproduciendo} />
        <BotonIcono
          icono={reproduciendo ? 'pausar' : 'reproducir'}
          etiqueta={reproduciendo ? 'Pausar' : animada ? 'Reproducir' : 'Reproducir (primero hay que animar)'}
          atajo="Espacio"
          onClick={() => setReproduciendo(!reproduciendo)}
          presionado={reproduciendo}
          disabled={!animada}
        />
        <BotonIcono icono="siguiente" etiqueta="Cuadro siguiente" atajo="→" onClick={() => irA(cuadro + 1)} disabled={reproduciendo} />
        <Contador fps={fps} cuadros={cuadros} duracion={duracion} />
        <label>
          <span className="sub">Calidad </span>
          <select value={calidad} onChange={(e) => setCalidad(Number(e.target.value))} disabled={animando}>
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

/** Cuadro y segundo que se ven; se actualiza solo, sin renderizar el lienzo entero. */
function Contador({ fps, cuadros, duracion }: { fps: number; cuadros: number; duracion: number }) {
  const t = useReloj();
  const cuadro = Math.min(Math.round(t * fps), Math.max(cuadros - 1, 0));
  return (
    <span>
      {String(cuadro + 1).padStart(4, ' ')}/{cuadros} · {t.toFixed(2)}/{duracion.toFixed(2)} s
    </span>
  );
}
