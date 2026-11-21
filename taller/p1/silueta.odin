package p1

// Paso 1 de P1: silueta → transformada de distancia → altura.
//
// Todo vive en una rejilla de N × N con margen: el borde de la rejilla siempre es
// fondo, así que ningún vecino se sale.

import "core:math"
import rl "vendor:raylib"

N :: 512

Figura :: enum {
	Gato, // muestras/silueta.png
	Logo, // muestras/logo.png: aro y estrella, dos piezas
	Circulo,
	Ovalo,
	Estrella,
	Corazon,
	Cacahuate,
	Archivo, // la imagen que se pase por argumento
}

NOMBRES_FIGURA := [Figura]cstring {
	.Gato      = "Gato",
	.Logo      = "Logo",
	.Circulo   = "Círculo",
	.Ovalo     = "Óvalo",
	.Estrella  = "Estrella",
	.Corazon   = "Corazón",
	.Cacahuate = "Cacahuate",
	.Archivo   = "Archivo",
}

Perfil :: enum {
	// Altura sqrt(2u) con ∇²u = -2 adentro y u = 0 en el borde. En un disco da una
	// semiesfera exacta (medido: altura/dmax = 1.009); en una tira larga de medio ancho
	// r, u = r² − x² y el corte es medio óvalo √2 veces más alto que ancho (el óvalo de
	// la lámina da 1.267, la teoría 1.25). Cada parte se infla según su propio grosor,
	// pero las alargadas de más.
	Circular,
	// Semiesfera del grosor máximo para toda la figura: sqrt(2·dmax·d − d²). Las partes
	// delgadas quedan casi planas.
	Esfera,
	// La distancia al borde tal cual: bisel o cono.
	Lineal,
	// Thin-plate spline por puntos del contorno (h = 0) y del eje central (h = distancia
	// al borde): cortes redondos sin importar lo alargado (rbf.odin).
	RBF,
}

Campo :: struct {
	mascara:   []bool,
	distancia: []f32, // al borde de la silueta, en pixeles
	dmax:      f32,
	poisson:   []f32, // u del perfil circular
	iteraciones: int, // del gradiente conjugado, para el reporte
	// Distancia con signo al borde (positiva adentro), suavizada: su cero es el
	// contorno con precisión de subpixel, sin la escalera de la rejilla (malla.odin).
	nivel:     []f32,
	rbf:       []f32, // altura del perfil RBF
	rbf_contorno, rbf_eje: int, // puntos de control
	rbf_ms:    f64,
	// Altura entre distancia al borde en el eje central: 1 es un corte redondo.
	redondez_circular, redondez_rbf: f32,
}

campo_crear :: proc() -> Campo {
	return Campo {
		mascara = make([]bool, N * N),
		distancia = make([]f32, N * N),
		poisson = make([]f32, N * N),
		nivel = make([]f32, N * N),
		rbf = make([]f32, N * N),
	}
}

// --- Siluetas ---

// Coordenadas de -1 a 1 con y hacia abajo, en el centro de cada pixel.
@(private)
normalizada :: proc(x, y: int) -> (f32, f32) {
	return (f32(x) + 0.5) / N * 2 - 1, (f32(y) + 0.5) / N * 2 - 1
}

@(private)
dentro_poligono :: proc(px, py: f32, v: [][2]f32) -> bool {
	dentro := false
	j := len(v) - 1
	for i in 0 ..< len(v) {
		a, b := v[i], v[j]
		if (a.y > py) != (b.y > py) && px < (b.x - a.x) * (py - a.y) / (b.y - a.y) + a.x {
			dentro = !dentro
		}
		j = i
	}
	return dentro
}

silueta_generada :: proc(f: Figura, m: []bool) {
	estrella: [10][2]f32
	for i in 0 ..< 10 {
		r: f32 = 0.82 if i % 2 == 0 else 0.36
		a := -math.PI / 2 + f32(i) * math.PI / 5
		estrella[i] = {r * math.cos(a), r * math.sin(a) + 0.08}
	}
	for y in 0 ..< N {
		for x in 0 ..< N {
			px, py := normalizada(x, y)
			v := false
			switch f {
			case .Circulo:
				v = px * px + py * py < 0.7 * 0.7
			case .Ovalo:
				v = (px / 0.8) * (px / 0.8) + (py / 0.42) * (py / 0.42) < 1
			case .Estrella:
				v = dentro_poligono(px, py, estrella[:])
			case .Corazon:
				// (X² + Y² − 1)³ − X²·Y³ ≤ 0, con y hacia arriba.
				X, Y := px * 1.35, -py * 1.35 + 0.15
				a := X * X + Y * Y - 1
				v = a * a * a - X * X * Y * Y * Y <= 0
			case .Cacahuate:
				d1 := (px + 0.3) * (px + 0.3) + (py - 0.12) * (py - 0.12)
				d2 := (px - 0.33) * (px - 0.33) + (py + 0.14) * (py + 0.14)
				v = d1 < 0.44 * 0.44 || d2 < 0.36 * 0.36
			case .Gato, .Logo, .Archivo:
			}
			m[y * N + x] = v
		}
	}
}

// Tinta de una imagen: opaca y más oscura que `umbral`, compuesta sobre blanco. La
// imagen se escala para caber en la rejilla con margen y se centra.
silueta_de_imagen :: proc(ruta: cstring, umbral: f32, m: []bool) -> bool {
	img := rl.LoadImage(ruta)
	if img.data == nil do return false
	defer rl.UnloadImage(img)
	rl.ImageFormat(&img, .UNCOMPRESSED_R8G8B8A8)
	escala := f32(N) * 0.88 / f32(max(img.width, img.height))
	ancho, alto := i32(f32(img.width) * escala), i32(f32(img.height) * escala)
	rl.ImageResize(&img, ancho, alto)
	pix := ([^]rl.Color)(img.data)
	ox, oy := (N - int(ancho)) / 2, (N - int(alto)) / 2
	for &v in m do v = false
	for y in 0 ..< int(alto) {
		for x in 0 ..< int(ancho) {
			c := pix[y * int(ancho) + x]
			a := f32(c.a) / 255
			lum := (0.2126 * f32(c.r) + 0.7152 * f32(c.g) + 0.0722 * f32(c.b)) / 255
			lum = lum * a + (1 - a)
			m[(y + oy) * N + x + ox] = lum < umbral
		}
	}
	return true
}

// --- Transformada de distancia euclidiana exacta (Felzenszwalb y Huttenlocher, 2012) ---

@(private)
INF :: 1e20

// Distancia al cuadrado en 1D: envolvente inferior de parábolas.
@(private)
edt_1d :: proc(f, d: []f64, v: []int, z: []f64) {
	n := len(f)
	k := 0
	v[0] = 0
	z[0], z[1] = -INF, INF
	for q in 1 ..< n {
		s: f64
		for {
			p := v[k]
			s = ((f[q] + f64(q * q)) - (f[p] + f64(p * p))) / f64(2 * q - 2 * p)
			if s > z[k] do break
			k -= 1
		}
		k += 1
		v[k] = q
		z[k], z[k + 1] = s, INF
	}
	k = 0
	for q in 0 ..< n {
		for z[k + 1] < f64(q) do k += 1
		p := v[k]
		d[q] = f64((q - p) * (q - p)) + f[p]
	}
}

// Distancia de cada pixel con `m == lado` al pixel más cercano del otro lado, menos
// medio pixel: la distancia al borde de la silueta. Los del otro lado valen 0.
distancia_a :: proc(m: []bool, lado: bool, salida: []f32) -> (dmax: f32) {
	f := make([]f64, N, context.temp_allocator)
	d := make([]f64, N, context.temp_allocator)
	v := make([]int, N, context.temp_allocator)
	z := make([]f64, N + 1, context.temp_allocator)
	cuadrado := make([]f64, N * N, context.temp_allocator)
	for i in 0 ..< N * N do cuadrado[i] = INF if m[i] == lado else 0
	for x in 0 ..< N {
		for y in 0 ..< N do f[y] = cuadrado[y * N + x]
		edt_1d(f, d, v, z)
		for y in 0 ..< N do cuadrado[y * N + x] = d[y]
	}
	for y in 0 ..< N {
		copy(f, cuadrado[y * N:][:N])
		edt_1d(f, d, v, z)
		for x in 0 ..< N {
			i := y * N + x
			salida[i] = m[i] == lado ? f32(math.sqrt(d[x])) - 0.5 : 0
			dmax = max(dmax, salida[i])
		}
	}
	return
}

// Distancia con signo, con un desenfoque gaussiano (σ = 1.5 px) que redondea la
// escalera de pixeles. En un borde recto la distancia es lineal y el desenfoque no la
// mueve; solo cambia en las esquinas de pixel.
nivel :: proc(c: ^Campo) {
	afuera := make([]f32, N * N, context.temp_allocator)
	distancia_a(c.mascara, false, afuera)
	s := make([]f32, N * N, context.temp_allocator)
	for i in 0 ..< N * N do s[i] = c.mascara[i] ? c.distancia[i] : -afuera[i]
	R :: 4
	peso: [2 * R + 1]f32
	total: f32 = 0
	for k in -R ..= R {
		peso[k + R] = math.exp(-f32(k * k) / (2 * 1.5 * 1.5))
		total += peso[k + R]
	}
	for &w in peso do w /= total
	for y in 0 ..< N {
		for x in 0 ..< N {
			acc: f32 = 0
			for k in -R ..= R do acc += peso[k + R] * s[y * N + clamp(x + k, 0, N - 1)]
			c.nivel[y * N + x] = acc
		}
	}
	copy(s, c.nivel)
	for y in 0 ..< N {
		for x in 0 ..< N {
			acc: f32 = 0
			for k in -R ..= R do acc += peso[k + R] * s[clamp(y + k, 0, N - 1) * N + x]
			c.nivel[y * N + x] = acc
		}
	}
}

// --- Perfil circular: ∇²u = -2 adentro, u = 0 afuera, por gradiente conjugado ---
//
// El sistema es A·u = 2 con A·u = 4u − (suma de los 4 vecinos), los vecinos de fondo
// en 0. A es simétrica y definida positiva, así que el gradiente conjugado converge
// siempre; la sobrerrelajación (SOR) no bajaba de la tolerancia en 5 000 pasadas.

poisson :: proc(c: ^Campo) {
	dentro := make([dynamic]int, 0, N * N, context.temp_allocator)
	for y in 1 ..< N - 1 {
		for x in 1 ..< N - 1 {
			i := y * N + x
			if c.mascara[i] do append(&dentro, i)
		}
	}
	u := c.poisson
	r := make([]f32, N * N, context.temp_allocator)
	p := make([]f32, N * N, context.temp_allocator)
	ap := make([]f32, N * N, context.temp_allocator)
	// En un disco de radio R la solución es R·d − d²/2: con R = dmax arranca exacta en
	// las partes redondas.
	for i in 0 ..< N * N {
		d := c.distancia[i]
		u[i] = c.mascara[i] ? max(0, c.dmax * d - d * d / 2) : 0
	}
	rr: f64 = 0
	for i in dentro {
		r[i] = 2 - (4 * u[i] - u[i - 1] - u[i + 1] - u[i - N] - u[i + N])
		p[i] = r[i]
		rr += f64(r[i]) * f64(r[i])
	}
	// Residuo relativo al de b = 2 en cada pixel.
	tope := 1e-6 * f64(len(dentro)) * 4
	c.iteraciones = 0
	for it in 0 ..< 4 * N {
		if rr < tope do break
		pap: f64 = 0
		for i in dentro {
			ap[i] = 4 * p[i] - p[i - 1] - p[i + 1] - p[i - N] - p[i + N]
			pap += f64(p[i]) * f64(ap[i])
		}
		alfa := f32(rr / pap)
		nuevo: f64 = 0
		for i in dentro {
			u[i] += alfa * p[i]
			r[i] -= alfa * ap[i]
			nuevo += f64(r[i]) * f64(r[i])
		}
		beta := f32(nuevo / rr)
		for i in dentro do p[i] = r[i] + beta * p[i]
		rr = nuevo
		c.iteraciones = it + 1
	}
}

// Prepara todo lo que depende solo de la silueta.
campo_preparar :: proc(c: ^Campo) {
	// El borde de la rejilla es fondo.
	for i in 0 ..< N {
		c.mascara[i] = false
		c.mascara[(N - 1) * N + i] = false
		c.mascara[i * N] = false
		c.mascara[i * N + N - 1] = false
	}
	c.dmax = distancia_a(c.mascara, true, c.distancia)
	nivel(c)
	poisson(c)
	rbf(c)
	free_all(context.temp_allocator)
}

// Altura en pixeles por perfil; `inflado` 1 da cortes redondos.
altura :: proc(c: ^Campo, perfil: Perfil, inflado: f32, h: []f32) {
	for i in 0 ..< N * N {
		if !c.mascara[i] {
			h[i] = 0
			continue
		}
		d := c.distancia[i]
		valor: f32
		switch perfil {
		case .Circular:
			valor = math.sqrt(2 * max(0, c.poisson[i]))
		case .Esfera:
			valor = math.sqrt(max(0, 2 * c.dmax * d - d * d))
		case .Lineal:
			valor = d
		case .RBF:
			valor = c.rbf[i]
		}
		h[i] = valor * inflado
	}
}
