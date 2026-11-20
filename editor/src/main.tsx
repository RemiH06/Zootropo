import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App.tsx';
import './estilos.css';
import { Nucleo } from './nucleo.ts';
import { VistaPrevia } from './vista-previa.ts';

const raiz = createRoot(document.getElementById('raiz')!);

// El núcleo se compila una vez: la ventana lo usa para validar cada cambio y cada
// worker de la vista previa crea su propia instancia del mismo módulo.
async function iniciar() {
  const respuesta = await fetch('/zootropo.wasm');
  if (!respuesta.ok) throw new Error('falta zootropo.wasm: corre `npm run wasm`');
  const modulo = await WebAssembly.compileStreaming(respuesta);
  const nucleo = await Nucleo.desdeModulo(modulo);
  const vista = new VistaPrevia(modulo, VistaPrevia.cuantos());
  raiz.render(
    <StrictMode>
      <App nucleo={nucleo} vista={vista} />
    </StrictMode>,
  );
}

iniciar().catch((e: Error) => {
  raiz.render(
    <p role="alert" style={{ padding: 24, color: 'var(--rojo)' }}>
      No se pudo cargar el núcleo de Zootropo: {e.message}
    </p>,
  );
});
