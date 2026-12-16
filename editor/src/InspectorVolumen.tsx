import type { Editor } from './App.tsx';
import { CampoCasilla, CampoColor, CampoNumero, CampoOpciones, CampoTexto } from './Campos.tsx';
import { CamposAnimables } from './CamposAnimables.tsx';
import { BotonIcono } from './iconos.tsx';
import { centro, masCercano, puntoNuevo } from './imagenes.ts';
import { type RutaCapa, cambiarCapa, capa as capaDe } from './operaciones.ts';
import { animablesDe, animablesDePieza } from './parametros.ts';
import {
  agregarPunto,
  borrarPunto,
  cambiarPieza,
  cambiarPunto,
  cambiarVolumen,
  padresPosibles,
  ponerDetalle,
} from './piezas.ts';
import type { ParametrosVolumen, Perfil, PiezaVolumen, PuntoRelieve } from './proyecto.ts';

/** Radio de la orilla si no se da otro, como `Perfil::radio_por_omision` del núcleo. */
const ORILLA: Record<Perfil, number | null> = { globo: null, bisel: 24, lamina: 4 };

/** La pieza elegida: a qué va cosida, su forma, sus giros y sus puntos de altura. */
export function SeccionPieza({ editor, r, q }: { editor: Editor; r: RutaCapa; q: PiezaVolumen }) {
  const { proyecto, cambiar, soltar, imagenes } = editor;
  const piezas = capaDe(proyecto, r).volumen!.piezas;
  const img = imagenes.get(q.fuente);
  const perfil = q.perfil ?? 'globo';
  const tieneHijas = piezas.some((x) => x.padre === q.id);
  const poner = (cambios: Partial<PiezaVolumen>, campo?: string) =>
    cambiar(cambiarPieza(proyecto, r, q.id, cambios), campo && `pieza:${q.id}:${campo}`);
  const ayudaDetalle = q.detalle
    ? 'Desmarca para inflarla como pieza propia'
    : tieneHijas
      ? 'Otras piezas van unidas a esta: únelas a otra primero'
      : q.padre
        ? 'Un detalle no se infla: se pega a su pieza (ojos, boca)'
        : 'Primero elige a qué pieza va unida';
  return (
    <section className="seccion" aria-label="Pieza">
      <h2>Pieza {q.id}</h2>
      <CampoOpciones
        etiqueta={q.detalle ? 'Pegada a' : 'Cosida a'}
        valor={q.padre ?? ''}
        opciones={[
          ...(q.detalle ? [] : [{ valor: '', etiqueta: 'Suelta' }]),
          ...padresPosibles(piezas, q.id).map((id) => ({ valor: id, etiqueta: id })),
        ]}
        onCambio={(id) => poner({ padre: id || undefined })}
      />
      <CampoCasilla
        etiqueta="Es detalle"
        valor={q.detalle ?? false}
        ayuda={ayudaDetalle}
        disabled={!q.detalle && (tieneHijas || !q.padre)}
        onCambio={(si) => cambiar(ponerDetalle(proyecto, r, q.id, si))}
      />
      {q.detalle && (
        <>
          <CampoOpciones
            etiqueta="Recortado por"
            valor={q.recorte ?? ''}
            opciones={[
              { valor: '', etiqueta: 'Nada' },
              ...piezas
                .filter((x) => x.detalle && x.padre === q.padre && x.id !== q.id)
                .map((x) => ({ valor: x.id, etiqueta: x.id })),
            ]}
            onCambio={(id) => poner({ recorte: id || undefined })}
          />
          <h3>Animables · en {editor.tiempo.toFixed(2)} s</h3>
          <CamposAnimables editor={editor} r={r} lista={animablesDePieza(q.id, true)} />
        </>
      )}
      {!q.detalle && (
        <>
          <CampoOpciones
            etiqueta="Perfil"
            valor={perfil}
            opciones={[
              { valor: 'globo', etiqueta: 'Globo (cabeza, cuerpo)' },
              { valor: 'bisel', etiqueta: 'Bisel (ropa, zapatos)' },
              { valor: 'lamina', etiqueta: 'Lámina (mechones, tela)' },
            ]}
            onCambio={(v: Perfil) => poner({ perfil: v === 'globo' ? undefined : v, radio: undefined })}
          />
          {ORILLA[perfil] !== null && (
            <CampoNumero
              etiqueta="Orilla (px)"
              valor={q.radio ?? ORILLA[perfil]!}
              paso={1}
              min={1}
              onCambio={(radio) => poner({ radio }, 'radio')}
              onSoltar={soltar}
            />
          )}
          <CampoNumero
            etiqueta="Grosor"
            valor={q.grosor ?? 1}
            paso={0.05}
            min={0.05}
            max={10}
            onCambio={(grosor) => poner({ grosor }, 'grosor')}
            onSoltar={soltar}
          />
          <CampoCasilla
            etiqueta="Profundidad"
            texto="Automática"
            valor={q.profundidad === undefined}
            onCambio={(auto) => poner({ profundidad: auto ? undefined : 0 })}
          />
          {q.profundidad !== undefined && (
            <CampoNumero
              etiqueta="Al frente (px)"
              valor={q.profundidad}
              paso={5}
              onCambio={(profundidad) => poner({ profundidad }, 'prof')}
              onSoltar={soltar}
            />
          )}
          <CampoCasilla
            etiqueta="Pivote"
            texto={q.pivote ? `Automático (ahora en ${q.pivote[0]}, ${q.pivote[1]})` : 'Automático'}
            ayuda={q.pivote ? 'Marca para volver al automático' : 'Se mueve arrastrando la cruz en la mesa'}
            valor={!q.pivote}
            disabled={!q.pivote}
            onCambio={() => poner({ pivote: undefined })}
          />
          <h3>Giros sobre el pivote y movimiento</h3>
          <CamposAnimables editor={editor} r={r} lista={animablesDePieza(q.id)} />
          <h3>
            Puntos de altura
            <BotonIcono
              icono="mas"
              etiqueta="Agregar un punto de altura"
              disabled={!img}
              onClick={() => {
                const en = masCercano(q, img!, centro(q, img!) ?? [0, 0]);
                cambiar(agregarPunto(proyecto, r, q.id, puntoNuevo(img!, en)));
              }}
            />
          </h3>
          {!q.relieve?.length && (
            <p className="vacio">Sacan el frente de la pieza, o lo hunden con altura negativa: una nariz, una panza.</p>
          )}
          {q.relieve?.map((p, i) => (
            <CamposPunto key={i} editor={editor} r={r} q={q} p={p} i={i} />
          ))}
        </>
      )}
    </section>
  );
}

function CamposPunto({ editor, r, q, p, i }: { editor: Editor; r: RutaCapa; q: PiezaVolumen; p: PuntoRelieve; i: number }) {
  const { proyecto, cambiar, soltar, imagenes } = editor;
  const img = imagenes.get(q.fuente);
  const poner = (cambios: Partial<PuntoRelieve>, campo?: string) =>
    cambiar(cambiarPunto(proyecto, r, q.id, i, cambios), campo && `punto:${q.id}:${i}:${campo}`);
  return (
    <div className="punto" role="group" aria-label={`Punto ${i + 1}`}>
      <CampoNumero
        etiqueta={`${i + 1} · Altura`}
        valor={p.altura}
        paso={5}
        onCambio={(altura) => poner({ altura }, 'altura')}
        onSoltar={soltar}
        extra={
          <BotonIcono
            icono="borrar"
            etiqueta={`Borrar el punto ${i + 1}`}
            onClick={() => cambiar(borrarPunto(proyecto, r, q.id, i))}
          />
        }
      />
      <CampoCasilla
        etiqueta="Alcance"
        texto="Toda la pieza"
        valor={p.radio === undefined}
        disabled={!img}
        onCambio={(toda) => poner({ radio: toda ? undefined : puntoNuevo(img!, [p.x, p.y]).radio })}
      />
      {p.radio !== undefined && (
        <CampoNumero
          etiqueta="Radio (px)"
          valor={p.radio}
          paso={5}
          min={4}
          onCambio={(radio) => poner({ radio }, 'radio')}
          onSoltar={soltar}
        />
      )}
    </div>
  );
}

/** El muñeco entero: giro, luz y acabado. */
export function SeccionMuneco({ editor, r }: { editor: Editor; r: RutaCapa }) {
  const { proyecto, cambiar, soltar, tiempo } = editor;
  const capa = capaDe(proyecto, r);
  const v = capa.volumen!;
  const poner = (cambios: Partial<ParametrosVolumen>, campo?: string) =>
    cambiar(cambiarVolumen(proyecto, r, cambios), campo && `vol:${capa.id}:${campo}`);
  return (
    <section className="seccion" aria-label="Capa">
      <h2>Muñeco</h2>
      <CampoTexto
        etiqueta="Id"
        valor={capa.id}
        onCambio={(id) => cambiar(cambiarCapa(proyecto, r, (c) => ({ ...c, id })))}
      />
      <h3>Animables · en {tiempo.toFixed(2)} s</h3>
      <CamposAnimables editor={editor} r={r} lista={animablesDe(capa)} />
      <h3>Acabado</h3>
      <CampoOpciones
        etiqueta="Luz"
        valor={v.acabado ?? 'vinilo'}
        opciones={[
          { valor: 'pintado', etiqueta: 'Pintada' },
          { valor: 'vinilo', etiqueta: 'Por pieza' },
        ]}
        onCambio={(a) => poner({ acabado: a === 'pintado' ? 'pintado' : undefined })}
      />
      {v.acabado === 'pintado' && (
        <CampoOpciones
          etiqueta="Pinceladas"
          valor={String(v.pinceladas ?? 0)}
          opciones={[
            { valor: '0', etiqueta: 'Sin pinceladas' },
            { valor: '0.5', etiqueta: 'Finas' },
            { valor: '1', etiqueta: 'Medianas' },
            { valor: '2', etiqueta: 'Gruesas' },
            { valor: '3', etiqueta: 'Muy gruesas' },
            // Un valor escrito a mano en el proyecto se respeta.
            ...([0, 0.5, 1, 2, 3].includes(v.pinceladas ?? 0)
              ? []
              : [{ valor: String(v.pinceladas), etiqueta: String(v.pinceladas) }]),
          ]}
          onCambio={(n) => poner({ pinceladas: Number(n) || undefined })}
        />
      )}
      <CampoOpciones
        etiqueta="Bandas de luz"
        valor={String(v.bandas)}
        opciones={[
          { valor: '0', etiqueta: 'Sin bandas' },
          ...[2, 3, 4, 5, 6, 7, 8].map((n) => ({ valor: String(n), etiqueta: String(n) })),
        ]}
        onCambio={(n) => poner({ bandas: Number(n) })}
      />
      <CampoCasilla etiqueta="Brillo" valor={v.brillo} onCambio={(brillo) => poner({ brillo })} />
      <CampoCasilla etiqueta="Luz de borde" valor={v.borde} onCambio={(borde) => poner({ borde })} />
      <CampoNumero
        etiqueta="Contorno"
        valor={v.contorno}
        paso={0.5}
        min={0}
        max={100}
        onCambio={(contorno) => poner({ contorno }, 'contorno')}
        onSoltar={soltar}
      />
      <CampoNumero
        etiqueta="Grosor global"
        valor={v.grosor}
        paso={0.05}
        min={0.05}
        max={10}
        onCambio={(grosor) => poner({ grosor }, 'grosor')}
        onSoltar={soltar}
      />
      {v.acabado === 'pintado' && (
        <CampoColor
          etiqueta="Color de la luz"
          valor={v.color_luz ?? '#fff8ea'}
          onCambio={(color_luz) => poner({ color_luz }, 'color_luz')}
          onSoltar={soltar}
        />
      )}
      <CampoColor etiqueta="Sombra" valor={v.sombra} onCambio={(sombra) => poner({ sombra }, 'sombra')} onSoltar={soltar} />
      <CampoColor etiqueta="Tinta" valor={v.tinta} onCambio={(tinta) => poner({ tinta }, 'tinta')} onSoltar={soltar} />
      <CampoCasilla
        etiqueta="Colores propios"
        valor={capa.parametros.colores_originales ?? false}
        onCambio={(si) =>
          cambiar(
            cambiarCapa(proyecto, r, (c) => ({ ...c, parametros: { ...c.parametros, colores_originales: si } })),
          )
        }
      />
    </section>
  );
}
