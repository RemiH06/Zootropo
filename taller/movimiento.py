"""Movimiento: la caminata de una figura de perfil y sus pisadas.

La caminata sale de dónde pisa cada pie: el apoyo no se mueve en el mundo y las piernas
se resuelven hacia él (dos huesos, ley de cosenos), así que los pies no patinan.
"""
import math

from taller.actuacion import bezier


def rotar(p, grados):
    s, c = math.sin(math.radians(grados)), math.cos(math.radians(grados))
    return p[0] * c - p[1] * s, p[0] * s + p[1] * c


def mezcla_suave(a, b, t):
    return a + (b - a) * bezier(0.42, 0.58, min(1, max(0, t)))


class Caminata:
    """Caminar de perfil hacia la derecha con las `medidas` de una figura.

    `ciclo`: segundos de un paso de cada pie; `velocidad`: metros por segundo; `apoyo`:
    parte del ciclo con el pie en el suelo; `peso`: cuánto baja la cadera y cuánto
    oscila (pixeles), más baja con los dos pies en el suelo."""

    def __init__(self, medidas, ciclo, velocidad, apoyo, peso):
        self.medidas, self.ciclo, self.velocidad, self.apoyo, self.peso = medidas, ciclo, velocidad, apoyo, peso
        self.zancada = ciclo * velocidad * medidas.metro

    def pie(self, u):
        """Tobillo (respecto a la cadera en reposo) e inclinación del pie en la fase `u`."""
        apoyo = self.apoyo
        plano = lambda u: (self.zancada * (apoyo / 2 - u) - 14, self.medidas.tobillo[1])
        if u < apoyo:
            x, y = plano(u)
            if u < 0.09:  # entra con el talón
                g, eje = mezcla_suave(-17, 0, u / 0.09), self.medidas.talon
            else:
                g, eje = mezcla_suave(0, 46, (u - 0.36) / (apoyo - 0.36)), self.medidas.bola
            r = rotar(eje, g)
            return x + eje[0] - r[0], y + eje[1] - r[1], g
        (x0, y0, g0), (x1, y1, g1) = self.pie(apoyo - 1e-6), self.pie(0)
        t = (u - apoyo) / (1 - apoyo)
        s = bezier(0.36, 0.6, t)
        alza = 62 * math.sin(math.pi * t ** 0.8)
        return x0 + (x1 - x0) * s, y0 + (y1 - y0) * s - alza, g0 + (g1 - g0) * bezier(0.2, 0.7, t)

    def claves(self, duracion, fps, inicio=0.0):
        """{(parámetro, pieza): [(t, valor)]} de la cadera y las piernas, cuadro a cuadro.
        Piezas: `cadera`, y `muslo-`, `pantorrilla-` y `pie-` de `cercana` y `lejana`."""
        med = self.medidas
        l1, l2 = med.rodilla[1] - med.cadera[1], med.tobillo[1] - med.rodilla[1]
        k = {}

        def pon(parametro, pieza, t, v):
            k.setdefault((parametro, pieza), []).append((t, round(v, 3)))
        for i in range(round(duracion * fps) + 1):
            t = i / fps
            fase = t / self.ciclo + inicio
            # Más baja con los dos pies en el suelo; el peso cae un poco después del contacto.
            baja = self.peso[0] + self.peso[1] * math.cos(4 * math.pi * (fase - 0.07))
            pon("mueve_y", "cadera", t, baja)
            for lado, desfase, sube in (("cercana", 0.0, 0), ("lejana", 0.5, 13)):
                x, y, g = self.pie((fase + desfase) % 1)
                dx, dy = x, y - sube - med.cadera[1] - baja
                d = min(math.hypot(dx, dy), l1 + l2 - 0.5)
                a = math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))
                b = math.acos((l1 * l1 + l2 * l2 - d * d) / (2 * l1 * l2))
                recto = math.atan2(dx, dy)  # de la vertical hacia el frente
                muslo = -math.degrees(recto + a)
                rodilla = 180 - math.degrees(b)
                pon("rotacion", f"muslo-{lado}", t, muslo)
                pon("rotacion", f"pantorrilla-{lado}", t, rodilla)
                pon("rotacion", f"pie-{lado}", t, g - muslo - rodilla)
        return k

    def pisadas(self, x0, distancia, duracion, inicio=0.0, antes=40, foco_y=0.07):
        """Huellas en el mundo: las de la caminata y las que ya venía dejando."""
        salida = []
        for lado, desfase in ((-foco_y, 0.0), (foco_y, 0.5)):
            n0 = math.floor(inicio + desfase)
            for n in range(n0 - antes, n0 + math.ceil(duracion / self.ciclo) + 2):
                t = (n - desfase - inicio) * self.ciclo  # cuando ese pie toca
                if t > duracion:
                    continue
                x = x0 + self.velocidad * t + (self.zancada * self.apoyo / 2 + 10) / self.medidas.metro
                salida.append([round(x, 3), round(distancia + lado, 3), round(t + 0.14, 3)])
        return salida
