// Llamadas al backend de Tauri (editor/src-tauri). Los diálogos de archivo se abren
// allá: cada función devuelve null si se canceló.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Importado } from './piezas.ts';
import type { Asset } from './proyecto.ts';

export interface Abierto {
  ruta: string;
  json: string;
}

export interface AssetElegido {
  ruta: string;
  hash: string;
  nombre: string;
}

export interface Exportado {
  ruta: string;
  hash: string;
}

/** Hay backend: la página corre dentro de Tauri y no en un navegador suelto. */
export const enTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const nuevo = (json: string) => invoke<Abierto | null>('nuevo', { json });
export const abrir = () => invoke<Abierto | null>('abrir');
export const guardar = (json: string) => invoke<void>('guardar', { json });
export const guardarComo = (json: string) => invoke<Abierto | null>('guardar_como', { json });
export const elegirAsset = () => invoke<AssetElegido | null>('elegir_asset');

export interface Actualizado {
  json: string;
  nuevas: string[];
  quitadas: string[];
  con_puntos_movidos: string[];
}

export const actualizarMuneco = (json: string, toma: string, capa: string) =>
  invoke<Actualizado | null>('actualizar_muneco', { json, toma, capa });

export const importarMuneco = () => invoke<Importado | null>('importar_muneco');

export async function leerAsset({ ruta, capa, hash }: Asset): Promise<Uint8Array> {
  return new Uint8Array(await invoke<ArrayBuffer>('leer_asset', { ruta, capa, hash }));
}

export async function exportar(
  json: string,
  toma: string,
  transparente: boolean,
  progreso: (cuadro: number, total: number) => void,
): Promise<Exportado | null> {
  const dejar = await listen<{ cuadro: number; total: number }>('exportar-progreso', (e) =>
    progreso(e.payload.cuadro, e.payload.total),
  );
  try {
    return await invoke<Exportado | null>('exportar', { json, toma, transparente });
  } finally {
    dejar();
  }
}
