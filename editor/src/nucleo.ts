// Envoltorio del núcleo en WASM (crates/zootropo-wasm): el mismo código de dibujo que
// el render final (RNF-03). No usa APIs del navegador, así que corre igual en Node
// para el banco y las pruebas.

interface Exportes {
  memory: WebAssembly.Memory;
  zoo_reservar(largo: number): number;
  zoo_asset(id: number, idLargo: number, datos: number, datosLargo: number): number;
  zoo_cargar(
    json: number,
    jsonLargo: number,
    toma: number,
    tomaLargo: number,
    ancho: number,
    alto: number,
    fps: number,
  ): number;
  zoo_validar(json: number, jsonLargo: number): number;
  zoo_cuadros(): number;
  zoo_dibujar(i: number): number;
  zoo_error(): number;
  zoo_error_largo(): number;
}

export type Carga = 'retocada' | 'preparada';

const codificador = new TextEncoder();
const decodificador = new TextDecoder();

export class Nucleo {
  private readonly e: Exportes;
  private ancho = 0;
  private alto = 0;

  private constructor(e: Exportes) {
    this.e = e;
  }

  static async crear(wasm: BufferSource): Promise<Nucleo> {
    const { instance } = await WebAssembly.instantiate(wasm, {});
    return new Nucleo(instance.exports as unknown as Exportes);
  }

  /** Otra instancia del mismo módulo ya compilado (una por worker). */
  static async desdeModulo(modulo: WebAssembly.Module): Promise<Nucleo> {
    const instancia = await WebAssembly.instantiate(modulo, {});
    return new Nucleo(instancia.exports as unknown as Exportes);
  }

  /** Copia `bytes` a un búfer del módulo, que la siguiente llamada consume. */
  private pasar(bytes: Uint8Array): [number, number] {
    const ptr = this.e.zoo_reservar(bytes.length);
    // La vista se crea después de reservar: reservar puede crecer la memoria.
    new Uint8Array(this.e.memory.buffer, ptr, bytes.length).set(bytes);
    return [ptr, bytes.length];
  }

  private error(): Error {
    const bytes = new Uint8Array(this.e.memory.buffer, this.e.zoo_error(), this.e.zoo_error_largo());
    return new Error(decodificador.decode(bytes));
  }

  asset(id: string, datos: Uint8Array): void {
    const [i, il] = this.pasar(codificador.encode(id));
    const [d, dl] = this.pasar(datos);
    if (this.e.zoo_asset(i, il, d, dl) < 0) throw this.error();
  }

  /** Valida el proyecto y deja lista la toma. Lanza el error del núcleo si no es válido. */
  cargar(json: string, toma: string, ancho: number, alto: number, fps: number): Carga {
    const [j, jl] = this.pasar(codificador.encode(json));
    const [t, tl] = this.pasar(codificador.encode(toma));
    const r = this.e.zoo_cargar(j, jl, t, tl, ancho, alto, fps);
    if (r < 0) throw this.error();
    this.ancho = ancho;
    this.alto = alto;
    return r === 0 ? 'retocada' : 'preparada';
  }

  /** Lanza el error del núcleo si el proyecto no es válido. */
  validar(json: string): void {
    const [j, jl] = this.pasar(codificador.encode(json));
    if (this.e.zoo_validar(j, jl) < 0) throw this.error();
  }

  cuadros(): number {
    return this.e.zoo_cuadros();
  }

  /**
   * Pixeles RGBA del cuadro `i`. Es una vista a la memoria del módulo: úsala antes de
   * volver a llamarlo (por ejemplo, con `putImageData`) y no la guardes.
   */
  dibujar(i: number): Uint8ClampedArray<ArrayBuffer> {
    const ptr = this.e.zoo_dibujar(i);
    if (ptr === 0) throw new Error('no hay una toma cargada');
    return new Uint8ClampedArray(this.e.memory.buffer as ArrayBuffer, ptr, this.ancho * this.alto * 4);
  }
}
