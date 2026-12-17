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
    oscila (pixeles), más baja con los dos pies en el suelo.

    La forma: `pie`, (grados del talón al entrar, grados del pie al despegar, pixeles que
    sube en el aire); `balanceo`, grados que la pelvis se inclina adelante y atrás en cada
    paso (gira en la cadera; lo de arriba la hereda y lo compensa quien anima el torso,
    con `giro`); `brazo`, (grados, retraso en ciclos) del brazo que se mece con la pierna
    cercana, que es el lejano."""

    def __init__(self, medidas, ciclo, velocidad, apoyo, peso, pie=(-17, 46, 62), balanceo=0.0, brazo=(0.0, 0.0)):
        self.medidas, self.ciclo, self.velocidad, self.apoyo, self.peso = medidas, ciclo, velocidad, apoyo, peso
        self.talon, self.despegue, self.alza = pie
        self.balanceo, self.brazo_ = balanceo, brazo
        self.zancada = ciclo * velocidad * medidas.metro
        self.muslo, self.tibia = medidas.rodilla[1] - medidas.cadera[1], medidas.tobillo[1] - medidas.rodilla[1]
        self.alcance = self.muslo + self.tibia - 0.5

    def cadera(self, fase, pies):
        """Cuánto baja la cadera: `peso`, más baja con los dos pies en el suelo y el peso
        un poco después del contacto. Si la zancada pide más pierna de la que hay, baja lo
        que falte."""
        baja = self.peso[0] + self.peso[1] * math.cos(4 * math.pi * (fase - 0.07))
        falta = max(max(0.0, y - sube - self.medidas.cadera[1] - baja - math.sqrt(max(0.0, self.alcance ** 2 - x * x))) for _, sube, (x, y, _) in pies)
        if falta > 0.15 * (self.muslo + self.tibia):
            raise ValueError(f"la zancada pide bajar la cadera {falta:.0f} px: más lenta o con ciclo más corto")
        return baja + falta

    def giro(self, fase):
        """Grados de la pelvis: adelante (negativo) al cargar el peso, atrás al despegar."""
        return -self.balanceo * math.cos(4 * math.pi * (fase - 0.1))

    def vaiven(self, fase, retraso=0.0):
        """De −1 (adelante) a 1 (atrás): el brazo lejano va adelante cuando pisa la pierna
        cercana, con el retraso del brazo y `retraso` más (antebrazo, mano)."""
        return -math.cos(2 * math.pi * (fase - self.brazo_[1] - retraso))

    def brazo(self, fase):
        """Grados del brazo lejano respecto a su pose."""
        return self.brazo_[0] * self.vaiven(fase)

    def plano(self, u):
        """Dónde queda el tobillo del pie plano (respecto a la cadera) en la fase `u`: va
        hacia atrás tan rápido como avanza la figura."""
        return self.zancada * (self.apoyo / 2 - u) - 14

    def pie(self, u):
        """Tobillo (respecto a la cadera en reposo) e inclinación del pie en la fase `u`."""
        apoyo = self.apoyo
        if u < apoyo:
            x, y = self.plano(u), self.medidas.tobillo[1]
            if u < 0.09:  # entra con el talón
                g, eje = mezcla_suave(self.talon, 0, u / 0.09), self.medidas.talon
            else:
                g, eje = mezcla_suave(0, self.despegue, (u - 0.36) / (apoyo - 0.36)), self.medidas.bola
            r = rotar(eje, g)
            return x + eje[0] - r[0], y + eje[1] - r[1], g
        (x0, y0, g0), (x1, y1, g1) = self.pie(apoyo - 1e-6), self.pie(0)
        t = (u - apoyo) / (1 - apoyo)
        s = bezier(0.36, 0.6, t)
        alza = self.alza * math.sin(math.pi * t ** 0.8)
        return x0 + (x1 - x0) * s, y0 + (y1 - y0) * s - alza, g0 + (g1 - g0) * bezier(0.2, 0.7, t)

    def claves(self, duracion, fps, inicio=0.0):
        """{(parámetro, pieza): [(t, valor)]} de la cadera y las piernas, cuadro a cuadro.
        Piezas: `cadera` (gira en la articulación de la cadera), y `muslo-`, `pantorrilla-` y `pie-` de `cercana` y `lejana`."""
        med, l1, l2, alcance = self.medidas, self.muslo, self.tibia, self.alcance
        k = {}

        def pon(parametro, pieza, t, v):
            k.setdefault((parametro, pieza), []).append((t, round(v, 3)))
        for i in range(round(duracion * fps) + 1):
            t = i / fps
            fase = t / self.ciclo + inicio
            pies = [(lado, sube, self.pie((fase + desfase) % 1)) for lado, desfase, sube in (("cercana", 0.0, 0), ("lejana", 0.5, 13))]
            baja = self.cadera(fase, pies)
            pon("mueve_y", "cadera", t, baja)
            giro = self.giro(fase) if self.balanceo else 0.0
            if self.balanceo:
                pon("rotacion", "cadera", t, giro)
            for lado, sube, (x, y, g) in pies:
                dx, dy = x, y - sube - med.cadera[1] - baja
                d = min(math.hypot(dx, dy), alcance)
                a = math.acos((l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))
                b = math.acos((l1 * l1 + l2 * l2 - d * d) / (2 * l1 * l2))
                recto = math.atan2(dx, dy)  # de la vertical hacia el frente
                muslo = -math.degrees(recto + a)
                rodilla = 180 - math.degrees(b)
                pon("rotacion", f"muslo-{lado}", t, muslo - giro)  # el muslo hereda la pelvis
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
                x = x0 + self.velocidad * t + (self.plano(0) + 24) / self.medidas.metro
                salida.append([round(x, 3), round(distancia + lado, 3), round(t + 0.14, 3)])
        return salida
