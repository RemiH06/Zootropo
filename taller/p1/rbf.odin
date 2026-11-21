package p1

// Paso 4 de P1: perfil RBF suave.
//
// Poisson resuelve una ecuación en cada pixel; aquí la altura sale de unos cientos de
// puntos de control. En el contorno la altura es 0 y en el eje central (donde el punto
// más cercano del borde cambia de lado) es la distancia al borde, que es lo que mide
// un corte redondo. Entre ellos, un thin-plate spline: la superficie que menos se dobla
// pasando por esos puntos (Duchon, 1977), con φ(r) = r² log r y un término afín.
//
// Se interpola h² y no h por la misma razón que el circular usa sqrt(2u): h² crece
// lineal desde el borde, así que su raíz llega vertical al contorno.

import "core:math"
import "core:slice"
import "core:time"

// Separación entre puntos de control, en pixeles.
SEP_CONTORNO :: 6
SEP_EJE_MIN :: 3
SEP_EJE_RADIO :: 0.15 // en el eje, además, esta fracción del radio local
// Con postes más separados el spline se hunde entre ellos como una tienda de campaña:
// con 6 px y 0.35 del radio, las curvas de nivel de los brazos de la estrella salían
// abombadas en cada punto.

// Suavizado en los puntos del eje (spline que aproxima en vez de interpolar), en las
// coordenadas de 0 a 1 de la matriz. 1e-3 ya baja el aro del logo a 0.92 de su altura.
LAMBDA_EJE :: 1e-4

// Un pixel es del eje si los gradientes de la distancia a sus dos lados (en alguna de
// las 4 direcciones) forman más de ~107° y los dos apuntan hacia él: ahí el borde más
// cercano cambia de lado. Si apuntan hacia afuera es un valle (el cuello del
// cacahuate, donde se juntan dos lóbulos), no el eje. Con un umbral más alto entran
// las ramitas que salen de cada bulto del contorno.
COS_EJE :: -0.3

@(private)
gradiente_unitario :: proc(d: []f32, i: int) -> [2]f32 {
	g := [2]f32{(d[i + 1] - d[i - 1]) / 2, (d[i + N] - d[i - N]) / 2}
	l := math.sqrt(g.x * g.x + g.y * g.y)
	return l > 1e-6 ? g / l : {}
}

@(private)
eje_central :: proc(c: ^Campo) -> [dynamic]int {
	eje := make([dynamic]int, context.temp_allocator)
	pares := [4][2]int{{-1, 1}, {-N, N}, {-N - 1, N + 1}, {-N + 1, N - 1}}
	sentidos := [4][2]f32{{1, 0}, {0, 1}, {1, 1}, {-1, 1}} // del primer vecino al segundo
	for y in 2 ..< N - 2 {
		for x in 2 ..< N - 2 {
			i := y * N + x
			if !c.mascara[i] || c.distancia[i] < 1.5 do continue
			for p, k in pares {
				a, b := gradiente_unitario(c.distancia, i + p[0]), gradiente_unitario(c.distancia, i + p[1])
				s := sentidos[k]
				hacia := a.x * s.x + a.y * s.y > 0 && b.x * s.x + b.y * s.y < 0
				if hacia && a.x * b.x + a.y * b.y < COS_EJE {
					append(&eje, i)
					break
				}
			}
		}
	}
	return eje
}

// Toma los candidatos en orden y salta los que caen a menos de `sep[k]` de uno ya
// tomado. Fuerza bruta: son unos miles contra unos cientos.
@(private)
espaciar :: proc(candidatos: []int, sep: []f32, tomados: ^[dynamic][2]f32) {
	for i, k in candidatos {
		p := [2]f32{f32(i % N), f32(i / N)}
		cerca := false
		for q in tomados {
			dx, dy := p.x - q.x, p.y - q.y
			if dx * dx + dy * dy < sep[k] * sep[k] {
				cerca = true
				break
			}
		}
		if !cerca do append(tomados, p)
	}
}

// φ(r) = r² log r, escrito con r² para no sacar raíz.
@(private)
tps :: #force_inline proc(r2: f64) -> f64 {
	return r2 > 0 ? 0.5 * r2 * math.ln(r2) : 0
}

// Eliminación gaussiana con pivoteo parcial; la matriz del thin-plate spline no es
// definida positiva (el bloque afín tiene ceros en la diagonal). `a` es n × n por filas.
@(private)
resolver :: proc(a: []f64, b: []f64, n: int) -> bool {
	for col in 0 ..< n {
		piv := col
		for f in col + 1 ..< n do if abs(a[f * n + col]) > abs(a[piv * n + col]) do piv = f
		if abs(a[piv * n + col]) < 1e-12 do return false
		if piv != col {
			for k in 0 ..< n do a[col * n + k], a[piv * n + k] = a[piv * n + k], a[col * n + k]
			b[col], b[piv] = b[piv], b[col]
		}
		for f in col + 1 ..< n {
			m := a[f * n + col] / a[col * n + col]
			if m == 0 do continue
			for k in col ..< n do a[f * n + k] -= m * a[col * n + k]
			b[f] -= m * b[col]
		}
	}
	for f := n - 1; f >= 0; f -= 1 {
		s := b[f]
		for k in f + 1 ..< n do s -= a[f * n + k] * b[k]
		b[f] = s / a[f * n + f]
	}
	return true
}

// Llena c.rbf con la altura (pixeles, inflado 1). Necesita la distancia y Poisson.
rbf :: proc(c: ^Campo) {
	inicio := time.tick_now()
	defer c.rbf_ms = time.duration_milliseconds(time.tick_since(inicio))

	// Contorno: pixeles de fondo pegados a la tinta, como el u = 0 de Poisson.
	contorno := make([dynamic]int, context.temp_allocator)
	for y in 1 ..< N - 1 {
		for x in 1 ..< N - 1 {
			i := y * N + x
			if c.mascara[i] do continue
			if c.mascara[i - 1] || c.mascara[i + 1] || c.mascara[i - N] || c.mascara[i + N] do append(&contorno, i)
		}
	}
	// En el eje van primero los más gruesos, que son los que dan la forma. El empate se
	// rompe por posición para que el orden no dependa del algoritmo de ordenamiento.
	Candidato :: struct {
		d: f32,
		i: int,
	}
	crudo := eje_central(c)
	orden := make([]Candidato, len(crudo), context.temp_allocator)
	for i, k in crudo do orden[k] = {c.distancia[i], i}
	slice.sort_by(orden, proc(a, b: Candidato) -> bool {return a.d > b.d || (a.d == b.d && a.i < b.i)})
	eje := make([]int, len(orden), context.temp_allocator)
	for o, k in orden do eje[k] = o.i

	puntos := make([dynamic][2]f32, context.temp_allocator)
	sep := make([]f32, max(len(contorno), len(eje)), context.temp_allocator)
	for &s in sep do s = SEP_CONTORNO
	espaciar(contorno[:], sep[:len(contorno)], &puntos)
	c.rbf_contorno = len(puntos)
	for i, k in eje do sep[k] = max(SEP_EJE_MIN, SEP_EJE_RADIO * c.distancia[i])
	espaciar(eje[:], sep[:len(eje)], &puntos)
	c.rbf_eje = len(puntos) - c.rbf_contorno

	// El spline amplifica el ruido de pixel (la raíz es empinada cerca de 0), así que
	// los puntos se afinan antes de resolver. Cada punto del contorno baja al cero del
	// nivel con un paso de Newton: queda en el borde suave y no en la escalera. En el
	// eje se toma la distancia mayor del vecindario de 3 × 3, porque el eje real puede
	// pasar entre pixeles y el pixel elegido quedar medio pixel a un lado.
	valores := make([]f64, len(puntos), context.temp_allocator)
	for &p, k in puntos {
		i := int(p.y) * N + int(p.x)
		if k < c.rbf_contorno {
			v := c.nivel[i]
			g := [2]f32{(c.nivel[i + 1] - c.nivel[i - 1]) / 2, (c.nivel[i + N] - c.nivel[i - N]) / 2}
			g2 := g.x * g.x + g.y * g.y
			if g2 > 1e-6 do p -= g * (v / g2)
		} else {
			d: f32 = 0
			for dy in -1 ..= 1 do for dx in -1 ..= 1 do d = max(d, c.distancia[i + dy * N + dx])
			valores[k] = f64(d) * f64(d)
		}
	}

	// h² = 0 en el contorno y d² en el eje.
	n := len(puntos)
	t := n + 3
	a := make([]f64, t * t, context.temp_allocator)
	b := make([]f64, t, context.temp_allocator)
	// Coordenadas entre 0 y 1: la matriz queda mejor condicionada y la solución es la
	// misma (el cambio de escala de r² log r se lo come el término afín).
	ESC :: 1.0 / f64(N)
	for p, f in puntos {
		px, py := f64(p.x) * ESC, f64(p.y) * ESC
		for q, k in puntos {
			dx, dy := px - f64(q.x) * ESC, py - f64(q.y) * ESC
			a[f * t + k] = tps(dx * dx + dy * dy)
		}
		a[f * t + n], a[f * t + n + 1], a[f * t + n + 2] = 1, px, py
		a[n * t + f], a[(n + 1) * t + f], a[(n + 2) * t + f] = 1, px, py
		b[f] = valores[f]
		if f >= c.rbf_contorno do a[f * t + f] += LAMBDA_EJE
	}
	for &v in c.rbf do v = 0
	if n == 0 || !resolver(a, b, t) do return

	// Evaluar solo adentro; afuera la altura es 0.
	for y in 0 ..< N {
		py := f64(y) * ESC
		for x in 0 ..< N {
			i := y * N + x
			if !c.mascara[i] do continue
			px := f64(x) * ESC
			g := b[n] + b[n + 1] * px + b[n + 2] * py
			for q, k in puntos {
				dx, dy := px - f64(q.x) * ESC, py - f64(q.y) * ESC
				g += b[k] * tps(dx * dx + dy * dy)
			}
			c.rbf[i] = f32(math.sqrt(max(0, g)))
		}
	}

	// Redondez: en los pixeles del eje que no son puntos de control, suma de alturas
	// entre suma de distancias al borde (pesa más lo grueso). Un corte redondo da 1.
	usados := make(map[int]bool, n, context.temp_allocator)
	for p in puntos[c.rbf_contorno:] do usados[int(p.y) * N + int(p.x)] = true
	suma_c, suma_r, suma_d: f64
	for i in eje {
		if i in usados do continue
		suma_d += f64(c.distancia[i])
		suma_c += math.sqrt(2 * max(0, f64(c.poisson[i])))
		suma_r += f64(c.rbf[i])
	}
	c.redondez_circular = suma_d > 0 ? f32(suma_c / suma_d) : 0
	c.redondez_rbf = suma_d > 0 ? f32(suma_r / suma_d) : 0
}
