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
malla_construir :: proc(m: ^Malla, c: ^Campo, h: []f32) {
	if m.cargada do rl.UnloadMesh(m.mesh)
	m.cargada = false

	pix :: proc(gx, gy: int) -> int {return min(gy * PASO, N - 1) * N + min(gx * PASO, N - 1)}
	celda := make([]bool, M * M, context.temp_allocator)
	celdas := 0
	for gy in 0 ..< M {
		for gx in 0 ..< M {
			v := c.mascara[pix(gx, gy)] && c.mascara[pix(gx + 1, gy)] && c.mascara[pix(gx + 1, gy + 1)] && c.mascara[pix(gx, gy + 1)]
			celda[gy * M + gx] = v
			if v do celdas += 1
		}
	}
	if celdas == 0 do return
	// Un vértice va en z = 0 si alguna de sus celdas vecinas queda fuera: ahí se cosen
	// frente y espalda sin rendija.
	en_borde :: proc(celda: []bool, gx, gy: int) -> bool {
		for dy in -1 ..= 0 {
			for dx in -1 ..= 0 {
				x, y := gx + dx, gy + dy
				if x < 0 || y < 0 || x >= M || y >= M || !celda[y * M + x] do return true
			}
		}
		return false
	}

	escala := 2 / f32(N) // la rejilla cabe en [-1, 1]
	n_vert := celdas * 12
	mesh: rl.Mesh
	mesh.vertexCount = i32(n_vert)
	mesh.triangleCount = i32(celdas * 4)
	mesh.vertices = ([^]f32)(rl.MemAlloc(u32(n_vert * 3 * size_of(f32))))
	mesh.normals = ([^]f32)(rl.MemAlloc(u32(n_vert * 3 * size_of(f32))))
	k := 0
	vertice :: proc(mesh: ^rl.Mesh, k: ^int, c: ^Campo, h: []f32, celda: []bool, gx, gy: int, lado: f32, escala: f32) {
		i := pix(gx, gy)
		x, y := min(gx * PASO, N - 1), min(gy * PASO, N - 1)
		borde := en_borde(celda, gx, gy)
		z := borde ? 0 : h[i] * lado
		// Gradiente de la altura en la imagen (y hacia abajo).
		hx := (h[y * N + min(x + 1, N - 1)] - h[y * N + max(x - 1, 0)]) / 2
		hy := (h[min(y + 1, N - 1) * N + x] - h[max(y - 1, 0) * N + x]) / 2
		// En el mundo y va hacia arriba: la componente y de la normal cambia de signo.
		nz := borde ? 0 : lado
		nrm := [3]f32{-hx, hy, nz}
		largo := math.sqrt(nrm.x * nrm.x + nrm.y * nrm.y + nrm.z * nrm.z)
		nrm = largo > 1e-6 ? nrm / largo : {0, 0, lado}
		p := [3]f32{(f32(x) - N / 2) * escala, -(f32(y) - N / 2) * escala, z * escala}
		for j in 0 ..< 3 {
			mesh.vertices[k^ * 3 + j] = p[j]
			mesh.normals[k^ * 3 + j] = nrm[j]
		}
		k^ += 1
	}
	for gy in 0 ..< M {
		for gx in 0 ..< M {
			if !celda[gy * M + gx] do continue
			// a arriba-izquierda, b arriba-derecha, c abajo-derecha, d abajo-izquierda.
			a, b, cc, d := [2]int{gx, gy}, [2]int{gx + 1, gy}, [2]int{gx + 1, gy + 1}, [2]int{gx, gy + 1}
			// Frente (visto desde +z, antihorario) y espalda (al revés).
			for v in ([3][2]int{a, d, cc}) do vertice(&mesh, &k, c, h, celda, v.x, v.y, 1, escala)
			for v in ([3][2]int{a, cc, b}) do vertice(&mesh, &k, c, h, celda, v.x, v.y, 1, escala)
			for v in ([3][2]int{a, cc, d}) do vertice(&mesh, &k, c, h, celda, v.x, v.y, -1, escala)
			for v in ([3][2]int{a, b, cc}) do vertice(&mesh, &k, c, h, celda, v.x, v.y, -1, escala)
		}
	}
	rl.UploadMesh(&mesh, false)
	m.mesh = mesh
	m.cargada = true
	m.triangulos = celdas * 4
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
