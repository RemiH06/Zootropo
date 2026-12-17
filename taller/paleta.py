"""Colores: de `#rrggbb` a tupla, mezclas entre dos tonos y de vuelta a texto."""


def rgb(c):
    return tuple(int(c[i:i + 2], 16) for i in (1, 3, 5))


def mezcla(a, b, t):
    a, b = (rgb(c) if isinstance(c, str) else c for c in (a, b))
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def hexa(c):
    return c if isinstance(c, str) else "#%02x%02x%02x" % tuple(c)


def tono(a, b, t):
    return hexa(mezcla(a, b, t))
