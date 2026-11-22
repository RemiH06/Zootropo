import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ATAJOS, enCampo } from './atajos.ts';
import { type Historial, aplicar, cerrarGrupo, deshacer, iniciar, rehacer } from './historial.ts';
import { BotonIcono } from './iconos.tsx';
import { Inspector } from './Inspector.tsx';
import { Lienzo } from './Lienzo.tsx';
import { LineaDeTiempo } from './LineaDeTiempo.tsx';
import type { Nucleo } from './nucleo.ts';
import {
  type RutaCapa,
  type RutaToma,
  agregarAsset as agregarAssetA,
  borrarKeyframe,
  proyectoVacio,
  toma as tomaDe,
} from './operaciones.ts';
import { Panel } from './Panel.tsx';
import { reloj } from './reloj.ts';
import type { Parametro, Proyecto } from './proyecto.ts';
import * as sistema from './sistema.ts';
import type { VistaPrevia } from './vista-previa.ts';

export interface Seleccion extends RutaToma {
  capa: number | null;
  keyframe: { parametro: Parametro; indice: number } | null;
}

export interface Mensaje {
  texto: string;
  error?: boolean;
}

/** Lo que los componentes necesitan para leer y cambiar el proyecto. */
export interface Editor {
  proyecto: Proyecto;
  sel: Seleccion;
  setSel: (s: Seleccion) => void;
  tiempo: number;
  setTiempo: (t: number) => void;
  /** Valida con el núcleo y, si pasa, aplica. Con la misma `grupo` seguida, un solo paso de deshacer. */
  cambiar: (nuevo: Proyecto, grupo?: string) => boolean;
  /** Termina un arrastre o una escritura: lo siguiente es otro paso de deshacer. */
  soltar: () => void;
  avisar: (m: Mensaje) => void;
  ruta: string | null;
  agregarAsset: () => Promise<{ id: string; proyecto: Proyecto } | null>;
}

export function rutaCapa(sel: Seleccion): RutaCapa | null {
  return sel.capa === null ? null : { escena: sel.escena, toma: sel.toma, capa: sel.capa };
}

/** Selección que sigue existiendo en `p` (tras deshacer, borrar o abrir otro proyecto). */
function sanear(p: Proyecto, s: Seleccion): Seleccion {
  const escena = Math.min(s.escena, p.escenas.length - 1);
  const toma = Math.min(s.toma, p.escenas[escena].tomas.length - 1);
  const capas = p.escenas[escena].tomas[toma].capas.length;
  const capa = s.capa === null || capas === 0 ? null : Math.min(s.capa, capas - 1);
  let keyframe = capa === null ? null : s.keyframe;
  if (keyframe && capa !== null) {
    const pista = p.escenas[escena].tomas[toma].capas[capa].pistas.find((x) => x.parametro === keyframe!.parametro);
    if (!pista || keyframe.indice >= pista.keyframes.length) keyframe = null;
  }
  if (escena === s.escena && toma === s.toma && capa === s.capa && keyframe === s.keyframe) return s;
  return { escena, toma, capa, keyframe };
}

export function App({ nucleo, vista }: { nucleo: Nucleo; vista: VistaPrevia }) {
  const [historial, setHistorial] = useState<Historial<Proyecto>>(() => iniciar(proyectoVacio()));
  const [guardado, setGuardado] = useState<Proyecto | null>(null);
  const [ruta, setRuta] = useState<string | null>(null);
  const [selCruda, setSel] = useState<Seleccion>({ escena: 0, toma: 0, capa: null, keyframe: null });
  const [tiempo, setTiempoEstado] = useState(0);
  const setTiempo = useCallback((t: number) => {
    reloj.fijar(t);
    setTiempoEstado(t);
  }, []);
  const [mensaje, setMensaje] = useState<Mensaje>({ texto: 'Proyecto nuevo sin guardar' });
  const [exportando, setExportando] = useState<number | null>(null);
  // Sube cada vez que cambian los assets que tienen los workers: la vista previa vuelve a cargar.
  const [assetsListos, setAssetsListos] = useState(0);
  const enviados = useRef(new Map<string, string>());

  const proyecto = historial.presente;
  const sel = sanear(proyecto, selCruda);
  const toma = tomaDe(proyecto, sel);
  const sucio = guardado !== proyecto;
  // Sin los bytes de cada asset en los workers, la toma no carga: se espera a que lleguen
  // en vez de mostrar un error que se queda aunque la siguiente carga salga bien.
  const pendientes = proyecto.assets.some((a) => enviados.current.get(a.id) !== a.hash);

  const cambiar = useCallback(
    (nuevo: Proyecto, grupo?: string) => {
      try {
        nucleo.validar(JSON.stringify(nuevo));
      } catch (e) {
        setMensaje({ texto: (e as Error).message, error: true });
        return false;
      }
      setHistorial((h) => aplicar(h, nuevo, grupo ?? null));
      setMensaje((m) => (m.error ? { texto: '' } : m));
      return true;
    },
    [nucleo],
  );
  const soltar = useCallback(() => setHistorial((h) => cerrarGrupo(h)), []);

  /** Manda a los workers los assets que les falten (o que cambiaron de hash). */
  const sincronizarAssets = useCallback(
    async (p: Proyecto) => {
      let nuevos = 0;
      for (const a of p.assets) {
        if (enviados.current.get(a.id) === a.hash) continue;
        vista.asset(a.id, await sistema.leerAsset(a.ruta, a.hash));
        enviados.current.set(a.id, a.hash);
        nuevos++;
      }
      if (nuevos) setAssetsListos((n) => n + 1);
    },
    [vista],
  );

  const abrirProyecto = (abierto: sistema.Abierto) => {
    const p = JSON.parse(abierto.json) as Proyecto;
    setHistorial(iniciar(p));
    setGuardado(p);
    setRuta(abierto.ruta);
    setSel({ escena: 0, toma: 0, capa: p.escenas[0]?.tomas[0]?.capas.length ? 0 : null, keyframe: null });
    setTiempo(0);
    enviados.current.clear();
    setMensaje({ texto: abierto.ruta });
    sincronizarAssets(p).catch((e) => setMensaje({ texto: String(e), error: true }));
  };

  const accion = (f: () => Promise<void>) => () => {
    f().catch((e) => setMensaje({ texto: String(e), error: true }));
  };

  const nuevo = accion(async () => {
    const abierto = await sistema.nuevo(JSON.stringify(proyectoVacio()));
    if (abierto) abrirProyecto(abierto);
  });
  const abrir = accion(async () => {
    const abierto = await sistema.abrir();
    if (abierto) abrirProyecto(abierto);
  });
  const guardar = accion(async () => {
    if (!ruta) {
      // Sin archivo todavía: el proyecto en memoria se guarda como nuevo.
      const abierto = await sistema.nuevo(JSON.stringify(proyecto));
      if (abierto) {
        setRuta(abierto.ruta);
        setGuardado(proyecto);
        setMensaje({ texto: `Guardado en ${abierto.ruta}` });
      }
      return;
    }
    await sistema.guardar(JSON.stringify(proyecto));
    setGuardado(proyecto);
    setMensaje({ texto: `Guardado en ${ruta}` });
  });
  const guardarComo = accion(async () => {
    const abierto = await sistema.guardarComo(JSON.stringify(proyecto));
    if (!abierto) return;
    // Las rutas de los assets cambiaron de carpeta: es el mismo proyecto, sin paso de deshacer.
    const p = JSON.parse(abierto.json) as Proyecto;
    setHistorial((h) => ({ ...h, presente: p }));
    setGuardado(p);
    setRuta(abierto.ruta);
    setMensaje({ texto: `Guardado en ${abierto.ruta}` });
  });
  const exportar = accion(async () => {
    if (!ruta) throw new Error('Guarda el proyecto antes de exportar');
    setExportando(0);
    try {
      const hecho = await sistema.exportar(JSON.stringify(proyecto), toma.id, (c, n) => setExportando(c / n));
      if (hecho) setMensaje({ texto: `Exportado a ${hecho.ruta} (sha256 ${hecho.hash.slice(0, 12)}…)` });
    } finally {
      setExportando(null);
    }
  });

  const agregarAsset = useCallback(async () => {
    if (!ruta) {
      setMensaje({ texto: 'Guarda el proyecto primero: las figuras se guardan con ruta relativa a él', error: true });
      return null;
    }
    const elegido = await sistema.elegirAsset();
    if (!elegido) return null;
    const [p, id] = agregarAssetA(proyecto, { ruta: elegido.ruta, hash: elegido.hash }, elegido.nombre);
    if (p !== proyecto && !cambiar(p)) return null;
    await sincronizarAssets(p);
    return { id, proyecto: p };
  }, [ruta, proyecto, cambiar, sincronizarAssets]);

  const editor: Editor = {
    proyecto,
    sel,
    setSel,
    tiempo,
    setTiempo,
    cambiar,
    soltar,
    avisar: setMensaje,
    ruta,
    agregarAsset,
  };

  // Atajos. Dentro de un campo de texto se respetan los del campo.
  const atajos = useRef<(e: KeyboardEvent) => void>(() => {});
  atajos.current = (e: KeyboardEvent) => {
    const campo = enCampo(e);
    const ctrl = e.ctrlKey || e.metaKey;
    const tecla = e.key.toLowerCase();
    const atajo = (f: () => void) => {
      e.preventDefault();
      f();
    };
    if (ctrl && tecla === 'n' && sistema.enTauri) atajo(nuevo);
    else if (ctrl && tecla === 'o' && sistema.enTauri) atajo(abrir);
    else if (ctrl && tecla === 'e' && sistema.enTauri && exportando === null) atajo(exportar);
    else if (ctrl && tecla === 'i') atajo(() => void agregarAsset());
    else if (!campo && !ctrl && e.key === '?') atajo(() => ayuda.current?.showModal());
    else if (ctrl && tecla === 'z' && !e.shiftKey) {
      e.preventDefault();
      setHistorial(deshacer);
    } else if (ctrl && (tecla === 'y' || (tecla === 'z' && e.shiftKey))) {
      e.preventDefault();
      setHistorial(rehacer);
    } else if (ctrl && tecla === 's') {
      e.preventDefault();
      (e.shiftKey ? guardarComo : guardar)();
    } else if (!campo && (e.key === 'Delete' || e.key === 'Backspace') && sel.keyframe) {
      const r = rutaCapa(sel);
      if (r) {
        cambiar(borrarKeyframe(proyecto, r, sel.keyframe.parametro, sel.keyframe.indice));
        setSel({ ...sel, keyframe: null });
      }
    }
  };
  useEffect(() => {
    const f = (e: KeyboardEvent) => atajos.current(e);
    window.addEventListener('keydown', f);
    return () => window.removeEventListener('keydown', f);
  }, []);

  // Aviso al cerrar con cambios sin guardar.
  useEffect(() => {
    const f = (e: BeforeUnloadEvent) => {
      if (sucio) e.preventDefault();
    };
    window.addEventListener('beforeunload', f);
    return () => window.removeEventListener('beforeunload', f);
  }, [sucio]);

  const json = useMemo(() => JSON.stringify(proyecto), [proyecto]);
  const ayuda = useRef<HTMLDialogElement>(null);

  return (
    <div className="app">
      <header className="barra">
        <span className="marca">Zootropo</span>
        <BotonIcono icono="nuevo" etiqueta="Proyecto nuevo" atajo="Ctrl+N" onClick={nuevo} disabled={!sistema.enTauri} />
        <BotonIcono icono="abrir" etiqueta="Abrir proyecto" atajo="Ctrl+O" onClick={abrir} disabled={!sistema.enTauri} />
        <BotonIcono icono="guardar" etiqueta="Guardar" atajo="Ctrl+S" onClick={guardar} disabled={!sistema.enTauri} />
        <BotonIcono
          icono="guardarComo"
          etiqueta="Guardar como"
          atajo="Ctrl+Shift+S"
          onClick={guardarComo}
          disabled={!sistema.enTauri || !ruta}
        />
        <span className="separador" />
        <BotonIcono
          icono="deshacer"
          etiqueta="Deshacer"
          atajo="Ctrl+Z"
          onClick={() => setHistorial(deshacer)}
          disabled={!historial.pasado.length}
        />
        <BotonIcono
          icono="rehacer"
          etiqueta="Rehacer"
          atajo="Ctrl+Y"
          onClick={() => setHistorial(rehacer)}
          disabled={!historial.futuro.length}
        />
        <span className="separador" />
        <BotonIcono
          icono="exportar"
          etiqueta={`Exportar la toma ${toma.id} a video`}
          onClick={exportar}
          atajo="Ctrl+E"
          disabled={!sistema.enTauri || exportando !== null}
        />
        {exportando !== null && (
          <div
            className="progreso"
            role="progressbar"
            aria-label="Exportando"
            aria-valuenow={Math.round(exportando * 100)}
            aria-valuemin={0}
            aria-valuemax={100}
          >
            <div style={{ width: `${exportando * 100}%` }} />
          </div>
        )}
        <span className={`estado${mensaje.error ? ' error' : ''}`} role="status" title={mensaje.texto}>
          {sucio && ruta ? '● ' : ''}
          {mensaje.texto}
        </span>
        <BotonIcono icono="ayuda" etiqueta="Atajos de teclado" atajo="?" onClick={() => ayuda.current?.showModal()} />
      </header>
      <dialog ref={ayuda} className="atajos" aria-label="Atajos de teclado" onClick={(e) => e.target === ayuda.current && ayuda.current.close()}>
        {ATAJOS.map((g) => (
          <section key={g.grupo}>
            <h2>{g.grupo}</h2>
            <table>
              <tbody>
                {g.lista.map(([tecla, que]) => (
                  <tr key={tecla}>
                    <td>
                      <kbd>{tecla}</kbd>
                    </td>
                    <td>{que}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </section>
        ))}
        <p className="sub">Esc o un clic afuera para cerrar.</p>
      </dialog>
      <Panel editor={editor} />
      <Lienzo
        vista={vista}
        json={json}
        tomaId={toma.id}
        resolucion={proyecto.resolucion}
        fps={proyecto.fps}
        duracion={toma.duracion}
        tiempo={tiempo}
        setTiempo={setTiempo}
        assetsListos={pendientes ? null : assetsListos}
        avisar={setMensaje}
        quieta={toma.capas.every((c) => c.pistas.length === 0)}
      />
      <Inspector editor={editor} />
      <LineaDeTiempo editor={editor} />
    </div>
  );
}
