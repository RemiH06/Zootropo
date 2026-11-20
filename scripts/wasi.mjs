// Corre el CLI compilado a WASM (wasm32-wasip1) con el WASI de Node, para comparar
// su hash de cuadros con el del binario nativo (RNF-03: mismo motor, mismos pixeles).
//
//   cargo build --release --target wasm32-wasip1 -p zootropo
//   node scripts/wasi.mjs target/wasm32-wasip1/release/zootropo.wasm . render /repo/ejemplos/corazon.zoo.json
//
// La carpeta del segundo argumento se monta como /repo dentro de WASM.
// En Git Bash, antepón MSYS_NO_PATHCONV=1: si no, convierte /repo en una ruta de Windows.
import { readFile } from 'node:fs/promises';
import { WASI } from 'node:wasi';

const [wasmPath, repo, ...args] = process.argv.slice(2);
if (!wasmPath || !repo) {
  console.error('uso: node scripts/wasi.mjs <zootropo.wasm> <carpeta del repo> <argumentos de zootropo>');
  process.exit(2);
}
const wasi = new WASI({ version: 'preview1', args: ['zootropo', ...args], preopens: { '/repo': repo } });
const module = await WebAssembly.compile(await readFile(wasmPath));
const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
process.exitCode = wasi.start(instance);
