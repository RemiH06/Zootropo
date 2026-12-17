// Prueba de punta a punta del panel de piezas (V2.4): desde un proyecto vacío, importa
// el gato por capas y arma su toma con el ratón y los campos, sin tocar el JSON; lo
// guarda y lo renderiza con el CLI. Es el criterio de cierre de la iteración, simulado.
//
//   npm run wasm && node scripts/e2e-munecos.ts [carpeta para capturas]

import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { Nucleo } from '../src/nucleo.ts';
import type { PiezaVolumen, Proyecto } from '../src/proyecto.ts';
import { leerAsset } from './assets.ts';
import { anotar, campo, capturas, cerrar, cli, cuadros, erroresConsola, fingido, hashLienzo, page, raiz, sha256, verificar } from './e2e-comun.ts';

const boton = (nombre: string | RegExp) => page.getByRole('button', { name: nombre });
const estado = async () => (await page.locator('.estado').textContent()) ?? '';
const pintados = () => page.evaluate(() => Number(document.querySelector('canvas')!.dataset.pintados ?? 0));

async function guardado(): Promise<Proyecto> {
  await page.keyboard.press('Control+s');
  await page.waitForTimeout(300);
  return JSON.parse(fingido.guardado) as Proyecto;
}
async function pieza(id: string): Promise<PiezaVolumen> {
  return (await guardado()).escenas[0].tomas[0].capas[0].volumen!.piezas.find((q) => q.id === id)!;
}

/** Punto de la pantalla donde cae un pixel del dibujo en la mesa. */
const enMesa = (x: number, y: number) =>
  page.evaluate(
    ([px, py]) => {
      const svg = document.querySelector<SVGSVGElement>('.mesa svg')!;
      const p = new DOMPoint(px, py).matrixTransform(svg.getScreenCTM()!);
      return { x: p.x, y: p.y };
    },
    [x, y],
  );

async function arrastrar(de: { x: number; y: number }, a: { x: number; y: number }) {
  await page.mouse.move(de.x, de.y);
  await page.mouse.down();
  await page.mouse.move((de.x + a.x) / 2, (de.y + a.y) / 2);
  await page.mouse.move(a.x, a.y, { steps: 4 });
  await page.mouse.up();
}

try {
  const trabajo = mkdtempSync(join(tmpdir(), 'zootropo-muneco-'));
  fingido.proyecto = join(trabajo, 'gato.zoo.json');
  // Una copia, para guardarle cambios como haría Krita.
  const ora = join(trabajo, 'gato.ora');
  copyFileSync(join(raiz, 'muestras/gato-piezas.ora'), ora);
  fingido.porElegir = [ora];
  await boton('Proyecto nuevo').click();
  await page.waitForTimeout(300);

  // Importar: 6 piezas, ya cosidas.
  await boton('+ muñeco').click();
  await page.locator('.mesa svg').waitFor({ timeout: 30_000 });
  verificar((await estado()).includes('6 piezas'), `importa 6 piezas: «${await estado()}»`);
  verificar((await pieza('oreja-derecha')).padre === 'cabeza' && (await pieza('cola')).padre === 'cuerpo', 'los padres vienen propuestos');
  verificar((await guardado()).assets.every((a) => a.ruta === 'gato.ora' && a.capa === a.id), 'los assets son capas del .ora');
  verificar(!readdirSync(trabajo).some((f) => f.endsWith('.piezas')), 'y no se copió ningún PNG');
  anotar('Importar: 6 piezas con padres propuestos, leídas del .ora, sin tocar el JSON');
  await campo(page, 'Duración (s)', '2');
  const giro = (await guardado()).escenas[0].tomas[0].capas[0].pistas[0].keyframes;
  verificar(giro.at(-1)!.t === 2, 'al acortar la toma, el giro sigue llegando hasta el final');
  await page.screenshot({ path: join(capturas, 'm1-importado.png') });

  // Elegir en la mesa: un clic en la cabeza (los ojos cuentan como cabeza).
  const ojo = await enMesa(455, 290);
  await page.mouse.click(ojo.x, ojo.y);
  await page.getByRole('heading', { name: 'Pieza cabeza' }).waitFor();

  // Pivote: la cruz empieza en la unión con el cuerpo y se arrastra.
  const cruz = page.locator('.asa-pivote');
  const caja = (await cruz.boundingBox())!;
  const destino = await enMesa(512, 440);
  await arrastrar({ x: caja.x + caja.width / 2, y: caja.y + caja.height / 2 }, destino);
  const pivote = (await pieza('cabeza')).pivote!;
  verificar(Math.hypot(pivote[0] - 512, pivote[1] - 440) < 4, `el pivote queda donde se soltó (${pivote})`);
  // Con el teclado, un pixel.
  await page.keyboard.press('ArrowRight');
  verificar((await pieza('cabeza')).pivote![0] === pivote[0] + 1, 'la flecha mueve el pivote un pixel');
  anotar(`Pivote: arrastrado a ${pivote} y movido con el teclado`);

  // Punto de altura con doble clic, y arrastrado.
  const nariz = await enMesa(512, 340);
  await page.mouse.dblclick(nariz.x, nariz.y);
  await page.locator('.asa-altura').waitFor();
  await campo(page, '1 · Altura', '50');
  await arrastrar(nariz, await enMesa(512, 350));
  const [punto] = (await pieza('cabeza')).relieve!;
  verificar(punto.altura === 50 && Math.abs(punto.y - 350) < 4, `el punto de altura queda en ${JSON.stringify(punto)}`);
  // Fuera de la pieza no se acepta.
  await arrastrar(await enMesa(punto.x, punto.y), await enMesa(30, 30));
  verificar((await pieza('cabeza')).relieve![0].y === punto.y, 'un punto soltado fuera de la pieza regresa');
  anotar(`Punto de altura: ${JSON.stringify(punto)}; fuera de la pieza no se acepta`);

  // Forma: bisel en la cola, y regreso con deshacer.
  await boton(/^cola /).click();
  await page.getByLabel('Perfil').selectOption('bisel');
  verificar((await pieza('cola')).perfil === 'bisel', 'la cola pasa a bisel');
  await page.keyboard.press('Control+z');
  verificar((await pieza('cola')).perfil === undefined, 'deshacer regresa la cola a globo');

  // Padres: la cabeza no se puede coser a su oreja.
  await boton(/^cabeza /).click();
  const opciones = await page.getByLabel('Cosida a').locator('option').allTextContents();
  verificar(!opciones.includes('oreja-derecha') && opciones.includes('cuerpo'), `padres posibles de la cabeza: ${opciones}`);

  // Ladear la cabeza: −15° al inicio, 15° al final.
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Home');
  await campo(page, 'Ladeo', '-15');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('End');
  await campo(page, 'Ladeo', '15');
  const pistas = (await guardado()).escenas[0].tomas[0].capas[0].pistas;
  const ladeo = pistas.find((p) => p.pieza === 'cabeza' && p.parametro === 'rotacion');
  verificar(ladeo?.keyframes.length === 2, 'el ladeo de la cabeza tiene 2 keyframes');
  verificar(ladeo.keyframes[1].t < 2, 'Fin lleva al último cuadro de la toma ya acortada');
  verificar((await page.getByRole('button', { name: /^Keyframe de ladeo de cabeza en/ }).count()) === 2, 'y se ven en la línea de tiempo');
  anotar('Giro por pieza: ladeo de la cabeza con 2 keyframes, desde el inspector');

  // Revisar desde otro ángulo no cambia el proyecto.
  await page.waitForTimeout(1500);
  const antes = fingido.guardado;
  const lienzo = (await page.locator('canvas').boundingBox())!;
  const medio = { x: lienzo.x + lienzo.width / 2, y: lienzo.y + lienzo.height / 2 };
  const previos = await pintados();
  await page.mouse.move(medio.x, medio.y);
  await page.mouse.down();
  for (let i = 1; i <= 20; i++) {
    await page.mouse.move(medio.x - i * 8, medio.y);
    await page.waitForTimeout(50);
  }
  const alArrastrar = (await pintados()) - previos;
  await page.mouse.up();
  await boton('Volver a la animación').waitFor();
  await page.waitForTimeout(2500);
  await page.screenshot({ path: join(capturas, 'm2-revisando.png') });
  await guardado();
  verificar(fingido.guardado === antes, 'girar la vista no cambia el proyecto');
  verificar(alArrastrar >= 4, `la vista sigue al ratón mientras se arrastra (${alArrastrar} cuadros en 1 s)`);
  anotar(`Revisión por los lados: ${alArrastrar} cuadros en 1 s de arrastre; el proyecto no cambia`);
  await boton('Volver a la animación').click();

  // RNF-03 con un muñeco: el lienzo es el cuadro del núcleo.
  await page.getByLabel('Calidad').selectOption('0.25');
  await page.keyboard.press('Escape');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Home');
  await cuadros(page, 20);
  await page.waitForTimeout(1500);
  const proyecto = await guardado();
  const nucleo = await Nucleo.crear(readFileSync(join(raiz, 'target/wasm32-unknown-unknown/release/zootropo_wasm.wasm')));
  for (const a of proyecto.assets) nucleo.asset(a.id, leerAsset(trabajo, a));
  nucleo.cargar(fingido.guardado, 'toma-1', 480, 270, 24);
  verificar((await hashLienzo(page)) === sha256(nucleo.dibujar(20)), 'el cuadro 20 del lienzo es el del núcleo');
  anotar('RNF-03: el cuadro del muñeco en el lienzo es idéntico al del núcleo');

  // Animar y reproducir.
  await page.getByRole('button', { name: 'Animar', exact: true }).click();
  await boton('Toma animada').waitFor({ timeout: 300_000 });
  anotar((await estado()).replace(/^● /, ''));
  await page.screenshot({ path: join(capturas, 'm3-animada.png') });

  // Otra versión del dibujo: la cabeza corrida y sin cola. Los ajustes se quedan.
  const otro = join(trabajo, 'gato-2');
  mkdirSync(otro);
  for (const a of proyecto.assets) if (a.id !== 'cola') writeFileSync(join(otro, `${a.id}.png`), leerAsset(trabajo, a));
  copyFileSync(join(otro, 'cuerpo.png'), join(otro, 'cabeza.png'));
  fingido.porElegir = [otro];
  const hashAntes = await hashLienzo(page);
  await boton('Actualizar el dibujo').click();
  await page.waitForFunction(() => document.querySelector('.estado')?.textContent?.includes('Dibujo actualizado'));
  verificar((await estado()).includes('quitadas: cola'), `avisa qué cambió: «${await estado()}»`);
  const nueva = await pieza('cabeza');
  verificar(nueva.pivote![0] === pivote[0] + 1 && nueva.relieve![0].altura === 50, 'la cabeza conserva pivote y punto de altura');
  await page.waitForTimeout(2500);
  verificar((await hashLienzo(page)) !== hashAntes, 'la vista muestra el dibujo nuevo');
  await page.keyboard.press('Control+z');
  await page.waitForTimeout(3000);
  verificar((await hashLienzo(page)) === hashAntes, 'deshacer regresa el dibujo anterior, también en la vista');
  verificar((await pieza('cola')) !== undefined, 'y sus piezas');
  anotar('Actualizar el dibujo: conserva pivote, altura y keyframes; deshacer regresa la versión anterior');

  // Un detalle se apaga con su pista, y vuelve.
  await boton(/^detalle-ojos /).click();
  await campo(page, 'Visible', '0');
  await page.waitForTimeout(2500);
  const sinOjos = await hashLienzo(page);
  verificar(sinOjos !== hashAntes, 'con «Visible» en 0 los ojos desaparecen');
  await campo(page, 'Visible', '1');
  await page.waitForTimeout(2500);
  verificar((await hashLienzo(page)) === hashAntes, 'y en 1 vuelven, igual que antes');
  await campo(page, 'Mover en X (px)', '15');
  await page.waitForTimeout(2500);
  verificar((await hashLienzo(page)) !== hashAntes, 'con «Mover en X» los ojos se corren');
  await campo(page, 'Mover en X (px)', '0');
  await page.waitForTimeout(2500);
  verificar((await hashLienzo(page)) === hashAntes, 'y en 0 regresan a su lugar');
  anotar('Detalle: se apaga, se prende y se corre con sus pistas');

  // Humo: nace como capa propia, se ve y se ajusta desde el inspector.
  await boton('+ humo').click();
  await page.getByRole('heading', { name: 'Humo', exact: true }).waitFor();
  await page.waitForTimeout(2500);
  const conHumo = await hashLienzo(page);
  verificar(conHumo !== hashAntes, 'la capa de humo se ve en el lienzo');
  await campo(page, 'Viento', '-0.6');
  await page.waitForTimeout(2500);
  verificar((await hashLienzo(page)) !== conHumo, 'cambiar el viento cambia el humo');
  verificar((await guardado()).escenas[0].tomas[0].capas[1].humo!.viento === -0.6, 'y queda en el proyecto');
  await page.screenshot({ path: join(capturas, 'm5-humo.png') });
  anotar('Humo: capa agregada y ajustada desde el inspector');

  // El CLI renderiza lo guardado, con alfa.
  const video = join(capturas, 'gato-del-editor.mov');
  const salida = execFileSync(cli, ['render', fingido.proyecto, '--salida', video, '--transparente', '--resolucion', '960x540'], { encoding: 'utf8' });
  anotar(`CLI sobre lo guardado: ${salida.trim().split('\n').join(' · ')}`);

  // El .ora cambió en su lugar (guardar en Krita): al abrir se avisa, y actualizar lo arregla.
  copyFileSync(join(raiz, 'muestras/remi/personaje.ora'), ora);
  await boton('Abrir proyecto').click();
  await page.waitForFunction(() => document.querySelector('.estado')?.textContent?.includes('cambió'));
  fingido.porElegir = [ora];
  await boton('Actualizar el dibujo').click();
  await page.waitForFunction(() => document.querySelector('.estado')?.textContent?.includes('Dibujo actualizado'));
  await page.waitForTimeout(3000);
  const alDia = await guardado();
  verificar(alDia.assets.every((a) => a.ruta === 'gato.ora' && leerAsset(trabajo, a).length > 0), 'los assets son los del .ora guardado');
  const deNuevo = await Nucleo.crear(readFileSync(join(raiz, 'target/wasm32-unknown-unknown/release/zootropo_wasm.wasm')));
  for (const a of alDia.assets) deNuevo.asset(a.id, leerAsset(trabajo, a));
  await page.getByLabel('Calidad').selectOption('0.25');
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('Home');
  await cuadros(page, 5);
  await page.waitForTimeout(2500);
  deNuevo.cargar(fingido.guardado, 'toma-1', 480, 270, 24);
  verificar((await hashLienzo(page)) === sha256(deNuevo.dibujar(5)), 'el lienzo muestra el dibujo guardado');
  anotar('Dibujo guardado en su lugar: se avisa al abrir y «Actualizar el dibujo» lo pone al día');

  // Ventana mínima: nada se sale.
  await page.setViewportSize({ width: 960, height: 600 });
  await page.waitForTimeout(500);
  await page.screenshot({ path: join(capturas, 'm4-minima.png') });

  verificar(erroresConsola.length === 0, `sin errores en la consola: ${erroresConsola.join(' | ')}`);
  anotar(`Capturas en ${capturas}`);
} catch (e) {
  await page.screenshot({ path: join(capturas, 'fallo.png') });
  console.error('estado:', await estado(), '| consola:', erroresConsola.join(' | '), '| capturas:', capturas);
  throw e;
} finally {
  await cerrar();
}
