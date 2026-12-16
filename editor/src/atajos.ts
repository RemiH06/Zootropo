// Atajos de teclado del editor, para el panel de ayuda (tecla ?). Los manejan App y
// Lienzo; si se agrega uno allá, va también aquí.

export const ATAJOS: { grupo: string; lista: [tecla: string, que: string][] }[] = [
  {
    grupo: 'Proyecto',
    lista: [
      ['Ctrl+N', 'Proyecto nuevo'],
      ['Ctrl+O', 'Abrir proyecto'],
      ['Ctrl+S', 'Guardar'],
      ['Ctrl+Shift+S', 'Guardar como'],
      ['Ctrl+I', 'Agregar figura'],
      ['Ctrl+E', 'Exportar la toma a video'],
      ['Ctrl+Z', 'Deshacer'],
      ['Ctrl+Y', 'Rehacer'],
      ['Supr', 'Borrar el keyframe elegido'],
      ['?', 'Ver los atajos'],
    ],
  },
  {
    grupo: 'Vista previa',
    lista: [
      ['A', 'Animar: calcular todos los cuadros de la toma'],
      ['Esc', 'Cancelar la animación en curso'],
      ['Espacio', 'Reproducir o pausar (anima antes si hace falta)'],
      ['← →', 'Cuadro anterior o siguiente'],
      ['Shift+← →', 'Un segundo atrás o adelante'],
      ['Inicio, Fin', 'Primer o último cuadro'],
      ['1, 2, 3', 'Calidad completa, mitad o cuarto'],
    ],
  },
  {
    grupo: 'Mesa de piezas, con un asa enfocada',
    lista: [
      ['Flechas', 'Mover el pivote o el punto un pixel del dibujo'],
      ['Shift+flechas', 'Moverlo diez'],
      ['Supr', 'Borrar el punto, o volver al pivote automático'],
    ],
  },
];

/** Si la tecla viene de un campo donde escribir, sus atajos de una sola tecla no aplican. */
export function enCampo(e: KeyboardEvent): boolean {
  const t = e.target;
  return t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement;
}
