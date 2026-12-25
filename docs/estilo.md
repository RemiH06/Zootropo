# Guía de estilo

Qué lenguaje visual busca Zootropo, de dónde sale cada rasgo y con qué parámetro se hace. Se estudia el lenguaje, no se copian personajes, planos ni cuadros: ninguna imagen de estas obras entra como insumo. Los dibujos de Remi mandan sobre todo lo que dice aquí; cuando lleguen, se miden y corrigen esta guía.

Los estilos de cada escena viven como datos en `taller/estilo.py` (`DESIERTO`, `AZOTEA`).

## Cómo leer cada rasgo

- **Fuente:** lo dice alguien del equipo (créditos, entrevista) o un análisis publicado, con enlace. Lo que es opinión del autor del análisis va marcado como opinión.
- **Por ver:** es la impresión de Remi o un rasgo conocido sin fuente leída. Se confirma viendo la obra, no se toma como dato.
- **En Zootropo:** el parámetro que lo hace hoy, o el hueco que falta (lista al final).

## Primer corte: cinco obras

Se eligieron porque tiran hacia lados distintos: paisaje y luz, poderes, surrealismo y cambio de registro, collage, y línea. Las otras nueve de `plan.md` (V2-19) entran después con la misma forma.

### Made in Abyss (paisaje, escenas, color)

| Rasgo | De dónde | En Zootropo |
|---|---|---|
| Fondos muy detallados, hasta la textura del yeso de cada edificio de Orth | Fuente: Tsukushi, entrevista en Animation Week | Fondo pintado por código (`azotea`, `dunas`); falta una capa de fondo general (hueco 6) |
| Dirección de arte de Osamu Masuyama, que viene de fondos de Ghibli y Shinkai | Fuente: Animation Week, ANN | Referencia de oficio, no un parámetro |
| Luz que cae desde arriba en todas las escenas grandes del episodio 1 | Fuente: análisis de Sakuga Blog (observación) | `luz_altura` alta y `resplandor` del `cine` |
| Planos pensados en vertical y formas redondas que dominan el mundo | Fuente: Sakuga Blog (observación) | Encuadre: resolución vertical de la toma y composición; las formas, en el dibujo |
| Personajes chatos y redondos (*stubby*) contra un mundo enorme | Fuente: Tsukushi (descripción suya) | Proporciones del muñeco; contraste de escala con la toma `lejos` del desierto |
| Paleta que cambia por capa del abismo, perspectiva de color con la profundidad | Por ver | `niebla` y `bruma` de `dunas` lo hacen solo en el desierto (hueco 6) |

### Mob Psycho 100 (personajes, poderes, luces)

| Rasgo | De dónde | En Zootropo |
|---|---|---|
| Secuencias de pintura sobre vidrio, con aspecto de óleo, en los créditos del episodio 1 | Fuente: créditos (Miyo Sato, *paint-on-glass*), Sakuga Blog | Acabado `pintado` con `pinceladas` grandes (hasta 4) |
| Línea bocetada y caras que se deforman en el resto del episodio; una apertura de línea fina y limpia | Fuente: Sakuga Blog (opinión del autor) | `contorno` parejo hoy; falta línea con temblor y grosor variable (hueco 2) |
| Fantasmas en neón holográfico | Fuente: Sakuga Blog (observación) | `resplandor` es de toda la toma; falta brillo por capa (hueco 5) |
| *Smears* en brazos y manos, poses exageradas | Fuente: Sakuga Blog (observación) | Falta (hueco 4) |
| Todo dibujado a mano: ningún equipo de CG en los créditos del episodio 1 | Fuente: créditos | Coincide con la regla de Zootropo: el mecanismo es explicable, nada genera |
| Auras de los poderes con capas de color y contorno propio | Por ver | `humo` hace columnas, no auras; falta |

### FLCL (personajes, surrealismo)

| Rasgo | De dónde | En Zootropo |
|---|---|---|
| Sin estilo único: cada animador empujó el suyo, el look cambia por escena y por episodio | Fuente: Tsurumaki en *FLCLick Noise*, vía el blog de Pettersson | Ya se puede: `volumen`, `acabado` y `cine` van por capa y por toma |
| Ritmo de comercial o video promocional, corto y muy denso | Fuente: Tsurumaki, *Pulp* 2002 | Cortes y duración de toma; sin música en Zootropo (el montaje es de 1.3 o Crewtive) |
| Animación hecha según la música elegida antes | Fuente: el blog de Pettersson (lectura suya) | Hoy no hay pistas por compás (hueco 7) |
| Escenas que pasan a páginas de manga | Fuente: ComicsAlliance (opinión, sin detalle) | `cine.efectos` con `halftone` (hueco 1, hecho); faltan las viñetas |
| Blanco y negro con trama en esas páginas | Por ver | `cine.efectos` con `halftone` gris o `dither` de dos niveles |

### Madoka Magica (escenas, poderes, paisajes surreales)

| Rasgo | De dónde | En Zootropo |
|---|---|---|
| Las brujas y sus laberintos los diseñó Gekidan Inu Curry, que además escribió su historia | Fuente: Sakuga Blog (Urobuchi en Otakon 2012) | Referencia de método: el diseño de un ser sale de su historia |
| Collage de papel, stop motion, materiales hechos a mano | Fuente: Sakuga Blog | Las piezas de un `.ora` ya son recortes: `volumen` con `bandas=0` y `contorno=0` es papel plano. Falta textura de material por pieza (hueco 3) |
| Influencia de la animación rusa y checa (marionetas; Trnka y Švankmajer, según el blog) | Fuente: la dupla lo dice; los nombres son del blog | Referencia de estudio (obras con licencia propia: se ven, no se usan) |
| Laberintos con color fuerte, capas de collage, texturas raras y movimiento errático, distintos al resto de la serie | Fuente: Variety, citada en Wikipedia, los llama collages de recortes; lo demás es de artículos de divulgación (por ver) | Cambio de estilo por toma (como FLCL); cadencia distinta por capa (hueco 3) |

### Chainsaw Man, manga (diseño de personajes y demonios)

| Rasgo | De dónde | En Zootropo |
|---|---|---|
| Línea gruesa y suelta, de boceto | Fuente: ANN, Sean Aitchison (opinión) | Hueco 2 |
| Demonios hechos de masas de líneas que forman su silueta | Fuente: ANN (opinión) | Falta: rayado que llena una forma (hueco 2) |
| Contraste fuerte de blanco y negro | Fuente: ANN (opinión) | `bandas=2` con `contraste` alto; `cine.efectos` con `dither` o `halftone` |
| Salpicadura de sangre y de línea cinética en los golpes | Fuente: ANN (opinión) | Hueco 4 |
| Caras feas y contorsionadas para los nervios | Fuente: ANN (opinión) | Actuación del dibujo: `cara.py` y las bocas de la azotea |
| Neón, negro y rojo sangre en portadas y créditos | Fuente: ANN (opinión sobre el anime) | Paleta por momento (hueco 5) |

## Lo que dicen las cinco juntas

- **Cambiar de registro a media obra es parte del estilo.** FLCL, Mob Psycho y Madoka pasan de un lenguaje a otro según la escena. Zootropo ya lo permite porque todo va por capa y por toma, y es un punto a su favor: un cambio de registro es otro juego de parámetros, no otro programa.
- **La línea pesa.** Mob Psycho y Chainsaw Man dependen de una línea viva, y hoy el contorno de Zootropo es parejo. Es el hueco que más se nota.
- **El material se ve.** Pintura sobre vidrio, collage de papel, yeso pintado: las cinco enseñan con qué están hechas. El acabado `pintado` va en esa dirección; falta el papel.

## Huecos, en orden

Cada uno con el módulo donde cabe. Ninguno se empieza sin que Remi lo apruebe.

1. ~~**Semitono y tramado dentro de la toma.**~~ Hecho (2026-12-24): `cine.efectos` recibe el objeto `finish` de Proun, el mismo de `zootropo filtrar`, y se aplica después de la cámara. Para una página de manga, la cámara en cero y un semitono gris:

   ```json
   "cine": { "resplandor": 0, "vineta": 0, "grano": 0, "contraste": 0.5,
             "efectos": { "halftone": { "cell": 0.004, "ink": "#140b10", "paper": "#f2ece0" } } }
   ```

   También `"dither": { "levels": 2, "mode": "bayer" }` (tramado), `"halftone": { "mode": "cmyk" }` (cómic a color) y los demás de `efectos::ORDEN`. Muestras en `salidas/proceso/manga/`. Lo que enseñaron: la trama sobre todo el cuadro no da manga, porque los medios tonos oscuros se vuelven un solo campo de puntos y la cara se pierde. El manga deja el papel blanco, la línea en tinta y la trama solo en la sombra; para eso faltan la línea (hueco 2) y la trama por zonas, y se puede probar subir los medios con `brightness` y `contrast` antes de la trama. También faltan las viñetas: componer varias tomas en una página.
2. **Línea con temblor y grosor variable, y rayado que llena una forma.** Sirve a Mob Psycho y a Chainsaw Man.
   - Hecho (2026-12-24): `temblor` en la capa `volumen` cambia el grosor del contorno a lo largo de la línea (de 0.3 a 1.7 veces con 1), pegado al dibujo y no a la pantalla; `hervor` lo redibuja tantas veces por segundo (12: a doses). En cero no cambian nada. Muestras en `salidas/proceso/linea/`.
   - Lo que enseñaron: con el acabado `pintado` el contorno no es tinta sino el color de la pieza oscurecido, y el temblor casi no se ve.
   - Hecho también (2026-12-24): `linea_tinta` pone el contorno en tinta con el acabado `pintado`, y `rayado` (`espacio`, `angulo`, `umbral`, `cruzado`) pone líneas de tinta donde la luz bajó, en las coordenadas del dibujo de cada pieza, más anchas hacia lo negro y cruzadas en lo más oscuro. Va al final, con toda la luz puesta, y sirve en los dos acabados. Muestras en `salidas/proceso/rayado/`: la línea se lee como pluma y, con el cine en blanco y negro (saturación 0, brillo y contraste en `efectos`), la toma se lee como manga, cosa que el semitono no lograba.
   - Hecho también (2026-12-24): el rayado sigue la forma. `curva` (de 0 a 60 grados, 45 por defecto) inclina hacia la cámara los planos que cortan las líneas, así que se doblan donde la pieza se abulta, como las líneas que rodean un cuello en una ilustración a pluma. La altura que usan se suaviza antes (2 % del lado del muñeco): con la altura tal cual, las líneas seguían cada pliegue y salían vetas de madera. Muestras en `salidas/proceso/forma/`: a 45 cuello y venda se leen redondos; a 70 los cortes van casi paralelos a la superficie y sale un mapa topográfico, por eso el tope es 60.
   - Hecho también (2026-12-25): las líneas se afinan hasta desaparecer donde la pieza queda casi paralela a sus planos (la punta de un codo, una frente). Antes una sola línea cubría toda la cima y salía una mancha. En pantalla ninguna pasa de 1.4 veces su ancho en plano (`TOPE_RAYA`).
   - Hecho también (2026-12-24): lo oscuro del dibujo. `papel` (0 a 1) aclara la pieza a papel y hace que las líneas midan lo oscuro del tono y no solo cuánto bajó la luz; esa oscuridad se estira en cada cuadro del 5 % más claro al 5 % más oscuro. `negro` pone tinta llena desde una oscuridad, como el negro sólido del pelo en el manga. Muestras en `salidas/proceso/oscuro/`: sin estirar todo quedaba en la misma retícula; con `papel` 1 y `negro` 0.85 el pelo es negro con sus mechones, la cara queda rayada con el lado de la luz en blanco y la venda en papel.
   - Hecho también (2026-12-24): los colores que sobreviven. `color` (0 a 1) es la saturación desde la que un color del dibujo se queda como es: ni se raya, ni se vuelve papel, ni cuenta al estirar lo oscuro. En la orilla el color se mezcla con el de junto y pierde saturación: sobre piel clara los anillos salían rotos, y sobre un tono oscuro salen enteros. Muestras en `salidas/proceso/kushim/`.
   - Lo que enseñó un personaje casi todo a color (la bestia, 2026-12-25): lo que se estira puede ser solo tinta o solo hueso, y entonces la tinta salía papel y la sombra del cráneo, negro lleno. Con `color`, el estirado siempre abarca hasta el tono 0.75 (`MEDIO_TONO`). Y en lo delgado (garras, mechones, puntas de asta) asomaba el fondo entre la línea y la forma: con `linea_tinta` el contorno se dibuja también por detrás. Lo casi negro de un personaje a color tiene que llevar saturación arriba del corte, o se vuelve tinta plana y pierde su forma. Muestras en `salidas/proceso/bestia/`.
   - El corte de `estilo.MAR` bajó de 0.6 a 0.45 (2026-12-25) para poder apagar el pelo de la bestia: el paso de luz a sombra de `pintado` sube la saturación hasta 45 %, así que un color sale más vivo que en su paleta.
   - Pendiente: el ángulo de partida es uno para todas las piezas; las líneas del rayado no cambian de grosor a lo largo.
3. **Textura de material por pieza y cadencia por capa** (a doses o a treses, como ya hace `humo`). En `capas/volumen.rs`. Sirve a Madoka.
4. **Cuadros de impacto y *smears*:** deformar una pieza según su velocidad, y cuadros sueltos de alto contraste. Va con la biblioteca de movimientos.
5. **Brillo y paleta por capa o por momento:** resplandor solo de una capa, y una paleta que cambia con una pista. En `cine.rs` y en las pistas.
   - Hecho (2026-12-24): resplandor por color. Con `cine.color` solo brilla lo que tiene al menos esa saturación, y el halo tiñe en vez de sumar luz, porque sobre papel blanco sumar no se ve. Falta la paleta que cambia con una pista.
   - Hecho (2026-12-25): luz propia. Una pieza con `luz_propia` se ve del color de su dibujo, sin sombra ni rayado, y así pasa entera el umbral del resplandor. Los ojos de la bestia la usan; sin ella la luz los sombreaba y no alcanzaban a brillar.
6. **Fondo pintado general con perspectiva de color:** lo que `dunas` hace con `niebla` y `bruma`, para cualquier fondo. Una capa nueva en `capas/`.
7. **Pistas por compás:** marcar el tiempo de una toma por golpes de música. Toca el formato; va después de hablarlo con Remi, porque el montaje vive fuera.

## Lo que sigue

- Remi confirma o corrige lo marcado «por ver», viendo las obras.
- Tus dibujos en papel: grosor de línea, cómo resuelves la sombra y proporciones. Lo que midan manda sobre esta guía.
- Las otras nueve obras con la misma tabla.

## Fuentes

- Made in Abyss: [entrevista a Tsukushi y Kojima, Animation Week](https://animation-week.com/made_in_abyss_interview/); [notas de producción 1, Sakuga Blog](https://blog.sakugabooru.com/2017/07/08/made-in-abyss-production-notes-1/); [entrevista a Kevin Penkin, ANN](https://www.animenewsnetwork.com/feature/2017-10-04/interview-made-in-abyss-composer-kevin-penkin/.122246).
- Mob Psycho 100: [episodio 1, Sakuga Blog](https://blog.sakugabooru.com/2016/07/11/mob-psycho-100-episode-1/); [entrevista al equipo, ANN](https://animenewsnetwork.com/feature/2019-09-09/interview-the-staff-of-mob-psycho-100/.150874).
- FLCL: [el proceso creativo, blog de H. Pettersson](https://vghpe.github.io/posts/flcl-creative-process) (cita *FLCLick Noise*, Mynavi y *Pulp*); [Screen and page, ComicsAlliance](https://comicsalliance.com/screen-and-page-flcl-manga-anime/).
- Madoka Magica: [Gekidan Inu Curry, Sakuga Blog](https://blog.sakugabooru.com/2019/09/16/gekidan-inu-curry/); [Gekidan Inu Curry, Wikipedia](https://en.wikipedia.org/wiki/Gekidan_Inu_Curry).
- Chainsaw Man: [The Chainsaw Man anime's style feels off, ANN](https://www.animenewsnetwork.com/feature/2022-11-18/the-chainsaw-man-anime-style-feels-off/.191720).

No se pudieron leer (403): los análisis de Medium sobre Mob Psycho y Chainsaw Man. Ninguna fuente leída da datos técnicos de paleta, grosor de línea ni software: para eso harían falta artbooks o entrevistas con los equipos de color y fotografía.
