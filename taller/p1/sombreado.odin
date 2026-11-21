package p1

// Paso 2 de P1: normales de la altura → sombreado por bandas con luz movible.

import "core:math"
import rl "vendor:raylib"

Vista :: enum {
	Sombreado,
	Altura,
	Normales,
	Distancia,
}

Luz :: struct {
	azimut:    f32, // grados; 0 viene de la derecha, 90 de arriba
	elevacion: f32, // grados sobre el plano del dibujo; 90 es de frente
}

Estilo :: struct {
	bandas:    int,
	especular: bool,
	borde:     bool, // luz de borde (rim)
	contorno:  bool,
}

// Paleta del editor: papel oscuro, trazo crema, epiciclos lavanda.
FONDO :: rl.Color{36, 33, 46, 255}
LUZ_COLOR :: rl.Color{242, 234, 216, 255}
SOMBRA :: rl.Color{88, 80, 128, 255}
BRILLO :: rl.Color{255, 255, 255, 255}
BORDE :: rl.Color{255, 206, 160, 255}
TINTA :: rl.Color{16, 14, 20, 255}

// Dirección hacia la luz, con y hacia abajo como la rejilla.
direccion :: proc(l: Luz) -> [3]f32 {
	a := l.azimut * math.PI / 180
	e := l.elevacion * math.PI / 180
	return {math.cos(e) * math.cos(a), -math.cos(e) * math.sin(a), math.sin(e)}
}

// Normal de cada pixel por diferencias centrales de la altura.
normales :: proc(h: []f32, mascara: []bool, n: [][3]f32) {
	for y in 0 ..< N {
		for x in 0 ..< N {
			i := y * N + x
			if !mascara[i] || x == 0 || y == 0 || x == N - 1 || y == N - 1 {
				n[i] = {0, 0, 1}
				continue
			}
			gx := (h[i + 1] - h[i - 1]) / 2
			gy := (h[i + N] - h[i - N]) / 2
			v := [3]f32{-gx, -gy, 1}
			n[i] = v / math.sqrt(v.x * v.x + v.y * v.y + v.z * v.z)
		}
	}
}

@(private)
mezclar :: proc(a, b: rl.Color, t: f32) -> rl.Color {
	m :: proc(x, y: u8, t: f32) -> u8 {return u8(f32(x) + (f32(y) - f32(x)) * t + 0.5)}
	return {m(a.r, b.r, t), m(a.g, b.g, t), m(a.b, b.b, t), 255}
}

@(private)
gris :: proc(t: f32) -> rl.Color {
	v := u8(clamp(t, 0, 1) * 255 + 0.5)
	return {v, v, v, 255}
}

sombrear :: proc(c: ^Campo, h: []f32, n: [][3]f32, luz: Luz, estilo: Estilo, vista: Vista, salida: []rl.Color) {
	l := direccion(luz)
	// Medio vector entre la luz y la vista (de frente) para el brillo especular.
	m := l + {0, 0, 1}
	m /= math.sqrt(m.x * m.x + m.y * m.y + m.z * m.z)
	hmax: f32 = 1e-6
	for v in h do hmax = max(hmax, v)
	bandas := max(2, estilo.bandas)

	for y in 0 ..< N {
		for x in 0 ..< N {
			i := y * N + x
			if !c.mascara[i] {
				salida[i] = FONDO
				continue
			}
			if estilo.contorno && vista == .Sombreado &&
			   (!c.mascara[i - 1] || !c.mascara[i + 1] || !c.mascara[i - N] || !c.mascara[i + N]) {
				salida[i] = TINTA
				continue
			}
			nn := n[i]
			switch vista {
			case .Altura:
				salida[i] = gris(h[i] / hmax)
			case .Distancia:
				salida[i] = gris(c.distancia[i] / max(c.dmax, 1e-6))
			case .Normales:
				salida[i] = {u8((nn.x * 0.5 + 0.5) * 255), u8((nn.y * 0.5 + 0.5) * 255), u8((nn.z * 0.5 + 0.5) * 255), 255}
			case .Sombreado:
				s := max(0, nn.x * l.x + nn.y * l.y + nn.z * l.z)
				banda := min(bandas - 1, int(s * f32(bandas)))
				color := mezclar(SOMBRA, LUZ_COLOR, f32(banda) / f32(bandas - 1))
				if estilo.borde && s > 0 && 1 - nn.z > 0.72 {
					color = mezclar(color, BORDE, 0.6)
				}
				if estilo.especular {
					e := nn.x * m.x + nn.y * m.y + nn.z * m.z
					if e > 0.985 do color = BRILLO
				}
				salida[i] = color
			}
		}
	}
}
