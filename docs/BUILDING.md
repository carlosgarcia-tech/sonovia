# Compilar Sonovia desde el código fuente

Sonovia se compone de un workspace de crates Rust (`crates/`), una CLI
(`apps/cli`) y una app de escritorio Tauri con frontend TypeScript
(`apps/desktop`). La build normal incluye el motor de voz sin conexión, así que
el binario resultante se distribuye bajo **GPL-3.0-or-later**; consulta
[`docs/LICENSING.md`](LICENSING.md) y
[`THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md).

## 1. Requisitos

| Herramienta | Versión | Para qué |
| --- | --- | --- |
| Rust estable | 1.88+ (núcleo y CLI); 1.90+ (escritorio) | Compilar el workspace y la app. |
| Node.js | 20.19+ o 22.12+ | Frontend, Vite y Tauri CLI. |
| npm | incluido con Node | Dependencias del frontend. |
| Git | reciente | Clonar el repositorio. |
| Red | primera compilación | Descargar las librerías estáticas de sherpa-onnx. |

Instala Rust con `rustup` para tener también `rustfmt`, Clippy y el toolchain
correcto:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
rustup component add rustfmt clippy rust-analyzer
```

### Linux

La app usa WebKitGTK 4.1 y GStreamer. En Ubuntu o Debian:

```sh
sudo apt-get update
sudo apt-get install -y build-essential pkg-config \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev \
  libayatana-appindicator3-dev libxdo-dev libssl-dev patchelf libfuse2 \
  gstreamer1.0-plugins-good gstreamer1.0-plugins-ugly gstreamer1.0-libav
```

En Fedora: `webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel
gstreamer1-plugins-good gstreamer1-plugins-ugly-free`. En Arch:
`webkit2gtk-4.1 gtk3 libsoup3 librsvg gst-plugins-good gst-plugins-ugly`.

### Windows

Rust con el toolchain `stable-x86_64-pc-windows-msvc`, Visual Studio Build
Tools (C++) y Node.js. Windows 10/11 ya incluye WebView2; si falta, Tauri lo
instala al ejecutar el instalador.

## 2. Clonar y compilar el núcleo

```sh
git clone https://github.com/carlosgarcia-tech/sonovia.git
cd sonovia
cargo build --workspace
```

La primera compilación descarga las librerías estáticas de `sherpa-onnx`
(v1.13.8) desde GitHub. No hace falta instalar `espeak-ng`, ONNX Runtime ni
LAME por separado: viajan en esa descarga o se compilan con el crate.

Si compilas sin red o quieres fijar la descarga, guarda el archivo
`sherpa-onnx-v1.13.8-<plataforma>-static-lib.tar.bz2` en un directorio y apunta
la variable:

```sh
SHERPA_ONNX_ARCHIVE_DIR=/ruta/a/sherpa-libs cargo build --workspace
```

### CLI

```sh
cargo build --release -p sonovia-cli
./target/release/sonovia --help
```

La CLI normal incluye `--engine local`. Una build sin el motor local se hace
con:

```sh
cargo build -p sonovia-cli --no-default-features
```

Ese binario responde `E_CONFIG` si se pide `--engine local`; el resto de la CLI
funciona igual. Es útil para probar la app sin enlazar espeak-ng.

## 3. Modelos de voz

Los modelos no están en el repositorio ni en el instalador. La app pedirá
descargarlos al activar la voz sin conexión; esa descarga todavía no está
implementada, así que por ahora se colocan a mano.

La estructura que espera el motor es una carpeta por voz:

```text
~/.local/share/sonovia/models/
├── es_MX-claude-high/
│   ├── model.onnx
│   ├── tokens.txt
│   └── espeak-ng-data/
└── en_US-libritts_r-medium/
    ├── model.onnx
    ├── tokens.txt
    └── espeak-ng-data/
```

La app de escritorio usa ese directorio. La CLI acepta
`--local-models <directorio>` o la variable `SONOVIA_LOCAL_MODELS`.

Descarga los dos paquetes oficiales:

```sh
mkdir -p /tmp/piper && cd /tmp/piper
base=https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models
curl -L -O "$base/vits-piper-es_MX-claude-high.tar.bz2"
curl -L -O "$base/vits-piper-en_US-libritts_r-medium.tar.bz2"
tar -xjf vits-piper-es_MX-claude-high.tar.bz2
tar -xjf vits-piper-en_US-libritts_r-medium.tar.bz2
```

Cada paquete trae el `.onnx`, `tokens.txt`, `espeak-ng-data/` y la tarjeta del
modelo. Copia o enlaza los archivos con los nombres que espera Sonovia:

```sh
models="$HOME/.local/share/sonovia/models"
mkdir -p "$models/es_MX-claude-high" "$models/en_US-libritts_r-medium"

cp vits-piper-es_MX-claude-high/es_MX-claude-high.onnx \
  "$models/es_MX-claude-high/model.onnx"
cp vits-piper-es_MX-claude-high/tokens.txt \
  "$models/es_MX-claude-high/tokens.txt"
cp -r vits-piper-es_MX-claude-high/espeak-ng-data \
  "$models/es_MX-claude-high/espeak-ng-data"

cp vits-piper-en_US-libritts_r-medium/en_US-libritts_r-medium.onnx \
  "$models/en_US-libritts_r-medium/model.onnx"
cp vits-piper-en_US-libritts_r-medium/tokens.txt \
  "$models/en_US-libritts_r-medium/tokens.txt"
cp -r vits-piper-es_MX-claude-high/espeak-ng-data \
  "$models/en_US-libritts_r-medium/espeak-ng-data"
```

`espeak-ng-data` es el mismo para las dos voces; por eso se copia una sola vez
desde el paquete español. Si el paquete inglés ya lo incluye, puedes usar el
suyo. Los modelos son Apache-2.0 (`es_MX-claude-high`) y CC BY 4.0
(`en_US-libritts_r-medium`); las atribuciones están en
[`THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md).

Prueba sin red:

```sh
cargo run -q -p sonovia-cli -- tts \
  --engine local \
  --local-models "$models" \
  --input capitulo.txt \
  --audio-out capitulo.mp3
```

## 4. App de escritorio

```sh
cd apps/desktop
npm ci
npm run tauri dev
```

Para generar instaladores:

```sh
npm run tauri build -- --bundles deb,rpm,appimage   # Linux
npm run tauri build -- --bundles nsis,msi           # Windows
```

`npm run tauri build` compila el frontend con Vite y el shell con Cargo. La
feature `local` está activada por defecto; para compilar el shell sin el motor
local:

```sh
cd apps/desktop/src-tauri
cargo build --no-default-features
```

Esa variante sigue necesitando GTK/WebKit y no incluye la voz sin conexión.

## 5. Pruebas

Núcleo, CLI y todo el workspace:

```sh
./scripts/check.sh
```

Equivale a `cargo fmt --all -- --check`, `cargo check`/`clippy` con
`--all-features` y `cargo test --workspace --all-features`.

Frontend:

```sh
cd apps/desktop
npm test          # Vitest
npm run test:e2e  # Playwright con ?mock=1, sin backend real
```

La app de escritorio real necesita GTK/WebKit. Para trabajar solo con el
frontend, `npm run dev` sirve la interfaz en el navegador y `?mock=1` usa el
backend simulado; el CI compila y prueba la app real en Linux y Windows.

## 6. Problemas frecuentes

- **`gdk-3.0` o `webkit2gtk` no encontrados**: faltan los paquetes de desarrollo
  de GTK/WebKit de la sección 1. El workspace del núcleo no los necesita; solo
  `apps/desktop/src-tauri`.
- **La descarga de sherpa-onnx falla**: revisa la red o usa
  `SHERPA_ONNX_ARCHIVE_DIR` con el `.tar.bz2` ya descargado.
- **`E_LOCAL_MODEL`**: falta un archivo del modelo. El error nombra el primero
  que no encuentra; comprueba la estructura de la sección 3.
- **`E_CONFIG` con `--engine local`**: la build se hizo con
  `--no-default-features` o sin la feature `local`.
- **`E_RENDER_PROFILE`**: el capítulo se empezó a renderizar con otro motor. Hay
  que terminarlo con el motor anterior o rehacerlo; la interfaz para elegir
  llegará con la fase de capítulo incompleto.
