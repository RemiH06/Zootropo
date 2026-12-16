import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ATAJOS, enCampo } from './atajos.ts';
import { type Historial, aplicar, cerrarGrupo, deshacer, iniciar, rehacer } from './historial.ts';
import { BotonIcono } from './iconos.tsx';
import { type ImagenPieza, leerImagen } from './imagenes.ts';
import { Inspector } from './Inspector.tsx';
import { Lienzo } from './Lienzo.tsx';
import { LineaDeTiempo } from './LineaDeTiempo.tsx';
import { Mesa } from './Mesa.tsx';
import type { Nucleo } from './nucleo.ts';
import {
  type RutaCapa,
  type RutaToma,
  agregarAsset as agregarAssetA,
  borrarKeyframe,
  proyectoVacio,
  toma as tomaDe,
  valorActual,
} from './operaciones.ts';
import { esPistaDe } from './parametros.ts';
import { agregarMuneco, conVistaLibre, fuentesDePiezas } from './piezas.ts';
import { Panel } from './Panel.tsx';
import { reloj } from './reloj.ts';
import type { Parametro, Proyecto } from './proyecto.ts';
import * as sistema from './sistema.ts';
import type { VistaPrevia } from './vista-previa.ts';

export interface Seleccion extends RutaToma {
  capa: number | null;
  keyframe: { parametro: Parametro; pieza?: string; indice: number } | null;
  /** En un muñeco, la pieza elegida. */
  pieza?: string | null;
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
  importarMuneco: () => Promise<void>;
  /** Otra versión del dibujo para el muñeco elegido, con los ajustes que ya tiene. */
  actualizarMuneco: () => Promise<void>;
  /** Imágenes de las piezas de los muñecos, por id de asset. */
  imagenes: ReadonlyMap<string, ImagenPieza>;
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
    const pista = p.escenas[escena].tomas[toma].capas[capa].pistas.find((x) => esPistaDe(x, { parametro: keyframe!.parametro, pieza: keyframe!.pieza }));
    if (!pista || keyframe.indice >= pista.keyframes.length) keyframe = null;
  }
  const piezas = capa === null ? undefined : p.escenas[escena].tomas[toma].capas[capa].volumen?.piezas;
  const pieza = piezas?.some((q) => q.id === s.pieza) ? s.pieza : null;
  return { escena, toma, capa, keyframe, pieza };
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
  const [imagenes, setImagenes] = useState<ReadonlyMap<string, ImagenPieza>>(new Map());
  const [vistaLibre, setVistaLibre] = useState<{ giro: number; inclinacion: number } | null>(null);
  const [sinFondo, setSinFondo] = useState(false);

  const proyecto = historial.presente;
  // El más reciente, para lo que espera a un diálogo: el de su clausura ya puede ser viejo.
  const reciente = useRef(proyecto);
  reciente.current = proyecto;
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
      reciente.current = nuevo;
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
      const dePiezas = fuentesDePiezas(p);
      for (const a of p.assets) {
        if (enviados.current.get(a.id) === a.hash) continue;
        const datos = await sistema.leerAsset(a.ruta, a.hash);
        if (dePiezas.has(a.id)) {
          const imagen = await leerImagen(datos);
          setImagenes((m) => new Map(m).set(a.id, imagen));
        }
        vista.asset(a.id, datos);
        enviados.current.set(a.id, a.hash);
        nuevos++;
      }
      if (nuevos) setAssetsListos((n) => n + 1);
    },
    [vista],
  );

  // Deshacer puede regresar a otra versión de un dibujo: se vuelve a mandar la que toca.
  useEffect(() => {
    if (ruta) sincronizarAssets(proyecto).catch((e) => setMensaje({ texto: String(e), error: true }));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [proyecto.assets, ruta, sincronizarAssets]);

  const abrirProyecto = (abierto: sistema.Abierto) => {
    const p = JSON.parse(abierto.json) as Proyecto;
    setHistorial(iniciar(p));
    setGuardado(p);
    setRuta(abierto.ruta);
    setSel({ escena: 0, toma: 0, capa: p.escenas[0]?.tomas[0]?.capas.length ? 0 : null, keyframe: null });
    setTiempo(0);
    enviados.current.clear();
    for (const i of imagenes.values()) URL.revokeObjectURL(i.url);
    setImagenes(new Map());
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
      const hecho = await sistema.exportar(JSON.stringify(proyecto), toma.id, sinFondo, (c, n) => setExportando(c / n));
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
    const [p, id] = agregarAssetA(reciente.current, { ruta: elegido.ruta, hash: elegido.hash }, elegido.nombre);
    if (p !== reciente.current && !cambiar(p)) return null;
    await sincronizarAssets(p);
    return { id, proyecto: p };
  }, [ruta, cambiar, sincronizarAssets]);

  const importarMuneco = async () => {
    try {
      if (!ruta) throw new Error('Guarda el proyecto primero: las piezas se guardan junto a él');
      const importado = await sistema.importarMuneco();
      if (!importado) return;
      const [p, r] = agregarMuneco(reciente.current, sel, importado);
      if (!cambiar(p)) return;
      setSel({ ...r, keyframe: null });
      await sincronizarAssets(p);
      setMensaje({ texto: `Importado con ${importado.piezas.length} piezas. Revisa a qué va cosida cada una.` });
    } catch (e) {
      setMensaje({ texto: e instanceof Error ? e.message : String(e), error: true });
    }
  };

  const actualizarMuneco = async () => {
    const capa = sel.capa === null ? undefined : toma.capas[sel.capa];
    if (!capa?.volumen) return;
    try {
      const r = await sistema.actualizarMuneco(JSON.stringify(proyecto), toma.id, capa.id);
      if (r && reciente.current !== proyecto) throw new Error('El proyecto cambió mientras elegías el dibujo: inténtalo otra vez');
      if (!r || !cambiar(JSON.parse(r.json) as Proyecto)) return;
      const partes = [
        r.nuevas.length && `nuevas: ${r.nuevas.join(', ')}`,
        r.quitadas.length && `quitadas: ${r.quitadas.join(', ')}`,
        r.con_puntos_movidos.length && `puntos de altura movidos al dibujo en ${r.con_puntos_movidos.join(', ')}`,
      ].filter(Boolean);
      setMensaje({ texto: `Dibujo actualizado${partes.length ? ` (${partes.join('; ')})` : ''}` });
    } catch (e) {
      setMensaje({ texto: e instanceof Error ? e.message : String(e), error: true });
    }
  };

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
    importarMuneco,
    actualizarMuneco,
    imagenes,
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
        cambiar(borrarKeyframe(proyecto, r, sel.keyframe.parametro, sel.keyframe.indice, sel.keyframe.pieza));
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

  const rc = rutaCapa(sel);
  const capaElegida = rc && toma.capas[rc.capa];
  const muneco = capaElegida?.volumen ? capaElegida : null;
  // El ángulo de revisión solo vale para el muñeco y el instante en que se puso.
  const claveVista = `${toma.id}|${muneco?.id}|${tiempo}`;
  const [claveAnterior, setClaveAnterior] = useState(claveVista);
  if (claveAnterior !== claveVista) {
    setClaveAnterior(claveVista);
    setVistaLibre(null);
  }
  const girarVista = (giro: number, inclinacion: number) =>
    setVistaLibre((v) => {
      const de = v ?? {
        giro: Number(valorActual(muneco!, 'giro', tiempo)),
        inclinacion: Number(valorActual(muneco!, 'inclinacion', tiempo)),
      };
      return { giro: de.giro + giro, inclinacion: Math.max(-89, Math.min(89, de.inclinacion + inclinacion)) };
    });
  const json = useMemo(
    () => JSON.stringify(vistaLibre && muneco ? conVistaLibre(proyecto, sel, muneco.id, vistaLibre) : proyecto),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [proyecto, vistaLibre, claveVista],
  );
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
        <label className="sin-fondo" title="Video con transparencia para componer: MOV (ProRes 4444) o WebM (VP9)">
          <input
            type="checkbox"
            checked={sinFondo}
            onChange={(e) => setSinFondo(e.target.checked)}
            disabled={exportando !== null}
          />
          Sin fondo
        </label>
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
        pesada={toma.capas.some((c) => c.volumen)}
        mesa={muneco && <Mesa key={`${toma.id}:${muneco.id}`} editor={editor} />}
        orbita={muneco && { vista: vistaLibre, girar: girarVista, volver: () => setVistaLibre(null) }}
      />
      <Inspector editor={editor} />
      <LineaDeTiempo editor={editor} />
    </div>
  );
}
