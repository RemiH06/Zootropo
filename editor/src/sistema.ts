// Llamadas al backend de Tauri (editor/src-tauri). Los diálogos de archivo se abren
// allá: cada función devuelve null si se canceló.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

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

export async function leerAsset(ruta: string, hash: string): Promise<Uint8Array> {
  return new Uint8Array(await invoke<ArrayBuffer>('leer_asset', { ruta, hash }));
}

export async function exportar(
  json: string,
  toma: string,
  progreso: (cuadro: number, total: number) => void,
): Promise<Exportado | null> {
  const dejar = await listen<{ cuadro: number; total: number }>('exportar-progreso', (e) =>
    progreso(e.payload.cuadro, e.payload.total),
  );
  try {
    return await invoke<Exportado | null>('exportar', { json, toma });
  } finally {
    dejar();
  }
}
