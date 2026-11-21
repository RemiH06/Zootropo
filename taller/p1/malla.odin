package p1

// Paso 3 de P1: la altura como malla 3D cerrada que la cámara puede rodear.
//
// El frente es z = h y la espalda z = −h (espejo, como Teddy): una sola vista no dice
// qué hay detrás, así que se supone simétrico. Los dos lados se cosen en el contorno,
// donde z = 0. Se dibuja con el mismo sombreado por bandas que el relieve, en la GPU,
// y un contorno de casco invertido: la malla un poco inflada por sus normales, solo
// con las caras de atrás, en color tinta.

import "core:math"
import rl "vendor:raylib"
import rlgl "vendor:raylib/rlgl"

// Un vértice cada PASO pixeles de la rejilla.
PASO :: 2
M :: N / PASO

VS_BANDAS :: `#version 330
in vec3 vertexPosition;
in vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform float grosor;
out vec3 normal;
out vec3 posicion;
void main() {
    normal = normalize(vec3(matNormal * vec4(vertexNormal, 0.0)));
    posicion = vec3(matModel * vec4(vertexPosition, 1.0));
    gl_Position = mvp * vec4(vertexPosition + vertexNormal * grosor, 1.0);
    // El casco se empuja un poco hacia el fondo: donde la superficie se ve de canto
    // (la costura de perfil) asomaba en rayitas; así solo queda visible en la silueta.
    if (grosor > 0.0) gl_Position.z += 0.004 * gl_Position.w;
}`

FS_BANDAS :: `#version 330
in vec3 normal;
in vec3 posicion;
out vec4 finalColor;
uniform int tintaSola;
uniform vec3 tinta;
uniform vec3 luz;
uniform vec3 camara;
uniform float bandas;
uniform vec3 sombra;
uniform vec3 claro;
uniform int especular;
uniform int borde;
void main() {
    if (tintaSola == 1) { finalColor = vec4(tinta, 1.0); return; }
    vec3 n = normalize(normal);
    if (!gl_FrontFacing) n = -n;
    vec3 v = normalize(camara - posicion);
    float s = max(dot(n, luz), 0.0);
    float b = min(bandas - 1.0, floor(s * bandas));
    vec3 color = mix(sombra, claro, b / (bandas - 1.0));
    if (borde == 1 && s > 0.0 && 1.0 - max(dot(n, v), 0.0) > 0.72)
        color = mix(color, vec3(1.0, 0.807, 0.627), 0.6);
    if (especular == 1 && dot(n, normalize(luz + v)) > 0.985) color = vec3(1.0);
    finalColor = vec4(color, 1.0);
}`

Malla :: struct {
	mesh:      rl.Mesh,
	cargada:   bool,
	shader:    rl.Shader,
	material:  rl.Material,
	loc:       struct {
		grosor, tinta_sola, tinta, luz, camara, bandas, sombra, claro, especular, borde: c_int,
	},
	triangulos: int,
}

@(private)
c_int :: i32

malla_iniciar :: proc(m: ^Malla) {
	m.shader = rl.LoadShaderFromMemory(VS_BANDAS, FS_BANDAS)
	m.material = rl.LoadMaterialDefault()
	m.material.shader = m.shader
	l := &m.loc
	l.grosor = rl.GetShaderLocation(m.shader, "grosor")
	l.tinta_sola = rl.GetShaderLocation(m.shader, "tintaSola")
	l.tinta = rl.GetShaderLocation(m.shader, "tinta")
	l.luz = rl.GetShaderLocation(m.shader, "luz")
	l.camara = rl.GetShaderLocation(m.shader, "camara")
	l.bandas = rl.GetShaderLocation(m.shader, "bandas")
	l.sombra = rl.GetShaderLocation(m.shader, "sombra")
	l.claro = rl.GetShaderLocation(m.shader, "claro")
	l.especular = rl.GetShaderLocation(m.shader, "especular")
	l.borde = rl.GetShaderLocation(m.shader, "borde")
}

// Reconstruye la malla desde la altura (pixeles) y la silueta.
//
// El contorno sale por cuadrados marchantes (marching squares) sobre `c.nivel`: en
// cada celda de la rejilla de vértices, las esquinas de adentro van a su altura y en
// cada arista que cruza el contorno se pone un punto en z = 0, interpolado donde el
// nivel vale 0. Así la costura sigue la forma con precisión de subpixel en vez de ir en
// escalones de PASO pixeles, y el frente y la espalda comparten esos puntos sin rendija.
malla_construir :: proc(m: ^Malla, c: ^Campo, h: []f32) {
	if m.cargada do rl.UnloadMesh(m.mesh)
	m.cargada = false

	// Vértice (gx, gy) de la rejilla → pixel; con M vértices por lado llega al 510.
	pix :: proc(g: [2]int) -> int {return g.y * PASO * N + g.x * PASO}
	adentro :: proc(c: ^Campo, g: [2]int) -> bool {return c.nivel[pix(g)] > 0}
	Punto :: struct {
		pos: [3]f32, // en pixeles, z del frente
		nrm: [3]f32, // del frente, en el mundo
	}
	// Esquina de adentro: la altura del perfil y la normal de su gradiente. En el mundo
	// y va hacia arriba: la componente y de la normal cambia de signo.
	//
	// Cerca del borde la altura hereda la escalera de la máscara y las bandas salían con
	// rayas horizontales en el lado iluminado. Ahí la pendiente sigue siendo la de h,
	// pero la dirección sale del nivel (suave): en un inflado h crece hacia adentro, así
	// que su gradiente apunta igual que el del nivel. Hacia el centro se vuelve a la
	// dirección de h, que en el eje central es la única que tiene sentido.
	esquina :: proc(c: ^Campo, h: []f32, g: [2]int) -> Punto {
		x, y := g.x * PASO, g.y * PASO
		dif :: proc(f: []f32, x, y: int) -> [2]f32 {
			return {
				(f[y * N + min(x + 1, N - 1)] - f[y * N + max(x - 1, 0)]) / 2,
				(f[min(y + 1, N - 1) * N + x] - f[max(y - 1, 0) * N + x]) / 2,
			}
		}
		gh, gn := dif(h, x, y), dif(c.nivel, x, y)
		largo_h := math.sqrt(gh.x * gh.x + gh.y * gh.y)
		largo_n := math.sqrt(gn.x * gn.x + gn.y * gn.y)
		if largo_n > 1e-6 {
			w := clamp((c.nivel[y * N + x] - 4) / 8, 0, 1) // 0 en el borde, 1 a 12 px
			gh = gh * w + gn * (largo_h / largo_n) * (1 - w)
		}
		return {pos = {f32(x), f32(y), h[y * N + x]}, nrm = {-gh.x, gh.y, 1}}
	}
	// Cruce del contorno en la arista a-b. Se ordenan los extremos para que las dos
	// celdas que comparten la arista calculen exactamente el mismo punto. La normal es
	// horizontal, hacia afuera: menos el gradiente del nivel, interpolado igual.
	cruce :: proc(c: ^Campo, a, b: [2]int) -> Punto {
		a, b := a, b
		if b.y < a.y || (b.y == a.y && b.x < a.x) do a, b = b, a
		va, vb := c.nivel[pix(a)], c.nivel[pix(b)]
		t := va / (va - vb)
		grad :: proc(f: []f32, g: [2]int) -> [2]f32 {
			x, y := g.x * PASO, g.y * PASO
			return {
				(f[y * N + min(x + 1, N - 1)] - f[y * N + max(x - 1, 0)]) / 2,
				(f[min(y + 1, N - 1) * N + x] - f[max(y - 1, 0) * N + x]) / 2,
			}
		}
		ga, gb := grad(c.nivel, a), grad(c.nivel, b)
		g := ga + (gb - ga) * t
		pa := [2]f32{f32(a.x * PASO), f32(a.y * PASO)}
		pb := [2]f32{f32(b.x * PASO), f32(b.y * PASO)}
		p := pa + (pb - pa) * t
		return {pos = {p.x, p.y, 0}, nrm = {-g.x, g.y, 0}}
	}

	pos := make([dynamic]f32, context.temp_allocator)
	nor := make([dynamic]f32, context.temp_allocator)
	escala := 2 / f32(N) // la rejilla cabe en [-1, 1]
	emitir :: proc(pos, nor: ^[dynamic]f32, p: Punto, lado: f32, escala: f32) {
		// La espalda es el espejo: z y la componente z de la normal cambian de signo.
		n := [3]f32{p.nrm.x, p.nrm.y, p.nrm.z * lado}
		largo := math.sqrt(n.x * n.x + n.y * n.y + n.z * n.z)
		n = largo > 1e-6 ? n / largo : {0, 0, lado}
		append(pos, (p.pos.x - N / 2) * escala, -(p.pos.y - N / 2) * escala, p.pos.z * lado * escala)
		append(nor, n.x, n.y, n.z)
	}
	for gy in 0 ..< M - 1 {
		for gx in 0 ..< M - 1 {
			// a arriba-izquierda, b arriba-derecha, c abajo-derecha, d abajo-izquierda: en
			// el mundo (y hacia arriba) es el sentido de las manecillas.
			esq := [4][2]int{{gx, gy}, {gx + 1, gy}, {gx + 1, gy + 1}, {gx, gy + 1}}
			poli: [6]Punto
			n := 0
			for k in 0 ..< 4 {
				p0, p1 := esq[k], esq[(k + 1) % 4]
				d0, d1 := adentro(c, p0), adentro(c, p1)
				if d0 {
					poli[n] = esquina(c, h, p0)
					n += 1
				}
				if d0 != d1 {
					poli[n] = cruce(c, p0, p1)
					n += 1
				}
			}
			// 3 a 6 puntos, siempre un polígono convexo (el cuadrado menos sus esquinas de
			// afuera; en las sillas, conectado): basta un abanico.
			for k in 1 ..< n - 1 {
				// Frente (visto desde +z, antihorario) y espalda (al revés).
				for p in ([3]Punto{poli[0], poli[k + 1], poli[k]}) do emitir(&pos, &nor, p, 1, escala)
				for p in ([3]Punto{poli[0], poli[k], poli[k + 1]}) do emitir(&pos, &nor, p, -1, escala)
			}
		}
	}
	n_vert := len(pos) / 3
	if n_vert == 0 do return
	mesh: rl.Mesh
	mesh.vertexCount = i32(n_vert)
	mesh.triangleCount = i32(n_vert / 3)
	mesh.vertices = ([^]f32)(rl.MemAlloc(u32(len(pos) * size_of(f32))))
	mesh.normals = ([^]f32)(rl.MemAlloc(u32(len(nor) * size_of(f32))))
	copy(mesh.vertices[:len(pos)], pos[:])
	copy(mesh.normals[:len(nor)], nor[:])
	rl.UploadMesh(&mesh, false)
	m.mesh = mesh
	m.cargada = true
	m.triangulos = n_vert / 3
}

Camara :: struct {
	giro:        f32, // grados alrededor del eje vertical; 0 es de frente
	inclinacion: f32, // grados hacia arriba
}

// Dibuja la malla en el render texture `rt` (cuadrado) con la cámara orbitando.
malla_dibujar :: proc(m: ^Malla, rt: rl.RenderTexture2D, cam: Camara, luz: Luz, estilo: Estilo) {
	rl.BeginTextureMode(rt)
	defer rl.EndTextureMode()
	rl.ClearBackground(FONDO)
	if !m.cargada do return
	g := cam.giro * math.PI / 180
	p := cam.inclinacion * math.PI / 180
	DIST :: 4.6
	pos := [3]f32{DIST * math.sin(g) * math.cos(p), DIST * math.sin(p), DIST * math.cos(g) * math.cos(p)}
	camara := rl.Camera3D {
		position   = pos,
		target     = {0, 0, 0},
		up         = {0, 1, 0},
		fovy       = 26,
		projection = .PERSPECTIVE,
	}
	// La luz está fija en el mundo: al rodear la figura, la sombra se queda donde está.
	d := direccion(luz)
	l := [3]f32{d.x, -d.y, d.z}
	color :: proc(c: rl.Color) -> [3]f32 {return {f32(c.r), f32(c.g), f32(c.b)} / 255}
	sombra, claro, tinta := color(SOMBRA), color(LUZ_COLOR), color(TINTA)
	bandas := f32(max(2, estilo.bandas))
	esp, bor := c_int(estilo.especular ? 1 : 0), c_int(estilo.borde ? 1 : 0)
	rl.SetShaderValue(m.shader, m.loc.luz, &l, .VEC3)
	rl.SetShaderValue(m.shader, m.loc.camara, &pos, .VEC3)
	rl.SetShaderValue(m.shader, m.loc.bandas, &bandas, .FLOAT)
	rl.SetShaderValue(m.shader, m.loc.sombra, &sombra, .VEC3)
	rl.SetShaderValue(m.shader, m.loc.claro, &claro, .VEC3)
	rl.SetShaderValue(m.shader, m.loc.tinta, &tinta, .VEC3)
	rl.SetShaderValue(m.shader, m.loc.especular, &esp, .INT)
	rl.SetShaderValue(m.shader, m.loc.borde, &bor, .INT)

	rl.BeginMode3D(camara)
	if estilo.contorno {
		// Casco invertido: caras de atrás, infladas por la normal, en tinta.
		grosor: f32 = 0.012
		uno := c_int(1)
		rl.SetShaderValue(m.shader, m.loc.grosor, &grosor, .FLOAT)
		rl.SetShaderValue(m.shader, m.loc.tinta_sola, &uno, .INT)
		rlgl.SetCullFace(.FRONT)
		rl.DrawMesh(m.mesh, m.material, rl.Matrix(1))
		rlgl.SetCullFace(.BACK)
	}
	cero_f: f32 = 0
	cero := c_int(0)
	rl.SetShaderValue(m.shader, m.loc.grosor, &cero_f, .FLOAT)
	rl.SetShaderValue(m.shader, m.loc.tinta_sola, &cero, .INT)
	rl.DrawMesh(m.mesh, m.material, rl.Matrix(1))
	rl.EndMode3D()
}
