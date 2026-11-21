package p1

// P1 · Del dibujo al volumen, pasos 1 a 4 (plan.md §8).
//
//   odin run taller/p1 -o:speed                      ventana con controles
//   odin run taller/p1 -o:speed -- dibujo.png        además, una imagen propia
//   odin run taller/p1 -o:speed -- -lamina salidas/taller
//                                                    lámina de todas las figuras y sale
//   odin run taller/p1 -o:speed -- -lamina3d salidas/taller
//                                                    lámina de la malla girada y sale
//   odin run taller/p1 -o:speed -- -medir            300 cuadros de relieve y 300 de malla
//                                                    sin tope de fps; imprime fps y guarda captura
//
// Las figuras de archivo salen de muestras/. Si la carpeta de trabajo no la tiene (al
// abrirlo con doble clic es taller/p1), se busca hacia arriba desde el .exe.

import "core:c"
import "core:fmt"
import "core:math"
import "core:os"
import "core:path/filepath"
import "core:strings"
import "core:time"
import rl "vendor:raylib"

Estado :: struct {
	figura:    Figura,
	archivo:   cstring, // imagen del argumento, si hay
	perfil:    Perfil,
	inflado:   f32,
	vista:     Vista,
	luz:       Luz,
	estilo:    Estilo,
	campo:     Campo,
	alturas:   []f32,
	normal:    [][3]f32,
	pixeles:   []rl.Color,
	preparar_ms: f64,
	// Paso 3: malla 3D. Solo existe con contexto de OpenGL (ventana o lámina 3D).
	malla:     Malla,
	con_malla: bool,
	camara:    Camara,
}

estado_crear :: proc() -> Estado {
	return Estado {
		figura = .Gato,
		perfil = .Circular,
		inflado = 1,
		vista = .Sombreado,
		luz = {azimut = 135, elevacion = 40},
		estilo = {bandas = 3, especular = true, borde = true, contorno = true},
		campo = campo_crear(),
		alturas = make([]f32, N * N),
		normal = make([][3]f32, N * N),
		pixeles = make([]rl.Color, N * N),
	}
}

// Silueta, distancia y Poisson: solo cuando cambia la figura.
cargar_figura :: proc(e: ^Estado) -> bool {
	inicio := time.tick_now()
	ok := true
	switch e.figura {
	case .Gato:
		ok = silueta_de_imagen("muestras/silueta.png", 0.5, e.campo.mascara)
	case .Logo:
		ok = silueta_de_imagen("muestras/logo.png", 0.5, e.campo.mascara)
	case .Archivo:
		ok = e.archivo != nil && silueta_de_imagen(e.archivo, 0.5, e.campo.mascara)
	case .Circulo, .Ovalo, .Estrella, .Corazon, .Cacahuate:
		silueta_generada(e.figura, e.campo.mascara)
	}
	if !ok do return false
	campo_preparar(&e.campo)
	e.preparar_ms = time.duration_milliseconds(time.tick_since(inicio))
	return true
}

// Altura y normales: cuando cambia la figura, el perfil o el inflado.
recalcular_forma :: proc(e: ^Estado) {
	altura(&e.campo, e.perfil, e.inflado, e.alturas)
	normales(e.alturas, e.campo.mascara, e.normal)
	if e.con_malla do malla_construir(&e.malla, &e.campo, e.alturas)
}

imagen_de :: proc(pixeles: []rl.Color, ancho, alto: int) -> rl.Image {
	return {data = raw_data(pixeles), width = i32(ancho), height = i32(alto), mipmaps = 1, format = .UNCOMPRESSED_R8G8B8A8}
}

// --- Lámina: cada figura en una fila; columnas de comparación ---

lamina :: proc(carpeta: string) {
	os.make_directory(carpeta)
	e := estado_crear()
	LADO :: N / 2
	figuras := []Figura{.Gato, .Logo, .Circulo, .Estrella, .Corazon, .Cacahuate, .Ovalo}
	Columna :: struct {
		vista:  Vista,
		perfil: Perfil,
		luz:    Luz,
		bandas: int,
	}
	columnas := []Columna {
		{.Distancia, .Circular, {135, 40}, 3},
		{.Altura, .Circular, {135, 40}, 3},
		{.Sombreado, .Circular, {135, 40}, 3},
		{.Sombreado, .Esfera, {135, 40}, 3},
		{.Sombreado, .Lineal, {135, 40}, 3},
		{.Sombreado, .RBF, {135, 40}, 3},
		{.Sombreado, .Circular, {0, 15}, 4}, // rasante desde la derecha
		{.Sombreado, .RBF, {0, 15}, 4},
		{.Sombreado, .Circular, {270, 35}, 2}, // desde abajo, dos bandas
	}
	ancho, alto := LADO * len(columnas), LADO * len(figuras)
	hoja := make([]rl.Color, ancho * alto)
	// Altura máxima del perfil circular entre dmax: 1 en un disco (semiesfera exacta).
	fmt.println("| Figura | dmax (px) | Altura circular / dmax | Altura RBF / dmax | Redondez circular | Redondez RBF | Puntos RBF (contorno + eje) | Iteraciones CG | RBF (ms) | Preparar (ms) | Sombrear (ms) |")
	fmt.println("|---|---|---|---|---|---|---|---|---|---|---|")
	for f, fila in figuras {
		e.figura = f
		if !cargar_figura(&e) {
			fmt.eprintln("no se pudo leer la figura", NOMBRES_FIGURA[f], "(¿se corre desde la raíz del repo?)")
			os.exit(1)
		}
		sombrear_ms: f64
		e.perfil, e.inflado = .Circular, 1
		recalcular_forma(&e)
		hmax, hmax_rbf: f32 = 0, 0
		for v in e.alturas do hmax = max(hmax, v)
		for v in e.campo.rbf do hmax_rbf = max(hmax_rbf, v)
		for col, j in columnas {
			e.perfil, e.luz, e.estilo.bandas = col.perfil, col.luz, col.bandas
			recalcular_forma(&e)
			inicio := time.tick_now()
			sombrear(&e.campo, e.alturas, e.normal, e.luz, e.estilo, col.vista, e.pixeles)
			sombrear_ms = max(sombrear_ms, time.duration_milliseconds(time.tick_since(inicio)))
			// Reducción 2 × 2 por promedio.
			for y in 0 ..< LADO {
				for x in 0 ..< LADO {
					s: [4]u32
					for dy in 0 ..< 2 {
						for dx in 0 ..< 2 {
							p := e.pixeles[(2 * y + dy) * N + 2 * x + dx]
							s += {u32(p.r), u32(p.g), u32(p.b), u32(p.a)}
						}
					}
					hoja[(fila * LADO + y) * ancho + j * LADO + x] = {u8(s[0] / 4), u8(s[1] / 4), u8(s[2] / 4), u8(s[3] / 4)}
				}
			}
		}
		fmt.printfln(
			"| %s | %.1f | %.3f | %.3f | %.3f | %.3f | %d + %d | %d | %.0f | %.0f | %.1f |",
			NOMBRES_FIGURA[f],
			e.campo.dmax,
			hmax / e.campo.dmax,
			hmax_rbf / e.campo.dmax,
			e.campo.redondez_circular,
			e.campo.redondez_rbf,
			e.campo.rbf_contorno,
			e.campo.rbf_eje,
			e.campo.iteraciones,
			e.campo.rbf_ms,
			e.preparar_ms,
			sombrear_ms,
		)
	}
	ruta := strings.clone_to_cstring(fmt.tprintf("%s/p1-lamina.png", carpeta))
	if !rl.ExportImage(imagen_de(hoja, ancho, alto), ruta) {
		fmt.eprintln("no se pudo escribir", ruta)
		os.exit(1)
	}
	fmt.println(ruta)
}

// --- Lámina 3D: cada figura girada; la cámara pasa de ±30° para ver dónde se rompe ---

lamina3d :: proc(carpeta: string) {
	os.make_directory(carpeta)
	LADO :: 384
	rl.SetConfigFlags({.WINDOW_HIDDEN})
	rl.InitWindow(LADO, LADO, "p1")
	defer rl.CloseWindow()
	e := estado_crear()
	malla_iniciar(&e.malla)
	e.con_malla = true
	rt := rl.LoadRenderTexture(LADO * 2, LADO * 2) // al doble y reducido: antialias
	defer rl.UnloadRenderTexture(rt)
	figuras := []Figura{.Gato, .Logo, .Estrella, .Corazon, .Cacahuate, .Ovalo}
	perfiles := []Perfil{.Circular, .RBF} // cada figura en dos filas
	camaras := []Camara{{-90, 0}, {-60, 0}, {-30, 0}, {0, 0}, {30, 0}, {30, 30}, {60, 0}, {90, 0}}
	ancho, alto := LADO * len(camaras), LADO * len(figuras) * len(perfiles)
	hoja := make([]rl.Color, ancho * alto)
	for f, k in figuras {
		e.figura = f
		if !cargar_figura(&e) {
			fmt.eprintln("no se pudo leer la figura", NOMBRES_FIGURA[f])
			os.exit(1)
		}
		for perfil, kp in perfiles {
		fila := k * len(perfiles) + kp
		e.perfil = perfil
		recalcular_forma(&e)
		for cam, j in camaras {
			malla_dibujar(&e.malla, rt, cam, e.luz, e.estilo)
			img := rl.LoadImageFromTexture(rt.texture)
			rl.ImageFlipVertical(&img)
			rl.ImageFormat(&img, .UNCOMPRESSED_R8G8B8A8)
			pix := ([^]rl.Color)(img.data)
			for y in 0 ..< LADO {
				for x in 0 ..< LADO {
					s: [4]u32
					for dy in 0 ..< 2 {
						for dx in 0 ..< 2 {
							p := pix[(2 * y + dy) * LADO * 2 + 2 * x + dx]
							s += {u32(p.r), u32(p.g), u32(p.b), u32(p.a)}
						}
					}
					hoja[(fila * LADO + y) * ancho + j * LADO + x] = {u8(s[0] / 4), u8(s[1] / 4), u8(s[2] / 4), 255}
				}
			}
			rl.UnloadImage(img)
		}
		fmt.printfln("%s, %v: %d triángulos", NOMBRES_FIGURA[f], perfil, e.malla.triangulos)
		}
	}
	ruta := strings.clone_to_cstring(fmt.tprintf("%s/p1-lamina3d.png", carpeta))
	if !rl.ExportImage(imagen_de(hoja, ancho, alto), ruta) {
		fmt.eprintln("no se pudo escribir", ruta)
		os.exit(1)
	}
	fmt.println(ruta)
}

// Cambia la carpeta de trabajo a la raíz del repo, la primera que tenga muestras/
// subiendo desde el .exe. Sin encontrarla, todo se queda igual y solo fallan las
// figuras de archivo.
ir_a_la_raiz :: proc() {
	if os.exists("muestras/silueta.png") do return
	dir, err := os.get_executable_directory(context.temp_allocator)
	if err != nil do return
	for _ in 0 ..< 8 {
		muestra, _ := os.join_path({dir, "muestras", "silueta.png"}, context.temp_allocator)
		if os.exists(muestra) {
			os.set_working_directory(dir)
			return
		}
		padre := os.dir(dir)
		if padre == dir do return
		dir = padre
	}
}

// Ruta absoluta respecto a la carpeta de trabajo de ahora, antes de cambiarla.
absoluta :: proc(ruta: string) -> string {
	a, err := filepath.abs(ruta)
	return err == nil ? a : ruta
}

// --- Ventana ---

ANCHO :: 1200
ALTO :: 800
PANEL :: 320
VISTA_LADO :: 768

main :: proc() {
	args := os.args[1:]
	if len(args) >= 1 && args[0] == "-lamina" {
		carpeta := len(args) >= 2 ? absoluta(args[1]) : ""
		ir_a_la_raiz()
		rl.SetTraceLogLevel(.WARNING)
		lamina(carpeta != "" ? carpeta : "salidas/taller")
		return
	}
	if len(args) >= 1 && args[0] == "-lamina3d" {
		carpeta := len(args) >= 2 ? absoluta(args[1]) : ""
		ir_a_la_raiz()
		rl.SetTraceLogLevel(.WARNING)
		lamina3d(carpeta != "" ? carpeta : "salidas/taller")
		return
	}
	e := estado_crear()
	medir := len(args) >= 1 && args[0] == "-medir"
	if len(args) >= 1 && !medir {
		e.archivo = strings.clone_to_cstring(absoluta(args[0]))
		e.figura = .Archivo
	}
	ir_a_la_raiz()

	rl.SetTraceLogLevel(.WARNING)
	rl.SetConfigFlags({.MSAA_4X_HINT})
	rl.InitWindow(ANCHO, ALTO, "Zootropo · taller P1: del dibujo al volumen")
	defer rl.CloseWindow()
	rl.SetTargetFPS(medir ? 0 : 60)
	if medir do e.estilo.bandas = 4
	rl.GuiSetStyle(.DEFAULT, i32(rl.GuiDefaultProperty.TEXT_SIZE), 16)
	malla_iniciar(&e.malla)
	e.con_malla = true
	// La malla se dibuja al doble y se reduce al mostrarla: antialias sin MSAA.
	rt := rl.LoadRenderTexture(VISTA_LADO * 2, VISTA_LADO * 2)
	defer rl.UnloadRenderTexture(rt)
	rl.SetTextureFilter(rt.texture, .BILINEAR)
	modo := c.int(0) // 0 relieve, 1 malla 3D
	limitar := true

	aviso: cstring = ""
	// Sin la imagen (otra carpeta, archivo movido), abre con una figura generada en vez
	// de cerrarse: con doble clic, la consola se cerraría antes de leer el error.
	if !cargar_figura(&e) {
		aviso = "no se encontró la imagen; uso el círculo"
		e.figura = .Circulo
		cargar_figura(&e)
	}
	recalcular_forma(&e)
	textura := rl.LoadTextureFromImage(imagen_de(e.pixeles, N, N))
	defer rl.UnloadTexture(textura)
	rl.SetTextureFilter(textura, .BILINEAR)
	vista_rect := rl.Rectangle{PANEL + 40, (ALTO - VISTA_LADO) / 2, VISTA_LADO, VISTA_LADO}

	figura := c.int(e.figura)
	perfil := c.int(e.perfil)
	vista := c.int(e.vista)
	bandas := f32(e.estilo.bandas)
	cuadros_medidos := 0
	inicio_medir := time.tick_now()

	for !rl.WindowShouldClose() {
		// Arrastrar sobre la figura mueve la luz: el punto es la dirección vista desde
		// enfrente, sobre una esfera que llena la vista.
		mouse := rl.GetMousePosition()
		en_vista := rl.IsMouseButtonDown(.LEFT) && rl.CheckCollisionPointRec(mouse, vista_rect)
		if modo == 1 && en_vista {
			// En la malla, arrastrar rodea la figura.
			delta := rl.GetMouseDelta()
			e.camara.giro += delta.x * 0.4
			e.camara.inclinacion += delta.y * 0.4
		} else if en_vista {
			px := (mouse.x - (vista_rect.x + VISTA_LADO / 2)) / (VISTA_LADO / 2)
			py := (mouse.y - (vista_rect.y + VISTA_LADO / 2)) / (VISTA_LADO / 2)
			r2 := min(px * px + py * py, 1)
			pz := math.sqrt(1 - r2)
			e.luz.elevacion = math.asin(pz) * 180 / math.PI
			e.luz.azimut = math.atan2(-py, px) * 180 / math.PI
			if e.luz.azimut < 0 do e.luz.azimut += 360
		}

		if medir {
			// 300 cuadros de relieve girando la luz y 300 de malla girando la cámara.
			if cuadros_medidos == 300 {
				segundos := time.duration_seconds(time.tick_since(inicio_medir))
				fmt.printfln("relieve: 300 cuadros en %.2f s, %.0f fps", segundos, 300 / segundos)
				modo = 1
				limitar = false
				inicio_medir = time.tick_now()
			}
			if modo == 1 do e.camara.giro = f32(cuadros_medidos - 300) * 0.6 - 90
			e.luz.azimut = f32(cuadros_medidos * 3 % 360)
			cuadros_medidos += 1
		}
		tope: f32 = limitar ? 30 : 180
		e.camara.giro = clamp(e.camara.giro, -tope, tope)
		e.camara.inclinacion = clamp(e.camara.inclinacion, -min(tope, 80), min(tope, 80))
		if modo == 1 {
			malla_dibujar(&e.malla, rt, e.camara, e.luz, e.estilo)
		} else {
			sombrear(&e.campo, e.alturas, e.normal, e.luz, e.estilo, e.vista, e.pixeles)
			rl.UpdateTexture(textura, raw_data(e.pixeles))
		}

		rl.BeginDrawing()
		rl.ClearBackground({24, 22, 30, 255})
		if modo == 1 {
			// El render texture sale de cabeza: alto negativo.
			lado := f32(VISTA_LADO * 2)
			rl.DrawTexturePro(rt.texture, {0, 0, lado, -lado}, vista_rect, {}, 0, rl.WHITE)
		} else {
			rl.DrawTexturePro(textura, {0, 0, N, N}, vista_rect, {}, 0, rl.WHITE)
		}

		// Controles. Un cambio de figura recalcula todo; de perfil o inflado, la forma.
		y: f32 = 20
		x: f32 = 20
		fila :: proc(y: ^f32, alto: f32 = 30) -> f32 {defer y^ += alto + 8; return y^}
		rl.GuiLabel({x, fila(&y, 20), PANEL, 20}, "Figura")
		antes_inflado, antes_perfil := e.inflado, perfil
		y_figura := fila(&y)
		rl.GuiLabel({x, fila(&y, 20), PANEL, 20}, "Perfil de inflado")
		rl.GuiToggleGroup({x, fila(&y), 68, 30}, "Circular;Esfera;Lineal;RBF", &perfil)
		rl.GuiSliderBar({x + 70, fila(&y, 20), PANEL - 140, 20}, "Inflado", fmt.ctprintf("%.2f", e.inflado), &e.inflado, 0.1, 2)
		rl.GuiLabel({x, fila(&y, 20), PANEL, 20}, "Luz (o arrastra sobre la figura)")
		rl.GuiSliderBar({x + 70, fila(&y, 20), PANEL - 140, 20}, "Azimut", fmt.ctprintf("%.0f°", e.luz.azimut), &e.luz.azimut, 0, 360)
		rl.GuiSliderBar({x + 70, fila(&y, 20), PANEL - 140, 20}, "Elevación", fmt.ctprintf("%.0f°", e.luz.elevacion), &e.luz.elevacion, 0, 90)
		rl.GuiSliderBar({x + 70, fila(&y, 20), PANEL - 140, 20}, "Bandas", fmt.ctprintf("%d", e.estilo.bandas), &bandas, 2, 8)
		e.estilo.bandas = int(bandas + 0.5)
		rl.GuiCheckBox({x, fila(&y, 20), 20, 20}, "Brillo especular", &e.estilo.especular)
		rl.GuiCheckBox({x, fila(&y, 20), 20, 20}, "Luz de borde", &e.estilo.borde)
		rl.GuiCheckBox({x, fila(&y, 20), 20, 20}, "Contorno", &e.estilo.contorno)
		rl.GuiLabel({x, fila(&y, 20), PANEL, 20}, "Ver")
		rl.GuiToggleGroup({x, fila(&y), 138, 30}, "Relieve;Malla 3D", &modo)
		if modo == 1 {
			rl.GuiSliderBar({x + 70, fila(&y, 20), PANEL - 140, 20}, "Giro", fmt.ctprintf("%.0f°", e.camara.giro), &e.camara.giro, -tope, tope)
			rl.GuiSliderBar({x + 70, fila(&y, 20), PANEL - 140, 20}, "Inclinac.", fmt.ctprintf("%.0f°", e.camara.inclinacion), &e.camara.inclinacion, -min(tope, 80), min(tope, 80))
			rl.GuiCheckBox({x, fila(&y, 20), 20, 20}, "Limitar a ±30° (arrastra para girar)", &limitar)
		} else {
			rl.GuiToggleGroup({x, fila(&y), 68, 30}, "Sombra;Altura;Normal;Distancia", &vista)
		}
		e.vista = Vista(vista)
		if rl.GuiButton({x, fila(&y), PANEL - 40, 30}, "Guardar PNG en salidas/taller") {
			os.make_directory("salidas")
			os.make_directory("salidas/taller")
			ruta := fmt.ctprintf(
				"salidas/taller/p1-%s-%v-%s.png",
				NOMBRES_FIGURA[e.figura],
				Perfil(perfil),
				modo == 1 ? fmt.tprintf("malla-%.0f", e.camara.giro) : fmt.tprint(Vista(vista)),
			)
			guardada: bool
			if modo == 1 {
				img := rl.LoadImageFromTexture(rt.texture)
				rl.ImageFlipVertical(&img)
				guardada = rl.ExportImage(img, ruta)
				rl.UnloadImage(img)
			} else {
				guardada = rl.ExportImage(imagen_de(e.pixeles, N, N), ruta)
			}
			aviso = guardada ? strings.clone_to_cstring(string(ruta)) : "no se pudo guardar"
		}
		rl.GuiLabel(
			{x, fila(&y, 60), PANEL, 60},
			fmt.ctprintf(
				"dmax %.1f px · CG %d iteraciones\npreparar %.0f ms · %d triángulos\n%s",
				e.campo.dmax,
				e.campo.iteraciones,
				e.preparar_ms,
				e.malla.triangulos,
				aviso,
			),
		)
		rl.DrawFPS(ANCHO - 100, 10)

		// El combo va al final para que su lista desplegada quede encima de lo demás.
		OPCIONES :: "Gato;Logo;Círculo;Óvalo;Estrella;Corazón;Cacahuate"
		opciones: cstring = e.archivo != nil ? OPCIONES + ";Archivo" : OPCIONES
		antes_figura := figura
		rl.GuiComboBox({x, y_figura, PANEL - 40, 30}, opciones, &figura)
		rl.EndDrawing()

		if figura != antes_figura {
			e.figura = Figura(figura)
			if !cargar_figura(&e) do aviso = "no se pudo leer la figura"
			recalcular_forma(&e)
		} else if perfil != antes_perfil || e.inflado != antes_inflado {
			e.perfil = Perfil(perfil)
			recalcular_forma(&e)
		}
		free_all(context.temp_allocator)
		if medir && cuadros_medidos == 600 {
			segundos := time.duration_seconds(time.tick_since(inicio_medir))
			fmt.printfln("malla: 300 cuadros en %.2f s, %.0f fps (%d triángulos, ventana %dx%d)", segundos, 300 / segundos, e.malla.triangulos, ANCHO, ALTO)
			os.make_directory("salidas")
			os.make_directory("salidas/taller")
			rl.TakeScreenshot("salidas/taller/p1-ventana.png")
			break
		}
	}
}
