"""Ropa: vendas, tela rasgada que se mueve con onda, orillas rotas y arrugas."""
import math

from taller.lienzo import suave
from taller.paleta import mezcla
from taller.pincel import trazo


def rasgado(a, b, azar, hondo, n=9):
    """Orilla rota de tela entre dos puntos: picos disparejos, no un zigzag."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    l = math.hypot(dx, dy) or 1
    nx, ny = -dy / l, dx / l
    salida = [a]
    for i in range(1, n):
        t = (i + azar.uniform(-0.32, 0.32)) / n
        h = hondo * (azar.uniform(0.35, 1.0) if i % 2 else azar.uniform(-0.25, 0.2))
        salida.append((a[0] + dx * t + nx * h, a[1] + dy * t + ny * h))
    return salida + [b]


def vendas(c, a, b, ancho, paso, azar, sesgo, tonos, tinta):
    """Vueltas de venda a lo largo de a-b: cada una pisa a la anterior y deja su sombra.
    `tonos`: base, luz y sombra."""
    base, luz, sombra = tonos
    dx, dy = b[0] - a[0], b[1] - a[1]
    l = math.hypot(dx, dy)
    ux, uy = dx / l, dy / l

    def pintar():
        s = -paso
        while s < l + paso:
            inclina = sesgo * ancho * azar.uniform(0.6, 1.3)
            g = paso * azar.uniform(1.05, 1.4)
            def p(u, v):
                q = s + u + inclina * v
                return (a[0] + ux * q - uy * ancho * v, a[1] + uy * q + ux * ancho * v)
            comba = paso * 0.35
            arriba = suave([p(0, -1.1), p(comba, 0), p(0, 1.1)], 8, cerrada=False)
            abajo = suave([p(g, -1.1), p(g + comba, 0), p(g, 1.1)], 8, cerrada=False)
            c.forma(arriba + abajo[::-1], mezcla(base, azar.choice([luz, sombra]), azar.uniform(0.0, 0.38)))
            trazo(c, [p(g * 0.99, -1.1), p(g + comba, 0), p(g * 0.99, 1.1)], paso * 0.17, mezcla(sombra, tinta, 0.25), lambda t: 1, pasos=8)
            trazo(c, [p(g * 0.12, -0.9), p(comba + g * 0.12, 0), p(g * 0.12, 0.7)], paso * 0.09, luz, pasos=8)
            s += paso * azar.uniform(0.75, 1.1)
    c.dentro(pintar)


def arrugas(c, puntos, color, n, azar, grueso):
    """`n` arrugas sueltas dentro de la caja de `puntos`, sin salirse de la tela."""
    xs, ys = [p[0] for p in puntos], [p[1] for p in puntos]
    def pintar():
        for _ in range(n):
            x, y = azar.uniform(min(xs), max(xs)), azar.uniform(min(ys), max(ys))
            d, g = azar.uniform(-0.5, 0.5), azar.uniform(0.5, 1) * grueso
            trazo(c, [(x, y), (x + 4 * g * d, y + 5 * g), (x + 10 * g * d, y + 11 * g)], g, color, pasos=6)
    c.dentro(pintar)


def tela(pieza, nombre, padre, raiz, puntos, tonos, onda, azar, orilla, **extra):
    """Trapo suelto que ondea desde `raiz`: `puntos` son sus dos lados, de la raíz a la
    punta, y la orilla de la punta va rota. `pieza(nombre, **ajustes)` da la capa donde
    se pinta, cosida a `padre`."""
    base, luz, sombra = tonos
    c = pieza(nombre, padre=padre, perfil="lamina", radio=5, pivote=list(raiz), onda=onda, **extra)
    a, b = puntos
    final = rasgado(a[-1], b[-1], azar, orilla, 9)
    c.forma(suave(a, 10, cerrada=False) + final[1:-1] + suave(b, 10, cerrada=False)[::-1], base)
    n = 7
    for i in range(1, n):
        t = i / n
        q = [(p[0] + (r[0] - p[0]) * t, p[1] + (r[1] - p[1]) * t) for p, r in zip(a, b)]
        c.dentro(lambda q=q, i=i: trazo(c, q, azar.uniform(7, 30), mezcla(base, azar.choice((sombra, sombra, luz)), azar.uniform(0.35, 1)), pasos=10))
    return c
